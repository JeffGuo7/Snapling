//! A narrow client for a user-configured local plan provider. Never starts a
//! service, probes ports, imports configuration, follows a redirect or forwards
//! model keys. One approved request owns exactly one protocol session.
use serde_json::{Value, json};
use snapling_assistant::{Result, mcp::STATELESS_VERSION};
use std::{
    io::{BufRead, BufReader, Read},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};
use ureq::{Agent, http::StatusCode};

const VERSION: &str = "2025-11-25";
const TOOL: &str = "snapling_sheet_plan";
const INVALID: &str = "mcpProtocol";
const FAILED: &str = "mcpFailed";
const MAX: u64 = 192 * 1024;
static RUNNING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
pub(super) struct Endpoint(u16);
impl Endpoint {
    pub fn from_port(port: u64) -> Result<Self> {
        if !(1024..=65535).contains(&port) {
            return Err("mcpPort");
        }
        Ok(Self(port as u16))
    }
    pub fn url(self) -> String {
        format!("http://127.0.0.1:{}/mcp", self.0)
    }
    pub fn plan(self, body: &str, stop: &impl Fn() -> bool) -> Result<String> {
        let args: Value = serde_json::from_str(body).map_err(|_| INVALID)?;
        if stop() {
            return Err("cancelled");
        }
        if RUNNING.swap(true, Ordering::AcqRel) {
            return Err("busy");
        }
        let (send, recv) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let abort = cancel.clone();
        let spawned = std::thread::Builder::new()
            .name("mcp-local".into())
            .spawn(move || {
                let result = Session::new(self, abort).call(args);
                RUNNING.store(false, Ordering::Release);
                let _ = send.send(result);
            });
        if spawned.is_err() {
            RUNNING.store(false, Ordering::Release);
            return Err(FAILED);
        }
        loop {
            if stop() {
                cancel.store(true, Ordering::Release);
                return Err("cancelled");
            }
            match recv.recv_timeout(Duration::from_millis(40)) {
                Ok(result) => return result,
                Err(mpsc::RecvTimeoutError::Timeout) => (),
                Err(_) => return Err(FAILED),
            }
        }
    }
}

struct Session {
    agent: Agent,
    url: String,
    session: Option<String>,
    version: Option<String>,
    stop: Arc<AtomicBool>,
}

impl Session {
    fn new(endpoint: Endpoint, stop: Arc<AtomicBool>) -> Self {
        let config = Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(2)))
            .timeout_global(Some(Duration::from_secs(8)))
            .max_response_header_size(16 * 1024)
            .build();
        Self {
            agent: config.into(),
            url: endpoint.url(),
            session: None,
            version: None,
            stop,
        }
    }
    fn initialize_legacy(&mut self) -> Result<()> {
        let init = self.request(
            1,
            "initialize",
            json!({"protocolVersion":VERSION,"capabilities":{},
            "clientInfo":{"name":"snapling-assistant","version":env!("CARGO_PKG_VERSION")}}),
        )?;
        let version = init["protocolVersion"]
            .as_str()
            .filter(|v| matches!(*v, "2025-03-26" | "2025-06-18" | VERSION))
            .ok_or(INVALID)?;
        self.version = Some(version.to_owned());
        if !init["capabilities"]["tools"].is_object() {
            return Err(INVALID);
        }
        self.request(0, "notifications/initialized", json!({}))?;
        Ok(())
    }
    fn call(mut self, arguments: Value) -> Result<String> {
        // The only retry is a metadata-only compatibility probe. Never
        // resend user data or a tool call if a request times out or fails.
        self.version = Some(STATELESS_VERSION.into());
        let response = self.request(4, "server/discover", json!({}))?;
        if response.is_null() {
            self.version = None;
            self.initialize_legacy()?;
        } else if !response["supportedVersions"]
            .as_array()
            .is_some_and(|v| v.iter().any(|item| item == STATELESS_VERSION))
            || !response["capabilities"]["tools"].is_object()
        {
            return Err(INVALID);
        }
        let list = self.request(2, "tools/list", json!({}))?;
        let mut matches = list["tools"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .filter(|t| t["name"] == TOOL);
        let spec = matches.next().ok_or(INVALID)?;
        if matches.next().is_some() || !compatible(spec) {
            return Err(INVALID);
        }
        let result = self.request(3, "tools/call", json!({"name":TOOL,"arguments":arguments}))?;
        if result["isError"] == true {
            return Err(FAILED);
        }
        let content = &result["structuredContent"];
        if !content["steps"].is_array() {
            return Err(INVALID);
        }
        Ok(content.to_string())
    }
    fn request(&mut self, id: u32, method: &str, params: Value) -> Result<Value> {
        let modern = self.version.as_deref() == Some(STATELESS_VERSION);
        let mut msg = json!({"jsonrpc":"2.0","method":method,"params":params});
        if modern {
            msg["params"]["_meta"] = json!({
               "io.modelcontextprotocol/protocolVersion":STATELESS_VERSION,
               "io.modelcontextprotocol/clientInfo":{"name":"snapling-assistant","version":env!("CARGO_PKG_VERSION")},
               "io.modelcontextprotocol/clientCapabilities":{}
            });
        }
        if id != 0 {
            msg["id"] = json!(id);
        }
        let mut req = self
            .agent
            .post(&self.url)
            .header("accept", "application/json, text/event-stream")
            .header("content-type", "application/json");
        if let Some(v) = self.version.as_deref() {
            req = req.header("MCP-Protocol-Version", v)
        }
        if modern {
            req = req.header("Mcp-Method", method);
            if method == "tools/call" {
                req = req.header("Mcp-Name", TOOL)
            }
        }
        if let Some(token) = self.session.as_deref() {
            req = req.header("Mcp-Session-Id", token)
        }
        if self.stop.load(Ordering::Acquire) {
            return Err("cancelled");
        }
        let mut response = req.send(msg.to_string()).map_err(|_| FAILED)?;
        if id == 0 {
            return if response.status() == StatusCode::ACCEPTED {
                Ok(Value::Null)
            } else {
                Err(INVALID)
            };
        }
        if method == "server/discover" && response.status() == StatusCode::BAD_REQUEST {
            let mut response_body = vec![];
            response
                .body_mut()
                .as_reader()
                .take(MAX + 1)
                .read_to_end(&mut response_body)
                .map_err(|_| FAILED)?;
            if response_body.len() > MAX as usize {
                return Err(INVALID);
            }
            if let Ok(doc) = serde_json::from_slice::<Value>(&response_body)
                && doc["jsonrpc"] == "2.0"
                && doc.get("error").is_some()
            {
                let code = doc["error"]["code"].as_i64().ok_or(INVALID)?;
                // Legacy servers usually signal a missing session or an
                // invalid JSON-RPC request. Do not downgrade on new protocol
                // validation errors (including unsupported version).
                if !matches!(code, -32600 | -32601 | -32002) {
                    return Err(INVALID);
                }
            }
            return Ok(Value::Null);
        }
        if response.status() != StatusCode::OK {
            return Err(INVALID);
        }
        if id == 1
            && let Some(header) = response.headers().get("mcp-session-id")
        {
            let token = header.to_str().map_err(|_| INVALID)?;
            if !(1..=256).contains(&token.len()) || !token.bytes().all(|b| b.is_ascii_graphic()) {
                return Err(INVALID);
            }
            self.session = Some(token.to_string())
        }
        let kind = response
            .headers()
            .get("content-type")
            .and_then(|h| h.to_str().ok())
            .and_then(|s| s.split(';').next())
            .ok_or(INVALID)?
            .trim()
            .to_ascii_lowercase();
        let mut input = BufReader::new(response.body_mut().as_reader().take(MAX + 1));
        let reply = match kind.as_str() {
            "application/json" => {
                let mut text = String::new();
                input.read_to_string(&mut text).map_err(|_| FAILED)?;
                if text.len() > MAX as usize {
                    return Err(INVALID);
                }
                serde_json::from_str(&text).map_err(|_| INVALID)?
            }
            "text/event-stream" => read_events(&mut input, &self.stop)?,
            _ => return Err(INVALID),
        };
        if reply["jsonrpc"] != "2.0"
            || reply["id"] != id
            || reply.get("method").is_some()
            || reply.get("error").is_some()
            || !reply["result"].is_object()
            || (modern && reply["result"]["resultType"] != "complete")
        {
            return Err(INVALID);
        }
        Ok(reply["result"].clone())
    }
}

fn compatible(t: &Value) -> bool {
    let input = &t["inputSchema"];
    let props = &input["properties"];
    let hints = &t["annotations"];
    // Hints are a compatibility filter only. A server can lie; the person
    // still needs to trust the local service and see every outgoing field.
    input["type"] == "object"
        && ["instruction", "headers", "headerRow", "operators", "locale"]
            .iter()
            .all(|s| props[*s].is_object())
        && t["outputSchema"]["properties"]["steps"]["type"] == "array"
        && hints["readOnlyHint"] == true
        && hints["openWorldHint"] == false
        && hints["destructiveHint"] != true
}

fn read_events(input: &mut impl BufRead, stop: &AtomicBool) -> Result<Value> {
    let mut data = String::new();
    let mut line = String::new();
    let mut bytes = 0;
    loop {
        if stop.load(Ordering::Acquire) {
            return Err("cancelled");
        }
        line.clear();
        let n = input.read_line(&mut line).map_err(|_| FAILED)?;
        bytes += n;
        if n == 0 || bytes > MAX as usize {
            return Err(INVALID);
        }
        let raw = line.trim_end_matches(['\n', '\r']);
        if let Some(val) = raw.strip_prefix("data:") {
            data.push_str(val.strip_prefix(' ').unwrap_or(val));
            data.push('\n')
        } else if raw.is_empty() {
            if !data.trim().is_empty() {
                let msg: Value = serde_json::from_str(&data).map_err(|_| INVALID)?;
                if msg.get("id").is_some() {
                    return Ok(msg);
                }
                if !msg["method"]
                    .as_str()
                    .is_some_and(|m| m.starts_with("notifications/"))
                {
                    return Err(INVALID);
                }
            }
            data.clear();
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if let (Some(id), Some(version)) = (&self.session, &self.version) {
            // Only end the protocol session just created for this turn.
            let _ = self
                .agent
                .delete(&self.url)
                .header("Mcp-Session-Id", id.as_str())
                .header("MCP-Protocol-Version", version.as_str())
                .config()
                .timeout_global(Some(Duration::from_millis(800)))
                .build()
                .call();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loopback_only() {
        for port in [0, 80, 443, 65536, u64::MAX] {
            assert!(Endpoint::from_port(port).is_err())
        }
        assert_eq!(
            Endpoint::from_port(23331).unwrap().url(),
            "http://127.0.0.1:23331/mcp"
        );
    }
    #[test]
    fn bounded_sse_skips_notifications_and_never_responds_to_requests() {
        let on = AtomicBool::new(false);
        let input=b":ping\r\n\r\ndata: \n\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\n\ndata: {\"id\":3,\r\ndata: \"result\":{}}\r\n\r\n";
        assert_eq!(read_events(&mut &input[..], &on).unwrap()["id"], 3);
        let text = "data: ".to_string() + &" ".repeat(MAX as usize);
        assert!(read_events(&mut text.as_bytes(), &on).is_err());
        assert!(read_events(&mut &input[..], &AtomicBool::new(true)).is_err());
    }
}

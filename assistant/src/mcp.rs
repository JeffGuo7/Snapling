//! Optional MCP stdio transport for external agents. It only transforms
//! inline data supplied by the caller. It cannot read the desktop session,
//! open files, access credentials, write the clipboard or invoke a shell.
use crate::{action::Plan, book::Book, intent::LANGUAGES, session::Session};
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};

const LIMIT: u64 = 192 * 1024;
pub const STATELESS_VERSION: &str = "2026-07-28";
const VERSION: &str = "2025-11-25";
const TOOL: &str = "snapling_sheet_preview";

fn tool() -> Value {
    json!({"name":TOOL,"title":"Preview spreadsheet edits",
        "description":"Apply local edits to caller-supplied CSV/TSV and return changed cells. No file access. Provide a supported command or a plan, never both. Up to 200 records. The desktop document is never accessed.",
        "inputSchema":{"type":"object","additionalProperties":false,
        "properties":{"table":{"type":"string","maxLength":65536},"locale":{"type":"string","enum":LANGUAGES},
            "command":{"type":"string","maxLength":2048},
            "plan":{"type":"object","properties":{"steps":{"type":"array","minItems":1,"maxItems":8,
                "items":{"type":"object","properties":{"op":{"type":"string","enum":["trim","fill","assign","set","match","addColumn","replace","calculate","shipping","duplicates"]}},"required":["op"]}}},"required":["steps"],"additionalProperties":false}},
        "required":["table"]},
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}})
}

fn preview(args: &Value) -> crate::Result<Value> {
    let map = args.as_object().ok_or("invalid")?;
    if map
        .keys()
        .any(|s| !matches!(s.as_str(), "table" | "command" | "plan" | "locale"))
    {
        return Err("invalid");
    }
    let data = args["table"]
        .as_str()
        .filter(|t| t.len() <= 65536)
        .ok_or("tooBig")?;
    let b = Book::text(data)?;
    if b.grid().rows.len() > 201 || b.grid().draft.width > 32 {
        return Err("tooBig");
    }
    let language = if let Some(locale) = map.get("locale") {
        LANGUAGES
            .iter()
            .position(|s| Some(*s) == locale.as_str())
            .ok_or("invalid")?
    } else {
        0
    };
    let mut session = Session::default();
    session.language = language;
    session.load(b);
    let p = match (map.get("command"), map.get("plan")) {
        (Some(c), None) => session.plan(c.as_str().ok_or("invalid")?)?,
        (None, Some(p)) => Plan::parse(&p.to_string())?,
        _ => return Err("invalid"),
    };
    session.perform(session.revision, &p, &|| false)?;
    let g = session.document()?.grid();
    let result=g.draft.changes.iter().map(|(&(r,c),e)|json!({"row":g.rows[r].number,"column":crate::grid::letters(c),"before":g.source(r,c),"after":e.text})).collect::<Vec<_>>();
    let body = json!({"changes":result,"count":result.len()});
    if body.to_string().len() > 128 * 1024 {
        return Err("tooBig");
    }
    Ok(body)
}

#[derive(Default)]
struct Channel {
    initialized: bool,
    ready: bool,
}
fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
impl Channel {
    fn answer(&mut self, r: Value) -> Option<Value> {
        let id = &r["id"];
        if r["jsonrpc"] != "2.0" || !r["method"].is_string() {
            return Some(error(id, -32600, "Invalid Request"));
        }
        if r.get("id").is_none() {
            if r["method"] == "notifications/initialized" && self.initialized {
                self.ready = true
            }
            return None;
        }
        if !id.is_string() && !id.is_i64() {
            return Some(error(&Value::Null, -32600, "Invalid Request"));
        }
        let params = &r["params"];
        let version = params["_meta"].get("io.modelcontextprotocol/protocolVersion");
        let modern = version.is_some();
        if let Some(value) = version
            && value != STATELESS_VERSION
        {
            let mut reply = error(id, -32022, "Unsupported protocol version");
            reply["error"]["data"] = json!({"supported":[STATELESS_VERSION],"requested":value});
            return Some(reply);
        }
        let mut result = match r["method"].as_str()? {
            "server/discover" if modern => json!({"supportedVersions":[STATELESS_VERSION],
                "capabilities":{"tools":{}}}),
            "initialize" if !modern && !self.initialized => {
                self.initialized = true;
                let v = match params["protocolVersion"].as_str() {
                    Some(s @ ("2024-11-05" | "2025-03-26" | "2025-06-18")) => s,
                    _ => VERSION,
                };
                json!({"protocolVersion":v,"capabilities":{"tools":{"listChanged":false}},
                    "serverInfo":{"name":"snapling-local","version":env!("CARGO_PKG_VERSION")}})
            }
            "ping" => json!({}),
            _ if !modern && !self.ready => return Some(error(id, -32002, "Not initialized")),
            "tools/list" => json!({"tools":[tool()]}),
            "tools/call" if params["name"] == TOOL => match preview(&params["arguments"]) {
                Ok(body) => {
                    json!({"content":[{"type":"text","text":body.to_string()}],"structuredContent":body,"isError":false})
                }
                Err(code) => json!({"content":[{"type":"text","text":code}],"isError":true}),
            },
            "tools/call" => return Some(error(id, -32602, "Unknown tool")),
            _ => return Some(error(id, -32601, "Method not found")),
        };
        if modern {
            result["resultType"] = json!("complete");
            result["_meta"] = json!({"io.modelcontextprotocol/serverInfo":{"name":"snapling-local","version":env!("CARGO_PKG_VERSION")}});
        }
        Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
    }
}

pub fn serve(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut state = Channel::default();
    loop {
        let mut buf = Vec::new();
        let n = (&mut input).take(LIMIT + 1).read_until(b'\n', &mut buf)?;
        if n == 0 || n > LIMIT as usize {
            return Ok(());
        }
        let reply = match serde_json::from_slice(&buf) {
            Err(_) => Some(error(&Value::Null, -32700, "Parse error")),
            Ok(r) => state.answer(r),
        };
        if let Some(v) = reply {
            writeln!(output, "{v}")?;
            output.flush()?
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_resources_or_paths_via_stdio() {
        let mut c = Channel::default();
        let req =
            |id: u32, m: &str, p: Value| json!({"jsonrpc":"2.0","id":id,"method":m,"params":p});
        assert!(
            c.answer(req(0, "tools/list", json!({})))
                .unwrap()
                .get("error")
                .is_some()
        );
        c.answer(req(1, "initialize", json!({})));
        c.answer(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        let a = json!({"name":TOOL,"arguments":{"table":"A,B\n1,2\n","command":"C = A+B"}});
        assert_eq!(
            c.answer(req(2, "tools/call", a.clone())).unwrap()["result"]["structuredContent"]["changes"]
                [1]["after"],
            "3"
        );
        let mut a = a;
        a["arguments"]["path"] = json!("unauthorized");
        assert_eq!(
            c.answer(req(3, "tools/call", a)).unwrap()["result"]["isError"],
            true
        );
        assert!(
            c.answer(req(4, "resources/read", json!({})))
                .unwrap()
                .get("error")
                .is_some()
        );
    }
}

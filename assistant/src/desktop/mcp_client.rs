//! Sheet-specific adapter. Other tools live in the task hub.
use super::transport::Endpoint;
use serde_json::{Value, json};
use snapling_assistant::Result;
const TOOL: &str = "snapling_sheet_plan";
const INVALID: &str = "mcpProtocol";
const FAILED: &str = "mcpFailed";
impl Endpoint {
    pub fn plan(self, body: &str, stop: &impl Fn() -> bool) -> Result<String> {
        let arguments: Value = serde_json::from_str(body).map_err(|_| INVALID)?;
        self.with_session(stop, move |session| {
            let list = session.request(2, "tools/list", json!({}))?;
            let mut matches = list["tools"]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .filter(|t| t["name"] == TOOL);
            let spec = matches.next().ok_or(INVALID)?;
            if matches.next().is_some() || !compatible(spec) {
                return Err(INVALID);
            }
            let result =
                session.request(3, "tools/call", json!({"name":TOOL,"arguments":arguments}))?;
            if result["isError"] == true {
                return Err(FAILED);
            }
            let content = &result["structuredContent"];
            if !content["steps"].is_array() {
                return Err(INVALID);
            }
            Ok(content.to_string())
        })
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

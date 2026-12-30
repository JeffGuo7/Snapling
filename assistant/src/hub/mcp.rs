//! Explicitly connected, session-scoped tools. Re-list in the same session
//! before a call so an approval cannot silently transfer to a different schema.
use super::transport::{Endpoint, Session};
use serde_json::{Value, json};
use snapling_assistant::Result;
const BAD: &str = "mcpProtocol";
const ARGS: &str = "arguments";

#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    pub endpoint: Endpoint,
    pub name: String,
    pub schema: Value,
    pub description: String,
}
pub fn port(s: &str) -> Result<Endpoint> {
    let s = s.trim();
    let s = s
        .strip_prefix("http://127.0.0.1:")
        .and_then(|s| s.strip_suffix("/mcp"))
        .unwrap_or(s);
    Endpoint::from_port(s.parse().map_err(|_| "mcpPort")?)
}
fn list(session: &mut Session, endpoint: Endpoint) -> Result<Vec<Remote>> {
    let mut items = vec![];
    let mut params = json!({});
    let mut bytes = 0;
    for page in 0..8 {
        let result = session.request(10 + page, "tools/list", params)?;
        for entry in result["tools"].as_array().ok_or(BAD)? {
            let name = entry["name"]
                .as_str()
                .filter(|n| {
                    (1..=96).contains(&n.len())
                        && n.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
                })
                .ok_or(BAD)?;
            let schema = &entry["inputSchema"];
            if schema["type"] != "object"
                || schema.get("properties").is_some_and(|p| !p.is_object())
                || items.iter().any(|t: &Remote| t.name == name)
            {
                return Err(BAD);
            }
            let description = entry["description"].as_str().unwrap_or("").to_owned();
            if description.contains('\0')
                || schema["properties"]
                    .as_object()
                    .is_some_and(|fields| fields.keys().any(|k| k.chars().any(char::is_control)))
            {
                return Err(BAD);
            }
            bytes += schema.to_string().len() + description.len();
            if items.len() >= 96 || bytes > 256 * 1024 {
                return Err("tooBig");
            }
            items.push(Remote {
                endpoint,
                name: name.to_owned(),
                schema: schema.clone(),
                description,
            })
        }
        if result["nextCursor"].is_null() {
            return Ok(items);
        }
        params = json!({"cursor":result["nextCursor"].as_str().filter(|s|s.len()<=1024&&!s.is_empty()).ok_or(BAD)?});
    }
    Err(BAD)
}
pub fn discover(endpoint: Endpoint, stop: &impl Fn() -> bool) -> Result<Vec<Remote>> {
    endpoint.with_session(stop, move |s| list(s, endpoint))
}

fn matches_type(value: &Value, schema: &Value) -> bool {
    let expected = schema.get("type");
    let fits = |kind: &str| match kind {
        "string" => value.is_string(),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "object" => value.is_object(),
        "array" => value.is_array(),
        "null" => value.is_null(),
        _ => false,
    };
    let valid = match expected {
        None => true,
        Some(Value::String(s)) => fits(s),
        Some(Value::Array(a)) => a.iter().any(|k| k.as_str().is_some_and(fits)),
        _ => false,
    };
    valid
        && schema
            .get("enum")
            .is_none_or(|e| e.as_array().is_some_and(|a| a.contains(value)))
}
impl Remote {
    pub fn id(&self) -> String {
        format!("mcp.{}.{}", self.endpoint.port(), self.name)
    }
    pub fn arguments(&self, text: &str) -> Result<Value> {
        let props = self.schema["properties"].as_object();
        let input = if text.trim().is_empty() {
            json!({})
        } else if text.trim_start().starts_with('{') {
            serde_json::from_str(text).map_err(|_| ARGS)?
        } else if let Some(p) = props
            && p.len() == 1
            && let Some((field, spec)) = p.iter().next()
            && spec["type"] == "string"
        {
            json!({(field):text})
        } else {
            return Err(ARGS);
        };
        let obj = input.as_object().ok_or(ARGS)?;
        if let Some(required) = self.schema.get("required") {
            for key in required.as_array().ok_or(BAD)? {
                if !obj.contains_key(key.as_str().ok_or(BAD)?) {
                    return Err(ARGS);
                }
            }
        }
        for (k, v) in obj {
            if let Some(s) = props.and_then(|p| p.get(k)) {
                if !matches_type(v, s) {
                    return Err(ARGS);
                }
            } else if self.schema["additionalProperties"] == false {
                return Err(ARGS);
            }
        }
        Ok(input)
    }
    pub fn call(&self, args: Value, stop: &impl Fn() -> bool) -> Result<String> {
        let approved = self.clone();
        self.endpoint.with_session(stop, move |s| {
            if !list(s, approved.endpoint)?.contains(&approved) {
                return Err("stale");
            }
            let r = s.request(
                30,
                "tools/call",
                json!({"name":approved.name,"arguments":args}),
            )?;
            if r.get("isError").is_some_and(|v| v != false) {
                return Err("mcpFailed");
            }
            let text = if r["structuredContent"].is_object() {
                r["structuredContent"].to_string()
            } else {
                r["content"]
                    .as_array()
                    .ok_or(BAD)?
                    .iter()
                    .filter(|v| v["type"] == "text")
                    .filter_map(|v| v["text"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            if text.is_empty() || text.contains('\0') {
                return Err(BAD);
            }
            if text.len() > 65536 {
                return Err("tooBig");
            }
            Ok(text)
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schema_and_endpoint() {
        let mut t = Remote {
            endpoint: port("23456").unwrap(),
            name: "echo".into(),
            description: String::new(),
            schema: json!({"type":"object","required":["a"],"properties":{"a":{"type":"string"}},"additionalProperties":false}),
        };
        assert_eq!(t.arguments("Hello").unwrap(), json!({"a":"Hello"}));
        for s in ["", "{}", "{\"a\":3}", "{\"a\":\"q\",\"b\":0}"] {
            assert!(t.arguments(s).is_err())
        }
        t.schema["properties"]["a"]["type"] = json!("integer");
        assert!(t.arguments("Hello").is_err());
        assert_eq!(t.arguments("{\"a\":3}").unwrap(), json!({"a":3}));
        for s in [
            "http://domain:3322/mcp",
            "http://127.0.0.1:3000/mcp?secret",
            "22",
            "70000",
        ] {
            assert!(port(s).is_err())
        }
    }
}

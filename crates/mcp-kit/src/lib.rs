use std::collections::BTreeMap;
use std::fmt;
use std::io::{BufRead, Write};

use serde_json::{json, Value};

pub const PROTOCOL_VERSION: &str = "2024-11-05";

#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    pub read_only: bool,
}

impl ToolSpec {
    pub fn new(name: &str, description: &str, input_schema: Value) -> Result<Self, String> {
        let valid_name = !name.is_empty()
            && name.len() <= 64
            && name.chars().all(|character| {
                character.is_ascii_alphanumeric() || character == '_' || character == '-'
            });
        if !valid_name {
            return Err("tool name must be 1-64 chars of letters, numbers, _ or -".to_string());
        }
        if description.trim().is_empty() {
            return Err("tool description is required".to_string());
        }
        if input_schema.get("type").and_then(Value::as_str) != Some("object") {
            return Err("tool input_schema must be a JSON Schema object".to_string());
        }
        Ok(Self {
            name: name.to_string(),
            description: description.to_string(),
            input_schema,
            read_only: true,
        })
    }

    pub fn write(mut self) -> Self {
        self.read_only = false;
        self
    }
}

#[derive(Debug)]
pub struct ToolError {
    pub code: String,
    pub message: String,
}

impl ToolError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }
}

impl fmt::Display for ToolError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ToolError {}

pub type ToolHandler = Box<dyn Fn(&Value) -> Result<Value, String> + Send + Sync>;

struct Tool {
    spec: ToolSpec,
    handler: ToolHandler,
}

pub struct ToolRegistry {
    name: String,
    version: String,
    tools: BTreeMap<String, Tool>,
}

impl ToolRegistry {
    pub fn new(name: &str, version: &str) -> Self {
        Self {
            name: name.to_string(),
            version: version.to_string(),
            tools: BTreeMap::new(),
        }
    }

    pub fn server_name(&self) -> &str {
        &self.name
    }

    pub fn server_version(&self) -> &str {
        &self.version
    }

    pub fn register<F>(&mut self, spec: ToolSpec, handler: F) -> Result<(), String>
    where
        F: Fn(&Value) -> Result<Value, String> + Send + Sync + 'static,
    {
        if self.tools.contains_key(&spec.name) {
            return Err(format!("tool already registered: {}", spec.name));
        }
        self.tools.insert(
            spec.name.clone(),
            Tool {
                spec,
                handler: Box::new(handler),
            },
        );
        Ok(())
    }

    pub fn specs(&self) -> Vec<Value> {
        self.tools
            .values()
            .map(|tool| {
                json!({
                    "name": tool.spec.name,
                    "description": tool.spec.description,
                    "inputSchema": tool.spec.input_schema,
                })
            })
            .collect()
    }

    pub fn call(
        &self,
        name: &str,
        arguments: Option<&Value>,
        allow_write: bool,
    ) -> Result<Value, ToolError> {
        let tool = self
            .tools
            .get(name)
            .ok_or_else(|| ToolError::new("unknown_tool", format!("unknown tool: {name}")))?;
        if !tool.spec.read_only && !allow_write {
            return Err(ToolError::new(
                "write_not_allowed",
                format!("tool {name} changes state; start the server with --allow-write"),
            ));
        }
        let payload = arguments.cloned().unwrap_or_else(|| json!({}));
        if !payload.is_object() {
            return Err(ToolError::new(
                "invalid_arguments",
                "tool arguments must be a JSON object",
            ));
        }
        (tool.handler)(&payload).map_err(|message| ToolError::new("tool_failed", message))
    }
}

pub fn handle_message(
    registry: &ToolRegistry,
    message: &Value,
    allow_write: bool,
    server_name: Option<&str>,
) -> Option<Value> {
    let object = message.as_object()?;
    let id = object.get("id").cloned();
    id.as_ref()?;
    let id = id.unwrap_or(Value::Null);
    let method = object.get("method").and_then(Value::as_str);
    if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") || method.is_none() {
        return Some(error(id, -32600, "invalid request"));
    }
    match method.unwrap_or_default() {
        "initialize" => Some(result(
            id,
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {"tools": {}},
                "serverInfo": {
                    "name": server_name.unwrap_or(registry.server_name()),
                    "version": registry.server_version(),
                },
            }),
        )),
        "ping" => Some(result(id, json!({}))),
        "tools/list" => Some(result(id, json!({"tools": registry.specs()}))),
        "tools/call" => {
            let params = object.get("params").and_then(Value::as_object);
            let name = params
                .and_then(|params| params.get("name"))
                .and_then(Value::as_str);
            if name.is_none() {
                return Some(error(id, -32602, "tools/call requires params.name"));
            }
            let arguments = params.and_then(|params| params.get("arguments"));
            if arguments.is_some_and(|arguments| !arguments.is_object()) {
                return Some(error(id, -32602, "params.arguments must be an object"));
            }
            match registry.call(name.unwrap_or_default(), arguments, allow_write) {
                Ok(value) => Some(result(
                    id,
                    json!({
                        "content": [{"type": "text", "text": value.to_string()}],
                        "isError": false,
                    }),
                )),
                Err(tool_error) => Some(result(
                    id,
                    json!({
                        "content": [{"type": "text", "text": tool_error.to_string()}],
                        "isError": true,
                    }),
                )),
            }
        }
        other => Some(error(id, -32601, format!("method not found: {other}"))),
    }
}

pub fn serve_stdio<R: BufRead, W: Write>(
    registry: &ToolRegistry,
    reader: R,
    writer: &mut W,
    allow_write: bool,
    server_name: Option<&str>,
) -> std::io::Result<()> {
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(trimmed) {
            Ok(message) => handle_message(registry, &message, allow_write, server_name),
            Err(_) => Some(error(Value::Null, -32700, "parse error")),
        };
        if let Some(response) = response {
            writeln!(writer, "{response}")?;
            writer.flush()?;
        }
    }
    Ok(())
}

fn result(id: Value, value: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": value})
}

fn error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message.into()}})
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn registry() -> ToolRegistry {
        let mut registry = ToolRegistry::new("test-server", "9.9");
        registry
            .register(
                ToolSpec::new(
                    "echo",
                    "Echo text",
                    json!({
                        "type": "object",
                        "properties": {"text": {"type": "string"}},
                        "required": ["text"],
                    }),
                )
                .expect("spec"),
                |arguments| Ok(json!({"echo": arguments["text"]})),
            )
            .expect("register");
        registry
            .register(
                ToolSpec::new("set_note", "Change state", json!({"type": "object"}))
                    .unwrap()
                    .write(),
                |_arguments| Ok(json!({"ok": true})),
            )
            .expect("register");
        registry
    }

    #[test]
    fn initialize_and_list() {
        let registry = registry();
        let init = handle_message(
            &registry,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
            false,
            None,
        )
        .expect("response");
        assert_eq!(init["result"]["serverInfo"]["name"], "test-server");
        let listed = handle_message(
            &registry,
            &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
            false,
            None,
        )
        .expect("response");
        assert_eq!(listed["result"]["tools"][0]["name"], "echo");
    }

    #[test]
    fn read_only_call() {
        let registry = registry();
        let response = handle_message(
            &registry,
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {"name": "echo", "arguments": {"text": "hi"}},
            }),
            false,
            None,
        )
        .expect("response");
        assert_eq!(response["result"]["isError"], false);
    }

    #[test]
    fn write_guard() {
        let registry = registry();
        let request = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": "set_note", "arguments": {}},
        });
        let denied = handle_message(&registry, &request, false, None).expect("response");
        assert_eq!(denied["result"]["isError"], true);
        let allowed = handle_message(&registry, &request, true, None).expect("response");
        assert_eq!(allowed["result"]["isError"], false);
    }

    #[test]
    fn unknown_method_and_parse_error() {
        let registry = registry();
        let unknown = handle_message(
            &registry,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "nope"}),
            false,
            None,
        )
        .expect("response");
        assert_eq!(unknown["error"]["code"], -32601);

        let input = Cursor::new(b"{not json\n".to_vec());
        let mut output = Vec::new();
        serve_stdio(&registry, input, &mut output, false, None).expect("serve");
        let response: Value = serde_json::from_slice(&output).expect("json");
        assert_eq!(response["error"]["code"], -32700);
    }
}

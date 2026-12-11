//! Tools: what the server offers and what a call answers.

use std::future::Future;

use serde::Serialize;
use serde_json::{Value, json};

/// One tool as `tools/list` describes it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    /// Unique name the model calls it by (`snake_case`).
    pub name: &'static str,
    /// Short human title.
    pub title: &'static str,
    /// What it does and when to use it, for the model.
    pub description: &'static str,
    /// JSON Schema of the arguments (an object schema).
    pub input_schema: Value,
    /// Hints for the client (`readOnlyHint`, `destructiveHint`, `idempotentHint`).
    pub annotations: Value,
}

impl Tool {
    /// A tool with the usual hints: `read_only` tools change nothing; `destructive` ones may
    /// remove something that cannot be brought back.
    pub fn new(
        name: &'static str,
        title: &'static str,
        description: &'static str,
        input_schema: Value,
        read_only: bool,
        destructive: bool,
    ) -> Self {
        Self {
            name,
            title,
            description,
            input_schema,
            annotations: json!({
                "title": title,
                "readOnlyHint": read_only,
                "destructiveHint": destructive,
                "openWorldHint": false,
            }),
        }
    }
}

/// What a tool call answers. Failures are results too (`is_error`), so the model can react.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolResult {
    /// Text the model reads.
    pub text: String,
    /// The same answer as JSON, when there is one.
    pub structured: Option<Value>,
    /// The tool failed.
    pub is_error: bool,
}

impl ToolResult {
    /// A successful answer carrying JSON (also given as text for older clients).
    pub fn json(value: Value) -> Self {
        Self {
            text: value.to_string(),
            structured: value.is_object().then(|| value.clone()),
            is_error: false,
        }
    }

    /// A failed call, explained in `text`.
    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            structured: None,
            is_error: true,
        }
    }

    /// The `tools/call` result object.
    pub fn into_json(self) -> Value {
        let mut out = json!({
            "content": [{ "type": "text", "text": self.text }],
            "isError": self.is_error,
        });
        if let Some(structured) = self.structured {
            out["structuredContent"] = structured;
        }
        out
    }
}

/// The tools a server offers, implemented by the caller.
pub trait ToolHost: Sync {
    /// Every tool, in the order to list them.
    fn tools(&self) -> Vec<Tool>;
    /// Runs the tool `name` (one of [`ToolHost::tools`]) with object `arguments`.
    fn call(&self, name: &str, arguments: Value) -> impl Future<Output = ToolResult> + Send;
}

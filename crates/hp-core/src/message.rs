use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fmt;

/// Message de présentation. Le texte de référence sert aux appelants historiques.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UiMessage {
    pub code: String,
    pub args: Map<String, Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip)]
    pub(crate) fallback: String,
}

impl UiMessage {
    pub fn new(code: &str, fallback: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            args: Map::new(),
            detail: None,
            fallback: fallback.into(),
        }
    }

    pub fn arg(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.args.insert(name.into(), value.into());
        self
    }

    pub fn detail(mut self, detail: impl fmt::Display) -> Self {
        self.detail = Some(detail.to_string());
        self
    }

    pub fn cancelled() -> Self {
        Self::new("operation.cancelled", "annulé")
    }

    pub fn unknown(detail: impl fmt::Display) -> Self {
        let detail = detail.to_string();
        Self::new("operation.failed", detail.clone()).detail(detail)
    }
}

impl fmt::Display for UiMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.fallback)
    }
}

impl std::error::Error for UiMessage {}

impl From<String> for UiMessage {
    fn from(value: String) -> Self {
        Self::unknown(value)
    }
}

impl From<&str> for UiMessage {
    fn from(value: &str) -> Self {
        Self::unknown(value)
    }
}

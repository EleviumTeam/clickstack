use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: String,
    pub details: Value,
    pub message: String,
    pub path: String,
}

impl Diagnostic {
    pub fn new(code: impl Into<String>, detail: impl Into<String>) -> Self {
        let code = code.into();
        let detail = detail.into();
        let details = if code == "CL_CAPABILITY_GAP" {
            json!({
                "construct": detail,
                "language_version": 1,
                "nearest_supported": "closed ClickProgramV1 surface",
                "source_path": "$",
            })
        } else {
            json!({"detail": detail})
        };
        Self {
            message: code.clone(),
            code,
            details,
            path: "$".into(),
        }
    }

    pub fn with_details(code: impl Into<String>, details: Value) -> Self {
        let code = code.into();
        Self {
            message: code.clone(),
            code,
            details,
            path: "$".into(),
        }
    }

    pub fn at(mut self, path: impl Into<String>) -> Self {
        self.path = path.into();
        self
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} at {}", self.code, self.path)
    }
}

impl std::error::Error for Diagnostic {}

pub type Result<T> = std::result::Result<T, Diagnostic>;

pub(crate) fn wire(detail: impl Into<String>) -> Diagnostic {
    Diagnostic::new("CL_WIRE_INVALID", detail)
}
pub(crate) fn unknown(detail: impl Into<String>) -> Diagnostic {
    Diagnostic::new("CL_UNKNOWN_REFERENCE", detail)
}
pub(crate) fn mismatch(detail: impl Into<String>) -> Diagnostic {
    Diagnostic::new("CL_TYPE_MISMATCH", detail)
}
pub(crate) fn resource(detail: impl Into<String>) -> Diagnostic {
    Diagnostic::new("CL_RESOURCE_LIMIT", detail)
}

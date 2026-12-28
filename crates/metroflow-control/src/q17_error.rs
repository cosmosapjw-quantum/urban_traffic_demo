//! Structured Q17 (`v1.5.6`) verification error type and exit-code contract.
//!
//! Every Q17 native verifier returns a structured `(code, stage, field, rc, message)`
//! tuple so callers and meta-auditors can match rejection causes independently
//! without scraping human-readable substrings (`D01`, `D08`).
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Q17Error {
    pub code: String,
    pub stage: String,
    pub field: String,
    pub rc: u8,
    pub message: String,
}

pub type Q17Result<T> = std::result::Result<T, Q17Error>;

impl Q17Error {
    pub fn new(
        code: impl Into<String>,
        stage: impl Into<String>,
        field: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            stage: stage.into(),
            field: field.into(),
            rc: 2,
            message: message.into(),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "ok": false,
            "code": self.code,
            "stage": self.stage,
            "field": self.field,
            "rc": self.rc,
            "message": self.message,
        })
    }

    pub fn to_compact_json_line(&self) -> String {
        serde_json::to_string(&self.to_json()).unwrap_or_else(|_| {
            format!(
                "{{\"ok\":false,\"code\":\"{}\",\"stage\":\"{}\",\"field\":\"{}\",\"rc\":{}}}",
                self.code, self.stage, self.field, self.rc
            )
        })
    }
}

impl fmt::Display for Q17Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}|{}|{}] {}",
            self.code, self.stage, self.field, self.message
        )
    }
}

impl std::error::Error for Q17Error {}

pub fn q17_err(
    code: &'static str,
    stage: &'static str,
    field: &'static str,
    message: impl Into<String>,
) -> Q17Error {
    Q17Error::new(code, stage, field, message)
}

pub fn q17_require(
    ok: bool,
    code: &'static str,
    stage: &'static str,
    field: &'static str,
    message: impl Into<String>,
) -> Q17Result<()> {
    if ok {
        Ok(())
    } else {
        Err(q17_err(code, stage, field, message))
    }
}

use thiserror::Error;

use crate::metadata::printable_lines;

#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Message(String),
    #[error("{0}")]
    Usage(String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Json(#[from] serde_json::Error),
    // Python exceptions from the resolver can quote index metadata.
    #[error("{}", printable_lines(&.0.to_string()))]
    Python(#[from] pyo3::PyErr),
}

impl Error {
    pub fn message(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }

    pub fn usage(message: impl Into<String>) -> Self {
        Self::Usage(message.into())
    }

    // The parser's Display includes the entire source line.
    pub(crate) fn malformed_toml(content: &str, error: &toml::de::Error) -> Self {
        let before = &content[..error.span().map_or(0, |span| span.start)];
        let line_start = before.rfind('\n').map_or(0, |index| index + 1);
        Self::message(format!(
            "malformed TOML at line {}, column {}: {}",
            before.matches('\n').count() + 1,
            before[line_start..].chars().count() + 1,
            error.message()
        ))
    }
}

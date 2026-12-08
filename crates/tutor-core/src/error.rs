//! Typed boundary errors.
//!
//! Codes are stable English identifiers consumed by the desktop layer, which
//! maps them to Vietnamese guidance. Messages stay developer-safe and never
//! contain raw upstream bodies, prompts or stack traces.

use thiserror::Error;

/// Configuration failures.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    /// `TUTOR_DB_PATH` was set but empty or whitespace only.
    #[error("TUTOR_DB_PATH is set but empty")]
    EmptyOverride,
    /// The operating system did not expose a local application data directory.
    #[error("could not resolve the local application data directory")]
    MissingLocalDataDirectory,
    /// The current working directory could not be resolved for a relative path.
    #[error("could not resolve the working directory for a relative database path")]
    MissingWorkingDirectory,
}

impl ConfigError {
    /// Stable error code mapped to Vietnamese guidance by the UI.
    pub fn code(&self) -> &'static str {
        "INVALID_CONFIG"
    }
}

/// Database failures.
#[derive(Debug, Error)]
pub enum DbError {
    /// The database could not be opened, created or used.
    #[error("the local database could not be opened or used")]
    OpenFailed,
    /// The file is not a valid SQLite database.
    #[error("the local database file is corrupt")]
    Corrupt,
    /// The database is locked by another writer.
    #[error("the local database is busy")]
    Busy,
    /// The file was written by a newer application version.
    #[error("the database schema version {found} is newer than supported version {supported}")]
    SchemaUnsupported { found: u32, supported: u32 },
}

impl DbError {
    /// Stable error code mapped to Vietnamese guidance by the UI.
    pub fn code(&self) -> &'static str {
        match self {
            Self::OpenFailed => "DB_OPEN_FAILED",
            Self::Corrupt => "DB_CORRUPT",
            Self::Busy => "DB_BUSY",
            Self::SchemaUnsupported { .. } => "DB_SCHEMA_UNSUPPORTED",
        }
    }
}

/// Local model boundary failures.
///
/// Variants never carry raw upstream bodies, prompts or stack traces. The
/// desktop layer maps [`LlmError::code`] to Vietnamese guidance.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LlmError {
    /// Ollama is not reachable on its loopback endpoint.
    #[error("Ollama is not reachable")]
    Unavailable,
    /// Ollama is reachable but the selected model is not installed.
    #[error("the selected model is not installed")]
    ModelMissing,
    /// A generation attempt exceeded its deadline.
    #[error("the model request exceeded its deadline")]
    Timeout,
    /// The stream ended without a valid terminal frame or contained an error.
    #[error("Ollama returned an invalid response")]
    Protocol,
    /// An HTTP or transport request failed without a more specific variant.
    #[error("the Ollama request failed")]
    RequestFailed,
    /// Caller input failed a local validation rule.
    #[error("{0}")]
    InvalidInput(String),
}

impl LlmError {
    /// Stable error code mapped to Vietnamese guidance by the UI.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unavailable => "OLLAMA_UNAVAILABLE",
            Self::ModelMissing => "MODEL_MISSING",
            Self::Timeout => "LLM_TIMEOUT",
            Self::Protocol => "LLM_PROTOCOL_ERROR",
            Self::RequestFailed => "LLM_REQUEST_FAILED",
            Self::InvalidInput(_) => "INVALID_INPUT",
        }
    }
}

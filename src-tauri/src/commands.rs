//! Thin Tauri commands over `tutor-core`.
//!
//! Commands only translate state, spawn short blocking database work and map
//! typed core errors to the stable `{ code, message }` boundary. No business
//! rule lives here.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::State;
use tutor_core::{
    ConfigError, DEFAULT_MODEL, Database, DatabaseHealth, DbError, GenerationResult, LlmError,
    OllamaClient, OllamaStatus, ollama_status, resolve_database_path_from_env, run_diagnostic,
};

/// JSON error returned to the webview.
///
/// Messages are safe English developer text; the UI maps codes to English
/// instructions. Raw upstream bodies, prompts and stack traces are never sent.
#[derive(Debug, Clone, Serialize)]
pub struct ApiError {
    /// Stable error code.
    pub code: String,
    /// Safe developer message.
    pub message: String,
}

impl ApiError {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
        }
    }
}

/// Managed desktop state.
pub struct AppState {
    db_path: Arc<Result<PathBuf, ConfigError>>,
    database: Arc<Mutex<Option<Database>>>,
    llm: Arc<Result<OllamaClient, LlmError>>,
    diagnostic_busy: Arc<AtomicBool>,
}

impl AppState {
    /// Builds state without failing startup when the database or adapter is
    /// unavailable. The shell must still open and explain the failure.
    pub fn new() -> Self {
        Self {
            db_path: Arc::new(resolve_database_path_from_env()),
            database: Arc::new(Mutex::new(None)),
            llm: Arc::new(OllamaClient::new()),
            diagnostic_busy: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

/// Returns database schema, WAL and FTS5 readiness.
#[tauri::command]
pub async fn get_database_health(state: State<'_, AppState>) -> Result<DatabaseHealth, ApiError> {
    let path = Arc::clone(&state.db_path);
    let slot = Arc::clone(&state.database);

    tauri::async_runtime::spawn_blocking(move || database_health(&path, &slot))
        .await
        .map_err(|_| ApiError::new("DB_OPEN_FAILED", "the database task did not complete"))?
}

/// Returns Ollama reachability and the exact installed model list.
#[tauri::command]
pub async fn get_ollama_status(state: State<'_, AppState>) -> Result<OllamaStatus, ApiError> {
    let client = llm_client(&state)?;
    ollama_status(client, DEFAULT_MODEL).await.map_err(map_llm)
}

/// Runs the fixed local diagnostic for one approved model.
///
/// Overlapping diagnostics are rejected before an upstream call.
#[tauri::command]
pub async fn run_llm_diagnostic(
    model: String,
    state: State<'_, AppState>,
) -> Result<GenerationResult, ApiError> {
    let _guard = DiagnosticGuard::acquire(Arc::clone(&state.diagnostic_busy))?;
    let client = llm_client(&state)?;
    run_diagnostic(client, &model).await.map_err(map_llm)
}

fn database_health(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Database>>,
) -> Result<DatabaseHealth, ApiError> {
    let path = path.as_ref().map_err(map_config)?;
    let mut guard = slot
        .lock()
        .map_err(|_| ApiError::new("DB_OPEN_FAILED", "the database lock is poisoned"))?;

    if guard.is_none() {
        *guard = Some(Database::open(path).map_err(map_db)?);
    }

    guard
        .as_ref()
        .ok_or_else(|| ApiError::new("DB_OPEN_FAILED", "the database is unavailable"))
        .and_then(|database| database.health().map_err(map_db))
}

fn llm_client(state: &AppState) -> Result<&OllamaClient, ApiError> {
    state
        .llm
        .as_ref()
        .as_ref()
        .map_err(|error| map_llm(error.clone()))
}

fn map_config(error: &ConfigError) -> ApiError {
    ApiError::new(error.code(), error.to_string())
}

fn map_db(error: DbError) -> ApiError {
    ApiError::new(error.code(), error.to_string())
}

fn map_llm(error: LlmError) -> ApiError {
    ApiError::new(error.code(), error.to_string())
}

#[derive(Debug)]
struct DiagnosticGuard {
    busy: Arc<AtomicBool>,
}

impl DiagnosticGuard {
    fn acquire(busy: Arc<AtomicBool>) -> Result<Self, ApiError> {
        if busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(ApiError::new(
                "INVALID_INPUT",
                "a diagnostic is already running",
            ));
        }
        Ok(Self { busy })
    }
}

impl Drop for DiagnosticGuard {
    fn drop(&mut self) {
        self.busy.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary_database_path() -> (tempfile::TempDir, PathBuf) {
        let directory = tempfile::tempdir().expect("temporary directory");
        let path = directory.path().join("tutor.sqlite3");
        (directory, path)
    }

    #[test]
    fn api_error_serializes_code_and_message() {
        let error = ApiError::new("OLLAMA_UNAVAILABLE", "Ollama is not reachable");
        let value = serde_json::to_value(error).expect("serialize error");
        assert_eq!(value["code"], "OLLAMA_UNAVAILABLE");
        assert_eq!(value["message"], "Ollama is not reachable");
    }

    #[test]
    fn database_health_opens_and_reuses_the_same_file() {
        let (_directory, path) = temporary_database_path();
        let slot = Mutex::new(None);

        let health = database_health(&Ok(path.clone()), &slot).expect("health");
        assert_eq!(health.schema_version, 1);
        assert!(health.journal_mode.eq_ignore_ascii_case("wal"));
        assert!(health.fts5);

        let health_again = database_health(&Ok(path), &slot).expect("health again");
        assert_eq!(health_again.schema_version, 1);
    }

    #[test]
    fn config_and_database_failures_keep_stable_codes() {
        let error = database_health(&Err(ConfigError::EmptyOverride), &Mutex::new(None))
            .expect_err("config failure");
        assert_eq!(error.code, "INVALID_CONFIG");

        let (directory, path) = temporary_database_path();
        std::fs::write(&path, b"not a sqlite database").expect("write corrupt file");
        let error = database_health(&Ok(path), &Mutex::new(None)).expect_err("corrupt");
        assert_eq!(error.code, "DB_CORRUPT");
        drop(directory);
    }

    #[test]
    fn llm_errors_keep_stable_codes() {
        assert_eq!(map_llm(LlmError::Unavailable).code, "OLLAMA_UNAVAILABLE");
        assert_eq!(map_llm(LlmError::ModelMissing).code, "MODEL_MISSING");
        assert_eq!(map_llm(LlmError::Timeout).code, "LLM_TIMEOUT");
        assert_eq!(map_llm(LlmError::Protocol).code, "LLM_PROTOCOL_ERROR");
        assert_eq!(map_llm(LlmError::RequestFailed).code, "LLM_REQUEST_FAILED");
        assert_eq!(
            map_llm(LlmError::InvalidInput("bad".to_owned())).code,
            "INVALID_INPUT"
        );
    }

    #[test]
    fn overlapping_diagnostics_are_rejected_and_released() {
        let busy = Arc::new(AtomicBool::new(false));
        let guard = DiagnosticGuard::acquire(Arc::clone(&busy)).expect("first guard");
        let error = DiagnosticGuard::acquire(Arc::clone(&busy)).expect_err("second guard");
        assert_eq!(error.code, "INVALID_INPUT");
        drop(guard);
        DiagnosticGuard::acquire(busy).expect("released");
    }
}

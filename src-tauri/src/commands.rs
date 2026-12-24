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
    CatalogError, ConfigError, DEFAULT_MODEL, Database, DatabaseHealth, DbError, GenerationResult,
    LlmError, OllamaClient, OllamaStatus, PracticeAnswers, PracticeError, PracticeExercise,
    PracticePreview, PracticeSubmission, built_in_catalog, ollama_status,
    preview_practice_answer as preview_practice_answer_core, resolve_database_path_from_env,
    run_diagnostic, submit_practice_answer as submit_practice_answer_core,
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
    /// Learner field associated with an invalid practice expression.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

impl ApiError {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
            field: None,
        }
    }

    fn with_field(code: &str, message: impl Into<String>, field: &str) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
            field: Some(field.to_owned()),
        }
    }
}

/// Managed desktop state.
pub struct AppState {
    db_path: Arc<Result<PathBuf, ConfigError>>,
    database: Arc<Mutex<Option<Database>>>,
    llm: Arc<Result<OllamaClient, LlmError>>,
    diagnostic_busy: Arc<AtomicBool>,
    practice_busy: Arc<AtomicBool>,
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
            practice_busy: Arc::new(AtomicBool::new(false)),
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

/// Loads the validated local Practice exercise catalog in reproducible order.
#[tauri::command]
pub fn list_practice_exercises() -> Result<Vec<PracticeExercise>, ApiError> {
    let catalog = built_in_catalog().map_err(map_catalog)?;
    Ok(catalog.exercises().to_vec())
}

/// Previews interpreted formulas for one named-answer Practice draft.
#[tauri::command]
pub fn preview_practice_answer(
    exercise_id: String,
    answers: PracticeAnswers,
) -> Result<PracticePreview, ApiError> {
    let catalog = built_in_catalog().map_err(map_catalog)?;
    preview_practice_answer_core(&catalog, &exercise_id, &answers).map_err(map_practice)
}

/// Grades one Practice draft and returns the saved attempt ID after commit.
#[tauri::command]
pub async fn submit_practice_answer(
    exercise_id: String,
    answers: PracticeAnswers,
    state: State<'_, AppState>,
) -> Result<PracticeSubmission, ApiError> {
    let _guard = PracticeSubmissionGuard::acquire(Arc::clone(&state.practice_busy))?;
    let catalog = built_in_catalog().map_err(map_catalog)?;
    let path = Arc::clone(&state.db_path);
    let slot = Arc::clone(&state.database);

    tauri::async_runtime::spawn_blocking(move || {
        submit_practice(&path, &slot, &catalog, &exercise_id, &answers)
    })
    .await
    .map_err(|_| ApiError::new("DB_OPEN_FAILED", "the practice task did not complete"))?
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

fn submit_practice(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Database>>,
    catalog: &tutor_core::ExerciseCatalog,
    exercise_id: &str,
    answers: &PracticeAnswers,
) -> Result<PracticeSubmission, ApiError> {
    let path = path.as_ref().map_err(map_config)?;
    let mut guard = slot
        .lock()
        .map_err(|_| ApiError::new("DB_OPEN_FAILED", "the database lock is poisoned"))?;
    if guard.is_none() {
        *guard = Some(Database::open(path).map_err(map_db)?);
    }
    let database = guard
        .as_ref()
        .ok_or_else(|| ApiError::new("DB_OPEN_FAILED", "the database is unavailable"))?;
    submit_practice_answer_core(database, catalog, exercise_id, answers).map_err(map_practice)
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

fn map_catalog(error: CatalogError) -> ApiError {
    ApiError::new(error.code(), error.to_string())
}

fn map_practice(error: PracticeError) -> ApiError {
    let code = error.code();
    let message = error.to_string();
    match error.field() {
        Some(field) => ApiError::with_field(code, message, field),
        None => ApiError::new(code, message),
    }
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

#[derive(Debug)]
struct PracticeSubmissionGuard {
    busy: Arc<AtomicBool>,
}

impl PracticeSubmissionGuard {
    fn acquire(busy: Arc<AtomicBool>) -> Result<Self, ApiError> {
        if busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(ApiError::new(
                "INVALID_PRACTICE_REQUEST",
                "a practice submission is already in flight",
            ));
        }
        Ok(Self { busy })
    }
}

impl Drop for PracticeSubmissionGuard {
    fn drop(&mut self) {
        self.busy.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tutor_core::SCHEMA_VERSION;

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
        assert_eq!(health.schema_version, SCHEMA_VERSION);
        assert!(health.journal_mode.eq_ignore_ascii_case("wal"));
        assert!(health.fts5);

        let health_again = database_health(&Ok(path), &slot).expect("health again");
        assert_eq!(health_again.schema_version, SCHEMA_VERSION);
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

    fn practice_answers(pairs: &[(&str, &str)]) -> PracticeAnswers {
        pairs
            .iter()
            .map(|(field, value)| ((*field).to_string(), (*value).to_string()))
            .collect()
    }

    #[test]
    fn practice_commands_load_preview_and_identify_fields() {
        let exercises = list_practice_exercises().expect("catalog command");
        assert_eq!(
            exercises
                .iter()
                .map(|exercise| exercise.id.as_str())
                .collect::<Vec<_>>(),
            [
                "direct-square",
                "product-x-sin-x",
                "quotient-sin-x-over-x",
                "composition-sin-x-squared"
            ]
        );

        let preview = preview_practice_answer(
            "direct-square".to_string(),
            practice_answers(&[("answer", "2x")]),
        )
        .expect("preview");
        assert_eq!(preview.fields[0].normalized, "2 * x");
        assert_eq!(preview.fields[0].display, r"2 \cdot x");

        let malformed = preview_practice_answer(
            "product-x-sin-x".to_string(),
            practice_answers(&[
                ("u", "x"),
                ("v", "sin(x)"),
                ("uPrime", "1"),
                ("vPrime", "cos("),
                ("result", "sin(x) + x*cos(x)"),
            ]),
        )
        .expect_err("malformed field");
        assert_eq!(malformed.code, "INVALID_PRACTICE_EXPRESSION");
        assert_eq!(malformed.field.as_deref(), Some("vPrime"));
        let value = serde_json::to_value(&malformed).expect("serialize typed error");
        assert_eq!(value["code"], "INVALID_PRACTICE_EXPRESSION");
        assert_eq!(value["field"], "vPrime");

        let missing = preview_practice_answer(
            "product-x-sin-x".to_string(),
            practice_answers(&[("u", "x")]),
        )
        .expect_err("missing fields");
        assert_eq!(missing.code, "INVALID_PRACTICE_REQUEST");

        let unknown =
            preview_practice_answer("missing".to_string(), practice_answers(&[("answer", "2x")]))
                .expect_err("unknown exercise");
        assert_eq!(unknown.code, "EXERCISE_NOT_FOUND");
    }

    #[test]
    fn practice_exercise_ui_payload_omits_internal_error_templates() {
        let exercises = list_practice_exercises().expect("catalog command");
        let payload = serde_json::to_value(&exercises).expect("serialize exercise payload");
        let items = payload.as_array().expect("exercise payload array");
        assert_eq!(items.len(), 4);
        for item in items {
            assert!(item.get("id").is_some());
            assert!(
                item.get("errorTemplates").is_none(),
                "UI payload must not include errorTemplates for {}",
                item["id"]
            );
        }
        assert!(
            !serde_json::to_string(&payload)
                .expect("serialize payload text")
                .contains("errorTemplates")
        );

        let catalog = built_in_catalog().expect("core catalog");
        assert!(
            catalog
                .exercises()
                .iter()
                .all(|exercise| !exercise.error_templates.is_empty()),
            "core catalog must retain templates for classification"
        );
        let direct = catalog.get("direct-square").expect("direct exercise");
        assert!(
            direct.error_templates.iter().any(|template| {
                template.concept_id == "power-rule" && template.expression == "x"
            })
        );
    }

    #[test]
    fn practice_submission_commits_and_maps_storage_and_guard_errors() {
        let (_directory, path) = temporary_database_path();
        let catalog = built_in_catalog().expect("catalog");
        let path_slot = Ok(path);
        let database_slot = Mutex::new(None);

        let submission = submit_practice(
            &path_slot,
            &database_slot,
            &catalog,
            "direct-square",
            &practice_answers(&[("answer", "2x")]),
        )
        .expect("saved submission");
        assert_eq!(submission.attempt_id, 1);
        let value = serde_json::to_value(&submission).expect("serialize submission");
        assert_eq!(value["attemptId"], 1);
        assert_eq!(value["verdict"]["status"], "verified");
        assert_eq!(value["verdict"]["evidence"]["validPoints"], 20);

        let malformed = submit_practice(
            &path_slot,
            &database_slot,
            &catalog,
            "direct-square",
            &practice_answers(&[("answer", "x+")]),
        )
        .expect("malformed verdict saved");
        let value = serde_json::to_value(&malformed).expect("serialize malformed submission");
        assert_eq!(value["verdict"]["status"], "unverified");
        assert_eq!(value["verdict"]["field"], "answer");

        let count: i64 = database_slot
            .lock()
            .expect("database lock")
            .as_ref()
            .expect("opened database")
            .with_connection(|connection| {
                connection.query_row("SELECT count(*) FROM attempts", [], |row| row.get(0))
            })
            .expect("count attempts");
        assert_eq!(count, 2);

        let (_corrupt_directory, corrupt_path) = temporary_database_path();
        std::fs::write(&corrupt_path, b"not a sqlite database").expect("write corrupt file");
        let error = submit_practice(
            &Ok(corrupt_path),
            &Mutex::new(None),
            &catalog,
            "direct-square",
            &practice_answers(&[("answer", "2x")]),
        )
        .expect_err("corrupt storage");
        assert_eq!(error.code, "DB_CORRUPT");

        let busy = Arc::new(AtomicBool::new(false));
        let guard = PracticeSubmissionGuard::acquire(Arc::clone(&busy)).expect("first guard");
        let error = PracticeSubmissionGuard::acquire(Arc::clone(&busy)).expect_err("second guard");
        assert_eq!(error.code, "INVALID_PRACTICE_REQUEST");
        drop(guard);
        PracticeSubmissionGuard::acquire(busy).expect("released");
    }
}

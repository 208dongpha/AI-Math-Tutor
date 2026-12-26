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
    PracticePreview, PracticeSubmission, TutorAnswers, TutorContentError, TutorPreview,
    TutorPreviewError, TutorSessionError, TutorSessionSnapshot, TutorSubmission, built_in_catalog,
    built_in_tutor_catalog, continue_tutor as continue_tutor_core, ollama_status,
    preview_practice_answer as preview_practice_answer_core,
    preview_tutor_answer as preview_tutor_answer_core, resolve_database_path_from_env,
    restart_tutor_session as restart_tutor_session_core, run_diagnostic,
    start_or_resume_tutor as start_or_resume_tutor_core,
    submit_practice_answer as submit_practice_answer_core,
    submit_tutor_answer as submit_tutor_answer_core,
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

/// Previews interpreted formulas for one Tutor answer draft.
#[tauri::command]
pub fn preview_tutor_answer(
    item_id: String,
    answers: TutorAnswers,
) -> Result<TutorPreview, ApiError> {
    let catalog = built_in_tutor_catalog().map_err(map_tutor_content)?;
    preview_tutor_answer_core(&catalog, &item_id, &answers).map_err(map_tutor_preview)
}

/// Starts or resumes the single local tutor session.
#[tauri::command]
pub async fn start_or_resume_tutor(
    state: State<'_, AppState>,
) -> Result<TutorSessionSnapshot, ApiError> {
    let path = Arc::clone(&state.db_path);
    let slot = Arc::clone(&state.database);

    tauri::async_runtime::spawn_blocking(move || start_or_resume_tutor_task(&path, &slot))
        .await
        .map_err(|_| ApiError::new("DB_OPEN_FAILED", "the tutor session task did not complete"))?
}

/// Explicitly restarts the tutor session while preserving prior history.
#[tauri::command]
pub async fn restart_tutor_session(
    state: State<'_, AppState>,
) -> Result<TutorSessionSnapshot, ApiError> {
    let path = Arc::clone(&state.db_path);
    let slot = Arc::clone(&state.database);

    tauri::async_runtime::spawn_blocking(move || restart_tutor_session_task(&path, &slot))
        .await
        .map_err(|_| ApiError::new("DB_OPEN_FAILED", "the tutor restart task did not complete"))?
}

/// Grades and commits one tutor answer draft using prepared offline hints.
#[tauri::command]
pub async fn submit_tutor_answer(
    session_id: i64,
    revision: u64,
    answers: TutorAnswers,
    state: State<'_, AppState>,
) -> Result<TutorSubmission, ApiError> {
    let path = Arc::clone(&state.db_path);
    let slot = Arc::clone(&state.database);

    tauri::async_runtime::spawn_blocking(move || {
        submit_tutor_answer_task(&path, &slot, session_id, revision, &answers)
    })
    .await
    .map_err(|_| {
        ApiError::new(
            "DB_OPEN_FAILED",
            "the tutor submission task did not complete",
        )
    })?
}

/// Continues from Reteach into normal selection using the current revision.
#[tauri::command]
pub async fn continue_tutor(
    session_id: i64,
    revision: u64,
    state: State<'_, AppState>,
) -> Result<TutorSessionSnapshot, ApiError> {
    let path = Arc::clone(&state.db_path);
    let slot = Arc::clone(&state.database);

    tauri::async_runtime::spawn_blocking(move || {
        continue_tutor_task(&path, &slot, session_id, revision)
    })
    .await
    .map_err(|_| ApiError::new("DB_OPEN_FAILED", "the tutor continue task did not complete"))?
}

fn with_database<T>(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Database>>,
    action: impl FnOnce(&Database) -> Result<T, ApiError>,
) -> Result<T, ApiError> {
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
    action(database)
}

fn start_or_resume_tutor_task(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Database>>,
) -> Result<TutorSessionSnapshot, ApiError> {
    let catalog = built_in_tutor_catalog().map_err(map_tutor_content)?;
    with_database(path, slot, |database| {
        start_or_resume_tutor_core(database, &catalog).map_err(map_tutor_session)
    })
}

fn restart_tutor_session_task(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Database>>,
) -> Result<TutorSessionSnapshot, ApiError> {
    let catalog = built_in_tutor_catalog().map_err(map_tutor_content)?;
    with_database(path, slot, |database| {
        restart_tutor_session_core(database, &catalog).map_err(map_tutor_session)
    })
}

fn submit_tutor_answer_task(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Database>>,
    session_id: i64,
    revision: u64,
    answers: &TutorAnswers,
) -> Result<TutorSubmission, ApiError> {
    let catalog = built_in_tutor_catalog().map_err(map_tutor_content)?;
    with_database(path, slot, |database| {
        submit_tutor_answer_core(database, &catalog, session_id, revision, answers)
            .map_err(map_tutor_session)
    })
}

fn continue_tutor_task(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Database>>,
    session_id: i64,
    revision: u64,
) -> Result<TutorSessionSnapshot, ApiError> {
    let catalog = built_in_tutor_catalog().map_err(map_tutor_content)?;
    with_database(path, slot, |database| {
        continue_tutor_core(database, &catalog, session_id, revision).map_err(map_tutor_session)
    })
}

fn map_tutor_content(error: TutorContentError) -> ApiError {
    ApiError::new(error.code(), error.to_string())
}

fn map_tutor_preview(error: TutorPreviewError) -> ApiError {
    let code = error.code();
    let message = error.to_string();
    match error.field() {
        Some(field) => ApiError::with_field(code, message, field),
        None => ApiError::new(code, message),
    }
}

fn map_tutor_session(error: TutorSessionError) -> ApiError {
    ApiError::new(error.code(), error.to_string())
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

    fn tutor_answer(value: &str) -> TutorAnswers {
        [("answer".to_string(), value.to_string())]
            .into_iter()
            .collect()
    }

    fn tutor_product(u: &str, v: &str, u_prime: &str, v_prime: &str, result: &str) -> TutorAnswers {
        [
            ("u", u),
            ("v", v),
            ("uPrime", u_prime),
            ("vPrime", v_prime),
            ("result", result),
        ]
        .into_iter()
        .map(|(field, value)| (field.to_string(), value.to_string()))
        .collect()
    }

    fn json_has_key(value: &serde_json::Value, key: &str) -> bool {
        match value {
            serde_json::Value::Object(object) => {
                object.contains_key(key) || object.values().any(|child| json_has_key(child, key))
            }
            serde_json::Value::Array(array) => array.iter().any(|child| json_has_key(child, key)),
            _ => false,
        }
    }

    fn assert_no_secret_tutor_keys(value: &serde_json::Value, context: &str) {
        for key in [
            "grading",
            "target",
            "hints",
            "ruleReminder",
            "guidingQuestion",
            "hypotheses",
            "probeRecords",
            "reteachDecision",
            "errorTemplates",
            "template",
            "expected",
            "counterexample",
        ] {
            assert!(
                !json_has_key(value, key),
                "{context} must not serialize hidden key {key}"
            );
        }
    }

    fn assert_no_hidden_tutor_keys(value: &serde_json::Value, context: &str) {
        assert_no_secret_tutor_keys(value, context);
        assert!(
            !json_has_key(value, "workedExample"),
            "{context} must not serialize workedExample outside Reteach"
        );
    }

    fn tutor_table_count(slot: &Mutex<Option<Database>>, table: &str) -> i64 {
        slot.lock()
            .expect("database lock")
            .as_ref()
            .expect("opened database")
            .with_connection(|connection| {
                connection.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
            })
            .expect("table count")
    }

    #[test]
    fn tutor_preview_command_is_field_aware_and_safe() {
        let direct = preview_tutor_answer("direct-square".to_string(), tutor_answer("2x"))
            .expect("direct preview");
        assert_eq!(direct.fields.len(), 1);
        assert_eq!(direct.fields[0].normalized, "2 * x");
        assert_eq!(direct.fields[0].display, r"2 \cdot x");

        let malformed = preview_tutor_answer(
            "product-x-sin-x".to_string(),
            tutor_product("x", "sin(x)", "1", "cos(", "sin(x) + x*cos(x)"),
        )
        .expect_err("malformed field");
        assert_eq!(malformed.code, "INVALID_TUTOR_EXPRESSION");
        assert_eq!(malformed.field.as_deref(), Some("vPrime"));
        let value = serde_json::to_value(&malformed).expect("serialize error");
        assert_eq!(value["code"], "INVALID_TUTOR_EXPRESSION");
        assert_eq!(value["field"], "vPrime");
        assert!(value.get("message").is_some());

        let missing = preview_tutor_answer(
            "product-x-sin-x".to_string(),
            [("u".to_string(), "x".to_string())].into_iter().collect(),
        )
        .expect_err("missing fields");
        assert_eq!(missing.code, "INVALID_TUTOR_REQUEST");

        let unknown = preview_tutor_answer("missing".to_string(), tutor_answer("4"))
            .expect_err("unknown item");
        assert_eq!(unknown.code, "TUTOR_ITEM_NOT_FOUND");

        let payload = serde_json::to_value(&direct).expect("preview payload");
        assert_eq!(payload["itemId"], "direct-square");
        assert_no_hidden_tutor_keys(&payload, "tutor preview");
    }

    #[test]
    fn tutor_commands_return_safe_snapshots_offline_hints_and_continue_flow() {
        let (_directory, path) = temporary_database_path();
        let path_slot = Ok(path);
        let database_slot = Mutex::new(None);
        let catalog = built_in_tutor_catalog().expect("tutor catalog");
        let item = catalog
            .get("algebra-expand-square")
            .expect("first algebra item");

        let start = start_or_resume_tutor_task(&path_slot, &database_slot).expect("start");
        assert_eq!(start.revision, 1);
        assert_eq!(start.hint_level, 0);
        assert_eq!(
            start.item.as_ref().map(|item| item.id.as_str()),
            Some("algebra-expand-square")
        );
        let start_value = serde_json::to_value(&start).expect("serialize snapshot");
        assert_no_hidden_tutor_keys(&start_value, "start snapshot");
        let start_text = serde_json::to_string(&start).expect("snapshot text");
        assert!(!start_text.contains(&item.hints.guiding_question));
        assert!(!start_text.contains(&item.hints.rule_reminder));
        assert!(!start_text.contains(&item.worked_example.title));
        assert!(!start_text.contains(&item.worked_example.answer));

        let wrong = tutor_answer("x^2 + 2*x + 4");
        let first = submit_tutor_answer_task(
            &path_slot,
            &database_slot,
            start.session_id,
            start.revision,
            &wrong,
        )
        .expect("first wrong");
        assert_eq!(first.attempt_id, 1);
        assert_eq!(first.verdict.verdict_name(), "Incorrect");
        let verdict_value = serde_json::to_value(&first.verdict).expect("verdict");
        assert_no_hidden_tutor_keys(&verdict_value, "incorrect verdict");
        assert!(verdict_value.get("evidence").is_none());
        assert_eq!(first.session.hint_level, 1);
        let hint = first.session.hint.as_ref().expect("guiding hint");
        assert_eq!(hint.level, 1);
        assert_eq!(hint.text, item.hints.guiding_question);
        assert_eq!(
            serde_json::to_value(hint).expect("hint")["source"],
            "prepared"
        );
        let first_value = serde_json::to_value(&first).expect("serialize submission");
        assert_no_hidden_tutor_keys(&first_value, "first submission");
        let first_text = serde_json::to_string(&first).expect("first text");
        assert!(!first_text.contains(&item.hints.rule_reminder));
        assert!(!first_text.contains(&item.worked_example.title));
        assert!(!first_text.contains(&item.worked_example.answer));

        let stale = submit_tutor_answer_task(
            &path_slot,
            &database_slot,
            start.session_id,
            start.revision,
            &wrong,
        )
        .expect_err("stale revision");
        assert_eq!(stale.code, "TUTOR_STALE_REVISION");
        assert_eq!(tutor_table_count(&database_slot, "attempts"), 1);

        let second = submit_tutor_answer_task(
            &path_slot,
            &database_slot,
            start.session_id,
            first.session.revision,
            &wrong,
        )
        .expect("second wrong");
        assert_eq!(second.session.hint_level, 2);
        let rule = second.session.hint.as_ref().expect("rule hint");
        assert_eq!(rule.level, 2);
        assert_eq!(rule.text, item.hints.rule_reminder);
        assert_eq!(
            serde_json::to_value(rule).expect("rule")["kind"],
            "ruleReminder"
        );
        assert_eq!(
            serde_json::to_value(rule).expect("rule")["source"],
            "prepared"
        );
        let second_text = serde_json::to_string(&second).expect("second text");
        assert!(!second_text.contains(&item.worked_example.title));
        assert!(!second_text.contains(&item.worked_example.answer));

        let third = submit_tutor_answer_task(
            &path_slot,
            &database_slot,
            start.session_id,
            second.session.revision,
            &wrong,
        )
        .expect("third wrong");
        assert_eq!(third.session.phase, tutor_core::TutorPhase::Reteach);
        assert_eq!(third.session.item, None);
        assert!(third.session.hint.is_none());
        let reteach = third.session.reteach.as_ref().expect("reteach payload");
        assert_eq!(reteach.concept_id, "algebraic-manipulation");
        assert_eq!(
            reteach.worked_example.steps.len(),
            item.worked_example.steps.len()
        );
        assert_eq!(third.session.revision, 4);
        let third_value = serde_json::to_value(&third).expect("serialize reteach");
        assert_no_secret_tutor_keys(&third_value, "reteach submission");
        assert!(json_has_key(&third_value, "workedExample"));
        assert_eq!(tutor_table_count(&database_slot, "attempts"), 3);

        let stale_continue = continue_tutor_task(
            &path_slot,
            &database_slot,
            start.session_id,
            third.session.revision - 1,
        )
        .expect_err("stale continue");
        assert_eq!(stale_continue.code, "TUTOR_STALE_REVISION");
        let continued = continue_tutor_task(
            &path_slot,
            &database_slot,
            start.session_id,
            third.session.revision,
        )
        .expect("continue");
        assert_eq!(continued.phase, tutor_core::TutorPhase::Present);
        assert_eq!(continued.revision, 5);
        assert!(continued.item.is_some());
        assert!(continued.reteach.is_none());
        assert_eq!(continued.hint_level, 0);
        assert_eq!(continued.wrong_count, 0);
        assert_eq!(continued.probe_count, 0);
    }

    #[test]
    fn tutor_commands_cover_diagnosis_probes_reteach_and_continue() {
        let (_directory, path) = temporary_database_path();
        let catalog = built_in_tutor_catalog().expect("tutor catalog");
        {
            let database = Database::open(&path).expect("seed database");
            database
                .with_connection(|connection| {
                    for concept in catalog.concepts() {
                        let probability = if concept.id == "product-rule" {
                            0.3
                        } else {
                            0.95
                        };
                        connection.execute(
                            "INSERT INTO mastery (concept_id, probability) VALUES (?1, ?2) \
                             ON CONFLICT(concept_id) DO UPDATE SET probability = excluded.probability",
                            (concept.id.as_str(), probability),
                        )?;
                    }
                    Ok(())
                })
                .expect("seed mastery");
        }
        let path_slot = Ok(path);
        let database_slot = Mutex::new(None);
        let start = start_or_resume_tutor_task(&path_slot, &database_slot).expect("start");
        assert_eq!(start.concept_id.as_deref(), Some("product-rule"));
        assert_eq!(
            start.item.as_ref().map(|item| item.id.as_str()),
            Some("product-x-sin-x")
        );
        let wrong = tutor_product("x", "sin(x)", "1", "cos(x)", "cos(x)");
        let first = submit_tutor_answer_task(
            &path_slot,
            &database_slot,
            start.session_id,
            start.revision,
            &wrong,
        )
        .expect("first wrong");
        let second = submit_tutor_answer_task(
            &path_slot,
            &database_slot,
            start.session_id,
            first.session.revision,
            &wrong,
        )
        .expect("second wrong");
        let third = submit_tutor_answer_task(
            &path_slot,
            &database_slot,
            start.session_id,
            second.session.revision,
            &wrong,
        )
        .expect("third wrong enters diagnosis");
        assert_eq!(third.session.phase, tutor_core::TutorPhase::Diagnosis);
        let probe = third.session.active_probe.as_ref().expect("active probe");
        assert_eq!(probe.concept_id, "product-rule");
        assert_eq!(probe.item_id, "product-x-exp");
        assert_eq!(third.session.probe_count, 0);
        assert_eq!(third.session.hint, None);
        let third_value = serde_json::to_value(&third).expect("diagnosis snapshot");
        assert_no_hidden_tutor_keys(&third_value, "diagnosis submission");

        let probe1 = submit_tutor_answer_task(
            &path_slot,
            &database_slot,
            start.session_id,
            third.session.revision,
            &tutor_answer("exp(x)"),
        )
        .expect("probe 1");
        assert_eq!(probe1.session.phase, tutor_core::TutorPhase::Diagnosis);
        assert_eq!(probe1.session.probe_count, 1);
        let probe1_active = probe1.session.active_probe.as_ref().expect("probe 2");
        assert_eq!(probe1_active.concept_id, "product-rule");
        assert_eq!(probe1_active.item_id, "product-x-sin-x");

        let probe2 = submit_tutor_answer_task(
            &path_slot,
            &database_slot,
            start.session_id,
            probe1.session.revision,
            &wrong,
        )
        .expect("probe 2 gap");
        assert_eq!(probe2.session.phase, tutor_core::TutorPhase::Reteach);
        assert_eq!(probe2.session.probe_count, 2);
        let reteach = probe2.session.reteach.as_ref().expect("gap reteach");
        assert_eq!(reteach.concept_id, "product-rule");
        assert!(reteach.uncertainty.is_none());
        assert_eq!(
            reteach.worked_example,
            catalog
                .get("product-x-sin-x")
                .expect("product item")
                .worked_example
        );

        let continued = continue_tutor_task(
            &path_slot,
            &database_slot,
            start.session_id,
            probe2.session.revision,
        )
        .expect("continue gap reteach");
        assert_eq!(continued.phase, tutor_core::TutorPhase::Present);
        assert_eq!(continued.revision, probe2.session.revision + 1);
        assert!(continued.item.is_some());
        assert!(continued.reteach.is_none());
        assert_eq!(continued.probe_count, 0);
        assert_eq!(continued.active_probe, None);
        assert!(tutor_table_count(&database_slot, "attempts") >= 5);
    }

    #[test]
    fn tutor_restart_recovers_legacy_v2_reteach_and_content_mismatch() {
        let (_legacy_directory, legacy_path) = temporary_database_path();
        {
            let database = Database::open(&legacy_path).expect("legacy-shaped database");
            database
                .with_connection(|connection| {
                    connection.execute_batch(
                        r#"
                        INSERT INTO attempts
                            (id, concept_id, exercise, answer, verdict, evidence, hint_level, error_ids, created_at)
                        VALUES
                            (1, 'product-rule', '{"id":"product-x-sin-x"}', '{"result":"cos(x)"}',
                             'Incorrect', '{"status":"incorrect"}', 2, '["E2"]', '2026-12-26T00:00:00.000Z');
                        INSERT INTO mastery (concept_id, probability, updated_at)
                        VALUES ('product-rule', 0.12, '2026-12-26T00:00:00.000Z');
                        INSERT INTO mastery_events
                            (id, attempt_id, concept_id, prior, posterior, param_version)
                        VALUES (1, 1, 'product-rule', 0.3, 0.12, 'bkt-v1');
                        INSERT INTO sessions
                            (id, state, concept_id, wrong_count, probe_count, updated_at, item_id,
                             hint_level, item_rotation, hypotheses, probe_records, active_probe,
                             revision, content_version, reteach_decision)
                        VALUES
                            (9, 'reteach', 'product-rule', 0, 2, '2026-12-26T00:00:00.000Z', NULL,
                             0, 'product-x-sin-x', '[{"errorId":"E2","conceptId":"product-rule"}]',
                             '[{"conceptId":"product-rule","outcome":"incorrect"},{"conceptId":"product-rule","outcome":"incorrect"}]',
                             NULL, 6, 1, NULL);
                        "#,
                    )
                })
                .expect("seed legacy v2 Reteach row");
        }
        let legacy_path_slot = Ok(legacy_path.clone());
        let legacy_slot = Mutex::new(None);
        let error = start_or_resume_tutor_task(&legacy_path_slot, &legacy_slot)
            .expect_err("legacy v2 Reteach row has no committed decision");
        assert_eq!(error.code, "TUTOR_SESSION_CORRUPT");
        assert_eq!(tutor_table_count(&legacy_slot, "sessions"), 1);
        assert_eq!(tutor_table_count(&legacy_slot, "attempts"), 1);

        let restarted =
            restart_tutor_session_task(&legacy_path_slot, &legacy_slot).expect("explicit restart");
        assert!(restarted.session_id > 9);
        assert_eq!(restarted.revision, 1);
        assert_eq!(restarted.phase, tutor_core::TutorPhase::Present);
        assert_eq!(restarted.content_version, 1);
        assert!(restarted.item.is_some());
        assert_eq!(tutor_table_count(&legacy_slot, "sessions"), 2);
        assert_eq!(tutor_table_count(&legacy_slot, "attempts"), 1);
        assert_eq!(tutor_table_count(&legacy_slot, "mastery"), 1);
        assert_eq!(tutor_table_count(&legacy_slot, "mastery_events"), 1);
        let legacy_row = legacy_slot
            .lock()
            .expect("legacy slot")
            .as_ref()
            .expect("legacy database")
            .with_connection(|connection| {
                connection.query_row(
                    "SELECT state, reteach_decision FROM sessions WHERE id = 9",
                    [],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
                )
            })
            .expect("preserved legacy row");
        assert_eq!(legacy_row, ("reteach".to_string(), None));

        let reopened_slot = Mutex::new(None);
        let resumed = start_or_resume_tutor_task(&Ok(legacy_path), &reopened_slot)
            .expect("resume restarted session after reopen");
        assert_eq!(resumed, restarted);

        let (_mismatch_directory, mismatch_path) = temporary_database_path();
        let old_session_id;
        {
            let database = Database::open(&mismatch_path).expect("mismatch database");
            let catalog = built_in_tutor_catalog().expect("tutor catalog");
            let start = tutor_core::start_or_resume_tutor(&database, &catalog).expect("start");
            old_session_id = start.session_id;
            tutor_core::submit_tutor_answer(
                &database,
                &catalog,
                start.session_id,
                start.revision,
                &tutor_answer("x^2 + 2*x + 4"),
            )
            .expect("wrong attempt");
            database
                .with_connection(|connection| {
                    connection.execute(
                        "UPDATE sessions SET content_version = 999 WHERE id = ?1",
                        [start.session_id],
                    )
                })
                .expect("simulate content mismatch");
        }
        let mismatch_path_slot = Ok(mismatch_path);
        let mismatch_slot = Mutex::new(None);
        let mismatch = start_or_resume_tutor_task(&mismatch_path_slot, &mismatch_slot)
            .expect_err("content version mismatch");
        assert_eq!(mismatch.code, "TUTOR_CONTENT_VERSION_MISMATCH");
        assert_eq!(tutor_table_count(&mismatch_slot, "attempts"), 1);
        let restarted_mismatch = restart_tutor_session_task(&mismatch_path_slot, &mismatch_slot)
            .expect("restart on content mismatch");
        assert!(restarted_mismatch.session_id > old_session_id);
        assert_eq!(restarted_mismatch.revision, 1);
        assert_eq!(restarted_mismatch.phase, tutor_core::TutorPhase::Present);
        assert_eq!(tutor_table_count(&mismatch_slot, "sessions"), 2);
        assert_eq!(tutor_table_count(&mismatch_slot, "attempts"), 1);
        assert_eq!(tutor_table_count(&mismatch_slot, "mastery"), 1);
        assert_eq!(tutor_table_count(&mismatch_slot, "mastery_events"), 1);
        assert_eq!(
            start_or_resume_tutor_task(&mismatch_path_slot, &mismatch_slot)
                .expect("resume restarted mismatch session"),
            restarted_mismatch
        );
    }
}

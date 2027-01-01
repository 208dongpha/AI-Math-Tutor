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
    CatalogError, ConfigError, DEFAULT_MODEL, Database, DatabaseHealth, DbError, DisplayLanguage,
    GenerationResult, HintDeliveryOptions, LlmClient, LlmError, OllamaClient, OllamaStatus,
    PracticeAnswers, PracticeError, PracticeExerciseView, PracticePreview, PracticeSubmission,
    TutorAnswers, TutorCatalog, TutorContentError, TutorPreview, TutorPreviewError,
    TutorSessionError, TutorSessionSnapshot, TutorSubmission, built_in_catalog,
    built_in_tutor_catalog, continue_tutor as continue_tutor_core, is_supported_model,
    localize_tutor_snapshot, ollama_status,
    preview_practice_answer as preview_practice_answer_core,
    preview_tutor_answer as preview_tutor_answer_core, resolve_database_path_from_env,
    restart_tutor_session as restart_tutor_session_core, run_diagnostic,
    start_or_resume_tutor as start_or_resume_tutor_core,
    submit_practice_answer as submit_practice_answer_core,
    submit_tutor_answer as submit_tutor_answer_core,
    submit_tutor_answer_with_hints as submit_tutor_answer_with_hints_core,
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
    database: Arc<Mutex<Option<Arc<Database>>>>,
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
pub fn list_practice_exercises(
    language: Option<String>,
) -> Result<Vec<PracticeExerciseView>, ApiError> {
    let language = display_language(language)?;
    let catalog = built_in_catalog().map_err(map_catalog)?;
    Ok(catalog.exercises_in(language))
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
    language: Option<String>,
    state: State<'_, AppState>,
) -> Result<TutorSessionSnapshot, ApiError> {
    let language = display_language(language)?;
    let path = Arc::clone(&state.db_path);
    let slot = Arc::clone(&state.database);

    tauri::async_runtime::spawn_blocking(move || {
        start_or_resume_tutor_task_in(&path, &slot, language)
    })
    .await
    .map_err(|_| ApiError::new("DB_OPEN_FAILED", "the tutor session task did not complete"))?
}

/// Explicitly restarts the tutor session while preserving prior history.
#[tauri::command]
pub async fn restart_tutor_session(
    language: Option<String>,
    state: State<'_, AppState>,
) -> Result<TutorSessionSnapshot, ApiError> {
    let language = display_language(language)?;
    let path = Arc::clone(&state.db_path);
    let slot = Arc::clone(&state.database);

    tauri::async_runtime::spawn_blocking(move || {
        restart_tutor_session_task_in(&path, &slot, language)
    })
    .await
    .map_err(|_| ApiError::new("DB_OPEN_FAILED", "the tutor restart task did not complete"))?
}

/// Grades and commits one tutor answer draft.
///
/// Prepared hints are used with zero model calls unless the caller opts in to
/// local phrasing with a supported model. Optional phrasing uses the existing
/// bounded T4 path outside DB transactions and falls back safely on failure.
#[tauri::command]
pub async fn submit_tutor_answer(
    session_id: i64,
    revision: u64,
    answers: TutorAnswers,
    phrase_hints: Option<bool>,
    model: Option<String>,
    language: Option<String>,
    state: State<'_, AppState>,
) -> Result<TutorSubmission, ApiError> {
    let language = display_language(language)?;
    let options = hint_delivery_options(phrase_hints, model)?;
    if !options.enabled {
        let path = Arc::clone(&state.db_path);
        let slot = Arc::clone(&state.database);

        return tauri::async_runtime::spawn_blocking(move || {
            submit_tutor_answer_task_in(&path, &slot, session_id, revision, &answers, language)
        })
        .await
        .map_err(|_| {
            ApiError::new(
                "DB_OPEN_FAILED",
                "the tutor submission task did not complete",
            )
        })?;
    }

    let catalog = built_in_tutor_catalog().map_err(map_tutor_content)?;
    let path = Arc::clone(&state.db_path);
    let slot = Arc::clone(&state.database);
    let llm = Arc::clone(&state.llm);
    let database = tauri::async_runtime::spawn_blocking(move || database_handle(&path, &slot))
        .await
        .map_err(|_| {
            ApiError::new("DB_OPEN_FAILED", "the tutor session task did not complete")
        })??;
    let client = llm
        .as_ref()
        .as_ref()
        .map_err(|error| map_llm(error.clone()))?;
    let client = Some(client);
    let submission = submit_tutor_answer_with_phrasing(
        database.as_ref(),
        &catalog,
        session_id,
        revision,
        &answers,
        &options,
        client,
    )
    .await?;
    Ok(localize_submission(&catalog, submission, language))
}

/// Continues from Reteach into normal selection using the current revision.
#[tauri::command]
pub async fn continue_tutor(
    session_id: i64,
    revision: u64,
    language: Option<String>,
    state: State<'_, AppState>,
) -> Result<TutorSessionSnapshot, ApiError> {
    let language = display_language(language)?;
    let path = Arc::clone(&state.db_path);
    let slot = Arc::clone(&state.database);

    tauri::async_runtime::spawn_blocking(move || {
        continue_tutor_task_in(&path, &slot, session_id, revision, language)
    })
    .await
    .map_err(|_| ApiError::new("DB_OPEN_FAILED", "the tutor continue task did not complete"))?
}

fn display_language(language: Option<String>) -> Result<DisplayLanguage, ApiError> {
    match language {
        None => Ok(DisplayLanguage::English),
        Some(code) => DisplayLanguage::from_code(&code)
            .ok_or_else(|| ApiError::new("INVALID_INPUT", "unsupported display language")),
    }
}

fn hint_delivery_options(
    phrase_hints: Option<bool>,
    model: Option<String>,
) -> Result<HintDeliveryOptions, ApiError> {
    if !phrase_hints.unwrap_or(false) {
        return Ok(HintDeliveryOptions::default());
    }
    let model = model.unwrap_or_default();
    if !is_supported_model(&model) {
        return Err(ApiError::new(
            "INVALID_INPUT",
            "unsupported tutor hint model",
        ));
    }
    Ok(HintDeliveryOptions {
        enabled: true,
        model,
    })
}

async fn submit_tutor_answer_with_phrasing<C: LlmClient + ?Sized>(
    database: &Database,
    catalog: &TutorCatalog,
    session_id: i64,
    revision: u64,
    answers: &TutorAnswers,
    options: &HintDeliveryOptions,
    client: Option<&C>,
) -> Result<TutorSubmission, ApiError> {
    submit_tutor_answer_with_hints_core(
        database, catalog, session_id, revision, answers, options, client,
    )
    .await
    .map_err(map_tutor_session)
}

fn localize_submission(
    catalog: &TutorCatalog,
    mut submission: TutorSubmission,
    language: DisplayLanguage,
) -> TutorSubmission {
    submission.session = localize_tutor_snapshot(catalog, &submission.session, language);
    submission
}

fn database_handle(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Arc<Database>>>,
) -> Result<Arc<Database>, ApiError> {
    let path = path.as_ref().map_err(map_config)?;
    let mut guard = slot
        .lock()
        .map_err(|_| ApiError::new("DB_OPEN_FAILED", "the database lock is poisoned"))?;
    if guard.is_none() {
        *guard = Some(Arc::new(Database::open(path).map_err(map_db)?));
    }
    guard
        .as_ref()
        .cloned()
        .ok_or_else(|| ApiError::new("DB_OPEN_FAILED", "the database is unavailable"))
}

fn with_database<T>(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Arc<Database>>>,
    action: impl FnOnce(&Database) -> Result<T, ApiError>,
) -> Result<T, ApiError> {
    let database = database_handle(path, slot)?;
    action(database.as_ref())
}

#[cfg(test)]
fn start_or_resume_tutor_task(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Arc<Database>>>,
) -> Result<TutorSessionSnapshot, ApiError> {
    start_or_resume_tutor_task_in(path, slot, DisplayLanguage::English)
}

fn start_or_resume_tutor_task_in(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Arc<Database>>>,
    language: DisplayLanguage,
) -> Result<TutorSessionSnapshot, ApiError> {
    let catalog = built_in_tutor_catalog().map_err(map_tutor_content)?;
    let snapshot = with_database(path, slot, |database| {
        start_or_resume_tutor_core(database, &catalog).map_err(map_tutor_session)
    })?;
    Ok(localize_tutor_snapshot(&catalog, &snapshot, language))
}

#[cfg(test)]
fn restart_tutor_session_task(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Arc<Database>>>,
) -> Result<TutorSessionSnapshot, ApiError> {
    restart_tutor_session_task_in(path, slot, DisplayLanguage::English)
}

fn restart_tutor_session_task_in(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Arc<Database>>>,
    language: DisplayLanguage,
) -> Result<TutorSessionSnapshot, ApiError> {
    let catalog = built_in_tutor_catalog().map_err(map_tutor_content)?;
    let snapshot = with_database(path, slot, |database| {
        restart_tutor_session_core(database, &catalog).map_err(map_tutor_session)
    })?;
    Ok(localize_tutor_snapshot(&catalog, &snapshot, language))
}

#[cfg(test)]
fn submit_tutor_answer_task(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Arc<Database>>>,
    session_id: i64,
    revision: u64,
    answers: &TutorAnswers,
) -> Result<TutorSubmission, ApiError> {
    submit_tutor_answer_task_in(
        path,
        slot,
        session_id,
        revision,
        answers,
        DisplayLanguage::English,
    )
}

fn submit_tutor_answer_task_in(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Arc<Database>>>,
    session_id: i64,
    revision: u64,
    answers: &TutorAnswers,
    language: DisplayLanguage,
) -> Result<TutorSubmission, ApiError> {
    let catalog = built_in_tutor_catalog().map_err(map_tutor_content)?;
    let submission = with_database(path, slot, |database| {
        submit_tutor_answer_core(database, &catalog, session_id, revision, answers)
            .map_err(map_tutor_session)
    })?;
    Ok(localize_submission(&catalog, submission, language))
}

#[cfg(test)]
fn continue_tutor_task(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Arc<Database>>>,
    session_id: i64,
    revision: u64,
) -> Result<TutorSessionSnapshot, ApiError> {
    continue_tutor_task_in(path, slot, session_id, revision, DisplayLanguage::English)
}

fn continue_tutor_task_in(
    path: &Result<PathBuf, ConfigError>,
    slot: &Mutex<Option<Arc<Database>>>,
    session_id: i64,
    revision: u64,
    language: DisplayLanguage,
) -> Result<TutorSessionSnapshot, ApiError> {
    let catalog = built_in_tutor_catalog().map_err(map_tutor_content)?;
    let snapshot = with_database(path, slot, |database| {
        continue_tutor_core(database, &catalog, session_id, revision).map_err(map_tutor_session)
    })?;
    Ok(localize_tutor_snapshot(&catalog, &snapshot, language))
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
    slot: &Mutex<Option<Arc<Database>>>,
) -> Result<DatabaseHealth, ApiError> {
    let path = path.as_ref().map_err(map_config)?;
    let mut guard = slot
        .lock()
        .map_err(|_| ApiError::new("DB_OPEN_FAILED", "the database lock is poisoned"))?;

    if guard.is_none() {
        *guard = Some(Arc::new(Database::open(path).map_err(map_db)?));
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
    slot: &Mutex<Option<Arc<Database>>>,
    catalog: &tutor_core::ExerciseCatalog,
    exercise_id: &str,
    answers: &PracticeAnswers,
) -> Result<PracticeSubmission, ApiError> {
    let path = path.as_ref().map_err(map_config)?;
    let mut guard = slot
        .lock()
        .map_err(|_| ApiError::new("DB_OPEN_FAILED", "the database lock is poisoned"))?;
    if guard.is_none() {
        *guard = Some(Arc::new(Database::open(path).map_err(map_db)?));
    }
    let database = guard
        .as_ref()
        .ok_or_else(|| ApiError::new("DB_OPEN_FAILED", "the database is unavailable"))?;
    submit_practice_answer_core(database.as_ref(), catalog, exercise_id, answers)
        .map_err(map_practice)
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
    use std::sync::atomic::AtomicUsize;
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
        let exercises = list_practice_exercises(None).expect("catalog command");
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
        let exercises = list_practice_exercises(None).expect("catalog command");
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
    fn practice_catalog_localizes_all_exercises_and_persists_canonical_attempts() {
        let catalog = built_in_catalog().expect("core catalog");
        let english = list_practice_exercises(None).expect("english catalog");
        let vietnamese =
            list_practice_exercises(Some("vi".to_string())).expect("vietnamese catalog");
        assert_eq!(english.len(), 4);
        assert_eq!(vietnamese.len(), 4);

        for (exercise, (en, vi)) in catalog
            .exercises()
            .iter()
            .zip(english.iter().zip(vietnamese.iter()))
        {
            assert_eq!(en.id, exercise.id);
            assert_eq!(en.concept_id, exercise.concept_id);
            assert_eq!(en.concept_name, exercise.concept_name);
            assert_eq!(en.title, exercise.title);
            assert_eq!(en.prompt, exercise.prompt);
            assert_eq!(en.function, exercise.function);
            assert_eq!(en.function_display, exercise.function_display);

            assert_eq!(vi.id, exercise.id);
            assert_eq!(vi.concept_id, exercise.concept_id);
            assert_eq!(vi.concept_name, exercise.vi.concept_name);
            assert_eq!(vi.title, exercise.vi.title);
            assert_eq!(vi.prompt, exercise.vi.prompt);
            assert_eq!(vi.function, exercise.function);
            assert_eq!(vi.function_display, exercise.function_display);
            assert_eq!(vi.interval, exercise.interval);
            assert_eq!(vi.seed, exercise.seed);
            assert_eq!(vi.allowed_functions, exercise.allowed_functions);

            let vi_payload = serde_json::to_value(vi).expect("vietnamese payload");
            assert!(vi_payload.get("errorTemplates").is_none());
            assert!(vi_payload.get("vi").is_none());
        }

        let invalid = list_practice_exercises(Some("fr".to_string()))
            .expect_err("unsupported display language");
        assert_eq!(invalid.code, "INVALID_INPUT");

        let (_directory, path) = temporary_database_path();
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
        assert_eq!(submission.verdict.verdict_name(), "Verified");

        let stored_exercise: String = database_slot
            .lock()
            .expect("database lock")
            .as_ref()
            .expect("opened database")
            .with_connection(|connection| {
                connection.query_row("SELECT exercise FROM attempts WHERE id = 1", [], |row| {
                    row.get(0)
                })
            })
            .expect("stored attempt exercise");
        let stored_value: serde_json::Value =
            serde_json::from_str(&stored_exercise).expect("stored exercise JSON");
        let canonical =
            serde_json::to_value(catalog.get("direct-square").expect("direct exercise"))
                .expect("canonical exercise JSON");
        assert_eq!(stored_value, canonical);
        assert_eq!(stored_value["conceptName"], "Power rule");
        assert_eq!(stored_value["title"], "Derivative of x squared");
        assert_eq!(stored_value["prompt"], "Find the derivative of f(x) = x^2.");
        assert!(stored_value.get("vi").is_none());
        assert!(stored_value.get("errorTemplates").is_none());
        let direct = catalog.get("direct-square").expect("direct exercise");
        assert!(!stored_exercise.contains(&direct.vi.concept_name));
        assert!(!stored_exercise.contains(&direct.vi.title));
        assert!(!stored_exercise.contains(&direct.vi.prompt));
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

    fn tutor_table_count(slot: &Mutex<Option<Arc<Database>>>, table: &str) -> i64 {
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

    struct FakeHintClient {
        response: Result<String, LlmError>,
        calls: AtomicUsize,
    }

    impl FakeHintClient {
        fn raw(response: &str) -> Self {
            Self {
                response: Ok(response.to_string()),
                calls: AtomicUsize::new(0),
            }
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    impl LlmClient for FakeHintClient {
        async fn available_models(&self) -> Result<Vec<tutor_core::ModelInfo>, LlmError> {
            Ok(Vec::new())
        }

        fn generate(
            &self,
            _request: tutor_core::GenerationRequest,
        ) -> impl std::future::Future<Output = Result<GenerationResult, LlmError>> + Send {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let response = self.response.clone();
            async move {
                response.map(|text| GenerationResult {
                    text,
                    metrics: tutor_core::GenerationMetrics {
                        output_tokens: Some(10),
                        generation_duration_ns: Some(1_000_000_000),
                        tokens_per_second: Some(10.0),
                        first_text_ms: 1,
                        total_ms: 10,
                        attempts: 1,
                    },
                })
            }
        }
    }

    struct GateHintClient {
        started: Arc<AtomicBool>,
        release: Arc<AtomicBool>,
        response: String,
        calls: AtomicUsize,
    }

    impl GateHintClient {
        fn new(response: &str) -> Self {
            Self {
                started: Arc::new(AtomicBool::new(false)),
                release: Arc::new(AtomicBool::new(false)),
                response: response.to_string(),
                calls: AtomicUsize::new(0),
            }
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    impl LlmClient for GateHintClient {
        async fn available_models(&self) -> Result<Vec<tutor_core::ModelInfo>, LlmError> {
            Ok(Vec::new())
        }

        fn generate(
            &self,
            _request: tutor_core::GenerationRequest,
        ) -> impl std::future::Future<Output = Result<GenerationResult, LlmError>> + Send {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let started = Arc::clone(&self.started);
            let release = Arc::clone(&self.release);
            let response = self.response.clone();
            async move {
                started.store(true, Ordering::SeqCst);
                while !release.load(Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                Ok(GenerationResult {
                    text: response,
                    metrics: tutor_core::GenerationMetrics {
                        output_tokens: Some(10),
                        generation_duration_ns: Some(1_000_000_000),
                        tokens_per_second: Some(10.0),
                        first_text_ms: 1,
                        total_ms: 10,
                        attempts: 1,
                    },
                })
            }
        }
    }

    fn attempt_count(database: &Database) -> i64 {
        database
            .with_connection(|connection| {
                connection.query_row("SELECT count(*) FROM attempts", [], |row| row.get(0))
            })
            .expect("attempt count")
    }

    #[test]
    fn tutor_optional_phrasing_defaults_off_and_validates_model() {
        let default = hint_delivery_options(None, None).expect("default options");
        assert!(!default.enabled);
        assert_eq!(default.model, tutor_core::DEFAULT_MODEL);

        let explicitly_off =
            hint_delivery_options(Some(false), Some("qwen3.5:9b".to_string())).expect("off");
        assert!(!explicitly_off.enabled);

        let enabled = hint_delivery_options(Some(true), Some("qwen3.5:9b".to_string()))
            .expect("enabled supported model");
        assert!(enabled.enabled);
        assert_eq!(enabled.model, "qwen3.5:9b");

        let unsupported = hint_delivery_options(Some(true), Some("bad-model".to_string()))
            .expect_err("unsupported model");
        assert_eq!(unsupported.code, "INVALID_INPUT");
        let missing = hint_delivery_options(Some(true), None).expect_err("missing model");
        assert_eq!(missing.code, "INVALID_INPUT");
    }

    #[test]
    fn tutor_optional_phrasing_covers_disabled_enabled_fallback_and_stale() {
        let catalog = built_in_tutor_catalog().expect("tutor catalog");
        let item = catalog.get("algebra-expand-square").expect("algebra item");
        let wrong = tutor_answer("x^2 + 2*x + 4");
        let valid_text = "How do you expand (a + b)^2 without omitting the middle term?";
        let valid_response = serde_json::json!({ "text": valid_text }).to_string();

        // Disabled: deterministic client is never called and prepared hints remain.
        let (_disabled_directory, disabled_path) = temporary_database_path();
        let disabled_db = Database::open(&disabled_path).expect("disabled database");
        let disabled_start =
            tutor_core::start_or_resume_tutor(&disabled_db, &catalog).expect("disabled start");
        let disabled_fake = FakeHintClient::raw(&valid_response);
        let disabled_options = hint_delivery_options(None, None).expect("disabled options");
        let disabled_submission =
            tauri::async_runtime::block_on(submit_tutor_answer_with_phrasing(
                &disabled_db,
                &catalog,
                disabled_start.session_id,
                disabled_start.revision,
                &wrong,
                &disabled_options,
                Some(&disabled_fake),
            ))
            .expect("disabled submission");
        assert_eq!(disabled_fake.calls(), 0);
        assert_eq!(attempt_count(&disabled_db), 1);
        let disabled_hint = disabled_submission
            .session
            .hint
            .as_ref()
            .expect("prepared hint");
        assert_eq!(disabled_hint.text, item.hints.guiding_question);
        assert_eq!(
            serde_json::to_value(disabled_hint).expect("hint json")["source"],
            "prepared"
        );

        // Enabled: one call, one committed attempt, accepted phrasing returned.
        let (_enabled_directory, enabled_path) = temporary_database_path();
        let enabled_db = Database::open(&enabled_path).expect("enabled database");
        let enabled_start =
            tutor_core::start_or_resume_tutor(&enabled_db, &catalog).expect("enabled start");
        let enabled_fake = FakeHintClient::raw(&valid_response);
        let enabled_options = hint_delivery_options(Some(true), Some("qwen3.5:4b".to_string()))
            .expect("enabled options");
        let enabled_submission = tauri::async_runtime::block_on(submit_tutor_answer_with_phrasing(
            &enabled_db,
            &catalog,
            enabled_start.session_id,
            enabled_start.revision,
            &wrong,
            &enabled_options,
            Some(&enabled_fake),
        ))
        .expect("enabled submission");
        assert_eq!(enabled_fake.calls(), 1);
        assert_eq!(attempt_count(&enabled_db), 1);
        let enabled_hint = enabled_submission
            .session
            .hint
            .as_ref()
            .expect("phrased hint");
        assert_eq!(enabled_hint.text, valid_text);
        assert_eq!(
            serde_json::to_value(enabled_hint).expect("hint json")["source"],
            "ollama"
        );

        // Enabled but invalid/unsafe output: one call and prepared fallback.
        let (_fallback_directory, fallback_path) = temporary_database_path();
        let fallback_db = Database::open(&fallback_path).expect("fallback database");
        let fallback_start =
            tutor_core::start_or_resume_tutor(&fallback_db, &catalog).expect("fallback start");
        let fallback_fake =
            FakeHintClient::raw(r#"{"text":"The simplified result is x^2 + 4*x + 4."}"#);
        let fallback_submission =
            tauri::async_runtime::block_on(submit_tutor_answer_with_phrasing(
                &fallback_db,
                &catalog,
                fallback_start.session_id,
                fallback_start.revision,
                &wrong,
                &enabled_options,
                Some(&fallback_fake),
            ))
            .expect("fallback submission");
        assert_eq!(fallback_fake.calls(), 1);
        assert_eq!(attempt_count(&fallback_db), 1);
        let fallback_hint = fallback_submission
            .session
            .hint
            .as_ref()
            .expect("fallback hint");
        assert_eq!(fallback_hint.text, item.hints.guiding_question);
        assert_eq!(
            serde_json::to_value(fallback_hint).expect("hint json")["source"],
            "prepared"
        );

        // Stale revision: rejected before any attempt or model call.
        let (_stale_directory, stale_path) = temporary_database_path();
        let stale_db = Database::open(&stale_path).expect("stale database");
        let stale_start =
            tutor_core::start_or_resume_tutor(&stale_db, &catalog).expect("stale start");
        let stale_fake = FakeHintClient::raw(&valid_response);
        let stale = tauri::async_runtime::block_on(submit_tutor_answer_with_phrasing(
            &stale_db,
            &catalog,
            stale_start.session_id,
            stale_start.revision + 99,
            &wrong,
            &enabled_options,
            Some(&stale_fake),
        ))
        .expect_err("stale submission");
        assert_eq!(stale.code, "TUTOR_STALE_REVISION");
        assert_eq!(stale_fake.calls(), 0);
        assert_eq!(attempt_count(&stale_db), 0);
    }

    #[test]
    fn tutor_phrasing_commits_before_awaiting_model_and_language_refresh_sees_committed_revision() {
        let catalog = built_in_tutor_catalog().expect("tutor catalog");
        let item = catalog.get("algebra-expand-square").expect("algebra item");
        let wrong = tutor_answer("x^2 + 2*x + 4");
        let valid_response = serde_json::json!({
            "text": "How do you expand (a + b)^2 without omitting the middle term?"
        })
        .to_string();
        let (_directory, path) = temporary_database_path();
        let database = Arc::new(Database::open(&path).expect("database"));
        let start = tutor_core::start_or_resume_tutor(database.as_ref(), &catalog).expect("start");
        assert_eq!(start.revision, 1);
        let options =
            hint_delivery_options(Some(true), Some("qwen3.5:4b".to_string())).expect("options");
        let fake = GateHintClient::new(&valid_response);

        let (submission, refreshed_vi) = std::thread::scope(|scope| {
            let database_ref = Arc::clone(&database);
            let started = Arc::clone(&fake.started);
            let release = Arc::clone(&fake.release);
            let catalog_ref = &catalog;
            let helper = scope.spawn(move || {
                while !started.load(Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                let committed =
                    tutor_core::start_or_resume_tutor(database_ref.as_ref(), catalog_ref)
                        .expect("committed snapshot while phrasing is pending");
                assert_eq!(committed.revision, 2);
                assert_eq!(committed.wrong_count, 1);
                assert_eq!(committed.hint_level, 1);
                assert_eq!(
                    committed
                        .hint
                        .as_ref()
                        .expect("prepared committed hint")
                        .text,
                    item.hints.guiding_question
                );
                let localized =
                    localize_tutor_snapshot(catalog_ref, &committed, DisplayLanguage::Vietnamese);
                assert_eq!(
                    localized.item.as_ref().expect("localized item").title,
                    item.vi.title
                );
                assert_eq!(
                    localized
                        .hint
                        .as_ref()
                        .expect("localized committed hint")
                        .text,
                    item.vi.hints.guiding_question
                );
                release.store(true, Ordering::SeqCst);
                localized
            });
            let submission = tauri::async_runtime::block_on(submit_tutor_answer_with_phrasing(
                database.as_ref(),
                &catalog,
                start.session_id,
                start.revision,
                &wrong,
                &options,
                Some(&fake),
            ))
            .expect("submission after phrasing");
            let refreshed_vi = helper.join().expect("helper thread");
            (submission, refreshed_vi)
        });

        assert_eq!(fake.calls(), 1);
        assert_eq!(attempt_count(database.as_ref()), 1);
        assert_eq!(submission.session.revision, refreshed_vi.revision);
        let localized_en = localize_submission(&catalog, submission, DisplayLanguage::English);
        assert_eq!(
            localized_en
                .session
                .item
                .as_ref()
                .expect("english localized item")
                .title,
            item.title
        );
        assert_eq!(
            refreshed_vi
                .item
                .as_ref()
                .expect("vietnamese localized item")
                .title,
            item.vi.title
        );
    }

    #[test]
    fn tutor_commands_localize_visible_strings_and_keep_english_attempt_records() {
        assert_eq!(
            display_language(None).expect("default language"),
            DisplayLanguage::English
        );
        assert_eq!(
            display_language(Some("vi".to_string())).expect("vietnamese"),
            DisplayLanguage::Vietnamese
        );
        let invalid = display_language(Some("fr".to_string())).expect_err("unsupported language");
        assert_eq!(invalid.code, "INVALID_INPUT");

        let (_directory, path) = temporary_database_path();
        let path_slot = Ok(path);
        let database_slot = Mutex::new(None);
        let catalog = built_in_tutor_catalog().expect("tutor catalog");
        let item = catalog.get("algebra-expand-square").expect("algebra item");

        let start =
            start_or_resume_tutor_task_in(&path_slot, &database_slot, DisplayLanguage::Vietnamese)
                .expect("vietnamese start");
        assert_eq!(start.content_version, 1);
        let summary = start.item.as_ref().expect("vietnamese summary");
        assert_eq!(summary.title, item.vi.title);
        assert_eq!(summary.prompt, item.vi.prompt);
        assert_eq!(summary.concept_name, item.concept_name_vi);
        assert_eq!(summary.id, item.id);
        let start_value = serde_json::to_value(&start).expect("start json");
        assert_no_hidden_tutor_keys(&start_value, "localized start");
        let start_text = serde_json::to_string(&start).expect("start text");
        assert!(!start_text.contains(&item.vi.hints.guiding_question));
        assert!(!start_text.contains(&item.vi.hints.rule_reminder));
        assert!(!start_text.contains(&item.vi.worked_example.answer));

        let wrong = tutor_answer("x^2 + 2*x + 4");
        let first = submit_tutor_answer_task_in(
            &path_slot,
            &database_slot,
            start.session_id,
            start.revision,
            &wrong,
            DisplayLanguage::Vietnamese,
        )
        .expect("vietnamese first wrong");
        assert_eq!(first.attempt_id, 1);
        assert_eq!(first.session.hint_level, 1);
        let hint = first
            .session
            .hint
            .as_ref()
            .expect("vietnamese guiding hint");
        assert_eq!(hint.text, item.vi.hints.guiding_question);
        assert_eq!(
            serde_json::to_value(hint).expect("hint json")["source"],
            "prepared"
        );
        let first_value = serde_json::to_value(&first).expect("first json");
        assert_no_hidden_tutor_keys(&first_value, "localized first submission");
        let first_text = serde_json::to_string(&first).expect("first text");
        assert!(!first_text.contains(&item.vi.hints.rule_reminder));
        assert!(!first_text.contains("workedExample"));
        assert!(!first_text.contains(&item.vi.worked_example.answer));

        let second = submit_tutor_answer_task_in(
            &path_slot,
            &database_slot,
            start.session_id,
            first.session.revision,
            &wrong,
            DisplayLanguage::Vietnamese,
        )
        .expect("vietnamese second wrong");
        assert_eq!(
            second.session.hint.as_ref().map(|hint| hint.text.as_str()),
            Some(item.vi.hints.rule_reminder.as_str())
        );
        let third = submit_tutor_answer_task_in(
            &path_slot,
            &database_slot,
            start.session_id,
            second.session.revision,
            &wrong,
            DisplayLanguage::Vietnamese,
        )
        .expect("vietnamese third wrong");
        let reteach = third.session.reteach.as_ref().expect("vietnamese reteach");
        assert_eq!(reteach.concept_name, item.concept_name_vi);
        assert_eq!(reteach.worked_example, item.vi.worked_example);
        let third_value = serde_json::to_value(&third).expect("third json");
        assert_no_secret_tutor_keys(&third_value, "localized reteach");

        // Canonical English snapshot remains available from the default helper.
        let english_snapshot =
            start_or_resume_tutor_task(&path_slot, &database_slot).expect("english resume");
        let english_reteach = english_snapshot.reteach.as_ref().expect("english reteach");
        assert_eq!(english_reteach.concept_name, item.concept_name);
        assert_eq!(english_reteach.worked_example, item.worked_example);

        // Persisted attempts keep the canonical English exercise summary shape.
        let canonical_exercise = serde_json::to_string(&item.summary()).expect("canonical summary");
        let persisted_exercises = database_slot
            .lock()
            .expect("database lock")
            .as_ref()
            .expect("opened database")
            .with_connection(|connection| {
                let mut statement =
                    connection.prepare("SELECT exercise FROM attempts ORDER BY id")?;
                let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
                rows.collect::<Result<Vec<_>, _>>()
            })
            .expect("attempt exercises");
        assert_eq!(persisted_exercises, vec![canonical_exercise; 3]);
        for exercise in persisted_exercises {
            assert!(!exercise.contains(&item.vi.title));
            assert!(!exercise.contains(&item.vi.prompt));
        }
    }
}

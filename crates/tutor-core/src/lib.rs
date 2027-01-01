//! Core logic shared by the desktop shell and future command-line entry points.
//!
//! This crate must never depend on Tauri: the desktop layer stays thin and the
//! same rules are reused by every entry point.

mod attempt;
pub mod classify;
pub mod config;
pub mod db;
pub mod diagnose;
pub mod error;
pub mod hints;
mod language;
pub mod llm;
pub mod mastery;
pub mod math;
pub mod metrics;
pub mod practice;
pub mod rag;
pub mod session;
pub mod tutor;

pub use classify::{ErrorHypothesis, classify_error, serialize_hypothesis_ids};
pub use config::{
    APP_DIR_NAME, DB_FILE_NAME, DB_PATH_ENV, resolve_database_path, resolve_database_path_from_env,
};
pub use db::{Database, DatabaseHealth, DatabaseOptions, SCHEMA_VERSION};
pub use diagnose::{
    ConceptGraph, Diagnosis, InconclusiveReason, MAX_DIAGNOSIS_PROBES, ProbeOutcome, ProbeRecord,
    diagnose,
};
pub use error::{ConfigError, DbError, LlmError};
pub use hints::{
    HintDeliveryOptions, MAX_HINT_RESPONSE_BYTES, MAX_HINT_TEXT_CHARS, phrase_tutor_hint,
    submit_tutor_answer_with_hints,
};
pub use language::DisplayLanguage;
pub use llm::{
    DEFAULT_MODEL, DIAGNOSTIC_PROMPT, GenerationRequest, GenerationResult, LlmClient, ModelInfo,
    OLLAMA_BASE_URL, OllamaClient, OllamaConfig, OllamaStatus, SUPPORTED_MODELS,
    is_supported_model, ollama_status, run_diagnostic,
};
pub use mastery::{
    BKT_PARAM_VERSION, BktParameters, MasteryError, MasteryUpdate, Observation, update_mastery,
};
pub use math::{
    Counterexample, DEFAULT_ABSOLUTE_TOLERANCE, DEFAULT_RELATIVE_TOLERANCE, Decomposition,
    DecompositionStage, DecompositionVerdict, DerivativeVerdict, ExpressionGrammar,
    ExpressionVerdict, Interval, MAX_EXPRESSION_LENGTH, MAX_NESTING_DEPTH, MIN_VALID_SAMPLES,
    MathContext, MathInputError, NormalizedExpression, NumericEvidence, ObservedValue,
    SAMPLE_COUNT, SUPPORTED_FUNCTIONS, UnverifiedReason, check_decomposition, check_derivative,
    check_expression_equivalence, normalize_expression,
};
pub use metrics::{GenerationMetrics, tokens_per_second};
pub use practice::{
    CatalogError, Concept, ErrorId, ErrorTemplate, ExerciseCatalog, FieldPreview, InputForm,
    PracticeAnswers, PracticeError, PracticeExercise, PracticeExerciseView, PracticeInterval,
    PracticeLocalizedContent, PracticePreview, PracticeSubmission, PracticeVerdict,
    built_in_catalog, display_math_from_normalized, parse_catalog, preview_practice_answer,
    submit_practice_answer, submit_practice_answer_with_hint, unverified_reason_message,
};
pub use rag::{
    ChunkDraft, DEFAULT_CHUNK_OVERLAP, DEFAULT_CHUNK_WINDOW, DocumentFormat, FileSnapshot,
    MAX_CHUNKS, MAX_DOCUMENT_BYTES, MAX_EXTRACTED_SCALARS, ReadError, SourceLocation,
    SourceSection, WindowError, extract_sections, read_file_snapshot, read_sections, split_section,
    window_sections,
};
pub use session::{
    ActiveProbe, TutorHint, TutorHintKind, TutorHintSource, TutorPhase, TutorReteach,
    TutorSessionError, TutorSessionSnapshot, TutorSubmission, TutorVerdict, continue_tutor,
    localize_tutor_snapshot, restart_tutor_session, start_or_resume_tutor, submit_tutor_answer,
};
pub use tutor::{
    MIN_ITEMS_PER_SKILL, SUPPORTED_TUTOR_CATALOG_VERSION, TutorAnswers, TutorCatalog,
    TutorContentError, TutorGrading, TutorGradingError, TutorHints, TutorItem, TutorItemSummary,
    TutorLanguage, TutorLocalizedContent, TutorPreview, TutorPreviewError, TutorSelection,
    TutorSelectionError, WorkedExample, built_in_tutor_catalog, grade_tutor_answer,
    parse_tutor_catalog, preview_tutor_answer, select_next_tutor_item,
};

/// Version reported by the crate manifest.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::CRATE_VERSION;

    #[test]
    fn crate_version_matches_manifest() {
        assert_eq!(CRATE_VERSION, "0.1.0");
    }
}

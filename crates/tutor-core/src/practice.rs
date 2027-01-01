//! M3 practice catalog, preview, grading and attempt persistence.
//!
//! The catalog is reviewed local content validated before use. Grading delegates
//! to the M2 numerical checker, and one committed SQLite row records each
//! submission.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::attempt::{
    AttemptRecord, AttemptWriteError, insert_attempt_with_mastery, observation_for_verdict,
};
use crate::classify::{classify_error, serialize_hypothesis_ids};
use crate::db::{Database, map_rusqlite_error};
use crate::error::DbError;
use crate::language::DisplayLanguage;
use crate::mastery::MasteryError;
use crate::math::{
    Counterexample, Decomposition, DecompositionStage, DecompositionVerdict, DerivativeVerdict,
    ExpressionGrammar, Interval, MIN_VALID_SAMPLES, MathContext, MathInputError, NumericEvidence,
    SUPPORTED_FUNCTIONS, UnverifiedReason, check_decomposition, check_derivative,
    normalize_expression,
};

/// Built-in reviewed exercise catalog bundled into the core library.
const BUILTIN_CATALOG_JSON: &str = include_str!("../../../content/derivatives.json");
/// Catalog schema version understood by this build.
const SUPPORTED_CATALOG_VERSION: u32 = 3;

/// Supported practice input forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InputForm {
    /// Direct derivative submission.
    Direct,
    /// Product-rule guided decomposition.
    Product,
    /// Quotient-rule guided decomposition.
    Quotient,
    /// Chain-rule guided composition.
    Composition,
}

impl InputForm {
    /// Stable field names sent by the Practice UI for this form, in display order.
    pub fn field_names(self) -> &'static [&'static str] {
        match self {
            Self::Direct => &["answer"],
            Self::Product | Self::Quotient => &["u", "v", "uPrime", "vPrime", "result"],
            Self::Composition => &["outer", "inner", "outerPrime", "innerPrime", "result"],
        }
    }
}

/// Finite exercise interval used for seeded numerical checking.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeInterval {
    /// Lower bound.
    pub lower: f64,
    /// Upper bound.
    pub upper: f64,
}

impl From<PracticeInterval> for Interval {
    fn from(interval: PracticeInterval) -> Self {
        Self::new(interval.lower, interval.upper)
    }
}

/// Stable E1-E4 error hypothesis identifiers from the specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ErrorId {
    /// Missing the inner-function derivative (chain rule).
    #[serde(rename = "E1")]
    E1,
    /// Incorrect product or quotient rule.
    #[serde(rename = "E2")]
    E2,
    /// Incorrect sign in a trigonometric derivative.
    #[serde(rename = "E3")]
    E3,
    /// Incorrect power rule.
    #[serde(rename = "E4")]
    E4,
}

impl ErrorId {
    /// Parses one stable `E1`..`E4` identifier.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "E1" => Some(Self::E1),
            "E2" => Some(Self::E2),
            "E3" => Some(Self::E3),
            "E4" => Some(Self::E4),
            _ => None,
        }
    }

    /// Stable identifier stored in content and hypotheses.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::E1 => "E1",
            Self::E2 => "E2",
            Self::E3 => "E3",
            Self::E4 => "E4",
        }
    }

    /// Concept IDs this error may implicate, matching the specification table.
    pub fn accepted_concepts(self) -> &'static [&'static str] {
        match self {
            Self::E1 => &["chain-rule"],
            Self::E2 => &["product-rule", "quotient-rule"],
            Self::E3 => &["trigonometric-derivatives"],
            Self::E4 => &["power-rule"],
        }
    }

    /// Whether a concept is a valid hypothesis target for this error.
    pub fn accepts_concept(self, concept_id: &str) -> bool {
        self.accepted_concepts().contains(&concept_id)
    }
}

/// A reviewed concept declaration with prerequisite and retrieval metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Concept {
    /// Stable concept identifier.
    pub id: String,
    /// English concept name.
    pub name: String,
    /// Direct prerequisite concept IDs in content order.
    pub prerequisites: Vec<String>,
    /// Retrieval keywords for this concept.
    pub keywords: Vec<String>,
}

/// One exercise-specific typical incorrect-answer template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorTemplate {
    /// E1-E4 error hypothesis supported by this template.
    pub error_id: ErrorId,
    /// Concept implicated when a learner response matches this template.
    pub concept_id: String,
    /// Validated canonical expression text for numerical comparison.
    pub expression: String,
}

/// Localized display copy for one practice exercise.
///
/// Presentation metadata only: grading, exercise IDs, functions and persisted
/// attempt snapshots keep their canonical English content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PracticeLocalizedContent {
    /// Localized concept name.
    pub concept_name: String,
    /// Localized exercise title.
    pub title: String,
    /// Localized task prompt.
    pub prompt: String,
}

/// A validated practice exercise with private grading and display content.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeExercise {
    /// Stable exercise identifier.
    pub id: String,
    /// Stable concept identifier; the single skill measured by this exercise.
    pub concept_id: String,
    /// Resolved canonical English concept name.
    pub concept_name: String,
    /// Canonical English exercise title.
    pub title: String,
    /// Canonical English task prompt.
    pub prompt: String,
    /// Input form and required named answer fields.
    pub input_form: InputForm,
    /// Canonical exercise function text from local content.
    pub function: String,
    /// Token-derived LaTeX for display through KaTeX.
    pub function_display: String,
    /// Exercise variable.
    pub variable: String,
    /// Declared outer variable for composition exercises.
    pub outer_variable: Option<String>,
    /// Finite exercise interval.
    pub interval: PracticeInterval,
    /// Deterministic sampling seed.
    pub seed: u64,
    /// Exercise-approved function subset.
    pub allowed_functions: Vec<String>,
    /// Internal E1-E4 incorrect-answer templates for Rust-side classification.
    ///
    /// Never serialized into the frontend exercise payload.
    #[serde(skip_serializing)]
    pub error_templates: Vec<ErrorTemplate>,
    /// Reviewed localized display metadata; never serialized into attempt
    /// snapshots or the frontend payload.
    #[serde(skip_serializing)]
    pub vi: PracticeLocalizedContent,
}

/// Safe learner-facing practice exercise payload in the requested language.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeExerciseView {
    /// Stable exercise identifier.
    pub id: String,
    /// Stable concept identifier; the single skill measured by this exercise.
    pub concept_id: String,
    /// Resolved concept name in the requested display language.
    pub concept_name: String,
    /// Short exercise title in the requested display language.
    pub title: String,
    /// Task prompt in the requested display language.
    pub prompt: String,
    /// Input form and required named answer fields.
    pub input_form: InputForm,
    /// Canonical exercise function text from local content.
    pub function: String,
    /// Token-derived LaTeX for display through KaTeX.
    pub function_display: String,
    /// Exercise variable.
    pub variable: String,
    /// Declared outer variable for composition exercises.
    pub outer_variable: Option<String>,
    /// Finite exercise interval.
    pub interval: PracticeInterval,
    /// Deterministic sampling seed.
    pub seed: u64,
    /// Exercise-approved function subset.
    pub allowed_functions: Vec<String>,
}

impl PracticeExercise {
    /// Safe display projection in the selected language.
    pub fn view_in(&self, language: DisplayLanguage) -> PracticeExerciseView {
        let (concept_name, title, prompt) = match language {
            DisplayLanguage::English => (
                self.concept_name.as_str(),
                self.title.as_str(),
                self.prompt.as_str(),
            ),
            DisplayLanguage::Vietnamese => (
                self.vi.concept_name.as_str(),
                self.vi.title.as_str(),
                self.vi.prompt.as_str(),
            ),
        };
        PracticeExerciseView {
            id: self.id.clone(),
            concept_id: self.concept_id.clone(),
            concept_name: concept_name.to_string(),
            title: title.to_string(),
            prompt: prompt.to_string(),
            input_form: self.input_form,
            function: self.function.clone(),
            function_display: self.function_display.clone(),
            variable: self.variable.clone(),
            outer_variable: self.outer_variable.clone(),
            interval: self.interval,
            seed: self.seed,
            allowed_functions: self.allowed_functions.clone(),
        }
    }
}

/// Validated ordered catalog of concepts and exercises.
#[derive(Debug, Clone, PartialEq)]
pub struct ExerciseCatalog {
    concepts: Vec<Concept>,
    exercises: Vec<PracticeExercise>,
}

impl ExerciseCatalog {
    /// Concepts in content order.
    pub fn concepts(&self) -> &[Concept] {
        &self.concepts
    }

    /// Exercises in reproducible content order.
    pub fn exercises(&self) -> &[PracticeExercise] {
        &self.exercises
    }

    /// Safe learner-facing exercise payloads in the selected display language.
    pub fn exercises_in(&self, language: DisplayLanguage) -> Vec<PracticeExerciseView> {
        self.exercises
            .iter()
            .map(|exercise| exercise.view_in(language))
            .collect()
    }

    /// Looks up one exercise by stable ID.
    pub fn get(&self, id: &str) -> Option<&PracticeExercise> {
        self.exercises.iter().find(|exercise| exercise.id == id)
    }

    /// Looks up an exercise by reproducible catalog index.
    pub fn exercise_at(&self, index: usize) -> Option<&PracticeExercise> {
        self.exercises.get(index)
    }

    /// Number of exercises in the catalog.
    pub fn len(&self) -> usize {
        self.exercises.len()
    }

    /// Whether the catalog has no exercises.
    pub fn is_empty(&self) -> bool {
        self.exercises.is_empty()
    }
}

/// Typed catalog validation failures with clear English messages.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CatalogError {
    /// JSON could not be parsed into the catalog shape.
    #[error("invalid catalog JSON: {0}")]
    InvalidJson(String),
    /// Unsupported schema version.
    #[error("unsupported catalog version {0}")]
    UnsupportedVersion(u32),
    /// Catalog has no concepts.
    #[error("catalog has no concepts")]
    NoConcepts,
    /// Catalog has no exercises.
    #[error("catalog has no exercises")]
    NoExercises,
    /// Invalid stable ID format.
    #[error("invalid {kind} id: {id}")]
    InvalidId {
        /// Entity kind (`concept` or `exercise`).
        kind: &'static str,
        /// Rejected ID value.
        id: String,
    },
    /// Duplicate concept ID.
    #[error("duplicate concept id: {0}")]
    DuplicateConceptId(String),
    /// Duplicate exercise ID.
    #[error("duplicate exercise id: {0}")]
    DuplicateExerciseId(String),
    /// Invalid concept metadata.
    #[error("concept {concept_id} is invalid: {message}")]
    InvalidConcept {
        /// Concept ID.
        concept_id: String,
        /// Clear reason for the failure.
        message: String,
    },
    /// Concept repeats one direct prerequisite.
    #[error("concept {concept_id} repeats prerequisite {prerequisite_id}")]
    DuplicatePrerequisite {
        /// Concept declaring the duplicate.
        concept_id: String,
        /// Repeated prerequisite ID.
        prerequisite_id: String,
    },
    /// Concept references a prerequisite not declared in the catalog.
    #[error("concept {concept_id} references unknown prerequisite {prerequisite_id}")]
    UnknownPrerequisite {
        /// Concept declaring the reference.
        concept_id: String,
        /// Missing prerequisite ID.
        prerequisite_id: String,
    },
    /// Concept repeats a retrieval keyword.
    #[error("concept {concept_id} repeats keyword {keyword}")]
    DuplicateKeyword {
        /// Concept declaring the duplicate.
        concept_id: String,
        /// Repeated keyword.
        keyword: String,
    },
    /// Concept prerequisites contain a directed cycle.
    #[error("prerequisite cycle: {}", cycle.join(" -> "))]
    PrerequisiteCycle {
        /// Cycle path with the repeated starting concept at the end.
        cycle: Vec<String>,
    },
    /// Exercise references a concept not declared in the catalog.
    #[error("exercise {exercise_id} references unknown concept {concept_id}")]
    UnknownConcept {
        /// Exercise declaring the reference.
        exercise_id: String,
        /// Missing concept ID.
        concept_id: String,
    },
    /// Exercise error template uses an identifier outside E1-E4.
    #[error("exercise {exercise_id} uses invalid error id {error_id}")]
    InvalidErrorId {
        /// Exercise declaring the template.
        exercise_id: String,
        /// Rejected error ID.
        error_id: String,
    },
    /// Error template references a concept not declared in the catalog.
    #[error(
        "exercise {exercise_id} error template {error_id} references unknown concept {concept_id}"
    )]
    UnknownTemplateConcept {
        /// Exercise declaring the template.
        exercise_id: String,
        /// E1-E4 error ID.
        error_id: String,
        /// Missing concept ID.
        concept_id: String,
    },
    /// Error template links an error ID to a concept that does not match its specification category.
    #[error("exercise {exercise_id} error template {error_id} cannot target concept {concept_id}")]
    MismatchedErrorConcept {
        /// Exercise declaring the template.
        exercise_id: String,
        /// E1-E4 error ID.
        error_id: String,
        /// Disallowed concept ID.
        concept_id: String,
    },
    /// Error template expression failed normalization and grammar validation.
    #[error("exercise {exercise_id} error template {error_id} is invalid: {message}")]
    InvalidErrorTemplate {
        /// Exercise ID.
        exercise_id: String,
        /// E1-E4 error ID.
        error_id: String,
        /// Clear reason for the failure.
        message: String,
    },
    /// Exercise repeats the same normalized template link.
    #[error(
        "exercise {exercise_id} repeats error template {error_id} for concept {concept_id}: {expression}"
    )]
    DuplicateErrorTemplate {
        /// Exercise declaring the duplicate.
        exercise_id: String,
        /// E1-E4 error ID.
        error_id: String,
        /// Target concept ID.
        concept_id: String,
        /// Normalized repeated expression.
        expression: String,
    },
    /// Exercise declares an unsupported function.
    #[error("exercise {exercise_id} uses unknown function {function}")]
    UnknownFunction {
        /// Exercise declaring the function.
        exercise_id: String,
        /// Unsupported function name.
        function: String,
    },
    /// Exercise declares an allowed function more than once.
    #[error("exercise {exercise_id} repeats allowed function {function}")]
    DuplicateFunction {
        /// Exercise declaring the duplicate.
        exercise_id: String,
        /// Repeated function name.
        function: String,
    },
    /// Exercise grammar/function/interval/declaration failed validation.
    #[error("exercise {exercise_id} is invalid: {message}")]
    InvalidExercise {
        /// Exercise ID.
        exercise_id: String,
        /// Clear reason for the failure.
        message: String,
    },
}

impl CatalogError {
    /// Stable code returned at the Tauri boundary.
    pub fn code(&self) -> &'static str {
        "CONTENT_CATALOG_INVALID"
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCatalog {
    version: u32,
    concepts: Vec<RawConcept>,
    exercises: Vec<RawExercise>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawConcept {
    id: String,
    name: String,
    prerequisites: Vec<String>,
    keywords: Vec<String>,
    vi: RawLocalizedConcept,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawLocalizedConcept {
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawErrorTemplate {
    error_id: String,
    concept_id: String,
    expression: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawExercise {
    id: String,
    concept_id: String,
    title: String,
    prompt: String,
    vi: RawLocalizedPracticeExercise,
    input_form: InputForm,
    function: String,
    variable: String,
    #[serde(default)]
    outer_variable: Option<String>,
    interval: PracticeInterval,
    seed: u64,
    allowed_functions: Vec<String>,
    error_templates: Vec<RawErrorTemplate>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawLocalizedPracticeExercise {
    title: String,
    prompt: String,
}

/// Parses and validates the bundled local exercise catalog.
pub fn built_in_catalog() -> Result<ExerciseCatalog, CatalogError> {
    parse_catalog(BUILTIN_CATALOG_JSON)
}

/// Parses and validates catalog JSON before any content is served.
pub fn parse_catalog(json: &str) -> Result<ExerciseCatalog, CatalogError> {
    let raw: RawCatalog =
        serde_json::from_str(json).map_err(|error| CatalogError::InvalidJson(error.to_string()))?;
    if raw.version != SUPPORTED_CATALOG_VERSION {
        return Err(CatalogError::UnsupportedVersion(raw.version));
    }
    if raw.concepts.is_empty() {
        return Err(CatalogError::NoConcepts);
    }
    if raw.exercises.is_empty() {
        return Err(CatalogError::NoExercises);
    }

    let mut concepts = Vec::with_capacity(raw.concepts.len());
    let mut concept_names = BTreeMap::new();
    let mut concept_names_vi = BTreeMap::new();
    for raw_concept in raw.concepts {
        if !is_valid_stable_id(&raw_concept.id) {
            return Err(CatalogError::InvalidId {
                kind: "concept",
                id: raw_concept.id,
            });
        }
        if raw_concept.name.trim().is_empty() {
            return Err(CatalogError::InvalidConcept {
                concept_id: raw_concept.id,
                message: "concept name is empty".to_string(),
            });
        }
        if concept_names.contains_key(&raw_concept.id) {
            return Err(CatalogError::DuplicateConceptId(raw_concept.id));
        }
        let vi_name = raw_concept.vi.name.trim().to_string();
        if vi_name.is_empty() {
            return Err(CatalogError::InvalidConcept {
                concept_id: raw_concept.id,
                message: "Vietnamese concept name is empty".to_string(),
            });
        }
        if raw_concept.keywords.is_empty() {
            return Err(CatalogError::InvalidConcept {
                concept_id: raw_concept.id,
                message: "at least one keyword is required".to_string(),
            });
        }
        let mut seen_keywords = BTreeSet::new();
        let mut keywords = Vec::with_capacity(raw_concept.keywords.len());
        for raw_keyword in raw_concept.keywords {
            let keyword = raw_keyword.trim().to_string();
            if keyword.is_empty() {
                return Err(CatalogError::InvalidConcept {
                    concept_id: raw_concept.id,
                    message: "keyword is empty".to_string(),
                });
            }
            if !seen_keywords.insert(keyword.to_ascii_lowercase()) {
                return Err(CatalogError::DuplicateKeyword {
                    concept_id: raw_concept.id,
                    keyword,
                });
            }
            keywords.push(keyword);
        }
        concept_names.insert(raw_concept.id.clone(), raw_concept.name.clone());
        concept_names_vi.insert(raw_concept.id.clone(), vi_name);
        concepts.push(Concept {
            id: raw_concept.id,
            name: raw_concept.name,
            prerequisites: raw_concept.prerequisites,
            keywords,
        });
    }

    validate_concept_prerequisites(&concepts, &concept_names)?;
    validate_prerequisite_cycles(&concepts)?;

    let mut exercises = Vec::with_capacity(raw.exercises.len());
    let mut seen_exercises = BTreeMap::new();
    for raw_exercise in raw.exercises {
        let exercise = validate_exercise(raw_exercise, &concept_names, &concept_names_vi)?;
        if seen_exercises.insert(exercise.id.clone(), ()).is_some() {
            return Err(CatalogError::DuplicateExerciseId(exercise.id));
        }
        exercises.push(exercise);
    }

    Ok(ExerciseCatalog {
        concepts,
        exercises,
    })
}

fn validate_concept_prerequisites(
    concepts: &[Concept],
    concept_names: &BTreeMap<String, String>,
) -> Result<(), CatalogError> {
    for concept in concepts {
        let mut seen = BTreeSet::new();
        for prerequisite in &concept.prerequisites {
            if !seen.insert(prerequisite.as_str()) {
                return Err(CatalogError::DuplicatePrerequisite {
                    concept_id: concept.id.clone(),
                    prerequisite_id: prerequisite.clone(),
                });
            }
            if !concept_names.contains_key(prerequisite) {
                return Err(CatalogError::UnknownPrerequisite {
                    concept_id: concept.id.clone(),
                    prerequisite_id: prerequisite.clone(),
                });
            }
        }
    }
    Ok(())
}

fn validate_prerequisite_cycles(concepts: &[Concept]) -> Result<(), CatalogError> {
    let index_by_id: BTreeMap<&str, usize> = concepts
        .iter()
        .enumerate()
        .map(|(index, concept)| (concept.id.as_str(), index))
        .collect();
    let mut state = vec![0u8; concepts.len()];
    let mut path = Vec::new();
    for index in 0..concepts.len() {
        if state[index] == 0 {
            visit_prerequisite(index, concepts, &index_by_id, &mut state, &mut path)?;
        }
    }
    Ok(())
}

fn visit_prerequisite(
    index: usize,
    concepts: &[Concept],
    index_by_id: &BTreeMap<&str, usize>,
    state: &mut [u8],
    path: &mut Vec<usize>,
) -> Result<(), CatalogError> {
    state[index] = 1;
    path.push(index);
    let concept = &concepts[index];
    for prerequisite in &concept.prerequisites {
        let next = index_by_id
            .get(prerequisite.as_str())
            .copied()
            .ok_or_else(|| CatalogError::UnknownPrerequisite {
                concept_id: concept.id.clone(),
                prerequisite_id: prerequisite.clone(),
            })?;
        match state[next] {
            0 => visit_prerequisite(next, concepts, index_by_id, state, path)?,
            1 => {
                let start = path.iter().position(|&entry| entry == next).unwrap_or(0);
                let mut cycle: Vec<String> = path[start..]
                    .iter()
                    .map(|&entry| concepts[entry].id.clone())
                    .collect();
                cycle.push(concepts[next].id.clone());
                return Err(CatalogError::PrerequisiteCycle { cycle });
            }
            _ => {}
        }
    }
    path.pop();
    state[index] = 2;
    Ok(())
}

fn validate_exercise(
    raw: RawExercise,
    concept_names: &BTreeMap<String, String>,
    concept_names_vi: &BTreeMap<String, String>,
) -> Result<PracticeExercise, CatalogError> {
    if !is_valid_stable_id(&raw.id) {
        return Err(CatalogError::InvalidId {
            kind: "exercise",
            id: raw.id,
        });
    }
    let concept_name = concept_names.get(&raw.concept_id).cloned().ok_or_else(|| {
        CatalogError::UnknownConcept {
            exercise_id: raw.id.clone(),
            concept_id: raw.concept_id.clone(),
        }
    })?;
    let concept_name_vi = concept_names_vi
        .get(&raw.concept_id)
        .cloned()
        .ok_or_else(|| CatalogError::UnknownConcept {
            exercise_id: raw.id.clone(),
            concept_id: raw.concept_id.clone(),
        })?;
    if raw.title.trim().is_empty() {
        return Err(CatalogError::InvalidExercise {
            exercise_id: raw.id,
            message: "title is empty".to_string(),
        });
    }
    if raw.prompt.trim().is_empty() {
        return Err(CatalogError::InvalidExercise {
            exercise_id: raw.id,
            message: "prompt is empty".to_string(),
        });
    }
    let vi_title = raw.vi.title.trim().to_string();
    let vi_prompt = raw.vi.prompt.trim().to_string();
    if vi_title.is_empty() {
        return Err(CatalogError::InvalidExercise {
            exercise_id: raw.id,
            message: "Vietnamese title is empty".to_string(),
        });
    }
    if vi_prompt.is_empty() {
        return Err(CatalogError::InvalidExercise {
            exercise_id: raw.id,
            message: "Vietnamese prompt is empty".to_string(),
        });
    }

    let mut seen_functions = Vec::new();
    for function in &raw.allowed_functions {
        if !SUPPORTED_FUNCTIONS.contains(&function.as_str()) {
            return Err(CatalogError::UnknownFunction {
                exercise_id: raw.id,
                function: function.clone(),
            });
        }
        if seen_functions.contains(&function.as_str()) {
            return Err(CatalogError::DuplicateFunction {
                exercise_id: raw.id,
                function: function.clone(),
            });
        }
        seen_functions.push(function.as_str());
    }

    let grammar = ExpressionGrammar::single(raw.variable.clone(), raw.allowed_functions.clone());
    grammar
        .validate()
        .map_err(|error| CatalogError::InvalidExercise {
            exercise_id: raw.id.clone(),
            message: format!("invalid grammar: {error}"),
        })?;
    let normalized_function = normalize_expression(&raw.function, &grammar).map_err(|error| {
        CatalogError::InvalidExercise {
            exercise_id: raw.id.clone(),
            message: format!("invalid function: {error}"),
        }
    })?;
    let function_display = display_math_from_normalized(normalized_function.as_str());
    if function_display.is_empty() {
        return Err(CatalogError::InvalidExercise {
            exercise_id: raw.id,
            message: "function display math is empty".to_string(),
        });
    }

    Interval::from(raw.interval)
        .validate()
        .map_err(|error| CatalogError::InvalidExercise {
            exercise_id: raw.id.clone(),
            message: format!("invalid interval: {error}"),
        })?;

    match raw.input_form {
        InputForm::Composition => {
            let Some(outer_variable) = raw.outer_variable.as_deref() else {
                return Err(CatalogError::InvalidExercise {
                    exercise_id: raw.id,
                    message: "composition requires outerVariable".to_string(),
                });
            };
            ExpressionGrammar::single(outer_variable, raw.allowed_functions.clone())
                .validate()
                .map_err(|error| CatalogError::InvalidExercise {
                    exercise_id: raw.id.clone(),
                    message: format!("invalid outerVariable: {error}"),
                })?;
        }
        _ => {
            if raw.outer_variable.is_some() {
                return Err(CatalogError::InvalidExercise {
                    exercise_id: raw.id,
                    message: "outerVariable is only allowed for composition".to_string(),
                });
            }
        }
    }

    if raw.error_templates.is_empty() {
        return Err(CatalogError::InvalidExercise {
            exercise_id: raw.id.clone(),
            message: "at least one error template is required".to_string(),
        });
    }
    let mut error_templates = Vec::with_capacity(raw.error_templates.len());
    let mut seen_templates = BTreeSet::new();
    for raw_template in raw.error_templates {
        let error_id =
            ErrorId::parse(&raw_template.error_id).ok_or_else(|| CatalogError::InvalidErrorId {
                exercise_id: raw.id.clone(),
                error_id: raw_template.error_id.clone(),
            })?;
        if !concept_names.contains_key(&raw_template.concept_id) {
            return Err(CatalogError::UnknownTemplateConcept {
                exercise_id: raw.id.clone(),
                error_id: error_id.as_str().to_string(),
                concept_id: raw_template.concept_id,
            });
        }
        if !error_id.accepts_concept(&raw_template.concept_id) {
            return Err(CatalogError::MismatchedErrorConcept {
                exercise_id: raw.id.clone(),
                error_id: error_id.as_str().to_string(),
                concept_id: raw_template.concept_id,
            });
        }
        let normalized =
            normalize_expression(&raw_template.expression, &grammar).map_err(|error| {
                CatalogError::InvalidErrorTemplate {
                    exercise_id: raw.id.clone(),
                    error_id: error_id.as_str().to_string(),
                    message: format!("invalid template expression: {error}"),
                }
            })?;
        let expression = normalized.into_string();
        let duplicate_key = (
            error_id,
            raw_template.concept_id.clone(),
            expression.clone(),
        );
        if !seen_templates.insert(duplicate_key) {
            return Err(CatalogError::DuplicateErrorTemplate {
                exercise_id: raw.id.clone(),
                error_id: error_id.as_str().to_string(),
                concept_id: raw_template.concept_id,
                expression,
            });
        }
        error_templates.push(ErrorTemplate {
            error_id,
            concept_id: raw_template.concept_id,
            expression,
        });
    }

    Ok(PracticeExercise {
        id: raw.id,
        concept_id: raw.concept_id,
        concept_name,
        title: raw.title,
        prompt: raw.prompt,
        input_form: raw.input_form,
        function: raw.function,
        function_display,
        variable: raw.variable,
        outer_variable: raw.outer_variable,
        interval: raw.interval,
        seed: raw.seed,
        allowed_functions: raw.allowed_functions,
        error_templates,
        vi: PracticeLocalizedContent {
            concept_name: concept_name_vi,
            title: vi_title,
            prompt: vi_prompt,
        },
    })
}

fn is_valid_stable_id(id: &str) -> bool {
    let mut characters = id.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    characters.all(|character| {
        character.is_ascii_lowercase()
            || character.is_ascii_digit()
            || character == '-'
            || character == '_'
    })
}

/// Converts validated normalized expression tokens to safe KaTeX input.
///
/// Parentheses are preserved and every emitted token is derived from the
/// validated lexical grammar; raw learner text is never copied as LaTeX.
pub fn display_math_from_normalized(normalized: &str) -> String {
    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Piece {
        Text(String),
        Function(String),
        OpenParen,
        CloseParen,
    }

    let characters: Vec<char> = normalized.chars().collect();
    let mut index = 0usize;
    let mut pieces: Vec<Piece> = Vec::new();
    while index < characters.len() {
        let character = characters[index];
        if character.is_whitespace() {
            index += 1;
            continue;
        }
        if character.is_ascii_digit() || character == '.' {
            let start = index;
            index += 1;
            while index < characters.len()
                && (characters[index].is_ascii_digit() || characters[index] == '.')
            {
                index += 1;
            }
            let token: String = characters[start..index].iter().collect();
            pieces.push(Piece::Text(token));
            continue;
        }
        if character.is_ascii_alphabetic() {
            let start = index;
            index += 1;
            while index < characters.len()
                && (characters[index].is_ascii_alphanumeric() || characters[index] == '_')
            {
                index += 1;
            }
            let identifier: String = characters[start..index].iter().collect();
            let latex = match identifier.as_str() {
                "sin" => "\\sin".to_string(),
                "cos" => "\\cos".to_string(),
                "tan" => "\\tan".to_string(),
                "exp" => "\\exp".to_string(),
                "ln" => "\\ln".to_string(),
                "sqrt" => "\\operatorname{sqrt}".to_string(),
                _ => identifier.replace('_', "\\_"),
            };
            if matches!(
                identifier.as_str(),
                "sin" | "cos" | "tan" | "exp" | "ln" | "sqrt"
            ) {
                pieces.push(Piece::Function(latex));
            } else {
                pieces.push(Piece::Text(latex));
            }
            continue;
        }
        let piece = match character {
            '(' => Piece::OpenParen,
            ')' => Piece::CloseParen,
            '+' => Piece::Text("+".to_string()),
            '-' => Piece::Text("-".to_string()),
            '*' => Piece::Text("\\cdot".to_string()),
            '/' => Piece::Text("\\div".to_string()),
            '^' => Piece::Text("^".to_string()),
            _ => return String::new(),
        };
        pieces.push(piece);
        index += 1;
    }

    let mut output = String::new();
    for (position, piece) in pieces.iter().enumerate() {
        let previous = position.checked_sub(1).and_then(|i| pieces.get(i));
        let text = match piece {
            Piece::Text(text) | Piece::Function(text) => text.as_str(),
            Piece::OpenParen => "(",
            Piece::CloseParen => ")",
        };
        let needs_space = !matches!(
            (previous, piece),
            (None, _)
                | (Some(Piece::OpenParen), _)
                | (_, Piece::CloseParen)
                | (Some(Piece::Function(_)), Piece::OpenParen)
        );
        if needs_space {
            output.push(' ');
        }
        output.push_str(text);
    }
    output
}

/// Named answer fields sent by the Practice UI.
pub type PracticeAnswers = BTreeMap<String, String>;

/// Preview of one validated learner field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldPreview {
    /// Stable field name such as `uPrime`.
    pub field: String,
    /// Canonical normalized expression text.
    pub normalized: String,
    /// Safe token-derived LaTeX for KaTeX display.
    pub display: String,
}

/// Preview result for all fields of one exercise draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticePreview {
    /// Exercise ID the preview belongs to.
    pub exercise_id: String,
    /// Validated fields in display order.
    pub fields: Vec<FieldPreview>,
}

/// Result of one submitted practice attempt.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum PracticeVerdict {
    /// Numerical match on seeded samples, not a proof.
    Verified {
        /// Numeric sample evidence.
        evidence: NumericEvidence,
    },
    /// Sampled mismatch with optional guided stage.
    Incorrect {
        /// Guided stage when the exercise uses a decomposition form.
        stage: Option<DecompositionStage>,
        /// Finite counterexample evidence.
        evidence: Counterexample,
    },
    /// The checker could not verify the submission.
    Unverified {
        /// Guided stage when the exercise uses a decomposition form.
        stage: Option<DecompositionStage>,
        /// Structured M2 reason.
        reason: UnverifiedReason,
        /// Learner field related to a malformed expression, when known.
        field: Option<String>,
        /// Safe English explanation for the UI.
        message: String,
    },
}

impl PracticeVerdict {
    /// Stable verdict label stored in the `attempts.verdict` column.
    pub fn verdict_name(&self) -> &'static str {
        match self {
            Self::Verified { .. } => "Verified",
            Self::Incorrect { .. } => "Incorrect",
            Self::Unverified { .. } => "Unverified",
        }
    }
}

/// Submission outcome after the attempt row has committed.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeSubmission {
    /// SQLite row ID of the saved attempt.
    pub attempt_id: i64,
    /// Preserved M2 verdict with practice metadata.
    pub verdict: PracticeVerdict,
}

/// Typed practice boundary errors.
#[derive(Debug, Error)]
pub enum PracticeError {
    /// Exercise ID is not present in the validated catalog.
    #[error("unknown exercise: {0}")]
    UnknownExercise(String),
    /// Request has missing, unknown or malformed field structure.
    #[error("invalid practice request: {0}")]
    MalformedRequest(String),
    /// Learner expression failed normalization and names its field.
    #[error("invalid expression in {field}: {error}")]
    InvalidExpression {
        /// Field name to highlight in the UI.
        field: String,
        /// Parser/normalizer failure.
        #[source]
        error: MathInputError,
    },
    /// Local SQLite storage could not commit the attempt.
    #[error(transparent)]
    Storage(#[from] DbError),
    /// BKT configuration or mastery state could not be updated.
    #[error(transparent)]
    Mastery(#[from] MasteryError),
    /// Attempt payload could not be serialized.
    #[error("attempt payload could not be serialized")]
    SerializationFailed,
}

impl PracticeError {
    /// Stable code returned at the Tauri boundary.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownExercise(_) => "EXERCISE_NOT_FOUND",
            Self::MalformedRequest(_) => "INVALID_PRACTICE_REQUEST",
            Self::InvalidExpression { .. } => "INVALID_PRACTICE_EXPRESSION",
            Self::Storage(error) => error.code(),
            Self::Mastery(_) => "MASTERY_UPDATE_FAILED",
            Self::SerializationFailed => "PRACTICE_SERIALIZATION_FAILED",
        }
    }

    /// Learner field associated with a malformed expression.
    pub fn field(&self) -> Option<&str> {
        match self {
            Self::InvalidExpression { field, .. } => Some(field),
            _ => None,
        }
    }
}

/// Safe English explanation for an M2 unverified reason.
pub fn unverified_reason_message(reason: &UnverifiedReason) -> String {
    match reason {
        UnverifiedReason::Input(error) => format!("The expression could not be checked: {error}."),
        UnverifiedReason::UnsupportedDifferentiation(_) => {
            "This expression uses a form the checker cannot differentiate.".to_string()
        }
        UnverifiedReason::InsufficientDomain { valid_points } => format!(
            "Not enough valid sample points were available ({valid_points} of at least {MIN_VALID_SAMPLES})."
        ),
    }
}

fn field_grammar(exercise: &PracticeExercise, field: &str) -> ExpressionGrammar {
    if exercise.input_form == InputForm::Composition && matches!(field, "outer" | "outerPrime") {
        let variable = exercise
            .outer_variable
            .as_deref()
            .unwrap_or(exercise.variable.as_str());
        ExpressionGrammar::single(variable.to_string(), exercise.allowed_functions.clone())
    } else {
        ExpressionGrammar::single(
            exercise.variable.clone(),
            exercise.allowed_functions.clone(),
        )
    }
}

fn validate_answer_keys(
    exercise: &PracticeExercise,
    answers: &PracticeAnswers,
) -> Result<(), PracticeError> {
    let expected = exercise.input_form.field_names();
    for key in answers.keys() {
        if !expected.contains(&key.as_str()) {
            return Err(PracticeError::MalformedRequest(format!(
                "unknown field: {key}"
            )));
        }
    }
    for field in expected {
        if !answers.contains_key(*field) {
            return Err(PracticeError::MalformedRequest(format!(
                "missing field: {field}"
            )));
        }
    }
    Ok(())
}

fn normalize_fields(
    exercise: &PracticeExercise,
    answers: &PracticeAnswers,
) -> Result<Vec<FieldPreview>, PracticeError> {
    validate_answer_keys(exercise, answers)?;
    let mut previews = Vec::with_capacity(exercise.input_form.field_names().len());
    for field in exercise.input_form.field_names() {
        let raw = answers.get(*field).map(String::as_str).unwrap_or("");
        let grammar = field_grammar(exercise, field);
        let normalized = normalize_expression(raw, &grammar).map_err(|error| {
            PracticeError::InvalidExpression {
                field: (*field).to_string(),
                error,
            }
        })?;
        let display = display_math_from_normalized(normalized.as_str());
        previews.push(FieldPreview {
            field: (*field).to_string(),
            normalized: normalized.into_string(),
            display,
        });
    }
    Ok(previews)
}

/// Previews the interpreted formulas for one exercise draft.
pub fn preview_practice_answer(
    catalog: &ExerciseCatalog,
    exercise_id: &str,
    answers: &PracticeAnswers,
) -> Result<PracticePreview, PracticeError> {
    let exercise = catalog
        .get(exercise_id)
        .ok_or_else(|| PracticeError::UnknownExercise(exercise_id.to_string()))?;
    let fields = normalize_fields(exercise, answers)?;
    Ok(PracticePreview {
        exercise_id: exercise.id.clone(),
        fields,
    })
}

fn invalid_field_in_m2_order(
    exercise: &PracticeExercise,
    answers: &PracticeAnswers,
) -> Option<String> {
    let order: &[&str] = match exercise.input_form {
        InputForm::Direct => &["answer"],
        InputForm::Product | InputForm::Quotient => &["u", "v", "uPrime", "vPrime", "result"],
        InputForm::Composition => &["inner", "outer", "outerPrime", "innerPrime", "result"],
    };
    order.iter().find_map(|field| {
        let raw = answers.get(*field).map(String::as_str).unwrap_or("");
        let grammar = field_grammar(exercise, field);
        normalize_expression(raw, &grammar)
            .err()
            .map(|_| (*field).to_string())
    })
}

fn from_derivative_verdict(
    verdict: DerivativeVerdict,
    invalid_field: Option<String>,
) -> PracticeVerdict {
    match verdict {
        DerivativeVerdict::Verified { evidence } => PracticeVerdict::Verified { evidence },
        DerivativeVerdict::Incorrect { evidence } => PracticeVerdict::Incorrect {
            stage: None,
            evidence,
        },
        DerivativeVerdict::Unverified { reason } => {
            let message = unverified_reason_message(&reason);
            let field = if matches!(reason, UnverifiedReason::Input(_)) {
                invalid_field
            } else {
                None
            };
            PracticeVerdict::Unverified {
                stage: None,
                reason,
                field,
                message,
            }
        }
    }
}

fn from_decomposition_verdict(
    verdict: DecompositionVerdict,
    invalid_field: Option<String>,
) -> PracticeVerdict {
    match verdict {
        DecompositionVerdict::Verified { evidence } => PracticeVerdict::Verified { evidence },
        DecompositionVerdict::Incorrect { stage, evidence } => PracticeVerdict::Incorrect {
            stage: Some(stage),
            evidence,
        },
        DecompositionVerdict::Unverified { stage, reason } => {
            let message = unverified_reason_message(&reason);
            let field = if matches!(reason, UnverifiedReason::Input(_)) {
                invalid_field
            } else {
                None
            };
            PracticeVerdict::Unverified {
                stage: Some(stage),
                reason,
                field,
                message,
            }
        }
    }
}

fn grade_exercise(exercise: &PracticeExercise, answers: &PracticeAnswers) -> PracticeVerdict {
    let context = MathContext::new(
        exercise.variable.clone(),
        exercise.allowed_functions.clone(),
        Interval::new(exercise.interval.lower, exercise.interval.upper),
        exercise.seed,
    );
    let invalid_field = invalid_field_in_m2_order(exercise, answers);
    let answer = |field: &str| answers.get(field).map(String::as_str).unwrap_or("");
    match exercise.input_form {
        InputForm::Direct => from_derivative_verdict(
            check_derivative(&exercise.function, answer("answer"), &context),
            invalid_field,
        ),
        InputForm::Product => {
            let decomposition = Decomposition::product(
                answer("u"),
                answer("v"),
                answer("uPrime"),
                answer("vPrime"),
                answer("result"),
            );
            from_decomposition_verdict(
                check_decomposition(&exercise.function, &decomposition, &context),
                invalid_field,
            )
        }
        InputForm::Quotient => {
            let decomposition = Decomposition::quotient(
                answer("u"),
                answer("v"),
                answer("uPrime"),
                answer("vPrime"),
                answer("result"),
            );
            from_decomposition_verdict(
                check_decomposition(&exercise.function, &decomposition, &context),
                invalid_field,
            )
        }
        InputForm::Composition => {
            let outer_variable = exercise
                .outer_variable
                .clone()
                .unwrap_or_else(|| exercise.variable.clone());
            let decomposition = Decomposition::composition(
                outer_variable,
                answer("outer"),
                answer("inner"),
                answer("outerPrime"),
                answer("innerPrime"),
                answer("result"),
            );
            from_decomposition_verdict(
                check_decomposition(&exercise.function, &decomposition, &context),
                invalid_field,
            )
        }
    }
}

fn map_attempt_write_error(error: AttemptWriteError) -> PracticeError {
    match error {
        AttemptWriteError::Storage(error) => PracticeError::Storage(error),
        AttemptWriteError::Mastery(error) => PracticeError::Mastery(error),
    }
}

fn persist_attempt(
    database: &Database,
    exercise: &PracticeExercise,
    answers: &PracticeAnswers,
    verdict: &PracticeVerdict,
    hint_level: u32,
) -> Result<i64, PracticeError> {
    let exercise_json =
        serde_json::to_string(exercise).map_err(|_| PracticeError::SerializationFailed)?;
    let answer_json =
        serde_json::to_string(answers).map_err(|_| PracticeError::SerializationFailed)?;
    let evidence_json =
        serde_json::to_string(verdict).map_err(|_| PracticeError::SerializationFailed)?;
    let verdict_name = verdict.verdict_name();
    let observation = observation_for_verdict(verdict);
    let hypotheses = classify_error(exercise, answers, verdict);
    let error_ids =
        serialize_hypothesis_ids(&hypotheses).map_err(|_| PracticeError::SerializationFailed)?;
    let attempt_id =
        database.with_connection_error(|connection| -> Result<i64, PracticeError> {
            let transaction = connection.transaction().map_err(map_rusqlite_error)?;
            let record = AttemptRecord {
                concept_id: exercise.concept_id.as_str(),
                exercise_json: exercise_json.as_str(),
                answer_json: answer_json.as_str(),
                verdict_name,
                evidence_json: evidence_json.as_str(),
                hint_level,
                error_ids: error_ids.as_deref(),
                observation,
            };
            let attempt_id = insert_attempt_with_mastery(&transaction, &record)
                .map_err(map_attempt_write_error)?;
            transaction.commit().map_err(map_rusqlite_error)?;
            Ok(attempt_id)
        })?;
    Ok(attempt_id)
}

/// Grades one exercise draft and saves one attempt in a committed transaction.
///
/// Success is returned only after the SQLite row commits. A malformed learner
/// expression remains an M2 `Unverified` verdict with its field identified.
pub fn submit_practice_answer(
    database: &Database,
    catalog: &ExerciseCatalog,
    exercise_id: &str,
    answers: &PracticeAnswers,
) -> Result<PracticeSubmission, PracticeError> {
    submit_practice_answer_with_hint(database, catalog, exercise_id, answers, 0)
}

/// Grades one exercise draft with an explicit hint level and saves the attempt.
///
/// Eligible attempts update mastery and append a `bkt-v1` mastery event in the
/// same SQLite transaction as the attempt. `Unverified` attempts save only the
/// attempt and leave mastery/events unchanged. A non-zero `hint_level` is stored
/// on the attempt and selects the approved hinted-correct or hinted-incorrect rule.
pub fn submit_practice_answer_with_hint(
    database: &Database,
    catalog: &ExerciseCatalog,
    exercise_id: &str,
    answers: &PracticeAnswers,
    hint_level: u32,
) -> Result<PracticeSubmission, PracticeError> {
    let exercise = catalog
        .get(exercise_id)
        .ok_or_else(|| PracticeError::UnknownExercise(exercise_id.to_string()))?;
    validate_answer_keys(exercise, answers)?;
    let verdict = grade_exercise(exercise, answers);
    let attempt_id = persist_attempt(database, exercise, answers, &verdict, hint_level)?;
    Ok(PracticeSubmission {
        attempt_id,
        verdict,
    })
}

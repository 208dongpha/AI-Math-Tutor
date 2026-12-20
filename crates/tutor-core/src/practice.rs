//! M3 practice catalog, preview, grading and attempt persistence.
//!
//! The catalog is reviewed local content validated before use. Grading delegates
//! to the M2 numerical checker, and one committed SQLite row records each
//! submission.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::math::{ExpressionGrammar, Interval, SUPPORTED_FUNCTIONS, normalize_expression};

/// Built-in reviewed exercise catalog bundled into the core library.
const BUILTIN_CATALOG_JSON: &str = include_str!("../../../content/derivatives.json");
/// Catalog schema version understood by this build.
const SUPPORTED_CATALOG_VERSION: u32 = 1;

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

/// A reviewed concept declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Concept {
    /// Stable concept identifier.
    pub id: String,
    /// English concept name.
    pub name: String,
}

/// A validated practice exercise served to the UI.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeExercise {
    /// Stable exercise identifier.
    pub id: String,
    /// Stable concept identifier.
    pub concept_id: String,
    /// Resolved concept name.
    pub concept_name: String,
    /// Short exercise title.
    pub title: String,
    /// English task prompt.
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
    /// Exercise references a concept not declared in the catalog.
    #[error("exercise {exercise_id} references unknown concept {concept_id}")]
    UnknownConcept {
        /// Exercise declaring the reference.
        exercise_id: String,
        /// Missing concept ID.
        concept_id: String,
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
struct RawConcept {
    id: String,
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawExercise {
    id: String,
    concept_id: String,
    title: String,
    prompt: String,
    input_form: InputForm,
    function: String,
    variable: String,
    #[serde(default)]
    outer_variable: Option<String>,
    interval: PracticeInterval,
    seed: u64,
    allowed_functions: Vec<String>,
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
    for raw_concept in raw.concepts {
        if !is_valid_stable_id(&raw_concept.id) {
            return Err(CatalogError::InvalidId {
                kind: "concept",
                id: raw_concept.id,
            });
        }
        if raw_concept.name.trim().is_empty() {
            return Err(CatalogError::InvalidExercise {
                exercise_id: raw_concept.id.clone(),
                message: "concept name is empty".to_string(),
            });
        }
        if concept_names.contains_key(&raw_concept.id) {
            return Err(CatalogError::DuplicateConceptId(raw_concept.id));
        }
        concept_names.insert(raw_concept.id.clone(), raw_concept.name.clone());
        concepts.push(Concept {
            id: raw_concept.id,
            name: raw_concept.name,
        });
    }

    let mut exercises = Vec::with_capacity(raw.exercises.len());
    let mut seen_exercises = BTreeMap::new();
    for raw_exercise in raw.exercises {
        let exercise = validate_exercise(raw_exercise, &concept_names)?;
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

fn validate_exercise(
    raw: RawExercise,
    concept_names: &BTreeMap<String, String>,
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

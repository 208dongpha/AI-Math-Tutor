//! M5 tutor content catalog, deterministic selection and grading.
//!
//! Reviewed single-skill items cover the validated derivative concept graph.
//! Selection and grading are deterministic pure Rust and never depend on the
//! LLM. Raw grading targets, hints and worked examples are kept out of public
//! item summaries.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::mastery::BktParameters;
use crate::math::{
    Decomposition, DecompositionVerdict, DerivativeVerdict, ExpressionGrammar, ExpressionVerdict,
    Interval, MathContext, MathInputError, SUPPORTED_FUNCTIONS, UnverifiedReason,
    check_decomposition, check_derivative, check_expression_equivalence, normalize_expression,
};
use crate::practice::{
    Concept, ExerciseCatalog, FieldPreview, InputForm, PracticeAnswers, PracticeInterval,
    PracticeVerdict, built_in_catalog, display_math_from_normalized, unverified_reason_message,
};

/// Built-in reviewed tutor content bundled into the core library.
const BUILTIN_TUTOR_JSON: &str = include_str!("../../../content/tutor.json");
/// Tutor catalog schema version understood by this build.
///
/// Localized copy is additive display metadata; it does not change grading,
/// selection or session semantics, so existing content-version-1 sessions stay
/// compatible without migration or forced restart.
pub const SUPPORTED_TUTOR_CATALOG_VERSION: u32 = 1;
/// Minimum distinct single-skill items required for every skill.
pub const MIN_ITEMS_PER_SKILL: usize = 2;

/// Learner-facing display language for localized tutor snapshots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TutorLanguage {
    /// Reviewed English content (canonical/default).
    #[default]
    English,
    /// Reviewed Vietnamese content stored as additive catalog metadata.
    Vietnamese,
}

impl TutorLanguage {
    /// Parses the stable two-letter UI language code.
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "en" => Some(Self::English),
            "vi" => Some(Self::Vietnamese),
            _ => None,
        }
    }

    /// Stable two-letter code stored by the UI language preference.
    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Vietnamese => "vi",
        }
    }
}

/// Two prepared hints shown in order when a learner answers incorrectly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TutorHints {
    /// First hint: a guiding question without revealing the answer.
    pub guiding_question: String,
    /// Second hint: a concise rule reminder.
    pub rule_reminder: String,
}

/// Parallel worked example shown during reteaching.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkedExample {
    /// Short example title.
    pub title: String,
    /// Parallel example prompt.
    pub prompt: String,
    /// Ordered detailed solution steps.
    pub steps: Vec<String>,
    /// Final example answer.
    pub answer: String,
}

/// Localized learner-facing copy for one tutor item.
///
/// Presentation metadata only: item IDs, prompts kept out of public summaries,
/// grading definitions and persisted attempt records keep their canonical
/// English content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TutorLocalizedContent {
    /// Localized item title.
    pub title: String,
    /// Localized task prompt.
    pub prompt: String,
    /// Localized prepared hints.
    pub hints: TutorHints,
    /// Localized parallel worked example.
    pub worked_example: WorkedExample,
}

/// Validated grading definition for one tutor item.
#[derive(Debug, Clone, PartialEq)]
pub enum TutorGrading {
    /// Derivative item graded through M2 derivative/decomposition checking.
    Derivative {
        /// Guided input form matching M3 field conventions.
        input_form: InputForm,
        /// Canonical function whose derivative is requested.
        function: String,
        /// Exercise variable.
        variable: String,
        /// Declared outer variable for composition forms.
        outer_variable: Option<String>,
        /// Finite sampling interval.
        interval: PracticeInterval,
        /// Deterministic sampling seed.
        seed: u64,
        /// Exercise-approved function subset.
        allowed_functions: Vec<String>,
    },
    /// Expression/constant target graded through M2 expression equivalence.
    Expression {
        /// Author-verified canonical target expression.
        target: String,
        /// Exercise variable.
        variable: String,
        /// Whether the answer must be a variable-free numeric expression.
        scalar: bool,
        /// Finite declared domain for comparing expressions.
        domain: PracticeInterval,
        /// Deterministic sampling seed.
        seed: u64,
        /// Exercise-approved function subset.
        allowed_functions: Vec<String>,
    },
}

/// One validated tutor item with private grading and teaching content.
#[derive(Debug, Clone, PartialEq)]
pub struct TutorItem {
    /// Stable item identifier.
    pub id: String,
    /// Single skill measured by this item.
    pub concept_id: String,
    /// Resolved canonical English concept name.
    pub concept_name: String,
    /// Resolved reviewed Vietnamese concept name.
    pub concept_name_vi: String,
    /// Canonical English item title.
    pub title: String,
    /// Canonical English task prompt.
    pub prompt: String,
    /// Validated grading definition, never serialized in safe summaries.
    pub grading: TutorGrading,
    /// Canonical English prepared hints.
    pub hints: TutorHints,
    /// Canonical English parallel worked example.
    pub worked_example: WorkedExample,
    /// Reviewed Vietnamese display metadata.
    pub vi: TutorLocalizedContent,
}

impl TutorItem {
    /// Named answer fields accepted for this item, in display order.
    pub fn answer_fields(&self) -> &'static [&'static str] {
        match &self.grading {
            TutorGrading::Derivative { input_form, .. } => input_form.field_names(),
            TutorGrading::Expression { .. } => &["answer"],
        }
    }

    /// Canonical English safe public summary (also persisted for attempts).
    pub fn summary(&self) -> TutorItemSummary {
        self.summary_in(TutorLanguage::English)
    }

    /// Safe public summary in the selected display language.
    pub fn summary_in(&self, language: TutorLanguage) -> TutorItemSummary {
        let (concept_name, title, prompt) = match language {
            TutorLanguage::English => (
                self.concept_name.as_str(),
                self.title.as_str(),
                self.prompt.as_str(),
            ),
            TutorLanguage::Vietnamese => (
                self.concept_name_vi.as_str(),
                self.vi.title.as_str(),
                self.vi.prompt.as_str(),
            ),
        };
        TutorItemSummary {
            id: self.id.clone(),
            concept_id: self.concept_id.clone(),
            concept_name: concept_name.to_string(),
            title: title.to_string(),
            prompt: prompt.to_string(),
            answer_fields: self
                .answer_fields()
                .iter()
                .map(|field| (*field).to_string())
                .collect(),
        }
    }

    /// Prepared hints in the selected display language.
    pub fn hints_in(&self, language: TutorLanguage) -> &TutorHints {
        match language {
            TutorLanguage::English => &self.hints,
            TutorLanguage::Vietnamese => &self.vi.hints,
        }
    }

    /// Parallel worked example in the selected display language.
    pub fn worked_example_in(&self, language: TutorLanguage) -> &WorkedExample {
        match language {
            TutorLanguage::English => &self.worked_example,
            TutorLanguage::Vietnamese => &self.vi.worked_example,
        }
    }
}

/// Public safe item summary suitable for presentation payloads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TutorItemSummary {
    /// Stable item identifier.
    pub id: String,
    /// Single skill measured by this item.
    pub concept_id: String,
    /// Resolved concept name.
    pub concept_name: String,
    /// Short item title in the requested display language.
    pub title: String,
    /// Task prompt in the requested display language.
    pub prompt: String,
    /// Named answer fields in display order.
    pub answer_fields: Vec<String>,
}

/// Safe preview of interpreted learner formulas for one tutor item draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TutorPreview {
    /// Stable item identifier the preview belongs to.
    pub item_id: String,
    /// Validated fields in answer-field display order.
    pub fields: Vec<FieldPreview>,
}

/// Validated tutor content plus the concept graph used for selection.
#[derive(Debug, Clone, PartialEq)]
pub struct TutorCatalog {
    version: u32,
    concepts: Vec<Concept>,
    items: Vec<TutorItem>,
}

impl TutorCatalog {
    /// Schema version of the loaded content.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Concepts in content order.
    pub fn concepts(&self) -> &[Concept] {
        &self.concepts
    }

    /// Tutor items in reproducible content order.
    pub fn items(&self) -> &[TutorItem] {
        &self.items
    }

    /// Looks up one item by stable ID.
    pub fn get(&self, id: &str) -> Option<&TutorItem> {
        self.items.iter().find(|item| item.id == id)
    }

    /// Items for one skill in content order.
    pub fn items_for_concept<'a>(
        &'a self,
        concept_id: &'a str,
    ) -> impl Iterator<Item = &'a TutorItem> + 'a {
        self.items
            .iter()
            .filter(move |item| item.concept_id == concept_id)
    }

    /// Safe public summary for one item in canonical English.
    pub fn summary(&self, item_id: &str) -> Option<TutorItemSummary> {
        self.get(item_id).map(TutorItem::summary)
    }

    /// Safe public summary for one item in the selected display language.
    pub fn summary_in(&self, item_id: &str, language: TutorLanguage) -> Option<TutorItemSummary> {
        self.get(item_id).map(|item| item.summary_in(language))
    }

    /// Resolved concept name in the selected display language.
    pub fn concept_name_in(&self, concept_id: &str, language: TutorLanguage) -> Option<&str> {
        let item = self
            .items
            .iter()
            .find(|item| item.concept_id == concept_id)?;
        Some(match language {
            TutorLanguage::English => item.concept_name.as_str(),
            TutorLanguage::Vietnamese => item.concept_name_vi.as_str(),
        })
    }
}

/// Typed tutor content validation failures.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TutorContentError {
    /// JSON could not be parsed into the tutor catalog shape.
    #[error("invalid tutor content JSON: {0}")]
    InvalidJson(String),
    /// Unsupported tutor content schema version.
    #[error("unsupported tutor content version {0}")]
    UnsupportedVersion(u32),
    /// Validated Practice concept catalog could not be loaded.
    #[error("concept catalog is invalid: {0}")]
    InvalidConceptCatalog(String),
    /// Tutor content contains no items.
    #[error("tutor content has no items")]
    NoItems,
    /// Invalid stable item ID format.
    #[error("invalid tutor item id: {id}")]
    InvalidId {
        /// Rejected ID value.
        id: String,
    },
    /// Duplicate tutor item ID.
    #[error("duplicate tutor item id: {0}")]
    DuplicateItemId(String),
    /// Tutor item references a concept not declared in the concept graph.
    #[error("tutor item {item_id} references unknown concept {concept_id}")]
    UnknownConcept {
        /// Item declaring the reference.
        item_id: String,
        /// Missing concept ID.
        concept_id: String,
    },
    /// A declared skill has fewer than two distinct reviewed items.
    #[error("skill {concept_id} has only {item_count} tutor items")]
    MissingCoverage {
        /// Under-covered concept ID.
        concept_id: String,
        /// Number of items found for the skill.
        item_count: usize,
    },
    /// Two items for the same skill repeat a prompt.
    #[error("skill {concept_id} repeats tutor prompt: {prompt}")]
    DuplicatePrompt {
        /// Concept declaring the duplicate.
        concept_id: String,
        /// Repeated normalized prompt.
        prompt: String,
    },
    /// Invalid item metadata or prompt.
    #[error("tutor item {item_id} is invalid: {message}")]
    InvalidItem {
        /// Item ID.
        item_id: String,
        /// Clear reason for the failure.
        message: String,
    },
    /// Invalid localized metadata.
    #[error("tutor localization {target} is invalid: {message}")]
    InvalidLocalization {
        /// Concept/localization target.
        target: String,
        /// Clear reason for the failure.
        message: String,
    },
    /// Invalid grading declaration.
    #[error("tutor item {item_id} has invalid grading: {message}")]
    InvalidGrading {
        /// Item ID.
        item_id: String,
        /// Clear reason for the failure.
        message: String,
    },
    /// Invalid prepared hints.
    #[error("tutor item {item_id} has invalid hints: {message}")]
    InvalidHints {
        /// Item ID.
        item_id: String,
        /// Clear reason for the failure.
        message: String,
    },
    /// Invalid parallel worked example.
    #[error("tutor item {item_id} has invalid worked example: {message}")]
    InvalidWorkedExample {
        /// Item ID.
        item_id: String,
        /// Clear reason for the failure.
        message: String,
    },
}

impl TutorContentError {
    /// Stable code returned at the Tauri boundary.
    pub fn code(&self) -> &'static str {
        "TUTOR_CONTENT_INVALID"
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTutorCatalog {
    version: u32,
    concept_names: RawTutorConceptNames,
    items: Vec<RawTutorItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTutorConceptNames {
    vi: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTutorItem {
    id: String,
    concept_id: String,
    title: String,
    prompt: String,
    grading: RawTutorGrading,
    hints: RawTutorHints,
    worked_example: RawTutorWorkedExample,
    vi: RawTutorLocalizedItem,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTutorLocalizedItem {
    title: String,
    prompt: String,
    hints: RawTutorHints,
    worked_example: RawTutorWorkedExample,
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum RawTutorGrading {
    Derivative {
        input_form: InputForm,
        function: String,
        variable: String,
        #[serde(default)]
        outer_variable: Option<String>,
        interval: PracticeInterval,
        seed: u64,
        allowed_functions: Vec<String>,
    },
    Expression {
        target: String,
        variable: String,
        scalar: bool,
        domain: PracticeInterval,
        seed: u64,
        allowed_functions: Vec<String>,
    },
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTutorHints {
    guiding_question: String,
    rule_reminder: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTutorWorkedExample {
    title: String,
    prompt: String,
    steps: Vec<String>,
    answer: String,
}

/// Parses and validates the bundled reviewed tutor content.
pub fn built_in_tutor_catalog() -> Result<TutorCatalog, TutorContentError> {
    let concept_catalog = built_in_catalog()
        .map_err(|error| TutorContentError::InvalidConceptCatalog(error.to_string()))?;
    parse_tutor_catalog(BUILTIN_TUTOR_JSON, &concept_catalog)
}

/// Parses tutor content against a validated concept graph before any item is served.
pub fn parse_tutor_catalog(
    json: &str,
    concept_catalog: &ExerciseCatalog,
) -> Result<TutorCatalog, TutorContentError> {
    let raw: RawTutorCatalog = serde_json::from_str(json)
        .map_err(|error| TutorContentError::InvalidJson(error.to_string()))?;
    if raw.version != SUPPORTED_TUTOR_CATALOG_VERSION {
        return Err(TutorContentError::UnsupportedVersion(raw.version));
    }
    if raw.items.is_empty() {
        return Err(TutorContentError::NoItems);
    }
    let RawTutorCatalog {
        version,
        concept_names: raw_concept_names,
        items: raw_items,
    } = raw;

    let concept_names: BTreeMap<&str, &str> = concept_catalog
        .concepts()
        .iter()
        .map(|concept| (concept.id.as_str(), concept.name.as_str()))
        .collect();
    let mut concept_names_vi: BTreeMap<&str, String> = BTreeMap::new();
    for concept in concept_catalog.concepts() {
        let Some(raw_name) = raw_concept_names.vi.get(&concept.id) else {
            return Err(TutorContentError::InvalidLocalization {
                target: concept.id.clone(),
                message: "missing Vietnamese concept name".to_string(),
            });
        };
        let name = raw_name.trim();
        if name.is_empty() {
            return Err(TutorContentError::InvalidLocalization {
                target: concept.id.clone(),
                message: "Vietnamese concept name is empty".to_string(),
            });
        }
        concept_names_vi.insert(concept.id.as_str(), name.to_string());
    }
    for key in raw_concept_names.vi.keys() {
        if !concept_names.contains_key(key.as_str()) {
            return Err(TutorContentError::InvalidLocalization {
                target: key.clone(),
                message: "unknown Vietnamese concept name".to_string(),
            });
        }
    }
    let mut counts: BTreeMap<&str, usize> = concept_catalog
        .concepts()
        .iter()
        .map(|concept| (concept.id.as_str(), 0))
        .collect();
    let mut seen_ids = BTreeSet::new();
    let mut seen_prompts: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut seen_vi_prompts: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut items = Vec::with_capacity(raw_items.len());

    for raw_item in raw_items {
        if !is_valid_stable_id(&raw_item.id) {
            return Err(TutorContentError::InvalidId { id: raw_item.id });
        }
        if !seen_ids.insert(raw_item.id.clone()) {
            return Err(TutorContentError::DuplicateItemId(raw_item.id));
        }
        let Some(concept_name) = concept_names.get(raw_item.concept_id.as_str()) else {
            return Err(TutorContentError::UnknownConcept {
                item_id: raw_item.id,
                concept_id: raw_item.concept_id,
            });
        };
        let Some(concept_name_vi) = concept_names_vi.get(raw_item.concept_id.as_str()) else {
            return Err(TutorContentError::InvalidLocalization {
                target: raw_item.concept_id.clone(),
                message: "missing Vietnamese concept name".to_string(),
            });
        };
        let title = raw_item.title.trim().to_string();
        let prompt = raw_item.prompt.trim().to_string();
        if title.is_empty() {
            return Err(TutorContentError::InvalidItem {
                item_id: raw_item.id,
                message: "title is empty".to_string(),
            });
        }
        if prompt.is_empty() {
            return Err(TutorContentError::InvalidItem {
                item_id: raw_item.id,
                message: "prompt is empty".to_string(),
            });
        }
        let prompt_key = prompt.to_ascii_lowercase();
        if !seen_prompts
            .entry(raw_item.concept_id.clone())
            .or_default()
            .insert(prompt_key)
        {
            return Err(TutorContentError::DuplicatePrompt {
                concept_id: raw_item.concept_id,
                prompt,
            });
        }

        let vi_title = raw_item.vi.title.trim().to_string();
        let vi_prompt = raw_item.vi.prompt.trim().to_string();
        if vi_title.is_empty() {
            return Err(TutorContentError::InvalidItem {
                item_id: raw_item.id,
                message: "Vietnamese title is empty".to_string(),
            });
        }
        if vi_prompt.is_empty() {
            return Err(TutorContentError::InvalidItem {
                item_id: raw_item.id,
                message: "Vietnamese prompt is empty".to_string(),
            });
        }
        if !seen_vi_prompts
            .entry(raw_item.concept_id.clone())
            .or_default()
            .insert(vi_prompt.to_lowercase())
        {
            return Err(TutorContentError::InvalidItem {
                item_id: raw_item.id,
                message: "duplicate Vietnamese prompt".to_string(),
            });
        }

        let grading = validate_grading(&raw_item.id, raw_item.grading)?;
        let hints = validate_hints(&raw_item.id, raw_item.hints)?;
        let worked_example = validate_worked_example(&raw_item.id, raw_item.worked_example)?;
        let vi_hints = validate_hints(&raw_item.id, raw_item.vi.hints)?;
        let vi_worked_example = validate_worked_example(&raw_item.id, raw_item.vi.worked_example)?;
        if let Some(count) = counts.get_mut(raw_item.concept_id.as_str()) {
            *count += 1;
        }
        items.push(TutorItem {
            id: raw_item.id,
            concept_id: raw_item.concept_id,
            concept_name: (*concept_name).to_string(),
            concept_name_vi: concept_name_vi.clone(),
            title,
            prompt,
            grading,
            hints,
            worked_example,
            vi: TutorLocalizedContent {
                title: vi_title,
                prompt: vi_prompt,
                hints: vi_hints,
                worked_example: vi_worked_example,
            },
        });
    }

    for concept in concept_catalog.concepts() {
        let item_count = counts.get(concept.id.as_str()).copied().unwrap_or(0);
        if item_count < MIN_ITEMS_PER_SKILL {
            return Err(TutorContentError::MissingCoverage {
                concept_id: concept.id.clone(),
                item_count,
            });
        }
    }

    Ok(TutorCatalog {
        version,
        concepts: concept_catalog.concepts().to_vec(),
        items,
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

fn normalized_uses_variable(normalized: &str, variable: &str) -> bool {
    let mut identifier = String::new();
    for character in normalized.chars() {
        if character.is_ascii_alphanumeric() || character == '_' {
            identifier.push(character);
        } else {
            if identifier == variable {
                return true;
            }
            identifier.clear();
        }
    }
    identifier == variable
}

fn validate_allowed_functions(
    item_id: &str,
    allowed_functions: &[String],
) -> Result<(), TutorContentError> {
    let mut seen = BTreeSet::new();
    for function in allowed_functions {
        if !SUPPORTED_FUNCTIONS.contains(&function.as_str()) {
            return Err(TutorContentError::InvalidGrading {
                item_id: item_id.to_string(),
                message: format!("unknown function {function}"),
            });
        }
        if !seen.insert(function.as_str()) {
            return Err(TutorContentError::InvalidGrading {
                item_id: item_id.to_string(),
                message: format!("repeats allowed function {function}"),
            });
        }
    }
    Ok(())
}

fn validate_grammar(
    item_id: &str,
    label: &str,
    grammar: &ExpressionGrammar,
) -> Result<(), TutorContentError> {
    grammar
        .validate()
        .map_err(|error| TutorContentError::InvalidGrading {
            item_id: item_id.to_string(),
            message: format!("invalid {label}: {error}"),
        })
}

fn validate_interval(
    item_id: &str,
    label: &str,
    interval: PracticeInterval,
) -> Result<(), TutorContentError> {
    Interval::from(interval)
        .validate()
        .map_err(|error| TutorContentError::InvalidGrading {
            item_id: item_id.to_string(),
            message: format!("invalid {label}: {error}"),
        })
}

fn unverified_reason_detail(reason: &UnverifiedReason) -> String {
    match reason {
        UnverifiedReason::Input(error) => format!("input error: {error}"),
        UnverifiedReason::UnsupportedDifferentiation(message) => {
            format!("unsupported differentiation: {message}")
        }
        UnverifiedReason::InsufficientDomain { valid_points } => {
            format!("only {valid_points} valid sample points on the declared domain")
        }
    }
}

fn validate_target_defined(
    item_id: &str,
    label: &str,
    target: &str,
    context: &MathContext,
) -> Result<(), TutorContentError> {
    match check_expression_equivalence(target, target, context) {
        ExpressionVerdict::Equivalent { .. } => Ok(()),
        ExpressionVerdict::Different { .. } => Err(TutorContentError::InvalidGrading {
            item_id: item_id.to_string(),
            message: format!("{label} could not be compared on its declared domain"),
        }),
        ExpressionVerdict::Unverified { reason } => Err(TutorContentError::InvalidGrading {
            item_id: item_id.to_string(),
            message: format!(
                "{label} is not sufficiently defined on its declared domain: {}",
                unverified_reason_detail(&reason)
            ),
        }),
    }
}

fn validate_grading(
    item_id: &str,
    raw: RawTutorGrading,
) -> Result<TutorGrading, TutorContentError> {
    match raw {
        RawTutorGrading::Derivative {
            input_form,
            function,
            variable,
            outer_variable,
            interval,
            seed,
            allowed_functions,
        } => {
            validate_allowed_functions(item_id, &allowed_functions)?;
            let grammar = ExpressionGrammar::single(variable.clone(), allowed_functions.clone());
            validate_grammar(item_id, "grammar", &grammar)?;
            let normalized_function =
                normalize_expression(&function, &grammar).map_err(|error| {
                    TutorContentError::InvalidGrading {
                        item_id: item_id.to_string(),
                        message: format!("invalid function: {error}"),
                    }
                })?;
            validate_interval(item_id, "interval", interval)?;
            match input_form {
                InputForm::Composition => {
                    let Some(outer) = outer_variable.as_deref() else {
                        return Err(TutorContentError::InvalidGrading {
                            item_id: item_id.to_string(),
                            message: "composition requires outerVariable".to_string(),
                        });
                    };
                    let outer_grammar =
                        ExpressionGrammar::single(outer.to_string(), allowed_functions.clone());
                    validate_grammar(item_id, "outerVariable", &outer_grammar)?;
                }
                _ => {
                    if outer_variable.is_some() {
                        return Err(TutorContentError::InvalidGrading {
                            item_id: item_id.to_string(),
                            message: "outerVariable is only allowed for composition".to_string(),
                        });
                    }
                }
            }
            let context = MathContext::new(
                variable.clone(),
                allowed_functions.clone(),
                Interval::new(interval.lower, interval.upper),
                seed,
            );
            validate_target_defined(item_id, "function", normalized_function.as_str(), &context)?;
            Ok(TutorGrading::Derivative {
                input_form,
                function,
                variable,
                outer_variable,
                interval,
                seed,
                allowed_functions,
            })
        }
        RawTutorGrading::Expression {
            target,
            variable,
            scalar,
            domain,
            seed,
            allowed_functions,
        } => {
            validate_allowed_functions(item_id, &allowed_functions)?;
            let grammar = ExpressionGrammar::single(variable.clone(), allowed_functions.clone());
            validate_grammar(item_id, "grammar", &grammar)?;
            let normalized_target = normalize_expression(&target, &grammar).map_err(|error| {
                TutorContentError::InvalidGrading {
                    item_id: item_id.to_string(),
                    message: format!("invalid target: {error}"),
                }
            })?;
            if scalar && normalized_uses_variable(normalized_target.as_str(), &variable) {
                return Err(TutorContentError::InvalidGrading {
                    item_id: item_id.to_string(),
                    message: "scalar target must be variable-free".to_string(),
                });
            }
            validate_interval(item_id, "domain", domain)?;
            let context = MathContext::new(
                variable.clone(),
                allowed_functions.clone(),
                Interval::new(domain.lower, domain.upper),
                seed,
            );
            validate_target_defined(item_id, "target", normalized_target.as_str(), &context)?;
            Ok(TutorGrading::Expression {
                target: normalized_target.into_string(),
                variable,
                scalar,
                domain,
                seed,
                allowed_functions,
            })
        }
    }
}

fn validate_hints(item_id: &str, raw: RawTutorHints) -> Result<TutorHints, TutorContentError> {
    let guiding_question = raw.guiding_question.trim().to_string();
    let rule_reminder = raw.rule_reminder.trim().to_string();
    if guiding_question.is_empty() {
        return Err(TutorContentError::InvalidHints {
            item_id: item_id.to_string(),
            message: "guiding question is empty".to_string(),
        });
    }
    if rule_reminder.is_empty() {
        return Err(TutorContentError::InvalidHints {
            item_id: item_id.to_string(),
            message: "rule reminder is empty".to_string(),
        });
    }
    if guiding_question.eq_ignore_ascii_case(&rule_reminder) {
        return Err(TutorContentError::InvalidHints {
            item_id: item_id.to_string(),
            message: "hints must be distinct".to_string(),
        });
    }
    Ok(TutorHints {
        guiding_question,
        rule_reminder,
    })
}

fn validate_worked_example(
    item_id: &str,
    raw: RawTutorWorkedExample,
) -> Result<WorkedExample, TutorContentError> {
    let title = raw.title.trim().to_string();
    let prompt = raw.prompt.trim().to_string();
    let answer = raw.answer.trim().to_string();
    if title.is_empty() {
        return Err(TutorContentError::InvalidWorkedExample {
            item_id: item_id.to_string(),
            message: "title is empty".to_string(),
        });
    }
    if prompt.is_empty() {
        return Err(TutorContentError::InvalidWorkedExample {
            item_id: item_id.to_string(),
            message: "prompt is empty".to_string(),
        });
    }
    if raw.steps.len() < 2 {
        return Err(TutorContentError::InvalidWorkedExample {
            item_id: item_id.to_string(),
            message: "at least two steps are required".to_string(),
        });
    }
    let mut steps = Vec::with_capacity(raw.steps.len());
    for raw_step in raw.steps {
        let step = raw_step.trim().to_string();
        if step.is_empty() {
            return Err(TutorContentError::InvalidWorkedExample {
                item_id: item_id.to_string(),
                message: "step is empty".to_string(),
            });
        }
        steps.push(step);
    }
    if answer.is_empty() {
        return Err(TutorContentError::InvalidWorkedExample {
            item_id: item_id.to_string(),
            message: "answer is empty".to_string(),
        });
    }
    Ok(WorkedExample {
        title,
        prompt,
        steps,
        answer,
    })
}

/// Typed deterministic selection failures.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum TutorSelectionError {
    /// The selected concept has no items in the loaded content.
    #[error("selected concept has no tutor content: {concept_id}")]
    MissingContent {
        /// Selected concept ID.
        concept_id: String,
    },
    /// A stored mastery probability is not a finite value in `[0, 1]`.
    #[error("invalid mastery probability for {concept_id}: {value}")]
    InvalidMastery {
        /// Concept with the invalid value.
        concept_id: String,
        /// Rejected probability.
        value: f64,
    },
    /// No unmastered concept has all prerequisites mastered.
    #[error("no eligible tutor concept remains")]
    NoEligibleConcept,
}

impl TutorSelectionError {
    /// Stable code returned at the Tauri boundary.
    pub fn code(&self) -> &'static str {
        match self {
            Self::MissingContent { .. } => "TUTOR_CONTENT_MISSING",
            Self::InvalidMastery { .. } => "TUTOR_MASTERY_INVALID",
            Self::NoEligibleConcept => "TUTOR_NO_ELIGIBLE_CONCEPT",
        }
    }
}

/// Deterministic next-item decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TutorSelection {
    /// Present this item for its single skill.
    Item {
        /// Stable item ID.
        item_id: String,
        /// Selected skill ID.
        concept_id: String,
    },
    /// Every skill meets the inclusive mastery threshold; offer Practice.
    Complete,
}

/// Selects the next tutor item deterministically.
///
/// Reads the lowest-mastery concept below the inclusive `0.95` threshold whose
/// direct prerequisites are all at least `0.95`. Missing mastery uses the
/// approved prior `0.3`; ties resolve by ascending concept ID. Items rotate in
/// content order within the selected skill, avoiding immediate repeats.
pub fn select_next_tutor_item(
    catalog: &TutorCatalog,
    mastery: &BTreeMap<String, f64>,
    previous_item_id: Option<&str>,
) -> Result<TutorSelection, TutorSelectionError> {
    let parameters = BktParameters::approved_defaults();
    let mut probabilities: BTreeMap<&str, f64> = BTreeMap::new();
    for concept in &catalog.concepts {
        let probability = match mastery.get(&concept.id) {
            Some(&value) => {
                if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                    return Err(TutorSelectionError::InvalidMastery {
                        concept_id: concept.id.clone(),
                        value,
                    });
                }
                value
            }
            None => parameters.prior,
        };
        probabilities.insert(concept.id.as_str(), probability);
    }

    if catalog
        .concepts
        .iter()
        .all(|concept| probabilities[concept.id.as_str()] >= parameters.mastery_threshold)
    {
        return Ok(TutorSelection::Complete);
    }

    let mut best: Option<(&str, f64)> = None;
    for concept in &catalog.concepts {
        let probability = probabilities[concept.id.as_str()];
        if probability >= parameters.mastery_threshold {
            continue;
        }
        let prerequisites_met = concept.prerequisites.iter().all(|prerequisite| {
            probabilities
                .get(prerequisite.as_str())
                .copied()
                .unwrap_or(parameters.prior)
                >= parameters.mastery_threshold
        });
        if !prerequisites_met {
            continue;
        }
        let is_better = match best {
            None => true,
            Some((best_id, best_probability)) => {
                probability < best_probability
                    || (probability == best_probability && concept.id.as_str() < best_id)
            }
        };
        if is_better {
            best = Some((concept.id.as_str(), probability));
        }
    }
    let Some((concept_id, _)) = best else {
        return Err(TutorSelectionError::NoEligibleConcept);
    };
    let items: Vec<&TutorItem> = catalog
        .items
        .iter()
        .filter(|item| item.concept_id == concept_id)
        .collect();
    if items.is_empty() {
        return Err(TutorSelectionError::MissingContent {
            concept_id: concept_id.to_string(),
        });
    }
    let selected = match previous_item_id
        .and_then(|previous| items.iter().position(|item| item.id == previous))
    {
        Some(index) => &items[(index + 1) % items.len()],
        None => &items[0],
    };
    Ok(TutorSelection::Item {
        item_id: selected.id.clone(),
        concept_id: concept_id.to_string(),
    })
}

/// Named learner fields submitted for one tutor item.
pub type TutorAnswers = PracticeAnswers;

/// Typed tutor grading request failures.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TutorGradingError {
    /// Item ID is not present in the validated catalog.
    #[error("unknown tutor item: {0}")]
    UnknownItem(String),
    /// Answer map has missing, unknown or extra fields.
    #[error("invalid tutor request: {0}")]
    MalformedRequest(String),
}

impl TutorGradingError {
    /// Stable code returned at the Tauri boundary.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownItem(_) => "TUTOR_ITEM_NOT_FOUND",
            Self::MalformedRequest(_) => "INVALID_TUTOR_REQUEST",
        }
    }
}

/// Typed tutor preview failures with field-aware expression errors.
#[derive(Debug, Error)]
pub enum TutorPreviewError {
    /// Item ID is not present in the validated catalog.
    #[error("unknown tutor item: {0}")]
    UnknownItem(String),
    /// Answer map has missing, unknown or extra fields.
    #[error("invalid tutor request: {0}")]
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
}

impl TutorPreviewError {
    /// Stable code returned at the Tauri boundary.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownItem(_) => "TUTOR_ITEM_NOT_FOUND",
            Self::MalformedRequest(_) => "INVALID_TUTOR_REQUEST",
            Self::InvalidExpression { .. } => "INVALID_TUTOR_EXPRESSION",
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

fn validate_answer_keys(fields: &[&str], answers: &TutorAnswers) -> Result<(), TutorGradingError> {
    for key in answers.keys() {
        if !fields.contains(&key.as_str()) {
            return Err(TutorGradingError::MalformedRequest(format!(
                "unknown field: {key}"
            )));
        }
    }
    for field in fields {
        if !answers.contains_key(*field) {
            return Err(TutorGradingError::MalformedRequest(format!(
                "missing field: {field}"
            )));
        }
    }
    Ok(())
}

fn field_grammar(grading: &TutorGrading, field: &str) -> ExpressionGrammar {
    match grading {
        TutorGrading::Derivative {
            input_form,
            variable,
            outer_variable,
            allowed_functions,
            ..
        } => {
            let active_variable = if *input_form == InputForm::Composition
                && matches!(field, "outer" | "outerPrime")
            {
                outer_variable.as_deref().unwrap_or(variable.as_str())
            } else {
                variable.as_str()
            };
            ExpressionGrammar::single(active_variable.to_string(), allowed_functions.clone())
        }
        TutorGrading::Expression {
            variable,
            allowed_functions,
            ..
        } => ExpressionGrammar::single(variable.clone(), allowed_functions.clone()),
    }
}

fn invalid_field_in_m2_order(item: &TutorItem, answers: &TutorAnswers) -> Option<String> {
    let order: &[&str] = match &item.grading {
        TutorGrading::Expression { .. } => &["answer"],
        TutorGrading::Derivative {
            input_form: InputForm::Direct,
            ..
        } => &["answer"],
        TutorGrading::Derivative {
            input_form: InputForm::Product | InputForm::Quotient,
            ..
        } => &["u", "v", "uPrime", "vPrime", "result"],
        TutorGrading::Derivative {
            input_form: InputForm::Composition,
            ..
        } => &["inner", "outer", "outerPrime", "innerPrime", "result"],
    };
    order.iter().find_map(|field| {
        let raw = answers.get(*field).map(String::as_str).unwrap_or("");
        let grammar = field_grammar(&item.grading, field);
        normalize_expression(raw, &grammar)
            .err()
            .map(|_| (*field).to_string())
    })
}

/// Previews interpreted learner formulas for one tutor item draft.
pub fn preview_tutor_answer(
    catalog: &TutorCatalog,
    item_id: &str,
    answers: &TutorAnswers,
) -> Result<TutorPreview, TutorPreviewError> {
    let item = catalog
        .get(item_id)
        .ok_or_else(|| TutorPreviewError::UnknownItem(item_id.to_string()))?;
    let fields = item.answer_fields();
    validate_answer_keys(fields, answers).map_err(|error| match error {
        TutorGradingError::UnknownItem(item) => TutorPreviewError::UnknownItem(item),
        TutorGradingError::MalformedRequest(message) => {
            TutorPreviewError::MalformedRequest(message)
        }
    })?;
    let mut previews = Vec::with_capacity(fields.len());
    for field in fields {
        let raw = answers.get(*field).map(String::as_str).unwrap_or("");
        let grammar = field_grammar(&item.grading, field);
        let normalized = normalize_expression(raw, &grammar).map_err(|error| {
            TutorPreviewError::InvalidExpression {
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
    Ok(TutorPreview {
        item_id: item.id.clone(),
        fields: previews,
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

fn scalar_variable_unverified(variable: &str) -> PracticeVerdict {
    PracticeVerdict::Unverified {
        stage: None,
        reason: UnverifiedReason::Input(MathInputError::UnsupportedSymbol(variable.to_string())),
        field: Some("answer".to_string()),
        message: format!(
            "This question expects a single number. Enter a numeric expression without variables (remove {variable})."
        ),
    }
}

fn from_expression_verdict(
    verdict: ExpressionVerdict,
    invalid_field: Option<String>,
) -> PracticeVerdict {
    match verdict {
        ExpressionVerdict::Equivalent { evidence } => PracticeVerdict::Verified { evidence },
        ExpressionVerdict::Different { evidence } => PracticeVerdict::Incorrect {
            stage: None,
            evidence,
        },
        ExpressionVerdict::Unverified { reason } => {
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

/// Grades one tutor answer deterministically without persistence.
///
/// Derivative items use M2 derivative/decomposition checking. Expression
/// targets use the M4/M2 numerical equivalence policy on the declared domain;
/// limit targets are authored constants and are never sampled near a
/// singularity. Malformed learner expressions return `Unverified` with the
/// related field when known.
pub fn grade_tutor_answer(
    catalog: &TutorCatalog,
    item_id: &str,
    answers: &TutorAnswers,
) -> Result<PracticeVerdict, TutorGradingError> {
    let item = catalog
        .get(item_id)
        .ok_or_else(|| TutorGradingError::UnknownItem(item_id.to_string()))?;
    validate_answer_keys(item.answer_fields(), answers)?;
    let answer = |field: &str| answers.get(field).map(String::as_str).unwrap_or("");
    let invalid_field = invalid_field_in_m2_order(item, answers);
    match &item.grading {
        TutorGrading::Derivative {
            input_form,
            function,
            variable,
            outer_variable,
            interval,
            seed,
            allowed_functions,
        } => {
            let context = MathContext::new(
                variable.clone(),
                allowed_functions.clone(),
                Interval::new(interval.lower, interval.upper),
                *seed,
            );
            match input_form {
                InputForm::Direct => Ok(from_derivative_verdict(
                    check_derivative(function, answer("answer"), &context),
                    invalid_field,
                )),
                InputForm::Product => Ok(from_decomposition_verdict(
                    check_decomposition(
                        function,
                        &Decomposition::product(
                            answer("u"),
                            answer("v"),
                            answer("uPrime"),
                            answer("vPrime"),
                            answer("result"),
                        ),
                        &context,
                    ),
                    invalid_field,
                )),
                InputForm::Quotient => Ok(from_decomposition_verdict(
                    check_decomposition(
                        function,
                        &Decomposition::quotient(
                            answer("u"),
                            answer("v"),
                            answer("uPrime"),
                            answer("vPrime"),
                            answer("result"),
                        ),
                        &context,
                    ),
                    invalid_field,
                )),
                InputForm::Composition => {
                    let outer = outer_variable
                        .as_deref()
                        .unwrap_or(variable.as_str())
                        .to_string();
                    Ok(from_decomposition_verdict(
                        check_decomposition(
                            function,
                            &Decomposition::composition(
                                outer,
                                answer("outer"),
                                answer("inner"),
                                answer("outerPrime"),
                                answer("innerPrime"),
                                answer("result"),
                            ),
                            &context,
                        ),
                        invalid_field,
                    ))
                }
            }
        }
        TutorGrading::Expression {
            target,
            variable,
            scalar,
            domain,
            seed,
            allowed_functions,
        } => {
            let context = MathContext::new(
                variable.clone(),
                allowed_functions.clone(),
                Interval::new(domain.lower, domain.upper),
                *seed,
            );
            let raw_answer = answer("answer");
            if *scalar
                && normalize_expression(raw_answer, &context.grammar())
                    .is_ok_and(|normalized| normalized_uses_variable(normalized.as_str(), variable))
            {
                return Ok(scalar_variable_unverified(variable));
            }
            Ok(from_expression_verdict(
                check_expression_equivalence(target, raw_answer, &context),
                invalid_field,
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{TutorCatalog, TutorSelectionError, select_next_tutor_item};
    use std::collections::BTreeMap;

    #[test]
    fn selection_reports_missing_content_for_an_empty_skill() {
        let concept_catalog = crate::practice::built_in_catalog().expect("built-in catalog");
        let concepts: Vec<_> = concept_catalog
            .concepts()
            .iter()
            .filter(|concept| concept.id == "algebraic-manipulation")
            .cloned()
            .collect();
        let catalog = TutorCatalog {
            version: 1,
            concepts,
            items: Vec::new(),
        };
        assert_eq!(
            select_next_tutor_item(&catalog, &BTreeMap::new(), None),
            Err(TutorSelectionError::MissingContent {
                concept_id: "algebraic-manipulation".to_string(),
            })
        );
    }
}

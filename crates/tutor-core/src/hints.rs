//! M5 T4 prepared hints and optional bounded Ollama phrasing.
//!
//! Prepared hints are always available from authored content without any model
//! call. Optional phrasing runs outside database transactions, uses one
//! [`LlmClient::generate`] call (the existing adapter owns timeout and at most
//! one retry), validates strict bounded JSON with immutable authored math
//! (including derivative primes), complete token coverage, ordered
//! meaning-anchor words, neutral scaffolding and reviewed synonyms plus
//! conservative answer checks, ignores stale responses, and falls back to
//! prepared content on any failure.

use serde::Deserialize;

use crate::db::Database;
use crate::llm::{DEFAULT_MODEL, GenerationRequest, LlmClient};
use crate::math::{
    DerivativeVerdict, ExpressionVerdict, Interval, MathContext, check_derivative,
    check_expression_equivalence,
};
use crate::session::{
    TutorHint, TutorHintKind, TutorHintSource, TutorSessionError, TutorSessionSnapshot,
    TutorSubmission, start_or_resume_tutor, submit_tutor_answer,
};
use crate::tutor::{TutorAnswers, TutorCatalog, TutorGrading, TutorItem};

/// Maximum accepted response body size for optional hint phrasing.
pub const MAX_HINT_RESPONSE_BYTES: usize = 2048;
/// Maximum accepted characters in phrased hint text.
pub const MAX_HINT_TEXT_CHARS: usize = 512;
/// Maximum hint prompt bytes accepted by the LLM boundary.
const MAX_HINT_PROMPT_BYTES: usize = 4096;
/// Maximum model name bytes accepted before asking the client.
const MAX_HINT_MODEL_BYTES: usize = 128;

/// Options controlling optional Ollama hint phrasing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HintDeliveryOptions {
    /// When false, zero model calls are made and prepared content is returned.
    pub enabled: bool,
    /// Selected approved local model name.
    pub model: String,
}

impl Default for HintDeliveryOptions {
    fn default() -> Self {
        Self {
            enabled: false,
            model: DEFAULT_MODEL.to_owned(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHintResponse {
    text: String,
}

/// Submits an answer and optionally phrases the resulting current hint.
///
/// The attempt/session transaction commits first via [`submit_tutor_answer`].
/// Optional phrasing then runs outside the transaction; any failure or stale
/// response leaves the committed submission with its prepared hint.
pub async fn submit_tutor_answer_with_hints<C: LlmClient + ?Sized>(
    database: &Database,
    catalog: &TutorCatalog,
    session_id: i64,
    submitted_revision: u64,
    answers: &TutorAnswers,
    options: &HintDeliveryOptions,
    client: Option<&C>,
) -> Result<TutorSubmission, TutorSessionError> {
    let mut submission =
        submit_tutor_answer(database, catalog, session_id, submitted_revision, answers)?;
    submission.session =
        phrase_tutor_hint(database, catalog, &submission.session, options, client).await;
    Ok(submission)
}

/// Optionally replaces one prepared hint with validated Ollama prose phrasing.
///
/// Returns the prepared snapshot unchanged when disabled, when no hint is
/// current (including Reteach), on any LLM/validation failure, or when the
/// session revision/context changed before or during the await. No database
/// connection or transaction is held while awaiting the model.
pub async fn phrase_tutor_hint<C: LlmClient + ?Sized>(
    database: &Database,
    catalog: &TutorCatalog,
    snapshot: &TutorSessionSnapshot,
    options: &HintDeliveryOptions,
    client: Option<&C>,
) -> TutorSessionSnapshot {
    let Some(prepared) = &snapshot.hint else {
        return snapshot.clone();
    };
    if !options.enabled {
        return snapshot.clone();
    }
    let Some(client) = client else {
        return snapshot.clone();
    };
    if options.model.trim().is_empty() || options.model.len() > MAX_HINT_MODEL_BYTES {
        return snapshot.clone();
    }
    let Some(item_id) = snapshot.item.as_ref().map(|item| item.id.as_str()) else {
        return snapshot.clone();
    };
    let Some(item) = catalog.get(item_id) else {
        return snapshot.clone();
    };
    let Ok(current) = start_or_resume_tutor(database, catalog) else {
        return snapshot.clone();
    };
    if !same_session_context(&current, snapshot) {
        return snapshot.clone();
    }
    let Some(prompt) = build_hint_prompt(prepared) else {
        return snapshot.clone();
    };

    let result = client
        .generate(GenerationRequest {
            model: options.model.clone(),
            prompt,
        })
        .await
        .ok();
    let Some(result) = result else {
        return snapshot.clone();
    };
    let Some(accepted) = validate_phrased_hint(item, &prepared.text, &result.text) else {
        return snapshot.clone();
    };

    let Ok(after) = start_or_resume_tutor(database, catalog) else {
        return snapshot.clone();
    };
    if !same_session_context(&after, snapshot) {
        return snapshot.clone();
    }

    let mut updated = snapshot.clone();
    updated.hint = Some(TutorHint {
        level: prepared.level,
        kind: prepared.kind,
        text: accepted,
        source: TutorHintSource::Ollama,
    });
    updated
}

fn same_session_context(left: &TutorSessionSnapshot, right: &TutorSessionSnapshot) -> bool {
    left.session_id == right.session_id
        && left.revision == right.revision
        && left.content_version == right.content_version
        && left.phase == right.phase
        && left.concept_id == right.concept_id
        && left.hint_level == right.hint_level
        && left.item.as_ref().map(|item| item.id.as_str())
            == right.item.as_ref().map(|item| item.id.as_str())
}

fn build_hint_prompt(hint: &TutorHint) -> Option<String> {
    let hint_kind = match hint.kind {
        TutorHintKind::GuidingQuestion => "guiding question",
        TutorHintKind::RuleReminder => "rule reminder",
    };
    let prompt = format!(
        "Rephrase this short math tutoring hint in clear English. Return only a strict JSON object with exactly one string field named text, for example {{\"text\":\"...\"}}. Do not add fields, code fences, answers, solutions, or new formulas. Keep any existing math notation unchanged. Hint kind: {hint_kind}. Prepared hint: {}",
        hint.text
    );
    if prompt.len() > MAX_HINT_PROMPT_BYTES {
        None
    } else {
        Some(prompt)
    }
}

fn validate_phrased_hint(item: &TutorItem, prepared: &str, raw: &str) -> Option<String> {
    if raw.is_empty() || raw.len() > MAX_HINT_RESPONSE_BYTES {
        return None;
    }
    let parsed: RawHintResponse = serde_json::from_str(raw).ok()?;
    let text = parsed.text.trim();
    if text.is_empty() || text.chars().count() > MAX_HINT_TEXT_CHARS {
        return None;
    }
    if text.chars().any(char::is_control) || !text.is_ascii() {
        return None;
    }
    if text.contains('`') || text.contains('\\') || text.contains('$') {
        return None;
    }
    let prepared_analysis = analyze_hint(prepared);
    let candidate_analysis = analyze_hint(text);
    // Every non-math token must be prose words/hyphens; digits, brackets or
    // other symbols cannot hide outside matched formulas.
    if prepared_analysis.has_unaccounted_text || candidate_analysis.has_unaccounted_text {
        return None;
    }
    if prepared_analysis.formula_spans != candidate_analysis.formula_spans {
        return None;
    }
    if prepared.trim_end().ends_with('?') && !text.ends_with('?') {
        return None;
    }
    if !candidate_vocabulary_allowed(&prepared_analysis, &candidate_analysis)
        || !candidate_anchor_sequence_allowed(&prepared_analysis, &candidate_analysis)
    {
        return None;
    }
    if answer_revealing(item, text) {
        return None;
    }
    Some(text.to_owned())
}

fn trim_prose_punctuation(token: &str) -> &str {
    token.trim_matches(|character: char| {
        matches!(
            character,
            '.' | ',' | ';' | ':' | '!' | '?' | '"' | '`' | '“' | '”' | '‘' | '’'
        )
    })
}

fn is_expression_token(token: &str) -> bool {
    !token.is_empty()
        && token.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(
                    character,
                    '_' | '^' | '*' | '/' | '+' | '-' | '=' | '(' | ')' | '.' | ',' | '\''
                )
        })
}

fn has_math_marker(token: &str) -> bool {
    token.chars().any(|character| {
        character.is_ascii_digit()
            || matches!(
                character,
                '^' | '*' | '/' | '+' | '-' | '=' | '(' | ')' | '.' | ',' | '\''
            )
    })
}

fn compact_formula(text: &str) -> String {
    text.chars()
        .filter(|character| !character.is_whitespace())
        .flat_map(|character| character.to_lowercase())
        .collect()
}

// Neutral scaffolding may be inserted or removed freely, but all other prose
// words must remain in authored order as anchors (up to reviewed synonyms).
const NEUTRAL_WORDS: &[&str] = &[
    "a", "an", "the", "this", "that", "these", "those", "it", "its", "they", "them", "their",
    "you", "your", "we", "our", "i", "what", "which", "who", "how", "why", "when", "where", "to",
    "of", "in", "on", "at", "by", "for", "from", "with", "as", "than", "and", "also", "try",
    "think", "consider", "remember", "recall", "check", "notice", "note", "look", "pattern",
    "patterns", "way", "ways", "idea", "ideas", "reason", "reasons", "help", "helps", "helping",
    "phrase", "phrases", "word", "words",
];

// Reviewed synonym groups preserve polarity, quantity and direction when
// substituting anchor words.
const SYNONYM_GROUPS: &[&[&str]] = &[
    &[
        "expand",
        "expands",
        "expanded",
        "expanding",
        "expansion",
        "expansions",
    ],
    &[
        "factor",
        "factors",
        "factored",
        "factoring",
        "factorization",
        "factorize",
    ],
    &[
        "simplify",
        "simplifies",
        "simplified",
        "simplifying",
        "simplification",
    ],
    &[
        "differentiate",
        "differentiates",
        "differentiated",
        "differentiating",
        "derivative",
        "derivatives",
        "differentiation",
    ],
    &[
        "evaluate",
        "evaluates",
        "evaluated",
        "evaluating",
        "evaluation",
    ],
    &[
        "substitute",
        "substitutes",
        "substituted",
        "substituting",
        "substitution",
    ],
    &["combine", "combines", "combined", "combining"],
    &[
        "cancel",
        "cancels",
        "canceled",
        "cancelling",
        "cancellation",
    ],
    &[
        "identify",
        "identifies",
        "identified",
        "identifying",
        "identification",
    ],
    &["compare", "compares", "compared", "comparing", "comparison"],
    &[
        "use",
        "uses",
        "used",
        "using",
        "apply",
        "applies",
        "applied",
        "applying",
        "application",
    ],
    &[
        "multiply",
        "multiplies",
        "multiplied",
        "multiplying",
        "multiplication",
        "product",
    ],
    &[
        "divide", "divides", "divided", "dividing", "division", "quotient",
    ],
    &["pair", "pairs", "paired", "pairing"],
    &["power", "powers", "exponent", "exponents"],
    &[
        "distinguish",
        "distinguishes",
        "distinguished",
        "distinguishing",
    ],
    &[
        "drop", "drops", "dropped", "dropping", "omit", "omits", "omitted", "omitting",
    ],
    &[
        "tend",
        "tends",
        "tended",
        "tending",
        "approach",
        "approaches",
        "approached",
        "approaching",
    ],
    &[
        "change", "changes", "changed", "changing", "flip", "flips", "flipped", "flipping",
    ],
];

struct AnalyzedHint {
    tokens: Vec<String>,
    in_formula: Vec<bool>,
    formula_spans: Vec<String>,
    has_unaccounted_text: bool,
}

fn is_accounted_prose_token(token: &str) -> bool {
    token
        .chars()
        .any(|character| character.is_ascii_alphabetic())
        && token
            .chars()
            .all(|character| character.is_ascii_alphabetic() || character == '-')
}

fn is_formula_token(token: &str) -> bool {
    if !is_expression_token(token) {
        return false;
    }
    if token.len() == 1
        && token
            .chars()
            .all(|character| character.is_ascii_alphabetic())
    {
        return true;
    }
    if !has_math_marker(token) {
        return false;
    }
    if token.contains('-')
        && !token.starts_with('-')
        && !token.ends_with('-')
        && token
            .chars()
            .all(|character| character.is_ascii_alphabetic() || character == '-')
    {
        return false;
    }
    true
}

fn analyze_hint(text: &str) -> AnalyzedHint {
    let raw_tokens: Vec<&str> = text
        .split_whitespace()
        .map(trim_prose_punctuation)
        .filter(|token| !token.is_empty())
        .collect();
    let mut in_formula = vec![false; raw_tokens.len()];
    let mut formula_spans = Vec::new();
    let mut index = 0;
    while index < raw_tokens.len() {
        if !is_formula_token(raw_tokens[index]) {
            index += 1;
            continue;
        }
        let start = index;
        while index < raw_tokens.len() && is_formula_token(raw_tokens[index]) {
            index += 1;
        }
        let run = &raw_tokens[start..index];
        if run.iter().any(|token| has_math_marker(token))
            && run.iter().any(|token| {
                token
                    .chars()
                    .any(|character| character.is_ascii_alphanumeric())
            })
        {
            for flag in &mut in_formula[start..index] {
                *flag = true;
            }
            formula_spans.push(compact_formula(&run.join(" ")));
        }
    }
    let has_unaccounted_text = raw_tokens
        .iter()
        .enumerate()
        .any(|(index, token)| !in_formula[index] && !is_accounted_prose_token(token));
    AnalyzedHint {
        tokens: raw_tokens
            .iter()
            .map(|token| token.to_ascii_lowercase())
            .collect(),
        in_formula,
        formula_spans,
        has_unaccounted_text,
    }
}

fn prose_word_sequence(analysis: &AnalyzedHint) -> Vec<String> {
    let mut words = Vec::new();
    for (index, token) in analysis.tokens.iter().enumerate() {
        if analysis.in_formula[index] {
            continue;
        }
        for word in token
            .split(|character: char| !character.is_ascii_alphabetic())
            .filter(|word| !word.is_empty())
        {
            words.push(word.to_ascii_lowercase());
        }
    }
    words
}

fn prose_words(analysis: &AnalyzedHint) -> Vec<String> {
    let mut words = Vec::new();
    for word in prose_word_sequence(analysis) {
        if !words.contains(&word) {
            words.push(word);
        }
    }
    words
}

fn words_equivalent(left: &str, right: &str) -> bool {
    left == right
        || SYNONYM_GROUPS
            .iter()
            .any(|group| group.contains(&left) && group.contains(&right))
}

fn anchor_words(analysis: &AnalyzedHint) -> Vec<String> {
    prose_word_sequence(analysis)
        .into_iter()
        .filter(|word| !NEUTRAL_WORDS.contains(&word.as_str()))
        .collect()
}

fn candidate_vocabulary_allowed(prepared: &AnalyzedHint, candidate: &AnalyzedHint) -> bool {
    let prepared_words = prose_words(prepared);
    prose_word_sequence(candidate).into_iter().all(|word| {
        NEUTRAL_WORDS.contains(&word.as_str())
            || prepared_words
                .iter()
                .any(|prepared_word| words_equivalent(prepared_word, &word))
    })
}

fn candidate_anchor_sequence_allowed(prepared: &AnalyzedHint, candidate: &AnalyzedHint) -> bool {
    let prepared_anchors = anchor_words(prepared);
    let candidate_anchors = anchor_words(candidate);
    prepared_anchors.len() == candidate_anchors.len()
        && prepared_anchors
            .iter()
            .zip(candidate_anchors.iter())
            .all(|(prepared_word, candidate_word)| words_equivalent(prepared_word, candidate_word))
}

fn expression_candidates(text: &str) -> Vec<String> {
    let tokens: Vec<&str> = text
        .split_whitespace()
        .map(trim_prose_punctuation)
        .filter(|token| !token.is_empty())
        .collect();
    let mut runs: Vec<Vec<&str>> = Vec::new();
    let mut current_run: Vec<&str> = Vec::new();
    for token in tokens {
        let math_token = is_expression_token(token)
            && (has_math_marker(token)
                || (token.len() == 1
                    && token
                        .chars()
                        .all(|character| character.is_ascii_alphabetic())));
        if math_token {
            current_run.push(token);
        } else if !current_run.is_empty() {
            runs.push(std::mem::take(&mut current_run));
        }
    }
    if !current_run.is_empty() {
        runs.push(current_run);
    }

    let mut candidates = Vec::new();
    for run in runs {
        for start in 0..run.len() {
            let max_end = (start + 12).min(run.len());
            for end in (start + 1)..=max_end {
                if run.len() > 1
                    && end == start + 1
                    && run[start]
                        .chars()
                        .all(|character| character.is_ascii_digit())
                {
                    continue;
                }
                let candidate = run[start..end].join(" ");
                if has_math_marker(&candidate) {
                    candidates.push(candidate);
                }
            }
        }
    }
    candidates
}

fn answer_revealing(item: &TutorItem, text: &str) -> bool {
    let candidates = expression_candidates(text);
    if candidates.is_empty() {
        return false;
    }
    match &item.grading {
        TutorGrading::Expression {
            target,
            variable,
            domain,
            seed,
            allowed_functions,
            ..
        } => {
            let context = MathContext::new(
                variable.clone(),
                allowed_functions.clone(),
                Interval::new(domain.lower, domain.upper),
                *seed,
            );
            candidates.iter().any(|candidate| {
                matches!(
                    check_expression_equivalence(target, candidate, &context),
                    ExpressionVerdict::Equivalent { .. }
                )
            })
        }
        TutorGrading::Derivative {
            function,
            variable,
            interval,
            seed,
            allowed_functions,
            ..
        } => {
            let context = MathContext::new(
                variable.clone(),
                allowed_functions.clone(),
                Interval::new(interval.lower, interval.upper),
                *seed,
            );
            candidates.iter().any(|candidate| {
                matches!(
                    check_derivative(function, candidate, &context),
                    DerivativeVerdict::Verified { .. }
                )
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{answer_revealing, validate_phrased_hint};
    use crate::tutor::built_in_tutor_catalog;

    #[test]
    fn detects_revealing_answers_and_validates_bounded_paraphrases() {
        let catalog = built_in_tutor_catalog().expect("tutor catalog");
        let algebra = catalog.get("algebra-expand-square").expect("algebra item");
        let limit = catalog.get("limit-removable-hole").expect("limit item");
        let direct = catalog.get("direct-square").expect("direct item");
        let trig = catalog.get("trig-sine-derivative").expect("trig item");

        assert!(answer_revealing(
            algebra,
            "The simplified result is x^2 + 4*x + 4."
        ));
        assert!(answer_revealing(limit, "After factoring, the value is 4."));
        assert!(answer_revealing(direct, "The derivative is 2x."));

        let safe = "How do you expand (a + b)^2 without omitting the middle term?";
        assert_eq!(
            validate_phrased_hint(
                algebra,
                &algebra.hints.guiding_question,
                &serde_json::json!({"text": safe}).to_string()
            ),
            Some(safe.to_string())
        );
        assert!(
            validate_phrased_hint(
                algebra,
                &algebra.hints.guiding_question,
                r#"{"text":"How do you expand (a - b)^2 without omitting the middle term?"}"#
            )
            .is_none()
        );
        assert!(
            validate_phrased_hint(
                algebra,
                &algebra.hints.rule_reminder,
                r#"{"text":"Use (a + b)^2 = b^2 + 2ab + a^2, then combine like terms."}"#
            )
            .is_none()
        );
        assert_eq!(
            validate_phrased_hint(
                algebra,
                &algebra.hints.rule_reminder,
                r#"{"text":"Use (a + b)^2 = a^2 + 2ab + b^2 and then combine like terms."}"#
            ),
            Some("Use (a + b)^2 = a^2 + 2ab + b^2 and then combine like terms.".to_string())
        );
        assert!(
            validate_phrased_hint(
                limit,
                &limit.hints.guiding_question,
                r#"{"text":"The answer is four."}"#
            )
            .is_none()
        );
        assert!(
            validate_phrased_hint(
                direct,
                &direct.hints.guiding_question,
                r#"{"text":"Try 2×x."}"#
            )
            .is_none()
        );
        assert!(
            validate_phrased_hint(
                trig,
                &trig.hints.rule_reminder,
                r#"{"text":"The derivative is cosine."}"#
            )
            .is_none()
        );
        assert!(
            validate_phrased_hint(
                trig,
                &trig.hints.guiding_question,
                r#"{"text":"The derivative of sine is positive."}"#
            )
            .is_none()
        );
        assert!(
            validate_phrased_hint(
                algebra,
                &algebra.hints.rule_reminder,
                r#"{"text":"Use the pattern (a + b)^2 = a^2 + 2ab + b^2 and then combine like terms."}"#
            )
            .is_some()
        );
        assert!(
            validate_phrased_hint(
                algebra,
                &algebra.hints.rule_reminder,
                r#"{"text":"Apply the pattern (a + b)^2 = a^2 + 2ab + b^2 and then combine like terms."}"#
            )
            .is_some()
        );
        let removable = catalog
            .get("limit-removable-hole")
            .expect("removable limit item");
        assert!(
            validate_phrased_hint(
                removable,
                &removable.hints.guiding_question,
                r#"{"text":"What happens after you factor x^2 - 4 and cancel x - 2 for x equal to 2?"}"#
            )
            .is_none()
        );

        let product = catalog.get("product-x-sin-x").expect("product item");
        assert!(
            validate_phrased_hint(
                product,
                &product.hints.rule_reminder,
                r#"{"text":"Product rule: (u*v) = u'*v + u*v."}"#
            )
            .is_none()
        );
        let infinity = catalog
            .get("limit-infinity-rational")
            .expect("limit infinity item");
        assert!(
            validate_phrased_hint(
                infinity,
                &infinity.hints.rule_reminder,
                r#"{"text":"Do not divide numerator and denominator by the highest power of x; lower-order terms tend to zero as x approaches infinity."}"#
            )
            .is_none()
        );
        let safe_limit = "Divide numerator and denominator by the highest power of x; lower-order terms approach zero as x tends to infinity.";
        assert_eq!(
            validate_phrased_hint(
                infinity,
                &infinity.hints.rule_reminder,
                &serde_json::json!({"text": safe_limit}).to_string()
            ),
            Some(safe_limit.to_string())
        );
    }

    #[test]
    fn authored_prepared_hints_pass_strict_validation_for_all_items() {
        let catalog = built_in_tutor_catalog().expect("tutor catalog");
        assert_eq!(catalog.items().len(), 24);
        for item in catalog.items() {
            for (level, hint) in [
                (1, item.hints.guiding_question.as_str()),
                (2, item.hints.rule_reminder.as_str()),
            ] {
                let raw = serde_json::json!({ "text": hint }).to_string();
                assert_eq!(
                    validate_phrased_hint(item, hint, &raw),
                    Some(hint.to_string()),
                    "{} level {level} must be safe and bounded",
                    item.id
                );
            }
        }
    }
}

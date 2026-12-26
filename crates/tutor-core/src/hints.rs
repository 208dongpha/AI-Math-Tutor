//! M5 T4 prepared hints and optional bounded Ollama phrasing.
//!
//! Prepared hints are always available from authored content without any model
//! call. Optional phrasing runs outside database transactions, uses one
//! [`LlmClient::generate`] call (the existing adapter owns timeout and at most
//! one retry), validates strict bounded JSON and answer/formula safety, ignores
//! stale responses, and falls back to prepared content on any failure.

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
    if text.chars().any(char::is_control) {
        return None;
    }
    if text.contains('`') || text.contains('\\') || text.contains('$') {
        return None;
    }
    if introduces_new_formula(prepared, text) {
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
            '.' | ',' | ';' | ':' | '!' | '?' | '"' | '\'' | '`' | '“' | '”' | '‘' | '’'
        )
    })
}

fn is_expression_token(token: &str) -> bool {
    !token.is_empty()
        && token.chars().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(
                    character,
                    '_' | '^' | '*' | '/' | '+' | '-' | '=' | '(' | ')' | '.' | ','
                )
        })
}

fn has_math_marker(token: &str) -> bool {
    token.chars().any(|character| {
        character.is_ascii_digit()
            || matches!(
                character,
                '^' | '*' | '/' | '+' | '-' | '=' | '(' | ')' | '.' | ','
            )
    })
}

fn compact_formula(text: &str) -> String {
    text.chars()
        .filter(|character| !character.is_whitespace())
        .flat_map(|character| character.to_lowercase())
        .collect()
}

fn formula_tokens(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(trim_prose_punctuation)
        .filter(|token| is_expression_token(token) && has_math_marker(token))
        .map(compact_formula)
        .filter(|token| !token.is_empty())
        .collect()
}

fn introduces_new_formula(prepared: &str, candidate: &str) -> bool {
    let prepared_compact = compact_formula(prepared);
    formula_tokens(candidate)
        .into_iter()
        .any(|token| !prepared_compact.contains(&token))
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
    use super::{answer_revealing, introduces_new_formula};
    use crate::tutor::built_in_tutor_catalog;

    #[test]
    fn detects_revealing_answers_and_new_formulas() {
        let catalog = built_in_tutor_catalog().expect("tutor catalog");
        let algebra = catalog.get("algebra-expand-square").expect("algebra item");
        let limit = catalog.get("limit-removable-hole").expect("limit item");
        let direct = catalog.get("direct-square").expect("direct item");

        assert!(answer_revealing(
            algebra,
            "The simplified result is x^2 + 4*x + 4."
        ));
        assert!(answer_revealing(limit, "After factoring, the value is 4."));
        assert!(answer_revealing(direct, "The derivative is 2x."));

        let safe = "Which expansion pattern helps you keep the middle term?";
        assert!(!answer_revealing(algebra, safe));
        assert!(!introduces_new_formula(
            &algebra.hints.guiding_question,
            "Which pattern for (a + b)^2 helps you keep the middle term?"
        ));
        assert!(introduces_new_formula(
            &algebra.hints.guiding_question,
            "Try expanding x^3 instead."
        ));
    }
}

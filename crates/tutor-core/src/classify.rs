//! Deterministic E1-E4 error hypothesis classification.
//!
//! Templates are validated in `content/derivatives.json` and compared to the
//! submitted expression with M2's seeded numerical policy. A match is only a
//! hypothesis, never a confirmed misconception.

use serde::{Deserialize, Serialize};

use crate::math::{ExpressionVerdict, Interval, MathContext, check_expression_equivalence};
use crate::practice::{ErrorId, InputForm, PracticeAnswers, PracticeExercise, PracticeVerdict};

/// One matched E1-E4 error hypothesis.
///
/// A hypothesis is never a confirmed misconception; diagnosis requires
/// additional evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorHypothesis {
    /// E1-E4 hypothesis identifier.
    pub error_id: ErrorId,
    /// Concept implicated by the matched template.
    pub concept_id: String,
}

fn submitted_expression<'a>(
    exercise: &PracticeExercise,
    answers: &'a PracticeAnswers,
) -> Option<&'a str> {
    let field = match exercise.input_form {
        InputForm::Direct => "answer",
        InputForm::Product | InputForm::Quotient | InputForm::Composition => "result",
    };
    answers
        .get(field)
        .map(String::as_str)
        .filter(|expression| !expression.trim().is_empty())
}

/// Classifies an incorrect practice attempt against every exercise template.
///
/// Only `Incorrect` verdicts can yield hypotheses; `Verified` and `Unverified`
/// verdicts always return an empty list. Each template is compared numerically
/// with the submitted answer using M2's seeded interval, seed, grammar and
/// tolerance policy. All distinct matching hypotheses are returned in stable
/// `(error_id, concept_id)` order; no match is an empty list (persisted as SQL
/// `NULL` in `attempts.error_ids`).
pub fn classify_error(
    exercise: &PracticeExercise,
    answers: &PracticeAnswers,
    verdict: &PracticeVerdict,
) -> Vec<ErrorHypothesis> {
    if !matches!(verdict, PracticeVerdict::Incorrect { .. }) {
        return Vec::new();
    }
    let Some(submitted) = submitted_expression(exercise, answers) else {
        return Vec::new();
    };
    let context = MathContext::new(
        exercise.variable.clone(),
        exercise.allowed_functions.clone(),
        Interval::new(exercise.interval.lower, exercise.interval.upper),
        exercise.seed,
    );
    let mut hypotheses = Vec::new();
    for template in &exercise.error_templates {
        let matched = matches!(
            check_expression_equivalence(&template.expression, submitted, &context),
            ExpressionVerdict::Equivalent { .. }
        );
        if !matched {
            continue;
        }
        let hypothesis = ErrorHypothesis {
            error_id: template.error_id,
            concept_id: template.concept_id.clone(),
        };
        if !hypotheses.contains(&hypothesis) {
            hypotheses.push(hypothesis);
        }
    }
    hypotheses.sort_by(|left, right| {
        (left.error_id, left.concept_id.as_str()).cmp(&(right.error_id, right.concept_id.as_str()))
    });
    hypotheses
}

/// Serializes hypothesis error IDs in stable order for `attempts.error_ids`.
///
/// No hypotheses (Unknown/no match) returns `None`, stored as SQL `NULL`.
pub fn serialize_hypothesis_ids(
    hypotheses: &[ErrorHypothesis],
) -> Result<Option<String>, serde_json::Error> {
    if hypotheses.is_empty() {
        return Ok(None);
    }
    let mut ids = Vec::new();
    for hypothesis in hypotheses {
        let id = hypothesis.error_id.as_str();
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    serde_json::to_string(&ids).map(Some)
}

//! Deterministic bounded prerequisite diagnosis.
//!
//! Diagnosis is a pure stepwise function over the validated prerequisite DAG,
//! current mastery, error hypotheses and the current session's completed probe
//! history. The caller updates mastery through T2 BKT after each response and
//! invokes diagnosis again.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::classify::ErrorHypothesis;
use crate::mastery::BktParameters;
use crate::practice::{Concept, ExerciseCatalog};

/// Hard limit on completed probes in one diagnosis session, including Unverified.
pub const MAX_DIAGNOSIS_PROBES: usize = 6;

/// Immutable prerequisite graph view built from a validated exercise catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConceptGraph {
    prerequisites: BTreeMap<String, Vec<String>>,
}

impl ConceptGraph {
    /// Builds the diagnosis graph from validated catalog concepts.
    pub fn from_concepts(concepts: &[Concept]) -> Self {
        let prerequisites = concepts
            .iter()
            .map(|concept| (concept.id.clone(), concept.prerequisites.clone()))
            .collect();
        Self { prerequisites }
    }

    /// Builds the diagnosis graph from the validated catalog's concepts.
    pub fn from_catalog(catalog: &ExerciseCatalog) -> Self {
        Self::from_concepts(catalog.concepts())
    }

    /// Returns whether the validated graph declares a concept.
    pub fn contains(&self, concept_id: &str) -> bool {
        self.prerequisites.contains_key(concept_id)
    }

    /// Direct prerequisites of a concept, or `None` when it is not in the graph.
    pub fn prerequisites(&self, concept_id: &str) -> Option<&[String]> {
        self.prerequisites.get(concept_id).map(Vec::as_slice)
    }
}

/// Outcome of one completed diagnostic probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProbeOutcome {
    /// Learner answered the probe correctly (no additional Incorrect evidence).
    Correct,
    /// Adds one cumulative Incorrect outcome for the probed concept.
    Incorrect,
    /// No Correct/Incorrect evidence; still consumes one question of budget.
    Unverified,
}

/// One completed probe in the current diagnosis session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeRecord {
    /// Concept/skill measured by this probe.
    pub concept_id: String,
    /// Observed probe outcome.
    pub outcome: ProbeOutcome,
}

/// Reason no gap was returned without exhausting the probe budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InconclusiveReason {
    /// No error hypotheses were supplied, so no starting concept exists.
    NoHypotheses,
    /// Six probes were completed without finding a Gap.
    BudgetExhausted,
}

/// Result of one stepwise diagnosis call.
///
/// Every variant returns the full completed probe history supplied to the call.
/// `NextProbe` names the next concept ID only; its outcome is not part of the
/// returned history until the following call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Diagnosis {
    /// Ask one question for this concept ID next.
    NextProbe {
        /// Concept/skill to probe next.
        concept_id: String,
        /// Full completed history supplied to this call.
        probes: Vec<ProbeRecord>,
    },
    /// A concept has two cumulative Incorrect outcomes and all direct
    /// prerequisites meet the inclusive mastery threshold.
    Gap {
        /// Concept identified as the gap.
        concept_id: String,
        /// Full completed history supplied to this call.
        probes: Vec<ProbeRecord>,
    },
    /// No gap can be selected without a hypothesis or within the probe budget.
    Inconclusive {
        /// Full completed history supplied to this call.
        probes: Vec<ProbeRecord>,
        /// Specific deterministic reason.
        reason: InconclusiveReason,
    },
}

fn incorrect_count(probe_history: &[ProbeRecord], concept_id: &str) -> usize {
    probe_history
        .iter()
        .filter(|record| {
            record.concept_id == concept_id && record.outcome == ProbeOutcome::Incorrect
        })
        .count()
}

fn mastery_probability(mastery: &BTreeMap<String, f64>, concept_id: &str, prior: f64) -> f64 {
    mastery.get(concept_id).copied().unwrap_or(prior)
}

/// Returns the next probe, a gap, or a bounded inconclusive result.
///
/// Rules follow the approved M4 contract: error hypotheses are considered in
/// stable T3 `(error_id, concept_id)` order and the first branch keeps
/// priority; two cumulative `Incorrect` probes are required for every Gap;
/// `Correct` does not erase earlier Incorrect evidence; `Unverified` adds no
/// evidence but consumes one of six probe slots; after two Incorrect probes, a
/// concept is a Gap only when every direct prerequisite has mastery at least
/// the inclusive `0.95` threshold. Otherwise diagnosis descends to the
/// lowest-mastery direct prerequisite below threshold, ties broken by concept
/// ID, using missing mastery `0.3`. The function never mutates mastery or
/// invents outcomes.
pub fn diagnose(
    graph: &ConceptGraph,
    mastery: &BTreeMap<String, f64>,
    error_hypotheses: &[ErrorHypothesis],
    probe_history: &[ProbeRecord],
) -> Diagnosis {
    let probes = probe_history.to_vec();
    if error_hypotheses.is_empty() {
        return Diagnosis::Inconclusive {
            probes,
            reason: InconclusiveReason::NoHypotheses,
        };
    }

    let mut ordered: Vec<&ErrorHypothesis> = error_hypotheses.iter().collect();
    ordered.sort_by(|left, right| {
        (left.error_id, left.concept_id.as_str()).cmp(&(right.error_id, right.concept_id.as_str()))
    });
    let Some(mut active) = ordered
        .into_iter()
        .find(|hypothesis| graph.contains(&hypothesis.concept_id))
        .map(|hypothesis| hypothesis.concept_id.clone())
    else {
        return Diagnosis::Inconclusive {
            probes,
            reason: InconclusiveReason::NoHypotheses,
        };
    };

    let parameters = BktParameters::approved_defaults();
    loop {
        if incorrect_count(probe_history, &active) < 2 {
            if probe_history.len() >= MAX_DIAGNOSIS_PROBES {
                return Diagnosis::Inconclusive {
                    probes,
                    reason: InconclusiveReason::BudgetExhausted,
                };
            }
            return Diagnosis::NextProbe {
                concept_id: active,
                probes,
            };
        }

        let direct_prerequisites = graph.prerequisites(&active).unwrap_or(&[]);
        let next_prerequisite = direct_prerequisites
            .iter()
            .filter_map(|prerequisite| {
                let probability =
                    mastery_probability(mastery, prerequisite.as_str(), parameters.prior);
                if probability >= parameters.mastery_threshold {
                    None
                } else {
                    Some((prerequisite, probability))
                }
            })
            .min_by(
                |(left_id, left_probability), (right_id, right_probability)| {
                    left_probability
                        .total_cmp(right_probability)
                        .then_with(|| left_id.as_str().cmp(right_id.as_str()))
                },
            );

        match next_prerequisite {
            Some((prerequisite, _)) => active = prerequisite.clone(),
            None => {
                return Diagnosis::Gap {
                    concept_id: active,
                    probes,
                };
            }
        }
    }
}

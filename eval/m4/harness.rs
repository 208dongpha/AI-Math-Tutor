//! Deterministic T5 evaluation harness.
//!
//! Expected labels in `eval/m4/scenarios.json` are hand-authored and are never
//! derived from implementation output. This harness drives the approved T4
//! stepwise diagnosis API and a prerequisite-only baseline over the same
//! scripted per-concept outcome queues, applying T2 BKT between probes.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use tutor_core::{
    BktParameters, ConceptGraph, Diagnosis, ErrorHypothesis, ErrorId, InconclusiveReason,
    MAX_DIAGNOSIS_PROBES, Observation, ProbeOutcome, ProbeRecord, built_in_catalog, diagnose,
    update_mastery,
};

/// Number of synthetic scenarios required by M4-AC5/T5.
pub const REQUIRED_SCENARIO_COUNT: usize = 20;

/// Scenario fixture or scripted-outcome failure.
#[derive(Debug, Error)]
pub enum FixtureError {
    /// Scenario file or fixture structure is invalid.
    #[error("invalid scenario fixture: {0}")]
    InvalidFixture(String),
    /// A probed concept had no scripted outcome queue.
    #[error("scenario {scenario_id}: no outcome queue for probed concept {concept_id}")]
    MissingOutcomeQueue {
        /// Scenario ID.
        scenario_id: String,
        /// Concept that was probed without a queue.
        concept_id: String,
    },
    /// A probed concept's scripted queue had no remaining outcome.
    #[error("scenario {scenario_id}: outcome queue exhausted for concept {concept_id}")]
    ExhaustedOutcomeQueue {
        /// Scenario ID.
        scenario_id: String,
        /// Concept whose scripted outcomes were exhausted.
        concept_id: String,
    },
    /// T2 BKT update failed for a scripted outcome.
    #[error("scenario {scenario_id}: BKT update failed: {message}")]
    BktUpdate {
        /// Scenario ID.
        scenario_id: String,
        /// BKT error text.
        message: String,
    },
}

/// One concept and its direct prerequisites as recorded in a scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioGraphConcept {
    /// Stable concept ID.
    pub id: String,
    /// Direct prerequisite concept IDs.
    pub prerequisites: Vec<String>,
}

/// One hand-authored error hypothesis in a scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioHypothesis {
    /// E1-E4 hypothesis ID.
    pub error_id: ErrorId,
    /// Concept implicated by the hypothesis.
    pub concept_id: String,
}

/// Hand-authored expected terminal result for a scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum ExpectedResult {
    /// Expected Gap concept.
    Gap {
        /// Concept expected to be identified as the gap.
        #[serde(rename = "conceptId")]
        concept_id: String,
    },
    /// Expected Inconclusive reason.
    Inconclusive {
        /// Expected reason.
        reason: InconclusiveReason,
    },
}

impl ExpectedResult {
    /// Human-readable label for Markdown evidence.
    pub fn label(&self) -> String {
        match self {
            Self::Gap { concept_id } => format!("Gap {concept_id}"),
            Self::Inconclusive { reason } => format!(
                "Inconclusive {}",
                match reason {
                    InconclusiveReason::NoHypotheses => "NoHypotheses",
                    InconclusiveReason::BudgetExhausted => "BudgetExhausted",
                }
            ),
        }
    }
}

/// One deterministic synthetic scenario.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scenario {
    /// Stable scenario ID (S01..S20).
    pub id: String,
    /// Short English scenario description.
    pub description: String,
    /// Original exercise concept; baseline starting point and case metadata.
    pub starting_concept_id: String,
    /// Complete validated prerequisite graph recorded with the case.
    pub graph: Vec<ScenarioGraphConcept>,
    /// Prior mastery probabilities; missing concepts use approved prior 0.3.
    pub mastery: BTreeMap<String, f64>,
    /// Error hypotheses in scenario-authored order.
    pub error_hypotheses: Vec<ScenarioHypothesis>,
    /// Scripted per-concept outcome queues consumed in NextProbe order.
    pub outcome_queues: BTreeMap<String, Vec<ProbeOutcome>>,
    /// Hand-authored expected terminal result.
    pub expected: ExpectedResult,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScenarioFile {
    version: u32,
    description: String,
    scenarios: Vec<Scenario>,
}

/// Two evaluated algorithms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Algorithm {
    /// Approved M4 hypothesis-prioritized stepwise diagnosis.
    M4Model,
    /// Prerequisite-only baseline starting at the case's startingConceptId.
    PrerequisiteBaseline,
}

impl Algorithm {
    fn label(self) -> &'static str {
        match self {
            Self::M4Model => "M4 model",
            Self::PrerequisiteBaseline => "Prerequisite-only baseline",
        }
    }
}

/// Result of running one algorithm on one scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlgorithmResult {
    /// Terminal predicted result (Gap or Inconclusive).
    pub predicted: ExpectedResult,
    /// Complete ordered probe history consumed by the scenario script.
    pub probes: Vec<ProbeRecord>,
    /// Number of completed probes.
    pub probe_count: usize,
    /// Whether the prediction is Inconclusive.
    pub inconclusive: bool,
    /// Whether the prediction exactly equals the hand-authored expected label.
    pub exact_match: bool,
}

/// Per-case evidence for both algorithms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioEvidence {
    /// Scenario ID.
    pub id: String,
    /// Scenario description.
    pub description: String,
    /// Original exercise concept / baseline starting point.
    pub starting_concept_id: String,
    /// Hand-authored expected result.
    pub expected: ExpectedResult,
    /// M4 diagnosis result.
    pub m4_model: AlgorithmResult,
    /// Baseline result.
    pub baseline: AlgorithmResult,
}

/// Aggregate comparison metrics for one algorithm.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AggregateMetrics {
    /// Total scenarios (denominator for all-scenario metrics).
    pub scenario_count: usize,
    /// Number of scenarios whose expected result is Gap.
    pub expected_gap_count: usize,
    /// Exact gap-concept matches among expected-Gap scenarios.
    pub exact_gap_matches: usize,
    /// `exact_gap_matches / expected_gap_count`.
    pub exact_gap_accuracy: f64,
    /// Exact terminal-result matches across all scenarios (Gap concept or Inconclusive reason).
    pub exact_outcome_matches: usize,
    /// `exact_outcome_matches / scenario_count`.
    pub exact_outcome_accuracy: f64,
    /// Sum of completed probes across all scenarios.
    pub total_probes: usize,
    /// `total_probes / scenario_count`.
    pub mean_probes: f64,
    /// Count of scenarios predicted Inconclusive.
    pub inconclusive_count: usize,
    /// `inconclusive_count / scenario_count`.
    pub inconclusive_rate: f64,
}

/// Reproducible evaluation evidence for all scenarios and both algorithms.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationEvidence {
    /// Total scenario count (20).
    pub scenario_count: usize,
    /// Number of scenarios with expected Gap results.
    pub expected_gap_count: usize,
    /// Number of scenarios with expected Inconclusive results.
    pub expected_inconclusive_count: usize,
    /// Per-scenario evidence in fixture order.
    pub scenarios: Vec<ScenarioEvidence>,
    /// Aggregate metrics for the M4 model.
    pub m4_model: AggregateMetrics,
    /// Aggregate metrics for the prerequisite-only baseline.
    pub baseline: AggregateMetrics,
}

struct OutcomeScript {
    queues: BTreeMap<String, VecDeque<ProbeOutcome>>,
}

impl OutcomeScript {
    fn new(scenario: &Scenario) -> Self {
        let queues = scenario
            .outcome_queues
            .iter()
            .map(|(concept_id, outcomes)| {
                (
                    concept_id.clone(),
                    outcomes.iter().copied().collect::<VecDeque<_>>(),
                )
            })
            .collect();
        Self { queues }
    }

    fn next(&mut self, scenario_id: &str, concept_id: &str) -> Result<ProbeOutcome, FixtureError> {
        let queue =
            self.queues
                .get_mut(concept_id)
                .ok_or_else(|| FixtureError::MissingOutcomeQueue {
                    scenario_id: scenario_id.to_string(),
                    concept_id: concept_id.to_string(),
                })?;
        queue
            .pop_front()
            .ok_or_else(|| FixtureError::ExhaustedOutcomeQueue {
                scenario_id: scenario_id.to_string(),
                concept_id: concept_id.to_string(),
            })
    }
}

fn scenario_graph_map(scenario: &Scenario) -> Result<BTreeMap<String, Vec<String>>, FixtureError> {
    let mut graph = BTreeMap::new();
    for concept in &scenario.graph {
        if graph
            .insert(concept.id.clone(), concept.prerequisites.clone())
            .is_some()
        {
            return Err(FixtureError::InvalidFixture(format!(
                "scenario {} repeats graph concept {}",
                scenario.id, concept.id
            )));
        }
    }
    Ok(graph)
}

/// Validates scenario count, IDs, graphs, references, queues and expected labels.
pub fn validate_scenarios(scenarios: &[Scenario]) -> Result<(), FixtureError> {
    if scenarios.len() != REQUIRED_SCENARIO_COUNT {
        return Err(FixtureError::InvalidFixture(format!(
            "expected exactly {REQUIRED_SCENARIO_COUNT} scenarios, found {}",
            scenarios.len()
        )));
    }

    let catalog = built_in_catalog().map_err(|error| {
        FixtureError::InvalidFixture(format!("built-in catalog failed validation: {error}"))
    })?;
    let expected_graph: BTreeMap<String, Vec<String>> = catalog
        .concepts()
        .iter()
        .map(|concept| (concept.id.clone(), concept.prerequisites.clone()))
        .collect();

    let mut seen_ids = BTreeSet::new();
    for scenario in scenarios {
        if !seen_ids.insert(scenario.id.as_str()) {
            return Err(FixtureError::InvalidFixture(format!(
                "duplicate scenario id {}",
                scenario.id
            )));
        }
        if scenario.description.trim().is_empty() {
            return Err(FixtureError::InvalidFixture(format!(
                "scenario {} has an empty description",
                scenario.id
            )));
        }
        let graph = scenario_graph_map(scenario)?;
        if graph != expected_graph {
            return Err(FixtureError::InvalidFixture(format!(
                "scenario {} graph does not match the validated catalog graph",
                scenario.id
            )));
        }
        if !graph.contains_key(&scenario.starting_concept_id) {
            return Err(FixtureError::InvalidFixture(format!(
                "scenario {} startingConceptId {} is not in the graph",
                scenario.id, scenario.starting_concept_id
            )));
        }
        match &scenario.expected {
            ExpectedResult::Gap { concept_id } => {
                if !graph.contains_key(concept_id) {
                    return Err(FixtureError::InvalidFixture(format!(
                        "scenario {} expected gap concept {} is not in the graph",
                        scenario.id, concept_id
                    )));
                }
            }
            ExpectedResult::Inconclusive { .. } => {}
        }
        for (concept_id, probability) in &scenario.mastery {
            if !graph.contains_key(concept_id) {
                return Err(FixtureError::InvalidFixture(format!(
                    "scenario {} mastery references unknown concept {}",
                    scenario.id, concept_id
                )));
            }
            if !probability.is_finite() || !(0.0..=1.0).contains(probability) {
                return Err(FixtureError::InvalidFixture(format!(
                    "scenario {} mastery for {} is not a finite probability in [0, 1]",
                    scenario.id, concept_id
                )));
            }
        }
        for hypothesis in &scenario.error_hypotheses {
            if !graph.contains_key(&hypothesis.concept_id) {
                return Err(FixtureError::InvalidFixture(format!(
                    "scenario {} hypothesis references unknown concept {}",
                    scenario.id, hypothesis.concept_id
                )));
            }
        }
        for (concept_id, queue) in &scenario.outcome_queues {
            if !graph.contains_key(concept_id) {
                return Err(FixtureError::InvalidFixture(format!(
                    "scenario {} outcome queue references unknown concept {}",
                    scenario.id, concept_id
                )));
            }
            if queue.is_empty() {
                return Err(FixtureError::InvalidFixture(format!(
                    "scenario {} outcome queue for {} is empty",
                    scenario.id, concept_id
                )));
            }
        }
    }
    Ok(())
}

/// Loads and validates `eval/m4/scenarios.json`.
pub fn load_scenarios(path: &Path) -> Result<Vec<Scenario>, FixtureError> {
    let text = fs::read_to_string(path).map_err(|error| {
        FixtureError::InvalidFixture(format!("could not read {}: {error}", path.display()))
    })?;
    let file: ScenarioFile = serde_json::from_str(&text).map_err(|error| {
        FixtureError::InvalidFixture(format!("could not parse scenario JSON: {error}"))
    })?;
    if file.version != 1 {
        return Err(FixtureError::InvalidFixture(format!(
            "unsupported scenario file version {}",
            file.version
        )));
    }
    if file.description.trim().is_empty() {
        return Err(FixtureError::InvalidFixture(
            "scenario file description is empty".to_string(),
        ));
    }
    validate_scenarios(&file.scenarios)?;
    Ok(file.scenarios)
}

fn mastery_probability(mastery: &BTreeMap<String, f64>, concept_id: &str, prior: f64) -> f64 {
    mastery.get(concept_id).copied().unwrap_or(prior)
}

/// Deterministic prerequisite-only baseline: starts at `starting_concept_id`,
/// ignores error hypotheses, and otherwise follows the same stepwise probe,
/// cumulative Incorrect, inclusive mastery-threshold, prerequisite-descent and
/// six-question budget rules as the M4 diagnosis contract.
pub fn baseline_diagnose(
    scenario_id: &str,
    graph: &ConceptGraph,
    mastery: &BTreeMap<String, f64>,
    starting_concept_id: &str,
    probe_history: &[ProbeRecord],
) -> Result<Diagnosis, FixtureError> {
    let probes = probe_history.to_vec();
    if !graph.contains(starting_concept_id) {
        return Err(FixtureError::InvalidFixture(format!(
            "scenario {scenario_id}: startingConceptId {starting_concept_id} is not in the graph"
        )));
    }
    let parameters = BktParameters::approved_defaults();
    let mut active = starting_concept_id.to_string();
    loop {
        let incorrect_count = probe_history
            .iter()
            .filter(|record| {
                record.concept_id == active && record.outcome == ProbeOutcome::Incorrect
            })
            .count();
        if incorrect_count < 2 {
            if probe_history.len() >= MAX_DIAGNOSIS_PROBES {
                return Ok(Diagnosis::Inconclusive {
                    probes,
                    reason: InconclusiveReason::BudgetExhausted,
                });
            }
            return Ok(Diagnosis::NextProbe {
                concept_id: active,
                probes,
            });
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
                return Ok(Diagnosis::Gap {
                    concept_id: active,
                    probes,
                });
            }
        }
    }
}

/// Runs one algorithm over one scenario using its per-concept outcome script.
pub fn run_scenario(
    scenario: &Scenario,
    graph: &ConceptGraph,
    algorithm: Algorithm,
) -> Result<AlgorithmResult, FixtureError> {
    let hypotheses: Vec<ErrorHypothesis> = scenario
        .error_hypotheses
        .iter()
        .map(|hypothesis| ErrorHypothesis {
            error_id: hypothesis.error_id,
            concept_id: hypothesis.concept_id.clone(),
        })
        .collect();
    let mut mastery = scenario.mastery.clone();
    let mut history: Vec<ProbeRecord> = Vec::new();
    let mut script = OutcomeScript::new(scenario);
    let parameters = BktParameters::approved_defaults();

    loop {
        let diagnosis = match algorithm {
            Algorithm::M4Model => diagnose(graph, &mastery, &hypotheses, &history),
            Algorithm::PrerequisiteBaseline => baseline_diagnose(
                &scenario.id,
                graph,
                &mastery,
                &scenario.starting_concept_id,
                &history,
            )?,
        };
        match diagnosis {
            Diagnosis::NextProbe { concept_id, probes } => {
                if probes != history {
                    return Err(FixtureError::InvalidFixture(format!(
                        "scenario {}: {} did not return the full probe history",
                        scenario.id,
                        algorithm.label()
                    )));
                }
                let outcome = script.next(&scenario.id, &concept_id)?;
                history.push(ProbeRecord {
                    concept_id: concept_id.clone(),
                    outcome,
                });
                match outcome {
                    ProbeOutcome::Correct | ProbeOutcome::Incorrect => {
                        let observation = if outcome == ProbeOutcome::Correct {
                            Observation::Correct
                        } else {
                            Observation::Incorrect
                        };
                        let prior = mastery
                            .get(&concept_id)
                            .copied()
                            .unwrap_or(parameters.prior);
                        let update = update_mastery(prior, observation, 0, &parameters).map_err(
                            |error| FixtureError::BktUpdate {
                                scenario_id: scenario.id.clone(),
                                message: error.to_string(),
                            },
                        )?;
                        mastery.insert(concept_id, update.posterior);
                    }
                    ProbeOutcome::Unverified => {}
                }
                if history.len() > MAX_DIAGNOSIS_PROBES {
                    return Err(FixtureError::InvalidFixture(format!(
                        "scenario {}: {} exceeded the six-probe budget",
                        scenario.id,
                        algorithm.label()
                    )));
                }
            }
            Diagnosis::Gap { concept_id, probes } => {
                if probes != history {
                    return Err(FixtureError::InvalidFixture(format!(
                        "scenario {}: {} did not return the full probe history",
                        scenario.id,
                        algorithm.label()
                    )));
                }
                let predicted = ExpectedResult::Gap { concept_id };
                return Ok(AlgorithmResult {
                    exact_match: predicted == scenario.expected,
                    inconclusive: false,
                    probe_count: probes.len(),
                    predicted,
                    probes,
                });
            }
            Diagnosis::Inconclusive { reason, probes } => {
                if probes != history {
                    return Err(FixtureError::InvalidFixture(format!(
                        "scenario {}: {} did not return the full probe history",
                        scenario.id,
                        algorithm.label()
                    )));
                }
                let predicted = ExpectedResult::Inconclusive { reason };
                return Ok(AlgorithmResult {
                    exact_match: predicted == scenario.expected,
                    inconclusive: true,
                    probe_count: probes.len(),
                    predicted,
                    probes,
                });
            }
        }
    }
}

fn aggregate_results(
    results: &[(ExpectedResult, AlgorithmResult)],
    expected_gap_count: usize,
) -> AggregateMetrics {
    let scenario_count = results.len();
    let exact_gap_matches = results
        .iter()
        .filter(|(expected, result)| {
            matches!(
                (expected, &result.predicted),
                (
                    ExpectedResult::Gap {
                        concept_id: expected_id
                    },
                    ExpectedResult::Gap {
                        concept_id: predicted_id
                    }
                ) if expected_id == predicted_id
            )
        })
        .count();
    let exact_outcome_matches = results
        .iter()
        .filter(|(expected, result)| *expected == result.predicted)
        .count();
    let total_probes = results
        .iter()
        .map(|(_, result)| result.probe_count)
        .sum::<usize>();
    let inconclusive_count = results
        .iter()
        .filter(|(_, result)| result.inconclusive)
        .count();
    let rate = |numerator: usize, denominator: usize| {
        if denominator == 0 {
            0.0
        } else {
            numerator as f64 / denominator as f64
        }
    };
    AggregateMetrics {
        scenario_count,
        expected_gap_count,
        exact_gap_matches,
        exact_gap_accuracy: rate(exact_gap_matches, expected_gap_count),
        exact_outcome_matches,
        exact_outcome_accuracy: rate(exact_outcome_matches, scenario_count),
        total_probes,
        mean_probes: rate(total_probes, scenario_count),
        inconclusive_count,
        inconclusive_rate: rate(inconclusive_count, scenario_count),
    }
}

/// Runs both algorithms on all scenarios and returns reproducible evidence.
pub fn evaluate_scenarios(
    scenarios: &[Scenario],
    graph: &ConceptGraph,
) -> Result<EvaluationEvidence, FixtureError> {
    validate_scenarios(scenarios)?;
    let expected_gap_count = scenarios
        .iter()
        .filter(|scenario| matches!(scenario.expected, ExpectedResult::Gap { .. }))
        .count();
    let expected_inconclusive_count = scenarios.len() - expected_gap_count;
    let mut scenario_evidence = Vec::with_capacity(scenarios.len());
    let mut m4_results = Vec::with_capacity(scenarios.len());
    let mut baseline_results = Vec::with_capacity(scenarios.len());

    for scenario in scenarios {
        let m4 = run_scenario(scenario, graph, Algorithm::M4Model)?;
        let baseline = run_scenario(scenario, graph, Algorithm::PrerequisiteBaseline)?;
        m4_results.push((scenario.expected.clone(), m4.clone()));
        baseline_results.push((scenario.expected.clone(), baseline.clone()));
        scenario_evidence.push(ScenarioEvidence {
            id: scenario.id.clone(),
            description: scenario.description.clone(),
            starting_concept_id: scenario.starting_concept_id.clone(),
            expected: scenario.expected.clone(),
            m4_model: m4,
            baseline,
        });
    }

    Ok(EvaluationEvidence {
        scenario_count: scenarios.len(),
        expected_gap_count,
        expected_inconclusive_count,
        scenarios: scenario_evidence,
        m4_model: aggregate_results(&m4_results, expected_gap_count),
        baseline: aggregate_results(&baseline_results, expected_gap_count),
    })
}

/// Loads a scenario file, builds the validated catalog graph and evaluates it.
pub fn evaluate_scenario_file(path: &Path) -> Result<EvaluationEvidence, FixtureError> {
    let scenarios = load_scenarios(path)?;
    let catalog = built_in_catalog().map_err(|error| {
        FixtureError::InvalidFixture(format!("built-in catalog failed validation: {error}"))
    })?;
    let graph = ConceptGraph::from_catalog(&catalog);
    evaluate_scenarios(&scenarios, &graph)
}

fn format_probe_sequence(probes: &[ProbeRecord]) -> String {
    if probes.is_empty() {
        return "(none)".to_string();
    }
    probes
        .iter()
        .map(|record| {
            let outcome = match record.outcome {
                ProbeOutcome::Correct => "correct",
                ProbeOutcome::Incorrect => "incorrect",
                ProbeOutcome::Unverified => "unverified",
            };
            format!("{}:{}", record.concept_id, outcome)
        })
        .collect::<Vec<_>>()
        .join(" -> ")
}

fn metric_row(label: &str, metrics: &AggregateMetrics) -> String {
    format!(
        "| {label} | {}/{} ({:.1}%) | {}/{} ({:.1}%) | {} | {:.2} | {}/{} ({:.1}%) |",
        metrics.exact_gap_matches,
        metrics.expected_gap_count,
        metrics.exact_gap_accuracy * 100.0,
        metrics.exact_outcome_matches,
        metrics.scenario_count,
        metrics.exact_outcome_accuracy * 100.0,
        metrics.total_probes,
        metrics.mean_probes,
        metrics.inconclusive_count,
        metrics.scenario_count,
        metrics.inconclusive_rate * 100.0,
    )
}

/// Renders stable Markdown evidence from an evaluation result.
pub fn render_markdown(evidence: &EvaluationEvidence) -> String {
    let mut lines = Vec::new();
    lines.push("# M4 scenario evaluation evidence".to_string());
    lines.push(String::new());
    lines.push(format!(
        "Generated deterministically from `eval/m4/scenarios.json` ({} hand-labeled synthetic scenarios). Expected labels are authored independently of implementation output; synthetic scenarios evaluate algorithm behavior and do not measure or prove learner improvement.",
        evidence.scenario_count
    ));
    lines.push(String::new());
    lines.push("## Algorithms".to_string());
    lines.push(String::new());
    lines.push("- **M4 model:** approved stepwise `diagnose` API. Error hypotheses keep T3 `(error_id, concept_id)` priority; two cumulative Incorrect probes are required for a Gap; direct prerequisites use inclusive 0.95 mastery; Unverified consumes budget without evidence; six-question budget.".to_string());
    lines.push("- **Prerequisite-only baseline:** starts at each scenario's explicit `startingConceptId` (original exercise concept) and ignores `errorHypotheses`; otherwise uses the same scripted per-concept outcome queues, T2 BKT updates after each probe (Unverified leaves mastery unchanged), six-question budget, two-Incorrect Gap rule, inclusive threshold and lowest-mastery/concept-ID prerequisite descent. It tests how much hypothesis prioritization contributes versus mastery-only prerequisite traversal; it is not a learner model or a claim about real learners.".to_string());
    lines.push(String::new());
    lines.push("## Aggregate metrics".to_string());
    lines.push(String::new());
    lines.push("Denominators: `expected_gap_count` is the number of scenarios labeled Gap; `scenario_count` is all 20 scenarios. Mean probes is total probes divided by all 20 scenarios.".to_string());
    lines.push(String::new());
    lines.push("| Algorithm | Exact gap matches / expected gaps | Exact outcome matches / all scenarios | Total probes | Mean probes / 20 | Inconclusive / 20 |".to_string());
    lines.push("| --- | --- | --- | --- | --- | --- |".to_string());
    lines.push(metric_row("M4 model", &evidence.m4_model));
    lines.push(metric_row("Prerequisite-only baseline", &evidence.baseline));
    lines.push(String::new());
    lines.push("## Per-case evidence".to_string());
    lines.push(String::new());
    for scenario in &evidence.scenarios {
        lines.push(format!("### {} — {}", scenario.id, scenario.description));
        lines.push(String::new());
        lines.push(format!(
            "- Starting concept: `{}`",
            scenario.starting_concept_id
        ));
        lines.push(format!(
            "- Expected (hand-authored): {}",
            scenario.expected.label()
        ));
        lines.push(format!(
            "- M4 model: {} (exact match: {}); probes ({}): {}",
            scenario.m4_model.predicted.label(),
            if scenario.m4_model.exact_match {
                "yes"
            } else {
                "no"
            },
            scenario.m4_model.probe_count,
            format_probe_sequence(&scenario.m4_model.probes)
        ));
        lines.push(format!(
            "- Prerequisite-only baseline: {} (exact match: {}); probes ({}): {}",
            scenario.baseline.predicted.label(),
            if scenario.baseline.exact_match {
                "yes"
            } else {
                "no"
            },
            scenario.baseline.probe_count,
            format_probe_sequence(&scenario.baseline.probes)
        ));
        lines.push(String::new());
    }
    lines.push("## Interpretation limits".to_string());
    lines.push(String::new());
    lines.push("- These are synthetic scripted outcomes, not observed learner data; no learner-improvement claim is made.".to_string());
    lines.push("- BKT parameters are uncalibrated initial assumptions and mastery values are model estimates.".to_string());
    lines.push("- The table reports measured results only; whether M4 matches more expected labels or uses more probes than the baseline is stated by the numbers above, without asserting a general superiority claim.".to_string());
    lines.push(String::new());
    lines.join("\n")
}

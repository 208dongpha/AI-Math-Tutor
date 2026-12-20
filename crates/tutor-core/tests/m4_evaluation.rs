#[path = "../../../eval/m4/harness.rs"]
mod harness;

use std::path::PathBuf;

use harness::{
    Algorithm, ExpectedResult, FixtureError, evaluate_scenario_file, load_scenarios,
    render_markdown, run_scenario, validate_scenarios,
};
use tutor_core::{ConceptGraph, ProbeOutcome, built_in_catalog};

fn scenarios_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("eval/m4/scenarios.json")
}

fn graph() -> ConceptGraph {
    ConceptGraph::from_catalog(&built_in_catalog().expect("catalog"))
}

#[test]
fn evaluates_twenty_hand_labeled_scenarios_deterministically() {
    let scenarios = load_scenarios(&scenarios_path()).expect("valid scenarios");
    assert_eq!(scenarios.len(), 20);
    assert_eq!(scenarios[0].id, "S01");
    assert_eq!(scenarios[19].id, "S20");
    assert!(
        scenarios
            .iter()
            .all(|scenario| !scenario.starting_concept_id.is_empty())
    );

    let first = evaluate_scenario_file(&scenarios_path()).expect("first evaluation");
    let second = evaluate_scenario_file(&scenarios_path()).expect("second evaluation");
    assert_eq!(first, second);
    assert_eq!(first.scenario_count, 20);
    assert_eq!(first.expected_gap_count, 17);
    assert_eq!(first.expected_inconclusive_count, 3);
    assert_eq!(first.scenarios.len(), 20);
    assert_eq!(first.m4_model.scenario_count, 20);
    assert_eq!(first.baseline.scenario_count, 20);
    assert_eq!(first.m4_model.expected_gap_count, 17);
    assert_eq!(first.baseline.expected_gap_count, 17);
    assert_eq!(first.m4_model.total_probes, 78);
    assert_eq!(first.baseline.total_probes, 69);
    assert_eq!(first.m4_model.exact_gap_matches, 15);
    assert_eq!(first.m4_model.exact_outcome_matches, 18);
    assert_eq!(first.m4_model.inconclusive_count, 5);
    assert_eq!(first.baseline.exact_gap_matches, 9);
    assert_eq!(first.baseline.exact_outcome_matches, 11);
    assert_eq!(first.baseline.inconclusive_count, 4);
    assert!(first.scenarios.iter().all(|case| {
        case.m4_model.probe_count <= 6
            && case.baseline.probe_count <= 6
            && case.m4_model.probe_count == case.m4_model.probes.len()
            && case.baseline.probe_count == case.baseline.probes.len()
    }));
    let markdown = render_markdown(&first);
    assert!(markdown.contains("M4 model"));
    assert!(markdown.contains("Prerequisite-only baseline"));
    assert!(markdown.contains("## Per-case evidence"));
}

#[test]
fn baseline_starts_at_starting_concept_and_ignores_hypotheses() {
    let scenarios = load_scenarios(&scenarios_path()).expect("valid scenarios");
    let graph = graph();
    let scenario = scenarios
        .iter()
        .find(|scenario| scenario.id == "S03")
        .expect("S03");

    let m4 = run_scenario(scenario, &graph, Algorithm::M4Model).expect("M4 run");
    let baseline =
        run_scenario(scenario, &graph, Algorithm::PrerequisiteBaseline).expect("baseline run");
    assert_eq!(m4.probes[0].concept_id, "product-rule");
    assert_eq!(baseline.probes[0].concept_id, "trigonometric-derivatives");
    assert_eq!(
        m4.predicted,
        ExpectedResult::Gap {
            concept_id: "product-rule".to_string()
        }
    );
    assert_eq!(
        baseline.predicted,
        ExpectedResult::Gap {
            concept_id: "trigonometric-derivatives".to_string()
        }
    );
}

#[test]
fn scripted_runs_consume_queues_and_apply_bkt_between_calls() {
    let scenarios = load_scenarios(&scenarios_path()).expect("valid scenarios");
    let graph = graph();
    let scenario = scenarios
        .iter()
        .find(|scenario| scenario.id == "S13")
        .expect("S13");

    let m4 = run_scenario(scenario, &graph, Algorithm::M4Model).expect("M4 run");
    assert_eq!(
        m4.predicted,
        ExpectedResult::Gap {
            concept_id: "product-rule".to_string()
        }
    );
    let concepts: Vec<&str> = m4
        .probes
        .iter()
        .map(|record| record.concept_id.as_str())
        .collect();
    assert_eq!(
        concepts,
        [
            "product-rule",
            "product-rule",
            "sum-and-constant-rules",
            "power-rule"
        ]
    );
    let outcomes: Vec<ProbeOutcome> = m4.probes.iter().map(|record| record.outcome).collect();
    assert_eq!(
        outcomes,
        [
            ProbeOutcome::Incorrect,
            ProbeOutcome::Incorrect,
            ProbeOutcome::Correct,
            ProbeOutcome::Correct
        ]
    );

    let baseline =
        run_scenario(scenario, &graph, Algorithm::PrerequisiteBaseline).expect("baseline run");
    assert_eq!(
        baseline.predicted,
        ExpectedResult::Inconclusive {
            reason: tutor_core::InconclusiveReason::BudgetExhausted
        }
    );
    assert_eq!(baseline.probe_count, 6);
}

#[test]
fn missing_and_exhausted_outcome_scripts_are_fixture_errors() {
    let scenarios = load_scenarios(&scenarios_path()).expect("valid scenarios");
    let graph = graph();

    let mut missing = scenarios[0].clone();
    missing.outcome_queues.clear();
    let error = run_scenario(&missing, &graph, Algorithm::M4Model)
        .expect_err("missing queue must be a fixture error");
    assert!(matches!(error, FixtureError::MissingOutcomeQueue { .. }));

    let mut exhausted = scenarios[0].clone();
    exhausted
        .outcome_queues
        .insert("power-rule".to_string(), vec![ProbeOutcome::Incorrect]);
    let error = run_scenario(&exhausted, &graph, Algorithm::M4Model)
        .expect_err("exhausted queue must be a fixture error");
    assert!(matches!(error, FixtureError::ExhaustedOutcomeQueue { .. }));
}

#[test]
fn scenario_validation_requires_exactly_twenty_cases() {
    let scenarios = load_scenarios(&scenarios_path()).expect("valid scenarios");
    let error = validate_scenarios(&scenarios[..19]).expect_err("19 cases must fail validation");
    assert!(matches!(error, FixtureError::InvalidFixture(_)));
}

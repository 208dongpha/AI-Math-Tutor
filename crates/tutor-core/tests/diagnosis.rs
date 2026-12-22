use std::collections::BTreeMap;

use tutor_core::{
    BktParameters, ConceptGraph, Diagnosis, ErrorHypothesis, ErrorId, InconclusiveReason,
    Observation, ProbeOutcome, ProbeRecord, built_in_catalog, diagnose, update_mastery,
};

fn graph() -> ConceptGraph {
    ConceptGraph::from_catalog(&built_in_catalog().expect("catalog"))
}

fn record(concept_id: &str, outcome: ProbeOutcome) -> ProbeRecord {
    ProbeRecord {
        concept_id: concept_id.to_string(),
        outcome,
    }
}

fn incorrect(concept_id: &str) -> ProbeRecord {
    record(concept_id, ProbeOutcome::Incorrect)
}

fn correct(concept_id: &str) -> ProbeRecord {
    record(concept_id, ProbeOutcome::Correct)
}

fn unverified(concept_id: &str) -> ProbeRecord {
    record(concept_id, ProbeOutcome::Unverified)
}

fn hypothesis(error_id: ErrorId, concept_id: &str) -> ErrorHypothesis {
    ErrorHypothesis {
        error_id,
        concept_id: concept_id.to_string(),
    }
}

fn mastery_map(entries: &[(&str, f64)]) -> BTreeMap<String, f64> {
    entries
        .iter()
        .map(|(concept_id, probability)| ((*concept_id).to_string(), *probability))
        .collect()
}

fn apply_bkt(mastery: &mut BTreeMap<String, f64>, record: &ProbeRecord) {
    let parameters = BktParameters::approved_defaults();
    let observation = match record.outcome {
        ProbeOutcome::Correct => Observation::Correct,
        ProbeOutcome::Incorrect => Observation::Incorrect,
        ProbeOutcome::Unverified => return,
    };
    let prior = mastery
        .get(&record.concept_id)
        .copied()
        .unwrap_or(parameters.prior);
    let update = update_mastery(prior, observation, 0, &parameters).expect("BKT update");
    mastery.insert(record.concept_id.clone(), update.posterior);
}

#[test]
fn no_hypotheses_returns_inconclusive_without_selecting_a_probe() {
    let graph = graph();
    let mastery = BTreeMap::new();
    let history = vec![correct("algebraic-manipulation")];
    assert_eq!(
        diagnose(&graph, &mastery, &[], &history),
        Diagnosis::Inconclusive {
            probes: history.clone(),
            reason: InconclusiveReason::NoHypotheses,
        }
    );
}

#[test]
fn hypotheses_follow_t3_order_and_first_branch_keeps_priority() {
    let graph = graph();
    let mastery = BTreeMap::new();
    let hypotheses = vec![
        hypothesis(ErrorId::E3, "trigonometric-derivatives"),
        hypothesis(ErrorId::E2, "product-rule"),
    ];
    assert_eq!(
        diagnose(&graph, &mastery, &hypotheses, &[]),
        Diagnosis::NextProbe {
            concept_id: "product-rule".to_string(),
            probes: Vec::new(),
        }
    );

    let same_error = vec![
        hypothesis(ErrorId::E2, "quotient-rule"),
        hypothesis(ErrorId::E2, "product-rule"),
    ];
    assert_eq!(
        diagnose(&graph, &mastery, &same_error, &[]),
        Diagnosis::NextProbe {
            concept_id: "product-rule".to_string(),
            probes: Vec::new(),
        }
    );

    let mastered_prerequisites =
        mastery_map(&[("power-rule", 0.95), ("sum-and-constant-rules", 0.95)]);
    let two_incorrect = vec![incorrect("product-rule"), incorrect("product-rule")];
    assert_eq!(
        diagnose(&graph, &mastered_prerequisites, &hypotheses, &two_incorrect),
        Diagnosis::Gap {
            concept_id: "product-rule".to_string(),
            probes: two_incorrect.clone(),
        }
    );

    let six_correct: Vec<ProbeRecord> = (0..6).map(|_| correct("product-rule")).collect();
    assert_eq!(
        diagnose(&graph, &mastered_prerequisites, &hypotheses, &six_correct),
        Diagnosis::Inconclusive {
            probes: six_correct.clone(),
            reason: InconclusiveReason::BudgetExhausted,
        }
    );
}

#[test]
fn two_cumulative_incorrect_outcomes_are_required_and_correct_does_not_reset() {
    let graph = graph();
    let mastery = mastery_map(&[("power-rule", 0.95), ("sum-and-constant-rules", 0.95)]);
    let hypotheses = vec![hypothesis(ErrorId::E2, "product-rule")];

    let one_incorrect = vec![incorrect("product-rule")];
    assert_eq!(
        diagnose(&graph, &mastery, &hypotheses, &one_incorrect),
        Diagnosis::NextProbe {
            concept_id: "product-rule".to_string(),
            probes: one_incorrect.clone(),
        }
    );

    let incorrect_then_correct = vec![incorrect("product-rule"), correct("product-rule")];
    assert_eq!(
        diagnose(&graph, &mastery, &hypotheses, &incorrect_then_correct),
        Diagnosis::NextProbe {
            concept_id: "product-rule".to_string(),
            probes: incorrect_then_correct.clone(),
        }
    );

    let two_incorrect_with_correct_between = vec![
        incorrect("product-rule"),
        correct("product-rule"),
        unverified("product-rule"),
        incorrect("product-rule"),
    ];
    assert_eq!(
        diagnose(
            &graph,
            &mastery,
            &hypotheses,
            &two_incorrect_with_correct_between
        ),
        Diagnosis::Gap {
            concept_id: "product-rule".to_string(),
            probes: two_incorrect_with_correct_between.clone(),
        }
    );

    let incorrect_and_unverified = vec![incorrect("product-rule"), unverified("product-rule")];
    assert_eq!(
        diagnose(&graph, &mastery, &hypotheses, &incorrect_and_unverified),
        Diagnosis::NextProbe {
            concept_id: "product-rule".to_string(),
            probes: incorrect_and_unverified.clone(),
        }
    );
}

#[test]
fn prerequisite_selection_uses_inclusive_threshold_lowest_mastery_tie_and_missing_prior() {
    let graph = graph();
    let hypotheses = vec![hypothesis(ErrorId::E1, "chain-rule")];
    let history = vec![incorrect("chain-rule"), incorrect("chain-rule")];

    let both_mastered = mastery_map(&[("power-rule", 0.95), ("function-composition", 0.95)]);
    assert_eq!(
        diagnose(&graph, &both_mastered, &hypotheses, &history),
        Diagnosis::Gap {
            concept_id: "chain-rule".to_string(),
            probes: history.clone(),
        }
    );

    let one_below = mastery_map(&[("power-rule", 0.95), ("function-composition", 0.949_999)]);
    assert_eq!(
        diagnose(&graph, &one_below, &hypotheses, &history),
        Diagnosis::NextProbe {
            concept_id: "function-composition".to_string(),
            probes: history.clone(),
        }
    );

    let equal_mastery = mastery_map(&[("power-rule", 0.6), ("function-composition", 0.6)]);
    assert_eq!(
        diagnose(&graph, &equal_mastery, &hypotheses, &history),
        Diagnosis::NextProbe {
            concept_id: "function-composition".to_string(),
            probes: history.clone(),
        }
    );

    let lower_power = mastery_map(&[("power-rule", 0.4), ("function-composition", 0.6)]);
    assert_eq!(
        diagnose(&graph, &lower_power, &hypotheses, &history),
        Diagnosis::NextProbe {
            concept_id: "power-rule".to_string(),
            probes: history.clone(),
        }
    );

    let missing_both = BTreeMap::new();
    assert_eq!(
        diagnose(&graph, &missing_both, &hypotheses, &history),
        Diagnosis::NextProbe {
            concept_id: "function-composition".to_string(),
            probes: history.clone(),
        }
    );
}

#[test]
fn prerequisite_descent_is_recursive_and_gap_can_complete_at_sixth_probe() {
    let graph = graph();
    let mastery = mastery_map(&[
        ("power-rule", 0.95),
        ("function-composition", 0.6),
        ("algebraic-manipulation", 0.3),
    ]);
    let hypotheses = vec![hypothesis(ErrorId::E1, "chain-rule")];

    let history = vec![incorrect("chain-rule"), incorrect("chain-rule")];
    assert_eq!(
        diagnose(&graph, &mastery, &hypotheses, &history),
        Diagnosis::NextProbe {
            concept_id: "function-composition".to_string(),
            probes: history.clone(),
        }
    );

    let mut history = history;
    history.push(incorrect("function-composition"));
    assert_eq!(
        diagnose(&graph, &mastery, &hypotheses, &history),
        Diagnosis::NextProbe {
            concept_id: "function-composition".to_string(),
            probes: history.clone(),
        }
    );

    history.push(incorrect("function-composition"));
    assert_eq!(
        diagnose(&graph, &mastery, &hypotheses, &history),
        Diagnosis::NextProbe {
            concept_id: "algebraic-manipulation".to_string(),
            probes: history.clone(),
        }
    );

    history.push(incorrect("algebraic-manipulation"));
    assert_eq!(
        diagnose(&graph, &mastery, &hypotheses, &history),
        Diagnosis::NextProbe {
            concept_id: "algebraic-manipulation".to_string(),
            probes: history.clone(),
        }
    );

    history.push(incorrect("algebraic-manipulation"));
    assert_eq!(history.len(), 6);
    assert_eq!(
        diagnose(&graph, &mastery, &hypotheses, &history),
        Diagnosis::Gap {
            concept_id: "algebraic-manipulation".to_string(),
            probes: history.clone(),
        }
    );
}

#[test]
fn six_question_budget_counts_unverified_and_handles_boundaries() {
    let graph = graph();
    let hypotheses = vec![hypothesis(ErrorId::E2, "product-rule")];
    let mastered = mastery_map(&[("power-rule", 0.95), ("sum-and-constant-rules", 0.95)]);

    let mut five_records = vec![
        incorrect("product-rule"),
        unverified("product-rule"),
        unverified("product-rule"),
        unverified("product-rule"),
        unverified("product-rule"),
    ];
    assert_eq!(five_records.len(), 5);
    assert_eq!(
        diagnose(&graph, &mastered, &hypotheses, &five_records),
        Diagnosis::NextProbe {
            concept_id: "product-rule".to_string(),
            probes: five_records.clone(),
        }
    );

    five_records.push(unverified("product-rule"));
    assert_eq!(five_records.len(), 6);
    assert_eq!(
        diagnose(&graph, &mastered, &hypotheses, &five_records),
        Diagnosis::Inconclusive {
            probes: five_records.clone(),
            reason: InconclusiveReason::BudgetExhausted,
        }
    );

    let gap_at_six = vec![
        incorrect("product-rule"),
        correct("product-rule"),
        correct("product-rule"),
        correct("product-rule"),
        unverified("product-rule"),
        incorrect("product-rule"),
    ];
    assert_eq!(gap_at_six.len(), 6);
    assert_eq!(
        diagnose(&graph, &mastered, &hypotheses, &gap_at_six),
        Diagnosis::Gap {
            concept_id: "product-rule".to_string(),
            probes: gap_at_six.clone(),
        }
    );

    let unmet_at_six = vec![
        incorrect("product-rule"),
        incorrect("product-rule"),
        correct("product-rule"),
        correct("product-rule"),
        correct("product-rule"),
        correct("product-rule"),
    ];
    assert_eq!(
        diagnose(&graph, &BTreeMap::new(), &hypotheses, &unmet_at_six),
        Diagnosis::Inconclusive {
            probes: unmet_at_six.clone(),
            reason: InconclusiveReason::BudgetExhausted,
        }
    );
}

#[test]
fn updated_mastery_across_calls_changes_prerequisite_selection_and_reaches_gap() {
    let graph = graph();
    let hypotheses = vec![hypothesis(ErrorId::E2, "product-rule")];
    let mut mastery = mastery_map(&[("power-rule", 0.94), ("sum-and-constant-rules", 0.9)]);
    let mut history = Vec::new();

    assert_eq!(
        diagnose(&graph, &mastery, &hypotheses, &history),
        Diagnosis::NextProbe {
            concept_id: "product-rule".to_string(),
            probes: history.clone(),
        }
    );

    for _ in 0..2 {
        history.push(incorrect("product-rule"));
        apply_bkt(&mut mastery, history.last().expect("just pushed"));
        let expected = if history.len() == 1 {
            Diagnosis::NextProbe {
                concept_id: "product-rule".to_string(),
                probes: history.clone(),
            }
        } else {
            Diagnosis::NextProbe {
                concept_id: "sum-and-constant-rules".to_string(),
                probes: history.clone(),
            }
        };
        assert_eq!(diagnose(&graph, &mastery, &hypotheses, &history), expected);
    }

    history.push(correct("sum-and-constant-rules"));
    apply_bkt(&mut mastery, history.last().expect("just pushed"));
    assert!(
        mastery["sum-and-constant-rules"] >= 0.95,
        "BKT should move 0.9 over threshold after a correct probe"
    );
    let before_call = mastery.clone();
    assert_eq!(
        diagnose(&graph, &mastery, &hypotheses, &history),
        Diagnosis::NextProbe {
            concept_id: "power-rule".to_string(),
            probes: history.clone(),
        }
    );
    assert_eq!(mastery, before_call, "diagnose must not mutate mastery");

    history.push(correct("power-rule"));
    apply_bkt(&mut mastery, history.last().expect("just pushed"));
    assert!(mastery["power-rule"] >= 0.95);
    assert_eq!(history.len(), 4);
    assert_eq!(
        diagnose(&graph, &mastery, &hypotheses, &history),
        Diagnosis::Gap {
            concept_id: "product-rule".to_string(),
            probes: history.clone(),
        }
    );
}

#[test]
fn results_return_full_ordered_history_and_repeat_deterministically() {
    let graph = graph();
    let hypotheses = vec![hypothesis(ErrorId::E1, "chain-rule")];
    let mastery = mastery_map(&[("power-rule", 0.95), ("function-composition", 0.4)]);
    let history = vec![
        correct("derivative-definition"),
        unverified("chain-rule"),
        incorrect("chain-rule"),
        correct("chain-rule"),
        incorrect("chain-rule"),
    ];

    let expected = Diagnosis::NextProbe {
        concept_id: "function-composition".to_string(),
        probes: history.clone(),
    };
    let first = diagnose(&graph, &mastery, &hypotheses, &history);
    let second = diagnose(&graph, &mastery, &hypotheses, &history);
    assert_eq!(first, expected);
    assert_eq!(second, expected);
    assert_eq!(history.len(), 5);
}

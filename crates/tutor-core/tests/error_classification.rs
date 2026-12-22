use std::path::PathBuf;

use serde_json::{Value, json};
use tempfile::TempDir;
use tutor_core::{
    Counterexample, Database, ErrorHypothesis, ErrorId, ErrorTemplate, ExpressionVerdict, Interval,
    MathContext, NumericEvidence, ObservedValue, PracticeAnswers, PracticeExercise,
    PracticeVerdict, UnverifiedReason, built_in_catalog, check_expression_equivalence,
    classify_error, parse_catalog, serialize_hypothesis_ids, submit_practice_answer,
};

fn temporary_database() -> (TempDir, PathBuf) {
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("tutor.sqlite3");
    (directory, path)
}

fn direct_answer(answer: &str) -> PracticeAnswers {
    [("answer".to_string(), answer.to_string())]
        .into_iter()
        .collect()
}

fn product_answers(
    u: &str,
    v: &str,
    u_prime: &str,
    v_prime: &str,
    result: &str,
) -> PracticeAnswers {
    [
        ("u", u),
        ("v", v),
        ("uPrime", u_prime),
        ("vPrime", v_prime),
        ("result", result),
    ]
    .into_iter()
    .map(|(field, value)| (field.to_string(), value.to_string()))
    .collect()
}

fn incorrect_verdict() -> PracticeVerdict {
    PracticeVerdict::Incorrect {
        stage: None,
        evidence: Counterexample {
            x: 0.0,
            expected: 0.0,
            actual: ObservedValue::Finite(0.0),
        },
    }
}

fn verified_verdict() -> PracticeVerdict {
    PracticeVerdict::Verified {
        evidence: NumericEvidence { valid_points: 20 },
    }
}

fn unverified_verdict() -> PracticeVerdict {
    PracticeVerdict::Unverified {
        stage: None,
        reason: UnverifiedReason::InsufficientDomain { valid_points: 0 },
        field: None,
        message: "not enough valid points".to_string(),
    }
}

fn hypothesis(error_id: ErrorId, concept_id: &str) -> ErrorHypothesis {
    ErrorHypothesis {
        error_id,
        concept_id: concept_id.to_string(),
    }
}

#[test]
fn classifies_single_template_matches_for_all_four_exercises() {
    let catalog = built_in_catalog().expect("catalog");

    let direct = catalog.get("direct-square").expect("direct");
    let direct_hits = classify_error(direct, &direct_answer("x"), &incorrect_verdict());
    assert_eq!(direct_hits, vec![hypothesis(ErrorId::E4, "power-rule")]);
    assert_eq!(
        serialize_hypothesis_ids(&direct_hits).expect("serialize"),
        Some("[\"E4\"]".to_string())
    );

    let product = catalog.get("product-x-sin-x").expect("product");
    let product_hits = classify_error(
        product,
        &product_answers("x", "sin(x)", "1", "cos(x)", "cos(x)"),
        &incorrect_verdict(),
    );
    assert_eq!(product_hits, vec![hypothesis(ErrorId::E2, "product-rule")]);

    let quotient = catalog.get("quotient-sin-x-over-x").expect("quotient");
    let quotient_hits = classify_error(
        quotient,
        &product_answers("sin(x)", "x", "cos(x)", "1", "(cos(x)*x + sin(x))/x^2"),
        &incorrect_verdict(),
    );
    assert_eq!(
        quotient_hits,
        vec![hypothesis(ErrorId::E2, "quotient-rule")]
    );

    let composition = catalog
        .get("composition-sin-x-squared")
        .expect("composition");
    let composition_hits = classify_error(
        composition,
        &[
            ("outer", "sin(t)"),
            ("inner", "x^2"),
            ("outerPrime", "cos(t)"),
            ("innerPrime", "x"),
            ("result", "cos(x^2)"),
        ]
        .into_iter()
        .map(|(field, value)| (field.to_string(), value.to_string()))
        .collect(),
        &incorrect_verdict(),
    );
    assert_eq!(
        composition_hits,
        vec![hypothesis(ErrorId::E1, "chain-rule")]
    );
}

#[test]
fn retains_all_matching_hypotheses_in_stable_order() {
    let catalog = built_in_catalog().expect("catalog");
    let mut exercise = catalog.get("product-x-sin-x").expect("product").clone();
    exercise.error_templates = vec![
        ErrorTemplate {
            error_id: ErrorId::E3,
            concept_id: "trigonometric-derivatives".to_string(),
            expression: "cos(x) / 1".to_string(),
        },
        ErrorTemplate {
            error_id: ErrorId::E1,
            concept_id: "chain-rule".to_string(),
            expression: "1 * cos(x)".to_string(),
        },
        ErrorTemplate {
            error_id: ErrorId::E2,
            concept_id: "product-rule".to_string(),
            expression: "(cos(x) + 0)".to_string(),
        },
        ErrorTemplate {
            error_id: ErrorId::E2,
            concept_id: "product-rule".to_string(),
            expression: "cos(x)".to_string(),
        },
    ];
    let answers = product_answers("x", "sin(x)", "1", "cos(x)", "cos(x)");

    let first = classify_error(&exercise, &answers, &incorrect_verdict());
    let second = classify_error(&exercise, &answers, &incorrect_verdict());
    assert_eq!(first, second);
    assert_eq!(
        first,
        vec![
            hypothesis(ErrorId::E1, "chain-rule"),
            hypothesis(ErrorId::E2, "product-rule"),
            hypothesis(ErrorId::E3, "trigonometric-derivatives"),
        ]
    );
    assert_eq!(
        serialize_hypothesis_ids(&first).expect("serialize"),
        Some("[\"E1\",\"E2\",\"E3\"]".to_string())
    );
    assert_eq!(
        serialize_hypothesis_ids(&[]).expect("serialize empty"),
        None
    );
}

#[test]
fn equivalent_forms_match_numerically_and_no_match_is_unknown() {
    let catalog = built_in_catalog().expect("catalog");
    let direct = catalog.get("direct-square").expect("direct");
    for equivalent in ["x + 0", "1*x", "x*1"] {
        assert_eq!(
            classify_error(direct, &direct_answer(equivalent), &incorrect_verdict()),
            vec![hypothesis(ErrorId::E4, "power-rule")],
            "equivalent answer {equivalent}"
        );
    }
    assert!(classify_error(direct, &direct_answer("3*x"), &incorrect_verdict()).is_empty());

    let product = catalog.get("product-x-sin-x").expect("product");
    let reordered = classify_error(
        product,
        &product_answers("x", "sin(x)", "1", "cos(x)", "sin(x) - cos(x)*x"),
        &incorrect_verdict(),
    );
    assert_eq!(
        reordered,
        vec![hypothesis(ErrorId::E3, "trigonometric-derivatives")]
    );
}

#[test]
fn expression_equivalence_reuses_m2_policy_and_domain_rules() {
    let context = MathContext::new(
        "x".to_string(),
        vec!["sqrt".to_string(), "sin".to_string(), "cos".to_string()],
        Interval::new(-1.0, 1.0),
        42,
    );
    assert_eq!(
        check_expression_equivalence("x", "x + 0", &context),
        ExpressionVerdict::Equivalent {
            evidence: NumericEvidence { valid_points: 20 }
        }
    );
    assert_eq!(
        check_expression_equivalence("x", "x + 0.0000001", &context),
        ExpressionVerdict::Equivalent {
            evidence: NumericEvidence { valid_points: 20 }
        }
    );
    assert!(matches!(
        check_expression_equivalence("x", "x + 0.001", &context),
        ExpressionVerdict::Different { .. }
    ));

    let undefined_context = MathContext::new(
        "x".to_string(),
        vec!["sqrt".to_string()],
        Interval::new(-1.0, -0.5),
        42,
    );
    let undefined_learner = check_expression_equivalence("x", "sqrt(x)", &undefined_context);
    match undefined_learner {
        ExpressionVerdict::Different { evidence } => {
            assert_eq!(evidence.actual, ObservedValue::Undefined);
            assert!(evidence.expected.is_finite());
            assert!(evidence.x < 0.0);
        }
        other => panic!("expected Different with undefined learner, got {other:?}"),
    }

    assert_eq!(
        check_expression_equivalence("sqrt(x)", "sqrt(x)", &context),
        ExpressionVerdict::Equivalent {
            evidence: NumericEvidence { valid_points: 8 }
        }
    );

    let negative_context = MathContext::new(
        "x".to_string(),
        vec!["sqrt".to_string()],
        Interval::new(-1.0, -0.5),
        42,
    );
    assert_eq!(
        check_expression_equivalence("sqrt(x)", "sqrt(x)", &negative_context),
        ExpressionVerdict::Unverified {
            reason: UnverifiedReason::InsufficientDomain { valid_points: 0 }
        }
    );
}

#[test]
fn verified_unverified_and_malformed_inputs_never_produce_hypotheses() {
    let catalog = built_in_catalog().expect("catalog");
    let direct = catalog.get("direct-square").expect("direct");
    let product = catalog.get("product-x-sin-x").expect("product");

    assert!(
        classify_error(direct, &direct_answer("x"), &verified_verdict()).is_empty(),
        "verified answers are not errors"
    );
    assert!(
        classify_error(direct, &direct_answer("x"), &unverified_verdict()).is_empty(),
        "unverified answers are not classified"
    );
    assert!(
        classify_error(direct, &direct_answer("x+"), &incorrect_verdict()).is_empty(),
        "malformed answers do not match templates"
    );
    assert!(
        classify_error(
            product,
            &product_answers("x", "sin(x)", "1", "cos(x)", "cos("),
            &incorrect_verdict()
        )
        .is_empty(),
        "malformed guided results do not match templates"
    );
}

#[test]
fn respects_allowed_functions_and_domain_boundaries() {
    let catalog = built_in_catalog().expect("catalog");

    let direct = catalog.get("direct-square").expect("direct");
    let mut negative_context = direct.clone();
    negative_context.interval = tutor_core::PracticeInterval {
        lower: -1.0,
        upper: -0.5,
    };
    assert!(
        classify_error(
            &negative_context,
            &direct_answer("sqrt(x)"),
            &incorrect_verdict()
        )
        .is_empty(),
        "learner undefined at a finite template point cannot match"
    );

    let mut sqrt_exercise: PracticeExercise = direct.clone();
    sqrt_exercise.allowed_functions = vec!["sqrt".to_string()];
    sqrt_exercise.error_templates = vec![ErrorTemplate {
        error_id: ErrorId::E4,
        concept_id: "power-rule".to_string(),
        expression: "sqrt(x)".to_string(),
    }];
    assert_eq!(
        classify_error(
            &sqrt_exercise,
            &direct_answer("sqrt(x)"),
            &incorrect_verdict()
        ),
        vec![hypothesis(ErrorId::E4, "power-rule")],
        "eight positive valid samples reach the minimum domain"
    );

    let mut out_of_domain = sqrt_exercise.clone();
    out_of_domain.interval = tutor_core::PracticeInterval {
        lower: -1.0,
        upper: -0.5,
    };
    assert!(
        classify_error(
            &out_of_domain,
            &direct_answer("sqrt(x)"),
            &incorrect_verdict()
        )
        .is_empty(),
        "undefined template domain yields no hypotheses"
    );

    let product = catalog.get("product-x-sin-x").expect("product");
    assert!(
        classify_error(
            product,
            &product_answers("x", "sin(x)", "1", "cos(x)", "tan(x)"),
            &incorrect_verdict()
        )
        .is_empty(),
        "disallowed function cannot match a template"
    );
}

fn attempt_error_ids(database: &Database) -> Vec<(i64, String, Option<String>)> {
    database
        .with_connection(|connection| {
            let mut statement =
                connection.prepare("SELECT id, verdict, error_ids FROM attempts ORDER BY id")?;
            let rows = statement.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            })?;
            rows.collect()
        })
        .expect("attempt error ids")
}

fn row_count(database: &Database, table: &str) -> i64 {
    database
        .with_connection(|connection| {
            connection.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
        })
        .expect("row count")
}

#[test]
fn persists_hypothesis_ids_with_attempts_and_reopen_preserves_them() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_catalog().expect("catalog");
    let database = Database::open(&path).expect("database");

    let verified =
        submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("2x"))
            .expect("verified");
    assert_eq!(verified.attempt_id, 1);
    let direct_incorrect =
        submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("x"))
            .expect("direct incorrect");
    assert_eq!(direct_incorrect.attempt_id, 2);
    let product_incorrect = submit_practice_answer(
        &database,
        &catalog,
        "product-x-sin-x",
        &product_answers("x", "sin(x)", "1", "cos(x)", "cos(x)"),
    )
    .expect("product incorrect");
    assert_eq!(product_incorrect.attempt_id, 3);
    let unknown =
        submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("3*x"))
            .expect("unknown hypothesis");
    assert_eq!(unknown.attempt_id, 4);
    let unverified =
        submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("x+"))
            .expect("unverified");
    assert_eq!(unverified.attempt_id, 5);

    assert_eq!(
        attempt_error_ids(&database),
        vec![
            (1, "Verified".to_string(), None),
            (2, "Incorrect".to_string(), Some("[\"E4\"]".to_string())),
            (3, "Incorrect".to_string(), Some("[\"E2\"]".to_string())),
            (4, "Incorrect".to_string(), None),
            (5, "Unverified".to_string(), None),
        ]
    );
    assert_eq!(row_count(&database, "mastery"), 2);
    assert_eq!(row_count(&database, "mastery_events"), 4);
    drop(database);

    let reopened = Database::open(&path).expect("reopen database");
    assert_eq!(
        attempt_error_ids(&reopened),
        vec![
            (1, "Verified".to_string(), None),
            (2, "Incorrect".to_string(), Some("[\"E4\"]".to_string())),
            (3, "Incorrect".to_string(), Some("[\"E2\"]".to_string())),
            (4, "Incorrect".to_string(), None),
            (5, "Unverified".to_string(), None),
        ]
    );
    assert_eq!(row_count(&reopened, "mastery"), 2);
    assert_eq!(row_count(&reopened, "mastery_events"), 4);
}

#[test]
fn persists_multiple_hypothesis_ids_in_stable_order() {
    let mut value: Value = serde_json::from_str(include_str!("../../../content/derivatives.json"))
        .expect("catalog fixture");
    let templates = value["exercises"][1]["errorTemplates"]
        .as_array_mut()
        .expect("product templates");
    templates.push(json!({
        "errorId": "E3",
        "conceptId": "trigonometric-derivatives",
        "expression": "cos(x)",
    }));
    templates.push(json!({
        "errorId": "E1",
        "conceptId": "chain-rule",
        "expression": "cos(x)",
    }));
    let catalog = parse_catalog(&value.to_string()).expect("valid custom catalog");
    assert_eq!(
        catalog
            .get("product-x-sin-x")
            .expect("product")
            .error_templates
            .len(),
        6
    );

    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let submission = submit_practice_answer(
        &database,
        &catalog,
        "product-x-sin-x",
        &product_answers("x", "sin(x)", "1", "cos(x)", "cos(x)"),
    )
    .expect("multiple-match submission");
    assert_eq!(submission.attempt_id, 1);
    assert_eq!(
        attempt_error_ids(&database),
        vec![(
            1,
            "Incorrect".to_string(),
            Some("[\"E1\",\"E2\",\"E3\"]".to_string())
        )]
    );
    drop(database);

    let reopened = Database::open(&path).expect("reopen");
    assert_eq!(
        attempt_error_ids(&reopened),
        vec![(
            1,
            "Incorrect".to_string(),
            Some("[\"E1\",\"E2\",\"E3\"]".to_string())
        )]
    );
}

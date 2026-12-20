use std::path::PathBuf;
use std::time::Duration;

use rusqlite::Connection;
use serde_json::Value;
use tempfile::TempDir;
use tutor_core::db::{Database, DatabaseOptions};
use tutor_core::error::DbError;
use tutor_core::math::{
    DecompositionStage, MathInputError, NumericEvidence, ObservedValue, UnverifiedReason,
};
use tutor_core::practice::{
    FieldPreview, PracticeAnswers, PracticeError, PracticeVerdict, built_in_catalog,
    preview_practice_answer, submit_practice_answer,
};

type AttemptRow = (
    i64,
    String,
    String,
    String,
    String,
    String,
    i64,
    Option<String>,
    String,
);

fn temporary_database() -> (TempDir, PathBuf) {
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("tutor.sqlite3");
    (directory, path)
}

fn answers(pairs: &[(&str, &str)]) -> PracticeAnswers {
    pairs
        .iter()
        .map(|(field, value)| ((*field).to_string(), (*value).to_string()))
        .collect()
}

fn direct_answer(answer: &str) -> PracticeAnswers {
    answers(&[("answer", answer)])
}

fn product_answers(
    u: &str,
    v: &str,
    u_prime: &str,
    v_prime: &str,
    result: &str,
) -> PracticeAnswers {
    answers(&[
        ("u", u),
        ("v", v),
        ("uPrime", u_prime),
        ("vPrime", v_prime),
        ("result", result),
    ])
}

#[test]
fn preview_normalizes_displays_and_identifies_bad_fields() {
    let catalog = built_in_catalog().expect("catalog");

    let preview = preview_practice_answer(&catalog, "direct-square", &direct_answer("2x"))
        .expect("valid preview");
    assert_eq!(preview.exercise_id, "direct-square");
    assert_eq!(
        preview.fields,
        vec![FieldPreview {
            field: "answer".to_string(),
            normalized: "2 * x".to_string(),
            display: r"2 \cdot x".to_string(),
        }]
    );

    let grouped = preview_practice_answer(&catalog, "direct-square", &direct_answer("(x+1)(x-1)"))
        .expect("grouped preview");
    assert_eq!(grouped.fields[0].display, r"(x + 1) \cdot (x - 1)");

    let composition = preview_practice_answer(
        &catalog,
        "composition-sin-x-squared",
        &answers(&[
            ("outer", "sin(t)"),
            ("inner", "x^2"),
            ("outerPrime", "cos(t)"),
            ("innerPrime", "2x"),
            ("result", "cos(x^2)*2x"),
        ]),
    )
    .expect("composition preview");
    assert_eq!(
        composition
            .fields
            .iter()
            .map(|field| field.field.as_str())
            .collect::<Vec<_>>(),
        ["outer", "inner", "outerPrime", "innerPrime", "result"]
    );
    assert_eq!(composition.fields[0].display, r"\sin(t)");
    assert_eq!(composition.fields[1].display, "x ^ 2");

    let bad_field = preview_practice_answer(
        &catalog,
        "product-x-sin-x",
        &product_answers("x", "sin(x)", "1", "cos(", "sin(x) + x*cos(x)"),
    )
    .expect_err("malformed field");
    assert!(matches!(
        bad_field,
        PracticeError::InvalidExpression {
            ref field,
            error: MathInputError::MalformedSyntax(_)
        } if field == "vPrime"
    ));
    assert_eq!(bad_field.field(), Some("vPrime"));
    assert_eq!(bad_field.code(), "INVALID_PRACTICE_EXPRESSION");

    let unknown_function = preview_practice_answer(
        &catalog,
        "product-x-sin-x",
        &product_answers("abs(x)", "sin(x)", "1", "cos(x)", "sin(x) + x*cos(x)"),
    )
    .expect_err("unsupported function");
    assert!(matches!(
        unknown_function,
        PracticeError::InvalidExpression {
            field,
            error: MathInputError::UnsupportedSymbol(symbol)
        } if field == "u" && symbol == "abs"
    ));

    let wrong_outer_variable = preview_practice_answer(
        &catalog,
        "composition-sin-x-squared",
        &answers(&[
            ("outer", "sin(x)"),
            ("inner", "x^2"),
            ("outerPrime", "cos(t)"),
            ("innerPrime", "2x"),
            ("result", "cos(x^2)*2x"),
        ]),
    )
    .expect_err("outer variable must be t");
    assert_eq!(wrong_outer_variable.field(), Some("outer"));

    let missing_field = preview_practice_answer(
        &catalog,
        "product-x-sin-x",
        &answers(&[("u", "x"), ("v", "sin(x)")]),
    )
    .expect_err("missing fields");
    assert!(matches!(missing_field, PracticeError::MalformedRequest(_)));
    assert_eq!(missing_field.code(), "INVALID_PRACTICE_REQUEST");

    let unknown_field = preview_practice_answer(
        &catalog,
        "direct-square",
        &answers(&[("answer", "2x"), ("extra", "1")]),
    )
    .expect_err("unknown field");
    assert!(matches!(unknown_field, PracticeError::MalformedRequest(_)));

    let unknown_exercise = preview_practice_answer(&catalog, "missing", &direct_answer("2x"))
        .expect_err("unknown exercise");
    assert!(matches!(
        unknown_exercise,
        PracticeError::UnknownExercise(ref id) if id == "missing"
    ));
    assert_eq!(unknown_exercise.code(), "EXERCISE_NOT_FOUND");
}

#[test]
fn direct_grading_persists_verdicts_and_survives_reopen() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_catalog().expect("catalog");
    let database = Database::open(&path).expect("database");

    let verified =
        submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("2x"))
            .expect("verified submission");
    assert_eq!(
        verified.verdict,
        PracticeVerdict::Verified {
            evidence: NumericEvidence { valid_points: 20 }
        }
    );
    assert!(verified.attempt_id > 0);

    let incorrect =
        submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("x"))
            .expect("incorrect submission");
    match &incorrect.verdict {
        PracticeVerdict::Incorrect { stage, evidence } => {
            assert_eq!(*stage, None);
            assert!(matches!(evidence.actual, ObservedValue::Finite(_)));
            assert!(evidence.x.is_finite() && evidence.expected.is_finite());
        }
        other => panic!("expected Incorrect, got {other:?}"),
    }
    assert!(incorrect.attempt_id > verified.attempt_id);

    let unverified =
        submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("x+"))
            .expect("unverified submission is still a verdict");
    match &unverified.verdict {
        PracticeVerdict::Unverified {
            stage,
            reason,
            field,
            message,
        } => {
            assert_eq!(*stage, None);
            assert!(matches!(reason, UnverifiedReason::Input(_)));
            assert_eq!(field.as_deref(), Some("answer"));
            assert!(message.contains("malformed syntax"));
        }
        other => panic!("expected Unverified, got {other:?}"),
    }
    assert_eq!(unverified.verdict.verdict_name(), "Unverified");

    let rows: Vec<AttemptRow> = database
        .with_connection(|connection| {
            let mut statement = connection.prepare(
                "SELECT id, concept_id, exercise, answer, verdict, evidence, \
                     hint_level, error_ids, created_at FROM attempts ORDER BY id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                ))
            })?;
            rows.collect()
        })
        .expect("attempt rows");
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].0, verified.attempt_id);
    assert_eq!(rows[1].0, incorrect.attempt_id);
    assert_eq!(rows[2].0, unverified.attempt_id);

    let snapshot: Value = serde_json::from_str(&rows[0].2).expect("exercise snapshot JSON");
    assert_eq!(snapshot["id"], "direct-square");
    assert_eq!(snapshot["conceptId"], "power-rule");
    assert_eq!(snapshot["function"], "x^2");
    assert_eq!(snapshot["seed"], 42);
    assert_eq!(snapshot["interval"]["lower"], -1.0);
    assert_eq!(snapshot["interval"]["upper"], 1.0);
    let submitted: Value = serde_json::from_str(&rows[1].3).expect("answer JSON");
    assert_eq!(submitted["answer"], "x");
    assert_eq!(rows[1].4, "Incorrect");
    let evidence: Value = serde_json::from_str(&rows[1].5).expect("evidence JSON");
    assert_eq!(evidence["status"], "incorrect");
    assert!(evidence["evidence"]["x"].is_number());
    assert!(evidence["evidence"]["expected"].is_number());
    assert_eq!(evidence["evidence"]["actual"]["kind"], "finite");
    assert_eq!(rows[1].1, "power-rule");
    assert_eq!(rows[1].6, 0);
    assert_eq!(rows[1].7, Some("[\"E4\"]".to_string()));
    assert!(!rows[1].8.is_empty());

    let unverified_evidence: Value =
        serde_json::from_str(&rows[2].5).expect("unverified evidence JSON");
    assert_eq!(unverified_evidence["status"], "unverified");
    assert_eq!(unverified_evidence["field"], "answer");
    assert_eq!(rows[2].4, "Unverified");

    drop(database);
    let reopened = Database::open(&path).expect("reopen database");
    let count: i64 = reopened
        .with_connection(|connection| {
            connection.query_row("SELECT count(*) FROM attempts", [], |row| row.get(0))
        })
        .expect("count after reopen");
    assert_eq!(count, 3);
    let saved_answer: String = reopened
        .with_connection(|connection| {
            connection.query_row(
                "SELECT answer FROM attempts WHERE id = ?1",
                [verified.attempt_id],
                |row| row.get(0),
            )
        })
        .expect("saved answer after reopen");
    assert_eq!(saved_answer, r#"{"answer":"2x"}"#);
}

#[test]
fn guided_forms_grade_alternate_and_wrong_steps_and_persist_fields() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_catalog().expect("catalog");
    let database = Database::open(&path).expect("database");

    let product_valid = submit_practice_answer(
        &database,
        &catalog,
        "product-x-sin-x",
        &product_answers("x", "sin(x)", "1", "cos(x)", "sin(x) + x*cos(x)"),
    )
    .expect("product valid");
    assert!(matches!(
        product_valid.verdict,
        PracticeVerdict::Verified {
            evidence: NumericEvidence { valid_points: 20 }
        }
    ));

    let product_alternate = submit_practice_answer(
        &database,
        &catalog,
        "product-x-sin-x",
        &product_answers("2x", "sin(x)/2", "2", "cos(x)/2", "sin(x) + x*cos(x)"),
    )
    .expect("product alternate");
    assert!(matches!(
        product_alternate.verdict,
        PracticeVerdict::Verified { .. }
    ));

    let product_wrong_u = submit_practice_answer(
        &database,
        &catalog,
        "product-x-sin-x",
        &product_answers("x", "sin(x)", "2", "cos(x)", "sin(x) + x*cos(x)"),
    )
    .expect("product wrong u derivative");
    match product_wrong_u.verdict {
        PracticeVerdict::Incorrect {
            stage: Some(stage),
            evidence,
        } => {
            assert_eq!(stage, DecompositionStage::UDerivative);
            assert!(matches!(evidence.actual, ObservedValue::Finite(_)));
        }
        other => panic!("expected UDerivative Incorrect, got {other:?}"),
    }

    let quotient_valid = submit_practice_answer(
        &database,
        &catalog,
        "quotient-sin-x-over-x",
        &product_answers("sin(x)", "x", "cos(x)", "1", "(cos(x)*x - sin(x))/x^2"),
    )
    .expect("quotient valid");
    assert!(matches!(
        quotient_valid.verdict,
        PracticeVerdict::Verified {
            evidence: NumericEvidence { valid_points: 20 }
        }
    ));

    let quotient_wrong_v = submit_practice_answer(
        &database,
        &catalog,
        "quotient-sin-x-over-x",
        &product_answers("sin(x)", "x", "cos(x)", "2", "(cos(x)*x - sin(x))/x^2"),
    )
    .expect("quotient wrong v derivative");
    match quotient_wrong_v.verdict {
        PracticeVerdict::Incorrect {
            stage: Some(DecompositionStage::VDerivative),
            ..
        } => {}
        other => panic!("expected VDerivative Incorrect, got {other:?}"),
    }

    let composition_valid = submit_practice_answer(
        &database,
        &catalog,
        "composition-sin-x-squared",
        &answers(&[
            ("outer", "sin(t)"),
            ("inner", "x^2"),
            ("outerPrime", "cos(t)"),
            ("innerPrime", "2x"),
            ("result", "cos(x^2)*2x"),
        ]),
    )
    .expect("composition valid");
    assert!(matches!(
        composition_valid.verdict,
        PracticeVerdict::Verified {
            evidence: NumericEvidence { valid_points: 20 }
        }
    ));

    let composition_wrong_outer = submit_practice_answer(
        &database,
        &catalog,
        "composition-sin-x-squared",
        &answers(&[
            ("outer", "sin(t)"),
            ("inner", "x^2"),
            ("outerPrime", "sin(t)"),
            ("innerPrime", "2x"),
            ("result", "cos(x^2)*2x"),
        ]),
    )
    .expect("composition wrong outer derivative");
    match composition_wrong_outer.verdict {
        PracticeVerdict::Incorrect {
            stage: Some(DecompositionStage::OuterDerivative),
            ..
        } => {}
        other => panic!("expected OuterDerivative Incorrect, got {other:?}"),
    }

    let saved_product: String = database
        .with_connection(|connection| {
            connection.query_row(
                "SELECT answer FROM attempts WHERE id = ?1",
                [product_wrong_u.attempt_id],
                |row| row.get(0),
            )
        })
        .expect("saved product answer");
    let saved_product: Value = serde_json::from_str(&saved_product).expect("product answer JSON");
    assert_eq!(saved_product["u"], "x");
    assert_eq!(saved_product["uPrime"], "2");
    let saved_stage: String = database
        .with_connection(|connection| {
            connection.query_row(
                "SELECT evidence FROM attempts WHERE id = ?1",
                [product_wrong_u.attempt_id],
                |row| row.get(0),
            )
        })
        .expect("saved product evidence");
    let saved_stage: Value = serde_json::from_str(&saved_stage).expect("product evidence JSON");
    assert_eq!(saved_stage["status"], "incorrect");
    assert_eq!(saved_stage["stage"], "uDerivative");
}

#[test]
fn malformed_guided_submission_keeps_unverified_verdict_and_names_field() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_catalog().expect("catalog");
    let database = Database::open(&path).expect("database");

    let submission = submit_practice_answer(
        &database,
        &catalog,
        "product-x-sin-x",
        &product_answers("x", "sin(x)", "1", "sin(", "sin(x) + x*cos(x)"),
    )
    .expect("malformed submission still returns a verdict");
    match &submission.verdict {
        PracticeVerdict::Unverified {
            stage,
            reason,
            field,
            message,
        } => {
            assert_eq!(*stage, Some(DecompositionStage::VDerivative));
            assert!(matches!(reason, UnverifiedReason::Input(_)));
            assert_eq!(field.as_deref(), Some("vPrime"));
            assert!(message.contains("malformed syntax"));
        }
        other => panic!("expected Unverified, got {other:?}"),
    }
    let saved_evidence: String = database
        .with_connection(|connection| {
            connection.query_row(
                "SELECT evidence FROM attempts WHERE id = ?1",
                [submission.attempt_id],
                |row| row.get(0),
            )
        })
        .expect("saved evidence");
    let saved_evidence: Value = serde_json::from_str(&saved_evidence).expect("evidence JSON");
    assert_eq!(saved_evidence["status"], "unverified");
    assert_eq!(saved_evidence["field"], "vPrime");
}

#[test]
fn unavailable_database_returns_busy_without_saving_and_preserves_database() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_catalog().expect("catalog");
    let database = Database::open_with_options(
        &path,
        DatabaseOptions {
            busy_timeout: Duration::from_millis(50),
        },
    )
    .expect("database");
    let blocker = Connection::open(&path).expect("blocker connection");
    blocker
        .execute_batch("BEGIN IMMEDIATE;")
        .expect("begin write lock");

    let error = submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("2x"))
        .expect_err("write must fail while database is busy");
    assert!(matches!(error, PracticeError::Storage(DbError::Busy)));
    assert_eq!(error.code(), "DB_BUSY");

    blocker.execute_batch("ROLLBACK;").expect("release lock");
    let count: i64 = database
        .with_connection(|connection| {
            connection.query_row("SELECT count(*) FROM attempts", [], |row| row.get(0))
        })
        .expect("count attempts");
    assert_eq!(count, 0);
}

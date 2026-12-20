use std::path::PathBuf;

use rusqlite::params;
use tempfile::TempDir;
use tutor_core::db::Database;
use tutor_core::mastery::{BKT_PARAM_VERSION, BktParameters, Observation, update_mastery};
use tutor_core::practice::{
    PracticeAnswers, PracticeError, built_in_catalog, submit_practice_answer,
    submit_practice_answer_with_hint,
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

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-12,
        "expected {expected}, got {actual}"
    );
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

fn mastery_probability(database: &Database, concept_id: &str) -> Option<f64> {
    use rusqlite::OptionalExtension;
    database
        .with_connection(|connection| {
            connection
                .query_row(
                    "SELECT probability FROM mastery WHERE concept_id = ?1",
                    [concept_id],
                    |row| row.get(0),
                )
                .optional()
        })
        .expect("mastery probability")
}

#[derive(Debug, PartialEq)]
struct AttemptSummary {
    id: i64,
    concept_id: String,
    verdict: String,
    hint_level: i64,
    error_ids: Option<String>,
}

fn attempt_summaries(database: &Database) -> Vec<AttemptSummary> {
    database
        .with_connection(|connection| {
            let mut statement = connection.prepare(
                "SELECT id, concept_id, verdict, hint_level, error_ids \
                 FROM attempts ORDER BY id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok(AttemptSummary {
                    id: row.get(0)?,
                    concept_id: row.get(1)?,
                    verdict: row.get(2)?,
                    hint_level: row.get(3)?,
                    error_ids: row.get(4)?,
                })
            })?;
            rows.collect()
        })
        .expect("attempt summaries")
}

#[derive(Debug, PartialEq)]
struct EventRow {
    attempt_id: i64,
    concept_id: String,
    prior: f64,
    posterior: f64,
    param_version: String,
}

fn event_rows(database: &Database) -> Vec<EventRow> {
    database
        .with_connection(|connection| {
            let mut statement = connection.prepare(
                "SELECT attempt_id, concept_id, prior, posterior, param_version \
                 FROM mastery_events ORDER BY id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok(EventRow {
                    attempt_id: row.get(0)?,
                    concept_id: row.get(1)?,
                    prior: row.get(2)?,
                    posterior: row.get(3)?,
                    param_version: row.get(4)?,
                })
            })?;
            rows.collect()
        })
        .expect("mastery events")
}

#[test]
fn correct_and_incorrect_attempts_update_mastery_and_record_events() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_catalog().expect("catalog");
    let database = Database::open(&path).expect("database");
    let parameters = BktParameters::approved_defaults();

    let first = submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("2x"))
        .expect("verified submission");
    let first_posterior = 291.0 / 410.0;
    assert_eq!(first.attempt_id, 1);
    assert_close(
        mastery_probability(&database, "power-rule").expect("mastery row"),
        first_posterior,
    );

    let second = submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("x"))
        .expect("incorrect submission");
    let second_update = update_mastery(first_posterior, Observation::Incorrect, 0, &parameters)
        .expect("second hand update");
    assert_eq!(second.attempt_id, 2);
    assert_close(
        mastery_probability(&database, "power-rule").expect("mastery row"),
        second_update.posterior,
    );

    assert_eq!(
        attempt_summaries(&database),
        vec![
            AttemptSummary {
                id: 1,
                concept_id: "power-rule".to_string(),
                verdict: "Verified".to_string(),
                hint_level: 0,
                error_ids: None,
            },
            AttemptSummary {
                id: 2,
                concept_id: "power-rule".to_string(),
                verdict: "Incorrect".to_string(),
                hint_level: 0,
                error_ids: Some("[\"E4\"]".to_string()),
            },
        ]
    );

    let events = event_rows(&database);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].attempt_id, 1);
    assert_eq!(events[0].concept_id, "power-rule");
    assert_eq!(events[0].prior, 0.3);
    assert_close(events[0].posterior, first_posterior);
    assert_eq!(events[0].param_version, BKT_PARAM_VERSION);
    assert_eq!(events[1].attempt_id, 2);
    assert_close(events[1].prior, first_posterior);
    assert_close(events[1].posterior, second_update.posterior);
    assert_eq!(events[1].param_version, "bkt-v1");
}

#[test]
fn unverified_attempt_saves_attempt_without_mastery_change_or_event() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_catalog().expect("catalog");
    let database = Database::open(&path).expect("database");

    let fresh = submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("x+"))
        .expect("unverified submission");
    assert_eq!(fresh.attempt_id, 1);
    assert_eq!(row_count(&database, "attempts"), 1);
    assert_eq!(row_count(&database, "mastery"), 0);
    assert_eq!(row_count(&database, "mastery_events"), 0);

    let verified =
        submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("2x"))
            .expect("verified submission");
    assert_eq!(verified.attempt_id, 2);
    let posterior = mastery_probability(&database, "power-rule").expect("mastery row");
    assert_close(posterior, 291.0 / 410.0);

    let unverified = submit_practice_answer_with_hint(
        &database,
        &catalog,
        "direct-square",
        &direct_answer("sin("),
        1,
    )
    .expect("unverified hinted submission");
    assert_eq!(unverified.attempt_id, 3);
    assert_eq!(row_count(&database, "attempts"), 3);
    assert_eq!(row_count(&database, "mastery"), 1);
    assert_eq!(row_count(&database, "mastery_events"), 1);
    assert_eq!(
        mastery_probability(&database, "power-rule").expect("unchanged mastery"),
        posterior
    );

    let attempts = attempt_summaries(&database);
    assert_eq!(attempts[2].hint_level, 1);
    assert_eq!(attempts[2].verdict, "Unverified");
    assert_eq!(attempts[2].error_ids, None);
    assert_eq!(event_rows(&database)[0].attempt_id, 2);
}

#[test]
fn hinted_attempts_preserve_hint_level_and_apply_approved_rules() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_catalog().expect("catalog");
    let database = Database::open(&path).expect("database");

    let hinted_correct = submit_practice_answer_with_hint(
        &database,
        &catalog,
        "direct-square",
        &direct_answer("2x"),
        1,
    )
    .expect("hinted correct");
    assert_eq!(hinted_correct.attempt_id, 1);
    assert_close(
        mastery_probability(&database, "power-rule").expect("mastery"),
        0.405,
    );

    let hinted_incorrect = submit_practice_answer_with_hint(
        &database,
        &catalog,
        "product-x-sin-x",
        &product_answers("x", "sin(x)", "2", "cos(x)", "sin(x) + x*cos(x)"),
        2,
    )
    .expect("hinted incorrect");
    assert_eq!(hinted_incorrect.attempt_id, 2);
    assert_close(
        mastery_probability(&database, "product-rule").expect("mastery"),
        57.0 / 295.0,
    );

    let attempts = attempt_summaries(&database);
    assert_eq!(attempts[0].hint_level, 1);
    assert_eq!(attempts[0].verdict, "Verified");
    assert_eq!(attempts[1].hint_level, 2);
    assert_eq!(attempts[1].verdict, "Incorrect");

    let events = event_rows(&database);
    assert_eq!(events.len(), 2);
    assert_close(events[0].posterior, 0.405);
    assert_eq!(events[0].prior, 0.3);
    assert_eq!(events[0].param_version, "bkt-v1");
    assert_close(events[1].posterior, 57.0 / 295.0);
    assert_eq!(events[1].prior, 0.3);
}

#[test]
fn reopen_preserves_mastery_events_and_uses_stored_prior() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_catalog().expect("catalog");
    let parameters = BktParameters::approved_defaults();

    {
        let database = Database::open(&path).expect("database");
        submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("2x"))
            .expect("first verified attempt");
    }

    let reopened = Database::open(&path).expect("reopen database");
    assert_eq!(row_count(&reopened, "attempts"), 1);
    assert_eq!(row_count(&reopened, "mastery"), 1);
    assert_eq!(row_count(&reopened, "mastery_events"), 1);
    let first_posterior = 291.0 / 410.0;
    assert_close(
        mastery_probability(&reopened, "power-rule").expect("reopened mastery"),
        first_posterior,
    );
    assert_eq!(event_rows(&reopened)[0].param_version, "bkt-v1");

    let second = submit_practice_answer(&reopened, &catalog, "direct-square", &direct_answer("x"))
        .expect("second attempt after reopen");
    assert_eq!(second.attempt_id, 2);
    let expected = update_mastery(first_posterior, Observation::Incorrect, 0, &parameters)
        .expect("sequential hand update");
    let events = event_rows(&reopened);
    assert_eq!(events.len(), 2);
    assert_eq!(events[1].attempt_id, 2);
    assert_close(events[1].prior, first_posterior);
    assert_close(events[1].posterior, expected.posterior);
    assert_close(
        mastery_probability(&reopened, "power-rule").expect("updated mastery"),
        expected.posterior,
    );
}

#[test]
fn rollback_leaves_no_partial_attempt_mastery_or_event_rows() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_catalog().expect("catalog");
    let database = Database::open(&path).expect("database");

    let create_trigger = |database: &Database| {
        database
            .with_connection(|connection| {
                connection.execute_batch(
                    "CREATE TRIGGER fail_mastery_events BEFORE INSERT ON mastery_events \
                     BEGIN SELECT RAISE(ABORT, 'forced event failure'); END;",
                )
            })
            .expect("create failing trigger");
    };
    let drop_trigger = |database: &Database| {
        database
            .with_connection(|connection| {
                connection.execute_batch("DROP TRIGGER fail_mastery_events;")
            })
            .expect("drop failing trigger");
    };

    create_trigger(&database);
    let failed = submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("2x"))
        .expect_err("mastery event failure must fail the submission");
    assert!(matches!(failed, PracticeError::Storage(_)));
    assert_eq!(row_count(&database, "attempts"), 0);
    assert_eq!(row_count(&database, "mastery"), 0);
    assert_eq!(row_count(&database, "mastery_events"), 0);
    drop_trigger(&database);

    let first = submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("2x"))
        .expect("retry after failure");
    assert_eq!(first.attempt_id, 1);
    assert_eq!(row_count(&database, "attempts"), 1);
    assert_eq!(row_count(&database, "mastery"), 1);
    assert_eq!(row_count(&database, "mastery_events"), 1);
    let first_posterior = mastery_probability(&database, "power-rule").expect("mastery");
    assert_close(first_posterior, 291.0 / 410.0);

    create_trigger(&database);
    let failed_second =
        submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("x"))
            .expect_err("second mastery event failure must fail the submission");
    assert!(matches!(failed_second, PracticeError::Storage(_)));
    assert_eq!(row_count(&database, "attempts"), 1);
    assert_eq!(row_count(&database, "mastery"), 1);
    assert_eq!(row_count(&database, "mastery_events"), 1);
    assert_eq!(
        mastery_probability(&database, "power-rule").expect("unchanged mastery"),
        first_posterior
    );
    drop_trigger(&database);

    let recovered =
        submit_practice_answer(&database, &catalog, "direct-square", &direct_answer("x"))
            .expect("second attempt after recovery");
    assert_eq!(recovered.attempt_id, 2);
    assert_eq!(row_count(&database, "attempts"), 2);
    assert_eq!(row_count(&database, "mastery"), 1);
    assert_eq!(row_count(&database, "mastery_events"), 2);
}

#[test]
fn legacy_m3_attempts_remain_untouched_without_backfilled_mastery_or_events() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_catalog().expect("catalog");

    {
        let database = Database::open(&path).expect("database");
        database
            .with_connection(|connection| {
                connection.execute(
                    "INSERT INTO attempts \
                     (id, concept_id, exercise, answer, verdict, evidence, hint_level, error_ids, created_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, NULL, ?7)",
                    params![
                        1_i64,
                        "power-rule",
                        r#"{"id":"direct-square","function":"x^2","seed":42,"interval":{"lower":-1.0,"upper":1.0}}"#,
                        r#"{"answer":"2x"}"#,
                        "Verified",
                        r#"{"status":"verified","evidence":{"validPoints":20}}"#,
                        "2026-12-20T00:00:00.000Z",
                    ],
                )?;
                connection.execute(
                    "INSERT INTO attempts \
                     (id, concept_id, exercise, answer, verdict, evidence, hint_level, error_ids, created_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, NULL, ?7)",
                    params![
                        2_i64,
                        "product-rule",
                        r#"{"id":"product-x-sin-x","function":"x*sin(x)","seed":42,"interval":{"lower":-1.0,"upper":1.0}}"#,
                        r#"{"u":"x","v":"sin(x)","uPrime":"2","vPrime":"cos(x)","result":"sin(x) + x*cos(x)"}"#,
                        "Incorrect",
                        r#"{"status":"incorrect","stage":"uDerivative"}"#,
                        "2026-12-20T00:01:00.000Z",
                    ],
                )?;
                Ok(())
            })
            .expect("seed legacy attempts");
    }

    let reopened = Database::open(&path).expect("reopen legacy database");
    assert_eq!(row_count(&reopened, "attempts"), 2);
    assert_eq!(row_count(&reopened, "mastery"), 0);
    assert_eq!(row_count(&reopened, "mastery_events"), 0);

    let legacy_before = reopened
        .with_connection(|connection| {
            let mut statement = connection.prepare(
                "SELECT id, concept_id, exercise, answer, verdict, evidence, hint_level, \
                     error_ids, created_at FROM attempts ORDER BY id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, String>(8)?,
                ))
            })?;
            rows.collect::<Result<Vec<_>, _>>()
        })
        .expect("legacy rows before");

    let new_attempt =
        submit_practice_answer(&reopened, &catalog, "direct-square", &direct_answer("2x"))
            .expect("first eligible M4 attempt");
    assert_eq!(new_attempt.attempt_id, 3);
    assert_eq!(row_count(&reopened, "attempts"), 3);
    assert_eq!(row_count(&reopened, "mastery"), 1);
    assert_eq!(row_count(&reopened, "mastery_events"), 1);
    assert_close(
        mastery_probability(&reopened, "power-rule").expect("new mastery"),
        291.0 / 410.0,
    );
    assert_eq!(mastery_probability(&reopened, "product-rule"), None);

    let events = event_rows(&reopened);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].attempt_id, 3);
    assert_eq!(events[0].prior, 0.3);
    assert_close(events[0].posterior, 291.0 / 410.0);
    assert_eq!(events[0].param_version, "bkt-v1");

    let legacy_after = reopened
        .with_connection(|connection| {
            let mut statement = connection.prepare(
                "SELECT id, concept_id, exercise, answer, verdict, evidence, hint_level, \
                     error_ids, created_at FROM attempts WHERE id IN (1, 2) ORDER BY id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, String>(8)?,
                ))
            })?;
            rows.collect::<Result<Vec<_>, _>>()
        })
        .expect("legacy rows after");
    assert_eq!(legacy_after, legacy_before);
}

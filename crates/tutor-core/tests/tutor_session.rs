use std::collections::BTreeMap;
use std::path::PathBuf;

use rusqlite::{OptionalExtension, params};
use serde_json::Value;
use tempfile::TempDir;
use tutor_core::db::Database;
use tutor_core::diagnose::InconclusiveReason;
use tutor_core::mastery::{BktParameters, Observation, update_mastery};
use tutor_core::practice::{built_in_catalog, submit_practice_answer};
use tutor_core::session::{
    ActiveProbe, TutorPhase, TutorSessionError, TutorSessionSnapshot, TutorVerdict, continue_tutor,
    localize_tutor_snapshot, restart_tutor_session, start_or_resume_tutor, submit_tutor_answer,
};
use tutor_core::tutor::{
    TutorAnswers, TutorCatalog, TutorGradingError, TutorItemSummary, TutorLanguage,
    built_in_tutor_catalog,
};

fn temporary_database() -> (TempDir, PathBuf) {
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("tutor.sqlite3");
    (directory, path)
}

fn answer(value: &str) -> TutorAnswers {
    [("answer".to_string(), value.to_string())]
        .into_iter()
        .collect()
}

fn product_answer(u: &str, v: &str, u_prime: &str, v_prime: &str, result: &str) -> TutorAnswers {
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

fn composition_answer(
    outer: &str,
    inner: &str,
    outer_prime: &str,
    inner_prime: &str,
    result: &str,
) -> TutorAnswers {
    [
        ("outer", outer),
        ("inner", inner),
        ("outerPrime", outer_prime),
        ("innerPrime", inner_prime),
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

fn set_mastery(database: &Database, pairs: &[(&str, f64)]) {
    database
        .with_connection(|connection| {
            for (concept_id, probability) in pairs {
                connection.execute(
                    "INSERT INTO mastery (concept_id, probability) VALUES (?1, ?2) \
                     ON CONFLICT(concept_id) DO UPDATE SET probability = excluded.probability",
                    params![concept_id, probability],
                )?;
            }
            Ok(())
        })
        .expect("seed mastery");
}

fn seed_mastery(
    database: &Database,
    catalog: &TutorCatalog,
    default_probability: f64,
    overrides: &[(&str, f64)],
) {
    let mut probabilities: BTreeMap<String, f64> = catalog
        .concepts()
        .iter()
        .map(|concept| (concept.id.clone(), default_probability))
        .collect();
    for (concept_id, probability) in overrides {
        probabilities.insert((*concept_id).to_string(), *probability);
    }
    let pairs: Vec<(&str, f64)> = probabilities
        .iter()
        .map(|(concept_id, probability)| (concept_id.as_str(), *probability))
        .collect();
    set_mastery(database, &pairs);
}

#[derive(Debug, Clone, PartialEq)]
struct SessionRow {
    id: i64,
    state: String,
    concept_id: Option<String>,
    item_id: Option<String>,
    wrong_count: i64,
    hint_level: i64,
    item_rotation: Option<String>,
    hypotheses: String,
    probe_records: String,
    active_probe: Option<String>,
    probe_count: i64,
    revision: i64,
    content_version: i64,
    reteach_decision: Option<String>,
}

fn session_row_by_id(database: &Database, session_id: i64) -> SessionRow {
    database
        .with_connection(|connection| {
            connection.query_row(
                "SELECT id, state, concept_id, item_id, wrong_count, hint_level, \
                        item_rotation, hypotheses, probe_records, active_probe, probe_count, \
                        revision, content_version, reteach_decision \
                 FROM sessions WHERE id = ?1",
                [session_id],
                |row| {
                    Ok(SessionRow {
                        id: row.get(0)?,
                        state: row.get(1)?,
                        concept_id: row.get(2)?,
                        item_id: row.get(3)?,
                        wrong_count: row.get(4)?,
                        hint_level: row.get(5)?,
                        item_rotation: row.get(6)?,
                        hypotheses: row.get(7)?,
                        probe_records: row.get(8)?,
                        active_probe: row.get(9)?,
                        probe_count: row.get(10)?,
                        revision: row.get(11)?,
                        content_version: row.get(12)?,
                        reteach_decision: row.get(13)?,
                    })
                },
            )
        })
        .expect("session row")
}

fn latest_session_row(database: &Database) -> SessionRow {
    database
        .with_connection(|connection| {
            connection.query_row(
                "SELECT id, state, concept_id, item_id, wrong_count, hint_level, \
                        item_rotation, hypotheses, probe_records, active_probe, probe_count, \
                        revision, content_version, reteach_decision \
                 FROM sessions ORDER BY id DESC LIMIT 1",
                [],
                |row| {
                    Ok(SessionRow {
                        id: row.get(0)?,
                        state: row.get(1)?,
                        concept_id: row.get(2)?,
                        item_id: row.get(3)?,
                        wrong_count: row.get(4)?,
                        hint_level: row.get(5)?,
                        item_rotation: row.get(6)?,
                        hypotheses: row.get(7)?,
                        probe_records: row.get(8)?,
                        active_probe: row.get(9)?,
                        probe_count: row.get(10)?,
                        revision: row.get(11)?,
                        content_version: row.get(12)?,
                        reteach_decision: row.get(13)?,
                    })
                },
            )
        })
        .expect("latest session row")
}

#[derive(Debug, Clone, PartialEq)]
struct AttemptRow {
    id: i64,
    concept_id: String,
    verdict: String,
    hint_level: i64,
    error_ids: Option<String>,
    exercise: String,
}

fn attempt_rows(database: &Database) -> Vec<AttemptRow> {
    database
        .with_connection(|connection| {
            let mut statement = connection.prepare(
                "SELECT id, concept_id, verdict, hint_level, error_ids, exercise \
                 FROM attempts ORDER BY id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok(AttemptRow {
                    id: row.get(0)?,
                    concept_id: row.get(1)?,
                    verdict: row.get(2)?,
                    hint_level: row.get(3)?,
                    error_ids: row.get(4)?,
                    exercise: row.get(5)?,
                })
            })?;
            rows.collect()
        })
        .expect("attempt rows")
}

#[derive(Debug, Clone, PartialEq)]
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
        .expect("event rows")
}

#[test]
fn localized_projection_changes_only_visible_strings_and_keeps_canonical_attempts() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");
    let item = catalog
        .get("algebra-expand-square")
        .expect("first algebra item");
    let database = Database::open(&path).expect("open database");

    let english_start = start_or_resume_tutor(&database, &catalog).expect("english start");
    let vietnamese_start =
        localize_tutor_snapshot(&catalog, &english_start, TutorLanguage::Vietnamese);
    assert_eq!(english_start.content_version, 1);
    assert_eq!(vietnamese_start.content_version, 1);
    assert_eq!(vietnamese_start.session_id, english_start.session_id);
    assert_eq!(vietnamese_start.revision, english_start.revision);
    assert_eq!(vietnamese_start.phase, english_start.phase);
    assert_eq!(
        vietnamese_start.item.as_ref().map(|i| i.id.as_str()),
        Some(item.id.as_str())
    );
    let english_summary = english_start.item.as_ref().expect("english summary");
    let vietnamese_summary = vietnamese_start.item.as_ref().expect("vietnamese summary");
    assert_eq!(english_summary.title, item.title);
    assert_eq!(english_summary.prompt, item.prompt);
    assert_eq!(vietnamese_summary.title, item.vi.title);
    assert_eq!(vietnamese_summary.prompt, item.vi.prompt);
    assert_eq!(vietnamese_summary.concept_name, item.concept_name_vi);
    assert_eq!(english_summary.concept_name, item.concept_name);
    assert_eq!(
        english_summary.answer_fields,
        vietnamese_summary.answer_fields
    );
    assert!(english_start.hint.is_none());
    assert!(vietnamese_start.hint.is_none());
    assert!(vietnamese_start.reteach.is_none());

    let start_json = serde_json::to_string(&vietnamese_start).expect("vietnamese start json");
    for hidden in [
        "grading",
        "target",
        "hints",
        "workedExample",
        "ruleReminder",
        "guidingQuestion",
        item.vi.hints.guiding_question.as_str(),
        item.vi.hints.rule_reminder.as_str(),
        item.vi.worked_example.title.as_str(),
        item.vi.worked_example.answer.as_str(),
    ] {
        assert!(
            !start_json.contains(hidden),
            "start snapshot leaked {hidden}"
        );
    }

    let wrong = answer("x^2 + 2*x + 4");
    let first_en = submit_tutor_answer(
        &database,
        &catalog,
        english_start.session_id,
        english_start.revision,
        &wrong,
    )
    .expect("first wrong");
    let first_vi = localize_tutor_snapshot(&catalog, &first_en.session, TutorLanguage::Vietnamese);
    let first_hint = first_vi.hint.as_ref().expect("localized guiding hint");
    assert_eq!(first_hint.source, tutor_core::TutorHintSource::Prepared);
    assert_eq!(first_hint.text, item.vi.hints.guiding_question);
    let first_json = serde_json::to_string(&first_vi).expect("vietnamese first json");
    assert!(!first_json.contains(&item.vi.hints.rule_reminder));
    assert!(!first_json.contains("workedExample"));
    assert!(!first_json.contains(&item.vi.worked_example.answer));

    let second_en = submit_tutor_answer(
        &database,
        &catalog,
        english_start.session_id,
        first_en.session.revision,
        &wrong,
    )
    .expect("second wrong");
    let second_vi =
        localize_tutor_snapshot(&catalog, &second_en.session, TutorLanguage::Vietnamese);
    assert_eq!(
        second_vi.hint.as_ref().map(|hint| hint.text.as_str()),
        Some(item.vi.hints.rule_reminder.as_str())
    );

    let third_en = submit_tutor_answer(
        &database,
        &catalog,
        english_start.session_id,
        second_en.session.revision,
        &wrong,
    )
    .expect("third wrong");
    assert_eq!(third_en.session.phase, TutorPhase::Reteach);
    assert_eq!(
        third_en
            .session
            .reteach
            .as_ref()
            .map(|reteach| &reteach.worked_example),
        Some(&item.worked_example),
        "canonical English snapshot and attempts remain English"
    );
    let third_vi = localize_tutor_snapshot(&catalog, &third_en.session, TutorLanguage::Vietnamese);
    assert_eq!(third_vi.phase, TutorPhase::Reteach);
    let reteach = third_vi.reteach.as_ref().expect("localized reteach");
    assert_eq!(reteach.concept_id, "algebraic-manipulation");
    assert_eq!(reteach.concept_name, item.concept_name_vi);
    assert_eq!(reteach.worked_example, item.vi.worked_example);
    assert_eq!(reteach.uncertainty, Some(InconclusiveReason::NoHypotheses));
    let third_value = serde_json::to_value(&third_vi).expect("localized reteach json");
    for key in [
        "target",
        "grading",
        "hypotheses",
        "probeRecords",
        "reteachDecision",
    ] {
        assert!(
            third_value.get(key).is_none(),
            "reteach snapshot leaked {key}"
        );
    }

    let canonical_exercise = serde_json::to_string(&item.summary()).expect("canonical summary");
    let attempts = attempt_rows(&database);
    assert_eq!(attempts.len(), 3);
    for attempt in &attempts {
        assert_eq!(attempt.exercise, canonical_exercise);
        assert!(!attempt.exercise.contains(&item.vi.title));
        assert!(!attempt.exercise.contains(&item.vi.prompt));
    }
    assert_eq!(row_count(&database, "mastery_events"), 3);
}

#[test]
fn start_commits_safe_snapshot_and_resume_after_reopen() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");

    let snapshot = {
        let database = Database::open(&path).expect("open database");
        let snapshot = start_or_resume_tutor(&database, &catalog).expect("start session");
        assert_eq!(
            snapshot,
            TutorSessionSnapshot {
                session_id: 1,
                revision: 1,
                content_version: 1,
                phase: TutorPhase::Present,
                concept_id: Some("algebraic-manipulation".to_string()),
                item: Some(TutorItemSummary {
                    id: "algebra-expand-square".to_string(),
                    concept_id: "algebraic-manipulation".to_string(),
                    concept_name: "Algebraic manipulation".to_string(),
                    title: "Expand a binomial square".to_string(),
                    prompt: "Simplify (x + 2)^2.".to_string(),
                    answer_fields: vec!["answer".to_string()],
                }),
                hint_level: 0,
                wrong_count: 0,
                probe_count: 0,
                active_probe: None,
                hint: None,
                reteach: None,
            }
        );
        assert_eq!(
            start_or_resume_tutor(&database, &catalog).expect("resume same session"),
            snapshot
        );
        assert_eq!(row_count(&database, "sessions"), 1);

        let row = latest_session_row(&database);
        assert_eq!(row.id, 1);
        assert_eq!(row.state, "present");
        assert_eq!(row.concept_id.as_deref(), Some("algebraic-manipulation"));
        assert_eq!(row.item_id.as_deref(), Some("algebra-expand-square"));
        assert_eq!((row.wrong_count, row.hint_level), (0, 0));
        assert_eq!(row.item_rotation.as_deref(), Some("algebra-expand-square"));
        assert_eq!(row.hypotheses, "[]");
        assert_eq!(row.probe_records, "[]");
        assert_eq!(row.active_probe, None);
        assert_eq!(
            (row.probe_count, row.revision, row.content_version),
            (0, 1, 1)
        );

        let serialized = serde_json::to_value(&snapshot).expect("serialize snapshot");
        assert!(serialized["item"].get("grading").is_none());
        assert!(serialized["item"].get("target").is_none());
        assert!(serialized["item"].get("hints").is_none());
        assert!(serialized["item"].get("workedExample").is_none());
        assert!(serialized.get("hypotheses").is_none());
        assert!(serialized.get("probeRecords").is_none());
        assert!(serialized["reteach"].is_null());
        snapshot
    };

    let reopened = Database::open(&path).expect("reopen database");
    assert_eq!(
        start_or_resume_tutor(&reopened, &catalog).expect("resume after reopen"),
        snapshot
    );
    assert_eq!(row_count(&reopened, "sessions"), 1);
    assert_eq!(row_count(&reopened, "attempts"), 0);
}

#[test]
fn unverified_keeps_exercise_and_counters_without_mastery_update() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let snapshot = start_or_resume_tutor(&database, &catalog).expect("start");

    let submission = submit_tutor_answer(
        &database,
        &catalog,
        snapshot.session_id,
        snapshot.revision,
        &answer("x +"),
    )
    .expect("unverified submission");
    assert_eq!(submission.attempt_id, 1);
    match &submission.verdict {
        TutorVerdict::Unverified { field, .. } => {
            assert_eq!(field.as_deref(), Some("answer"));
        }
        other => panic!("expected Unverified, got {other:?}"),
    }
    assert_eq!(submission.session.revision, 2);
    assert_eq!(submission.session.phase, TutorPhase::Present);
    assert_eq!(
        submission
            .session
            .item
            .as_ref()
            .map(|item| item.id.as_str()),
        Some("algebra-expand-square")
    );
    assert_eq!(
        (
            submission.session.hint_level,
            submission.session.wrong_count
        ),
        (0, 0)
    );
    assert_eq!(row_count(&database, "attempts"), 1);
    assert_eq!(row_count(&database, "mastery"), 0);
    assert_eq!(row_count(&database, "mastery_events"), 0);
    let attempts = attempt_rows(&database);
    assert_eq!(attempts[0].verdict, "Unverified");
    assert_eq!(attempts[0].hint_level, 0);
    assert_eq!(attempts[0].error_ids, None);

    let resumed = {
        drop(database);
        let reopened = Database::open(&path).expect("reopen database");
        let resumed = start_or_resume_tutor(&reopened, &catalog).expect("resume");
        assert_eq!(resumed, submission.session);
        resumed
    };
    assert_eq!(resumed.revision, 2);
}

#[test]
fn incorrect_hints_and_third_incorrect_enter_inconclusive_reteach() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let parameters = BktParameters::approved_defaults();
    let wrong = answer("x^2 + 2*x + 4");

    let third_snapshot = {
        let database = Database::open(&path).expect("database");
        let start = start_or_resume_tutor(&database, &catalog).expect("start");
        let session_id = start.session_id;

        let first = submit_tutor_answer(&database, &catalog, session_id, start.revision, &wrong)
            .expect("first incorrect");
        assert!(matches!(first.verdict, TutorVerdict::Incorrect { .. }));
        assert_eq!(first.attempt_id, 1);
        assert_eq!(first.session.revision, 2);
        assert_eq!(first.session.hint_level, 1);
        assert_eq!(first.session.wrong_count, 1);
        assert_eq!(
            first.session.item.as_ref().map(|item| item.id.as_str()),
            Some("algebra-expand-square")
        );
        let first_posterior =
            update_mastery(parameters.prior, Observation::Incorrect, 0, &parameters)
                .expect("first BKT update")
                .posterior;
        assert_close(
            mastery_probability(&database, "algebraic-manipulation").expect("mastery"),
            first_posterior,
        );

        let unverified = submit_tutor_answer(
            &database,
            &catalog,
            session_id,
            first.session.revision,
            &answer("x +"),
        )
        .expect("unverified after hint");
        assert!(matches!(
            unverified.verdict,
            TutorVerdict::Unverified { .. }
        ));
        assert_eq!(unverified.session.revision, 3);
        assert_eq!(unverified.session.hint_level, 1);
        assert_eq!(unverified.session.wrong_count, 1);
        assert_eq!(row_count(&database, "mastery_events"), 1);
        assert_close(
            mastery_probability(&database, "algebraic-manipulation").expect("mastery"),
            first_posterior,
        );

        let second = submit_tutor_answer(
            &database,
            &catalog,
            session_id,
            unverified.session.revision,
            &wrong,
        )
        .expect("second incorrect");
        assert!(matches!(second.verdict, TutorVerdict::Incorrect { .. }));
        assert_eq!(second.session.revision, 4);
        assert_eq!(second.session.hint_level, 2);
        assert_eq!(second.session.wrong_count, 2);
        let second_posterior =
            update_mastery(first_posterior, Observation::Incorrect, 1, &parameters)
                .expect("second BKT update")
                .posterior;
        assert_close(
            mastery_probability(&database, "algebraic-manipulation").expect("mastery"),
            second_posterior,
        );

        let resumed = start_or_resume_tutor(&database, &catalog).expect("resume before third");
        assert_eq!(resumed, second.session);

        let third = submit_tutor_answer(&database, &catalog, session_id, resumed.revision, &wrong)
            .expect("third incorrect");
        assert!(matches!(third.verdict, TutorVerdict::Incorrect { .. }));
        assert_eq!(third.attempt_id, 4);
        assert_eq!(third.session.revision, 5);
        assert_eq!(third.session.phase, TutorPhase::Reteach);
        assert_eq!(third.session.item, None);
        assert_eq!(
            third.session.concept_id.as_deref(),
            Some("algebraic-manipulation")
        );
        assert_eq!(
            (third.session.hint_level, third.session.wrong_count),
            (0, 0)
        );
        assert_eq!(
            (
                third.session.probe_count,
                third.session.active_probe.clone()
            ),
            (0, None)
        );
        let reteach = third.session.reteach.as_ref().expect("reteach payload");
        assert_eq!(reteach.concept_id, "algebraic-manipulation");
        assert_eq!(reteach.concept_name, "Algebraic manipulation");
        assert_eq!(reteach.uncertainty, Some(InconclusiveReason::NoHypotheses));
        assert_eq!(
            reteach.worked_example,
            catalog
                .get("algebra-expand-square")
                .expect("first algebra item")
                .worked_example
        );
        assert!(reteach.worked_example.steps.len() >= 2);

        let third_posterior =
            update_mastery(second_posterior, Observation::Incorrect, 2, &parameters)
                .expect("third BKT update")
                .posterior;
        assert_close(
            mastery_probability(&database, "algebraic-manipulation").expect("mastery"),
            third_posterior,
        );
        let attempts = attempt_rows(&database);
        let attempt_summary: Vec<(i64, &str, i64, Option<&str>)> = attempts
            .iter()
            .map(|attempt| {
                (
                    attempt.id,
                    attempt.verdict.as_str(),
                    attempt.hint_level,
                    attempt.error_ids.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            attempt_summary,
            vec![
                (1, "Incorrect", 0, None),
                (2, "Unverified", 1, None),
                (3, "Incorrect", 1, None),
                (4, "Incorrect", 2, None),
            ]
        );
        let events = event_rows(&database);
        assert_eq!(
            events
                .iter()
                .map(|event| event.attempt_id)
                .collect::<Vec<_>>(),
            vec![1, 3, 4]
        );
        assert!(events.iter().all(|event| event.param_version == "bkt-v1"));

        let row = session_row_by_id(&database, session_id);
        assert_eq!(row.state, "reteach");
        assert_eq!(row.item_id, None);
        assert_eq!(row.concept_id.as_deref(), Some("algebraic-manipulation"));
        assert_eq!((row.wrong_count, row.hint_level), (0, 0));
        assert_eq!(row.hypotheses, "[]");
        assert_eq!(row.probe_records, "[]");
        assert_eq!(row.active_probe, None);
        assert_eq!(row.probe_count, 0);
        assert_eq!(row.item_rotation.as_deref(), Some("algebra-expand-square"));
        assert_eq!((row.revision, row.content_version), (5, 1));
        assert_eq!(
            row.reteach_decision.as_deref(),
            Some(r#"{"conceptId":"algebraic-manipulation","uncertainty":"noHypotheses"}"#)
        );
        third.session
    };

    let reopened = Database::open(&path).expect("reopen database");
    let resumed = start_or_resume_tutor(&reopened, &catalog).expect("resume reteach phase");
    assert_eq!(resumed, third_snapshot);
    assert_eq!(resumed.phase, TutorPhase::Reteach);
    let error = submit_tutor_answer(
        &reopened,
        &catalog,
        resumed.session_id,
        resumed.revision,
        &answer("x^2 + 4*x + 4"),
    )
    .expect_err("reteach phase requires continue_tutor");
    assert_eq!(error.code(), "TUTOR_INVALID_PHASE");
    assert_eq!(row_count(&reopened, "attempts"), 4);
    assert_eq!(latest_session_row(&reopened).revision, 5);
}

#[test]
fn third_incorrect_stores_answer_hypotheses_for_reviewed_practice_item() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    seed_mastery(
        &database,
        &catalog,
        0.95,
        &[("power-rule", 0.3), ("derivative-definition", 0.95)],
    );

    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    assert_eq!(
        start.item.as_ref().map(|item| item.id.as_str()),
        Some("direct-square")
    );
    assert_eq!(start.concept_id.as_deref(), Some("power-rule"));

    let first = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x"),
    )
    .expect("first incorrect");
    assert_eq!(first.session.hint_level, 1);
    let second = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        first.session.revision,
        &answer("x"),
    )
    .expect("second incorrect");
    assert_eq!(second.session.hint_level, 2);
    let third = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        second.session.revision,
        &answer("x"),
    )
    .expect("third incorrect");

    assert_eq!(third.session.phase, TutorPhase::Diagnosis);
    assert_eq!(third.session.revision, 4);
    assert_eq!(third.session.probe_count, 0);
    assert_eq!(
        third.session.active_probe,
        Some(ActiveProbe {
            concept_id: "power-rule".to_string(),
            item_id: "power-cube".to_string(),
        })
    );
    assert_eq!(
        third.session.item.as_ref().map(|item| item.id.as_str()),
        Some("power-cube")
    );
    assert_eq!(third.session.concept_id.as_deref(), Some("power-rule"));
    assert_eq!(third.session.reteach, None);
    let attempts = attempt_rows(&database);
    assert_eq!(attempts.len(), 3);
    assert!(
        attempts
            .iter()
            .all(|attempt| attempt.error_ids.as_deref() == Some("[\"E4\"]"))
    );
    let row = session_row_by_id(&database, start.session_id);
    assert_eq!(row.state, "diagnosis");
    assert_eq!(row.item_id.as_deref(), Some("power-cube"));
    assert_eq!(row.concept_id.as_deref(), Some("power-rule"));
    assert_eq!(
        row.hypotheses,
        r#"[{"errorId":"E4","conceptId":"power-rule"}]"#
    );
    assert_eq!(row.probe_records, "[]");
    assert_eq!(
        row.active_probe.as_deref(),
        Some(r#"{"conceptId":"power-rule","itemId":"power-cube"}"#)
    );
    assert_eq!(row.probe_count, 0);
    assert_eq!(row.item_rotation.as_deref(), Some("power-cube"));
}

#[test]
fn correct_applies_hint_aware_bkt_rotates_items_and_resumes() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let parameters = BktParameters::approved_defaults();

    let (snapshot, final_snapshot) = {
        let database = Database::open(&path).expect("database");
        let start = start_or_resume_tutor(&database, &catalog).expect("start");

        let first = submit_tutor_answer(
            &database,
            &catalog,
            start.session_id,
            start.revision,
            &answer("x^2 + 4*x + 4"),
        )
        .expect("first correct");
        assert!(matches!(first.verdict, TutorVerdict::Verified { .. }));
        let first_posterior =
            update_mastery(parameters.prior, Observation::Correct, 0, &parameters)
                .expect("first BKT update")
                .posterior;
        assert_close(
            mastery_probability(&database, "algebraic-manipulation").expect("mastery"),
            first_posterior,
        );
        assert_eq!(first.session.revision, 2);
        assert_eq!(first.session.hint_level, 0);
        assert_eq!(first.session.wrong_count, 0);
        assert_eq!(
            first.session.item.as_ref().map(|item| item.id.as_str()),
            Some("algebra-factor-difference")
        );
        assert_eq!(
            first.session.concept_id.as_deref(),
            Some("algebraic-manipulation")
        );

        let wrong = submit_tutor_answer(
            &database,
            &catalog,
            start.session_id,
            first.session.revision,
            &answer("x - 3"),
        )
        .expect("wrong after rotation");
        assert!(matches!(wrong.verdict, TutorVerdict::Incorrect { .. }));
        assert_eq!(wrong.session.hint_level, 1);
        assert_eq!(wrong.session.wrong_count, 1);
        let after_wrong = update_mastery(first_posterior, Observation::Incorrect, 0, &parameters)
            .expect("wrong BKT update")
            .posterior;
        assert_close(
            mastery_probability(&database, "algebraic-manipulation").expect("mastery"),
            after_wrong,
        );

        let hinted_correct = submit_tutor_answer(
            &database,
            &catalog,
            start.session_id,
            wrong.session.revision,
            &answer("x + 3"),
        )
        .expect("hinted correct");
        assert!(matches!(
            hinted_correct.verdict,
            TutorVerdict::Verified { .. }
        ));
        assert_eq!(hinted_correct.attempt_id, 3);
        let hinted_posterior = update_mastery(after_wrong, Observation::Correct, 1, &parameters)
            .expect("hinted BKT update")
            .posterior;
        assert_close(
            mastery_probability(&database, "algebraic-manipulation").expect("mastery"),
            hinted_posterior,
        );
        assert!(
            (hinted_posterior - 1.0).abs() > 0.5,
            "hinted correct must not get unhinted evidence"
        );
        assert_eq!(hinted_correct.session.revision, 4);
        assert_eq!(hinted_correct.session.hint_level, 0);
        assert_eq!(hinted_correct.session.wrong_count, 0);
        assert_eq!(
            hinted_correct
                .session
                .item
                .as_ref()
                .map(|item| item.id.as_str()),
            Some("algebra-expand-square")
        );
        assert_eq!(hinted_correct.attempt_id, 3);

        let attempts = attempt_rows(&database);
        assert_eq!(
            attempts
                .iter()
                .map(|attempt| (attempt.id, attempt.verdict.as_str(), attempt.hint_level))
                .collect::<Vec<_>>(),
            vec![(1, "Verified", 0), (2, "Incorrect", 0), (3, "Verified", 1),]
        );
        let events = event_rows(&database);
        assert_eq!(
            events
                .iter()
                .map(|event| event.attempt_id)
                .collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert_close(events[0].prior, 0.3);
        assert_close(events[0].posterior, first_posterior);
        assert_close(events[1].prior, first_posterior);
        assert_close(events[1].posterior, after_wrong);
        assert_close(events[2].prior, after_wrong);
        assert_close(events[2].posterior, hinted_posterior);
        assert!(events.iter().all(|event| event.param_version == "bkt-v1"));
        (first.session, hinted_correct.session)
    };

    assert_ne!(snapshot.item, final_snapshot.item);
    let reopened = Database::open(&path).expect("reopen database");
    assert_eq!(
        start_or_resume_tutor(&reopened, &catalog).expect("resume after reopen"),
        final_snapshot
    );
}

#[test]
fn completion_starts_or_enters_complete_phase_and_resumes() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let database = Database::open(&path).expect("database");

    seed_mastery(&database, &catalog, 0.95, &[]);
    let complete = start_or_resume_tutor(&database, &catalog).expect("complete start");
    assert_eq!(complete.phase, TutorPhase::Complete);
    assert_eq!(complete.revision, 1);
    assert_eq!(complete.content_version, 1);
    assert_eq!(complete.concept_id, None);
    assert_eq!(complete.item, None);
    assert_eq!((complete.hint_level, complete.wrong_count), (0, 0));
    let row = latest_session_row(&database);
    assert_eq!(row.state, "complete");
    assert_eq!(row.concept_id, None);
    assert_eq!(row.item_id, None);
    assert_eq!(row.item_rotation, None);
    assert_eq!((row.revision, row.content_version), (1, 1));

    let (complete_path, _complete_dir) = {
        let directory = tempfile::tempdir().expect("second temp directory");
        (directory.path().join("complete.sqlite3"), directory)
    };
    let complete_database = Database::open(&complete_path).expect("second database");
    seed_mastery(
        &complete_database,
        &catalog,
        0.95,
        &[("algebraic-manipulation", 0.94)],
    );
    let started = start_or_resume_tutor(&complete_database, &catalog).expect("start near complete");
    assert_eq!(started.phase, TutorPhase::Present);
    assert_eq!(
        started.item.as_ref().map(|item| item.id.as_str()),
        Some("algebra-expand-square")
    );

    let submitted = submit_tutor_answer(
        &complete_database,
        &catalog,
        started.session_id,
        started.revision,
        &answer("x^2 + 4*x + 4"),
    )
    .expect("final correct");
    assert_eq!(submitted.session.phase, TutorPhase::Complete);
    assert_eq!(submitted.session.item, None);
    assert_eq!(submitted.session.concept_id, None);
    assert_eq!(submitted.session.revision, 2);
    let parameters = BktParameters::approved_defaults();
    let expected = update_mastery(0.94, Observation::Correct, 0, &parameters)
        .expect("final BKT update")
        .posterior;
    assert_close(
        mastery_probability(&complete_database, "algebraic-manipulation").expect("mastery"),
        expected,
    );
    assert_eq!(row_count(&complete_database, "mastery_events"), 1);

    drop(database);
    let reopened = Database::open(&path).expect("reopen complete database");
    assert_eq!(
        start_or_resume_tutor(&reopened, &catalog).expect("resume complete"),
        complete
    );
    drop(complete_database);
    let reopened_complete = Database::open(&complete_path).expect("reopen second database");
    assert_eq!(
        start_or_resume_tutor(&reopened_complete, &catalog).expect("resume complete after answer"),
        submitted.session
    );
}

#[test]
fn stale_and_duplicate_submissions_reject_before_writing() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let start = start_or_resume_tutor(&database, &catalog).expect("start");

    let first = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x^2 + 4*x + 4"),
    )
    .expect("first correct");
    let attempts_before = attempt_rows(&database);
    let events_before = event_rows(&database);
    let session_before = session_row_by_id(&database, start.session_id);

    let duplicate = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x^2 + 4*x + 4"),
    )
    .expect_err("duplicate submission with old revision");
    match duplicate {
        TutorSessionError::StaleRevision {
            session_id,
            stored_revision,
            submitted_revision,
        } => {
            assert_eq!(session_id, start.session_id);
            assert_eq!(stored_revision, first.session.revision);
            assert_eq!(submitted_revision, start.revision);
        }
        other => panic!("expected StaleRevision, got {other:?}"),
    }
    let stale = submit_tutor_answer(&database, &catalog, start.session_id, 0, &answer("x + 3"))
        .expect_err("stale lower revision");
    assert_eq!(stale.code(), "TUTOR_STALE_REVISION");

    let unknown = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id + 999,
        1,
        &answer("x + 3"),
    )
    .expect_err("unknown session");
    assert_eq!(unknown.code(), "TUTOR_SESSION_NOT_FOUND");

    let invalid = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        first.session.revision,
        &TutorAnswers::new(),
    )
    .expect_err("missing answer field");
    assert!(matches!(
        invalid,
        TutorSessionError::InvalidSubmission(TutorGradingError::MalformedRequest(_))
    ));
    assert_eq!(invalid.code(), "INVALID_TUTOR_REQUEST");

    assert_eq!(attempt_rows(&database), attempts_before);
    assert_eq!(event_rows(&database), events_before);
    assert_eq!(
        session_row_by_id(&database, start.session_id),
        session_before
    );
    assert_eq!(row_count(&database, "mastery"), 1);
}

#[test]
fn failed_saves_roll_back_all_rows_and_allow_draft_retry() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let parameters = BktParameters::approved_defaults();
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    let initial_session = session_row_by_id(&database, start.session_id);

    database
        .with_connection(|connection| {
            connection.execute_batch(
                "CREATE TRIGGER fail_session_update BEFORE UPDATE ON sessions \
                 BEGIN SELECT RAISE(ABORT, 'forced session failure'); END;",
            )
        })
        .expect("create failing session trigger");
    let failed = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x^2 + 4*x + 4"),
    )
    .expect_err("session update failure must roll back everything");
    assert!(matches!(failed, TutorSessionError::Storage(_)));
    assert_eq!(row_count(&database, "attempts"), 0);
    assert_eq!(row_count(&database, "mastery"), 0);
    assert_eq!(row_count(&database, "mastery_events"), 0);
    assert_eq!(
        session_row_by_id(&database, start.session_id),
        initial_session
    );
    let resumed = start_or_resume_tutor(&database, &catalog).expect("resume after failed save");
    assert_eq!(resumed, start);

    database
        .with_connection(|connection| connection.execute_batch("DROP TRIGGER fail_session_update;"))
        .expect("drop session trigger");
    let retried = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x^2 + 4*x + 4"),
    )
    .expect("retry same draft and revision");
    assert_eq!(retried.attempt_id, 1);
    assert_eq!(retried.session.revision, 2);
    assert_eq!(
        retried.session.item.as_ref().map(|item| item.id.as_str()),
        Some("algebra-factor-difference")
    );
    let first_posterior = update_mastery(parameters.prior, Observation::Correct, 0, &parameters)
        .expect("first BKT update")
        .posterior;
    assert_close(
        mastery_probability(&database, "algebraic-manipulation").expect("mastery"),
        first_posterior,
    );
    let session_after_first = session_row_by_id(&database, start.session_id);
    let mastery_count_after_first = row_count(&database, "mastery");
    assert_eq!(mastery_count_after_first, 1);

    database
        .with_connection(|connection| {
            connection.execute_batch(
                "CREATE TRIGGER fail_mastery_events BEFORE INSERT ON mastery_events \
                 BEGIN SELECT RAISE(ABORT, 'forced event failure'); END;",
            )
        })
        .expect("create failing event trigger");
    let failed_second = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        retried.session.revision,
        &answer("x - 3"),
    )
    .expect_err("event insert failure must roll back attempt and mastery");
    assert!(matches!(failed_second, TutorSessionError::Storage(_)));
    assert_eq!(row_count(&database, "attempts"), 1);
    assert_eq!(row_count(&database, "mastery"), 1);
    assert_eq!(row_count(&database, "mastery_events"), 1);
    assert_close(
        mastery_probability(&database, "algebraic-manipulation").expect("unchanged mastery"),
        first_posterior,
    );
    assert_eq!(
        session_row_by_id(&database, start.session_id),
        session_after_first
    );
    assert_eq!(
        start_or_resume_tutor(&database, &catalog).expect("resume after second failure"),
        retried.session
    );

    database
        .with_connection(|connection| connection.execute_batch("DROP TRIGGER fail_mastery_events;"))
        .expect("drop event trigger");
    let recovered = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        retried.session.revision,
        &answer("x - 3"),
    )
    .expect("retry second draft after failure");
    assert_eq!(recovered.attempt_id, 2);
    assert_eq!(recovered.session.revision, 3);
    assert_eq!(recovered.session.hint_level, 1);
    assert_eq!(recovered.session.wrong_count, 1);
    assert_eq!(row_count(&database, "attempts"), 2);
    assert_eq!(row_count(&database, "mastery_events"), 2);
}

#[test]
fn content_mismatch_requires_explicit_restart_preserving_learning_history() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let (old_session_id, new_snapshot) = {
        let database = Database::open(&path).expect("database");
        let start = start_or_resume_tutor(&database, &catalog).expect("start");
        let first = submit_tutor_answer(
            &database,
            &catalog,
            start.session_id,
            start.revision,
            &answer("x^2 + 4*x + 4"),
        )
        .expect("first correct");
        assert_eq!(first.session.revision, 2);

        database
            .with_connection(|connection| {
                connection.execute(
                    "UPDATE sessions SET content_version = 999 WHERE id = ?1",
                    [start.session_id],
                )?;
                Ok(())
            })
            .expect("simulate incompatible stored content version");
        let before = session_row_by_id(&database, start.session_id);

        let mismatch = start_or_resume_tutor(&database, &catalog).expect_err("content mismatch");
        match mismatch {
            TutorSessionError::ContentVersionMismatch {
                session_id,
                stored_version,
                catalog_version,
            } => {
                assert_eq!(session_id, start.session_id);
                assert_eq!(stored_version, 999);
                assert_eq!(catalog_version, 1);
            }
            other => panic!("expected ContentVersionMismatch, got {other:?}"),
        }
        let submit_mismatch =
            submit_tutor_answer(&database, &catalog, start.session_id, 2, &answer("x + 3"))
                .expect_err("mismatched content also rejects submissions");
        assert_eq!(submit_mismatch.code(), "TUTOR_CONTENT_VERSION_MISMATCH");
        assert_eq!(session_row_by_id(&database, start.session_id), before);
        assert_eq!(row_count(&database, "attempts"), 1);
        assert_eq!(row_count(&database, "mastery"), 1);
        assert_eq!(row_count(&database, "mastery_events"), 1);

        let restarted = restart_tutor_session(&database, &catalog).expect("explicit restart");
        assert!(restarted.session_id > start.session_id);
        assert_eq!(restarted.revision, 1);
        assert_eq!(restarted.content_version, 1);
        assert_eq!(restarted.phase, TutorPhase::Present);
        assert_eq!(
            restarted.item.as_ref().map(|item| item.id.as_str()),
            Some("algebra-expand-square")
        );
        assert_eq!(
            restarted.concept_id.as_deref(),
            Some("algebraic-manipulation")
        );
        assert_eq!(row_count(&database, "sessions"), 2);
        assert_eq!(row_count(&database, "attempts"), 1);
        assert_eq!(row_count(&database, "mastery"), 1);
        assert_eq!(row_count(&database, "mastery_events"), 1);
        assert_eq!(
            session_row_by_id(&database, start.session_id),
            before,
            "old session row must be preserved"
        );
        assert_eq!(
            start_or_resume_tutor(&database, &catalog).expect("resume restarted session"),
            restarted
        );
        let inactive =
            submit_tutor_answer(&database, &catalog, start.session_id, 2, &answer("x + 3"))
                .expect_err("superseded session must not accept submissions");
        assert_eq!(inactive.code(), "TUTOR_SESSION_INACTIVE");
        assert_eq!(row_count(&database, "attempts"), 1);
        assert_eq!(row_count(&database, "mastery"), 1);
        assert_eq!(row_count(&database, "mastery_events"), 1);
        assert_eq!(session_row_by_id(&database, start.session_id), before);
        (start.session_id, restarted)
    };

    let reopened = Database::open(&path).expect("reopen database");
    let resumed = start_or_resume_tutor(&reopened, &catalog).expect("resume after restart");
    assert_eq!(resumed, new_snapshot);
    assert!(resumed.session_id > old_session_id);
    assert_eq!(row_count(&reopened, "attempts"), 1);
    assert_eq!(row_count(&reopened, "mastery"), 1);
    assert_eq!(row_count(&reopened, "mastery_events"), 1);
}

fn json_has_key(value: &Value, key: &str) -> bool {
    match value {
        Value::Object(object) => {
            object.contains_key(key) || object.values().any(|child| json_has_key(child, key))
        }
        Value::Array(array) => array.iter().any(|child| json_has_key(child, key)),
        _ => false,
    }
}

fn attempt_evidence(database: &Database, attempt_id: i64) -> Value {
    let text: String = database
        .with_connection(|connection| {
            connection.query_row(
                "SELECT evidence FROM attempts WHERE id = ?1",
                [attempt_id],
                |row| row.get(0),
            )
        })
        .expect("attempt evidence");
    serde_json::from_str(&text).expect("evidence JSON")
}

#[test]
fn tutor_incorrect_submission_redacts_expected_counterexample_from_public_json() {
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let mut findings = Vec::new();
    for (concept_id, item_id, expected) in [
        ("limits-and-continuity", "limit-removable-hole", 4.0),
        ("implicit-differentiation", "implicit-circle-slope", -0.75),
    ] {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("database");
        seed_mastery(&database, &catalog, 0.95, &[(concept_id, 0.3)]);
        let start = start_or_resume_tutor(&database, &catalog).expect("start");
        if start.item.as_ref().map(|item| item.id.as_str()) != Some(item_id) {
            findings.push(format!("{item_id} was not selected"));
            continue;
        }
        let submission = submit_tutor_answer(
            &database,
            &catalog,
            start.session_id,
            start.revision,
            &answer("0"),
        )
        .expect("incorrect scalar submission");
        let serialized = serde_json::to_value(&submission).expect("serialize submission");
        if serialized["verdict"]["status"] != "incorrect" {
            findings.push(format!(
                "{item_id} status changed: {}",
                serialized["verdict"]
            ));
        }
        if serialized["verdict"].get("evidence").is_some() {
            findings.push(format!(
                "{item_id} serialized verdict includes evidence: {}",
                serialized["verdict"]
            ));
        }
        if json_has_key(&serialized, "expected") {
            findings.push(format!(
                "{item_id} serialized submission includes expected: {}",
                serialized["verdict"]
            ));
        }
        let evidence = attempt_evidence(&database, submission.attempt_id);
        if evidence["status"] != "incorrect" {
            findings.push(format!(
                "{item_id} SQLite evidence status changed: {evidence}"
            ));
        }
        let stored_expected = evidence["evidence"]["expected"].as_f64();
        if stored_expected != Some(expected) {
            findings.push(format!(
                "{item_id} SQLite evidence lost expected {expected}: {evidence}"
            ));
        }
    }
    assert!(
        findings.is_empty(),
        "tutor submission public disclosure regression: {}",
        findings.join("; ")
    );
}

#[test]
fn tutor_unverified_submission_preserves_actionable_field_feedback() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    seed_mastery(&database, &catalog, 0.95, &[("limits-and-continuity", 0.3)]);
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    assert_eq!(
        start.item.as_ref().map(|item| item.id.as_str()),
        Some("limit-removable-hole")
    );
    let submission = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x"),
    )
    .expect("scalar variable answer");
    let serialized = serde_json::to_value(&submission).expect("serialize submission");
    assert_eq!(serialized["verdict"]["status"], "unverified");
    assert_eq!(serialized["verdict"]["field"], "answer");
    let message = serialized["verdict"]["message"]
        .as_str()
        .expect("verdict message");
    let lower = message.to_ascii_lowercase();
    assert!(lower.contains("numeric") && lower.contains("variable"));
    assert!(!json_has_key(&serialized, "expected"));
    let evidence = attempt_evidence(&database, submission.attempt_id);
    assert_eq!(evidence["status"], "unverified");
    assert_eq!(evidence["field"], "answer");
}

#[test]
fn practice_submission_keeps_full_counterexample_evidence() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_catalog().expect("practice catalog");
    let submission = submit_practice_answer(&database, &catalog, "direct-square", &answer("x"))
        .expect("incorrect practice submission");
    let serialized = serde_json::to_value(&submission).expect("serialize practice submission");
    assert_eq!(serialized["verdict"]["status"], "incorrect");
    assert!(serialized["verdict"]["evidence"]["expected"].is_number());
    let evidence = attempt_evidence(&database, submission.attempt_id);
    assert_eq!(evidence["status"], "incorrect");
    assert!(evidence["evidence"]["expected"].is_number());
}

#[test]
fn third_incorrect_without_hypotheses_reteaches_original_skill_and_continue_resets() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let wrong = answer("x^2 + 2*x + 4");
    let session_id;
    let third_snapshot;
    {
        let database = Database::open(&path).expect("database");
        let start = start_or_resume_tutor(&database, &catalog).expect("start");
        session_id = start.session_id;
        let mut revision = start.revision;
        let mut last = None;
        for _ in 0..3 {
            let submission = submit_tutor_answer(&database, &catalog, session_id, revision, &wrong)
                .expect("incorrect attempt");
            assert!(matches!(submission.verdict, TutorVerdict::Incorrect { .. }));
            revision = submission.session.revision;
            last = Some(submission.session);
        }
        third_snapshot = last.expect("third incorrect snapshot");
        assert_eq!(third_snapshot.phase, TutorPhase::Reteach);
        assert_eq!(third_snapshot.item, None);
        assert_eq!(third_snapshot.revision, 4);
        assert_eq!(
            third_snapshot.concept_id.as_deref(),
            Some("algebraic-manipulation")
        );
        assert_eq!(
            (third_snapshot.hint_level, third_snapshot.wrong_count),
            (0, 0)
        );
        assert_eq!(third_snapshot.active_probe, None);
        assert_eq!(third_snapshot.probe_count, 0);
        let reteach = third_snapshot.reteach.as_ref().expect("reteach payload");
        assert_eq!(reteach.concept_id, "algebraic-manipulation");
        assert_eq!(reteach.concept_name, "Algebraic manipulation");
        assert_eq!(reteach.uncertainty, Some(InconclusiveReason::NoHypotheses));
        assert_eq!(
            reteach.worked_example,
            catalog
                .get("algebra-expand-square")
                .expect("first algebra item")
                .worked_example
        );
        assert!(reteach.worked_example.steps.len() >= 2);

        let serialized = serde_json::to_value(&third_snapshot).expect("serialize reteach snapshot");
        assert_eq!(serialized["phase"], "reteach");
        assert_eq!(serialized["reteach"]["conceptId"], "algebraic-manipulation");
        assert_eq!(serialized["reteach"]["uncertainty"], "noHypotheses");
        assert!(
            serialized["reteach"]["workedExample"]["steps"]
                .as_array()
                .is_some_and(|steps| steps.len() >= 2)
        );
        assert!(serialized.get("hypotheses").is_none());
        assert!(serialized.get("probeRecords").is_none());
        assert!(serialized["reteach"].get("hints").is_none());

        let row = session_row_by_id(&database, session_id);
        assert_eq!(row.state, "reteach");
        assert_eq!(row.item_id, None);
        assert_eq!(row.concept_id.as_deref(), Some("algebraic-manipulation"));
        assert_eq!(row.hypotheses, "[]");
        assert_eq!(row.probe_records, "[]");
        assert_eq!(row.active_probe, None);
        assert_eq!(row.probe_count, 0);
        assert_eq!((row.revision, row.content_version), (4, 1));
        assert_eq!(
            row.reteach_decision.as_deref(),
            Some(r#"{"conceptId":"algebraic-manipulation","uncertainty":"noHypotheses"}"#)
        );
        assert_eq!(row_count(&database, "attempts"), 3);
        assert_eq!(row_count(&database, "mastery_events"), 3);
    }

    let database = Database::open(&path).expect("reopen database");
    let resumed = start_or_resume_tutor(&database, &catalog).expect("resume reteach");
    assert_eq!(resumed, third_snapshot);
    let stale = continue_tutor(&database, &catalog, session_id, 3)
        .expect_err("stale continue revision must reject");
    assert_eq!(stale.code(), "TUTOR_STALE_REVISION");
    assert_eq!(row_count(&database, "attempts"), 3);
    assert_eq!(session_row_by_id(&database, session_id).revision, 4);

    let continued = continue_tutor(&database, &catalog, session_id, 4).expect("continue reteach");
    assert_eq!(continued.revision, 5);
    assert_eq!(continued.phase, TutorPhase::Present);
    assert_eq!(
        continued.concept_id.as_deref(),
        Some("algebraic-manipulation")
    );
    assert_eq!(
        continued.item.as_ref().map(|item| item.id.as_str()),
        Some("algebra-factor-difference")
    );
    assert_eq!((continued.hint_level, continued.wrong_count), (0, 0));
    assert_eq!(continued.probe_count, 0);
    assert_eq!(continued.active_probe, None);
    assert_eq!(continued.reteach, None);
    let serialized = serde_json::to_value(&continued).expect("serialize continued snapshot");
    assert_eq!(serialized["phase"], "present");
    assert!(serialized["reteach"].is_null());
    assert!(serialized.get("workedExample").is_none());

    let row = session_row_by_id(&database, session_id);
    assert_eq!(row.state, "present");
    assert_eq!(row.item_id.as_deref(), Some("algebra-factor-difference"));
    assert_eq!(row.hypotheses, "[]");
    assert_eq!(row.probe_records, "[]");
    assert_eq!(row.active_probe, None);
    assert_eq!(row.probe_count, 0);
    assert_eq!((row.wrong_count, row.hint_level), (0, 0));
    assert_eq!(row.revision, 5);
    assert_eq!(row_count(&database, "attempts"), 3);
    assert_eq!(row_count(&database, "mastery_events"), 3);

    let duplicate = continue_tutor(&database, &catalog, session_id, 4)
        .expect_err("duplicate continue must reject");
    assert_eq!(duplicate.code(), "TUTOR_STALE_REVISION");
    let invalid = continue_tutor(&database, &catalog, session_id, 5)
        .expect_err("present phase cannot continue");
    assert_eq!(invalid.code(), "TUTOR_INVALID_PHASE");
    assert_eq!(session_row_by_id(&database, session_id).revision, 5);
}

#[test]
fn probes_rotate_apply_hint_zero_bkt_and_gap_on_sixth_probe() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let parameters = BktParameters::approved_defaults();
    let wrong_composition = composition_answer("sin(t)", "x^2", "cos(t)", "2*x", "-cos(x^2)*2*x");
    let session_id;
    let final_snapshot;
    {
        let database = Database::open(&path).expect("database");
        seed_mastery(
            &database,
            &catalog,
            0.95,
            &[("chain-rule", 0.3), ("derivative-definition", 0.5)],
        );
        let start = start_or_resume_tutor(&database, &catalog).expect("start");
        session_id = start.session_id;
        assert_eq!(start.concept_id.as_deref(), Some("chain-rule"));
        assert_eq!(
            start.item.as_ref().map(|item| item.id.as_str()),
            Some("composition-sin-x-squared")
        );
        let mut revision = start.revision;
        for _ in 0..3 {
            let submission = submit_tutor_answer(
                &database,
                &catalog,
                session_id,
                revision,
                &wrong_composition,
            )
            .expect("third-incorrect episode");
            assert!(matches!(submission.verdict, TutorVerdict::Incorrect { .. }));
            revision = submission.session.revision;
        }
        let diagnosed = start_or_resume_tutor(&database, &catalog).expect("resume diagnosis");
        assert_eq!(diagnosed.revision, 4);
        assert_eq!(diagnosed.phase, TutorPhase::Diagnosis);
        assert_eq!(diagnosed.concept_id.as_deref(), Some("chain-rule"));
        assert_eq!(diagnosed.probe_count, 0);
        assert_eq!(
            diagnosed.active_probe,
            Some(ActiveProbe {
                concept_id: "trigonometric-derivatives".to_string(),
                item_id: "trig-sine-derivative".to_string(),
            })
        );
        assert_eq!(
            diagnosed.item.as_ref().map(|item| item.id.as_str()),
            Some("trig-sine-derivative")
        );

        let probe1 = submit_tutor_answer(
            &database,
            &catalog,
            session_id,
            diagnosed.revision,
            &answer("sin(x)"),
        )
        .expect("probe 1 incorrect");
        assert!(matches!(probe1.verdict, TutorVerdict::Incorrect { .. }));
        assert!(!json_has_key(
            &serde_json::to_value(&probe1).expect("serialize probe submission"),
            "expected"
        ));
        assert_eq!(probe1.session.revision, 5);
        assert_eq!(probe1.session.phase, TutorPhase::Diagnosis);
        assert_eq!(probe1.session.probe_count, 1);
        assert_eq!(
            probe1.session.active_probe,
            Some(ActiveProbe {
                concept_id: "trigonometric-derivatives".to_string(),
                item_id: "trig-cosine-derivative".to_string(),
            })
        );
        assert_eq!(
            probe1.session.item.as_ref().map(|item| item.id.as_str()),
            Some("trig-cosine-derivative")
        );

        let stale = submit_tutor_answer(
            &database,
            &catalog,
            session_id,
            diagnosed.revision,
            &answer("x +"),
        )
        .expect_err("stale probe submission must reject");
        assert_eq!(stale.code(), "TUTOR_STALE_REVISION");
        assert_eq!(row_count(&database, "attempts"), 4);
        assert_eq!(session_row_by_id(&database, session_id).revision, 5);

        let probe2 = submit_tutor_answer(
            &database,
            &catalog,
            session_id,
            probe1.session.revision,
            &answer("x +"),
        )
        .expect("probe 2 unverified");
        assert!(matches!(probe2.verdict, TutorVerdict::Unverified { .. }));
        assert_eq!(probe2.session.revision, 6);
        assert_eq!(probe2.session.probe_count, 2);
        assert_eq!(
            probe2.session.active_probe,
            Some(ActiveProbe {
                concept_id: "trigonometric-derivatives".to_string(),
                item_id: "trig-sine-derivative".to_string(),
            })
        );

        let probe3 = submit_tutor_answer(
            &database,
            &catalog,
            session_id,
            probe2.session.revision,
            &answer("sin(x)"),
        )
        .expect("probe 3 incorrect descends");
        assert_eq!(probe3.session.revision, 7);
        assert_eq!(probe3.session.probe_count, 3);
        assert_eq!(
            probe3.session.active_probe,
            Some(ActiveProbe {
                concept_id: "derivative-definition".to_string(),
                item_id: "derivative-definition-linear-quotient".to_string(),
            })
        );
        assert_eq!(
            probe3.session.item.as_ref().map(|item| item.id.as_str()),
            Some("derivative-definition-linear-quotient")
        );
        assert_eq!(probe3.session.concept_id.as_deref(), Some("chain-rule"));

        let probe4 = submit_tutor_answer(
            &database,
            &catalog,
            session_id,
            probe3.session.revision,
            &answer("2"),
        )
        .expect("probe 4 incorrect");
        assert_eq!(probe4.session.revision, 8);
        assert_eq!(probe4.session.probe_count, 4);
        assert_eq!(
            probe4.session.active_probe,
            Some(ActiveProbe {
                concept_id: "derivative-definition".to_string(),
                item_id: "derivative-definition-tangent-slope".to_string(),
            })
        );

        let probe5 = submit_tutor_answer(
            &database,
            &catalog,
            session_id,
            probe4.session.revision,
            &answer("x +"),
        )
        .expect("probe 5 unverified");
        assert_eq!(probe5.session.revision, 9);
        assert_eq!(probe5.session.probe_count, 5);
        assert_eq!(
            probe5.session.active_probe,
            Some(ActiveProbe {
                concept_id: "derivative-definition".to_string(),
                item_id: "derivative-definition-linear-quotient".to_string(),
            })
        );

        let before_probe6 = session_row_by_id(&database, session_id);
        assert_eq!(before_probe6.reteach_decision, None);
        database
            .with_connection(|connection| {
                connection.execute_batch(
                    "CREATE TRIGGER fail_session_update BEFORE UPDATE ON sessions \
                     BEGIN SELECT RAISE(ABORT, 'forced session failure'); END;",
                )
            })
            .expect("create failing session trigger");
        let failed_terminal = submit_tutor_answer(
            &database,
            &catalog,
            session_id,
            probe5.session.revision,
            &answer("2"),
        )
        .expect_err("terminal Reteach save failure must roll back");
        assert!(matches!(failed_terminal, TutorSessionError::Storage(_)));
        assert_eq!(attempt_rows(&database).len(), 8);
        assert_eq!(event_rows(&database).len(), 6);
        assert_eq!(session_row_by_id(&database, session_id), before_probe6);
        database
            .with_connection(|connection| {
                connection.execute_batch("DROP TRIGGER fail_session_update;")
            })
            .expect("drop failing session trigger");

        let probe6 = submit_tutor_answer(
            &database,
            &catalog,
            session_id,
            probe5.session.revision,
            &answer("2"),
        )
        .expect("probe 6 incorrect finds gap");
        assert!(matches!(probe6.verdict, TutorVerdict::Incorrect { .. }));
        assert_eq!(probe6.session.revision, 10);
        assert_eq!(probe6.session.phase, TutorPhase::Reteach);
        assert_eq!(probe6.session.item, None);
        assert_eq!(probe6.session.active_probe, None);
        assert_eq!(probe6.session.probe_count, 6);
        assert_eq!(
            probe6.session.concept_id.as_deref(),
            Some("derivative-definition")
        );
        let reteach = probe6
            .session
            .reteach
            .as_ref()
            .expect("gap reteach payload");
        assert_eq!(reteach.concept_id, "derivative-definition");
        assert_eq!(reteach.concept_name, "Definition of the derivative");
        assert_eq!(reteach.uncertainty, None);
        assert_eq!(
            reteach.worked_example,
            catalog
                .get("derivative-definition-linear-quotient")
                .expect("first derivative-definition item")
                .worked_example
        );

        let attempts = attempt_rows(&database);
        assert_eq!(attempts.len(), 9);
        assert_eq!(
            attempts
                .iter()
                .map(|attempt| (attempt.verdict.as_str(), attempt.hint_level))
                .collect::<Vec<_>>(),
            vec![
                ("Incorrect", 0),
                ("Incorrect", 1),
                ("Incorrect", 2),
                ("Incorrect", 0),
                ("Unverified", 0),
                ("Incorrect", 0),
                ("Incorrect", 0),
                ("Unverified", 0),
                ("Incorrect", 0),
            ]
        );
        let events = event_rows(&database);
        assert_eq!(
            events
                .iter()
                .map(|event| event.attempt_id)
                .collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 6, 7, 9]
        );
        assert!(events.iter().all(|event| event.param_version == "bkt-v1"));
        let mut expected_chain = parameters.prior;
        for hint in [0, 1, 2] {
            expected_chain =
                update_mastery(expected_chain, Observation::Incorrect, hint, &parameters)
                    .expect("chain BKT")
                    .posterior;
        }
        assert_close(
            mastery_probability(&database, "chain-rule").expect("chain mastery"),
            expected_chain,
        );
        let trig1 = update_mastery(0.95, Observation::Incorrect, 0, &parameters)
            .expect("first trig BKT")
            .posterior;
        let trig2 = update_mastery(trig1, Observation::Incorrect, 0, &parameters)
            .expect("second trig BKT")
            .posterior;
        assert_close(
            mastery_probability(&database, "trigonometric-derivatives").expect("trig mastery"),
            trig2,
        );
        let deriv1 = update_mastery(0.5, Observation::Incorrect, 0, &parameters)
            .expect("first derivative BKT")
            .posterior;
        let deriv2 = update_mastery(deriv1, Observation::Incorrect, 0, &parameters)
            .expect("second derivative BKT")
            .posterior;
        assert_close(
            mastery_probability(&database, "derivative-definition").expect("deriv mastery"),
            deriv2,
        );

        let row = session_row_by_id(&database, session_id);
        assert_eq!(row.state, "reteach");
        assert_eq!(row.item_id, None);
        assert_eq!(row.concept_id.as_deref(), Some("derivative-definition"));
        assert_eq!(
            row.hypotheses,
            r#"[{"errorId":"E3","conceptId":"trigonometric-derivatives"}]"#
        );
        assert_eq!(row.active_probe, None);
        assert_eq!(row.probe_count, 6);
        assert_eq!(row.revision, 10);
        assert_eq!(
            row.reteach_decision.as_deref(),
            Some(r#"{"conceptId":"derivative-definition","uncertainty":null}"#)
        );
        let probes: Value = serde_json::from_str(&row.probe_records).expect("probe records JSON");
        let probes = probes.as_array().expect("probe records array");
        assert_eq!(probes.len(), 6);
        assert_eq!(
            probes
                .iter()
                .map(|probe| {
                    (
                        probe["conceptId"].as_str().expect("probe concept"),
                        probe["outcome"].as_str().expect("probe outcome"),
                    )
                })
                .collect::<Vec<_>>(),
            vec![
                ("trigonometric-derivatives", "incorrect"),
                ("trigonometric-derivatives", "unverified"),
                ("trigonometric-derivatives", "incorrect"),
                ("derivative-definition", "incorrect"),
                ("derivative-definition", "unverified"),
                ("derivative-definition", "incorrect"),
            ]
        );
        final_snapshot = probe6.session;
    }

    let database = Database::open(&path).expect("reopen database");
    let resumed = start_or_resume_tutor(&database, &catalog).expect("resume sixth-probe reteach");
    assert_eq!(resumed, final_snapshot);
    let serialized = serde_json::to_value(&resumed).expect("serialize gap reteach");
    assert_eq!(serialized["phase"], "reteach");
    assert_eq!(serialized["reteach"]["conceptId"], "derivative-definition");
    assert_eq!(serialized["reteach"]["uncertainty"], Value::Null);
    assert!(
        serialized["reteach"]["workedExample"]["steps"]
            .as_array()
            .is_some_and(|steps| steps.len() >= 2)
    );
    assert!(serialized.get("probeRecords").is_none());

    let stale = continue_tutor(&database, &catalog, resumed.session_id, 9)
        .expect_err("stale continue must reject");
    assert_eq!(stale.code(), "TUTOR_STALE_REVISION");
    let continued = continue_tutor(&database, &catalog, resumed.session_id, resumed.revision)
        .expect("continue after gap");
    assert_eq!(continued.revision, 11);
    assert_eq!(continued.phase, TutorPhase::Present);
    assert_eq!(continued.concept_id.as_deref(), Some("chain-rule"));
    assert_eq!(
        continued.item.as_ref().map(|item| item.id.as_str()),
        Some("composition-sin-x-squared")
    );
    assert_eq!((continued.hint_level, continued.wrong_count), (0, 0));
    assert_eq!(continued.probe_count, 0);
    assert_eq!(continued.active_probe, None);
    assert_eq!(continued.reteach, None);
    let row = session_row_by_id(&database, resumed.session_id);
    assert_eq!(row.state, "present");
    assert_eq!(row.hypotheses, "[]");
    assert_eq!(row.probe_records, "[]");
    assert_eq!(row.probe_count, 0);
    assert_eq!(row.revision, 11);
}

#[test]
fn diagnosis_budget_exhaustion_reviews_original_skill_with_uncertainty() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let practice = built_in_catalog().expect("practice catalog");
    let wrong_composition = composition_answer("sin(t)", "x^2", "cos(t)", "2*x", "-cos(x^2)*2*x");
    let session_id;
    let final_snapshot;
    {
        let database = Database::open(&path).expect("database");
        seed_mastery(&database, &catalog, 0.95, &[("chain-rule", 0.3)]);
        let start = start_or_resume_tutor(&database, &catalog).expect("start");
        session_id = start.session_id;
        let mut revision = start.revision;
        for _ in 0..3 {
            let submission = submit_tutor_answer(
                &database,
                &catalog,
                session_id,
                revision,
                &wrong_composition,
            )
            .expect("normal third-incorrect episode");
            revision = submission.session.revision;
        }
        let diagnosis = start_or_resume_tutor(&database, &catalog).expect("resume diagnosis");
        assert_eq!(diagnosis.phase, TutorPhase::Diagnosis);
        assert_eq!(diagnosis.concept_id.as_deref(), Some("chain-rule"));
        assert_eq!(
            diagnosis.active_probe,
            Some(ActiveProbe {
                concept_id: "trigonometric-derivatives".to_string(),
                item_id: "trig-sine-derivative".to_string(),
            })
        );
        let mut revision = diagnosis.revision;
        let expected_items = [
            "trig-cosine-derivative",
            "trig-sine-derivative",
            "trig-cosine-derivative",
            "trig-sine-derivative",
            "trig-cosine-derivative",
        ];
        let probe_answers = [
            answer("sin(x)"),
            answer("x +"),
            answer("cos(x)"),
            answer("x +"),
            answer("cos(x)"),
            answer("-sin(x)"),
        ];
        let mut submissions = Vec::new();
        for index in 0..6 {
            let submission = submit_tutor_answer(
                &database,
                &catalog,
                session_id,
                revision,
                &probe_answers[index],
            )
            .expect("budget probe");
            if index < 5 {
                assert_eq!(submission.session.phase, TutorPhase::Diagnosis);
                assert_eq!(
                    submission
                        .session
                        .item
                        .as_ref()
                        .map(|item| item.id.as_str()),
                    Some(expected_items[index])
                );
                assert_eq!(submission.session.probe_count, (index + 1) as u32);
            }
            revision = submission.session.revision;
            submissions.push(submission);
        }
        let last = submissions.pop().expect("sixth probe");
        assert_eq!(last.session.phase, TutorPhase::Reteach);
        assert_eq!(last.session.item, None);
        assert_eq!(last.session.active_probe, None);
        assert_eq!(last.session.probe_count, 6);
        assert_eq!(last.session.concept_id.as_deref(), Some("chain-rule"));
        assert_eq!(last.session.revision, 10);
        let reteach = last.session.reteach.as_ref().expect("inconclusive reteach");
        assert_eq!(reteach.concept_id, "chain-rule");
        assert_eq!(reteach.concept_name, "Chain rule");
        assert_eq!(
            reteach.uncertainty,
            Some(InconclusiveReason::BudgetExhausted)
        );
        assert_eq!(
            reteach.worked_example,
            catalog
                .get("composition-sin-x-squared")
                .expect("first chain item")
                .worked_example
        );

        let attempts = attempt_rows(&database);
        assert_eq!(attempts.len(), 9);
        assert_eq!(
            attempts
                .iter()
                .map(|attempt| (attempt.verdict.as_str(), attempt.hint_level))
                .collect::<Vec<_>>(),
            vec![
                ("Incorrect", 0),
                ("Incorrect", 1),
                ("Incorrect", 2),
                ("Incorrect", 0),
                ("Unverified", 0),
                ("Verified", 0),
                ("Unverified", 0),
                ("Verified", 0),
                ("Verified", 0),
            ]
        );
        let events = event_rows(&database);
        assert_eq!(
            events
                .iter()
                .map(|event| event.attempt_id)
                .collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 6, 8, 9]
        );
        let parameters = BktParameters::approved_defaults();
        let mut expected_trig = 0.95;
        for observation in [
            Observation::Incorrect,
            Observation::Correct,
            Observation::Correct,
            Observation::Correct,
        ] {
            expected_trig = update_mastery(expected_trig, observation, 0, &parameters)
                .expect("trig probe BKT")
                .posterior;
        }
        assert_close(
            mastery_probability(&database, "trigonometric-derivatives").expect("trig mastery"),
            expected_trig,
        );
        let row = session_row_by_id(&database, session_id);
        assert_eq!(row.state, "reteach");
        assert_eq!(row.item_id, None);
        assert_eq!(row.concept_id.as_deref(), Some("chain-rule"));
        assert_eq!(row.probe_count, 6);
        assert_eq!(row.active_probe, None);
        assert_eq!(row.item_rotation.as_deref(), Some("trig-cosine-derivative"));
        assert_eq!(row.revision, 10);
        assert_eq!(
            row.reteach_decision.as_deref(),
            Some(r#"{"conceptId":"chain-rule","uncertainty":"budgetExhausted"}"#)
        );
        final_snapshot = last.session;

        let practice_submission =
            submit_practice_answer(&database, &practice, "direct-square", &answer("x"))
                .expect("independent practice update");
        assert_eq!(practice_submission.verdict.verdict_name(), "Incorrect");
        assert!(mastery_probability(&database, "power-rule").expect("updated power-rule") < 0.95);
    }

    let database = Database::open(&path).expect("reopen database");
    let resumed = start_or_resume_tutor(&database, &catalog).expect("resume inconclusive reteach");
    assert_eq!(resumed, final_snapshot);
    assert_eq!(
        session_row_by_id(&database, session_id)
            .reteach_decision
            .as_deref(),
        Some(r#"{"conceptId":"chain-rule","uncertainty":"budgetExhausted"}"#)
    );
    let serialized = serde_json::to_value(&resumed).expect("serialize inconclusive reteach");
    assert_eq!(serialized["phase"], "reteach");
    assert_eq!(serialized["reteach"]["conceptId"], "chain-rule");
    assert_eq!(serialized["reteach"]["uncertainty"], "budgetExhausted");
    assert_eq!(serialized["probeCount"], 6);
    assert!(serialized.get("probeRecords").is_none());
    assert!(
        serialized["reteach"]["workedExample"]["steps"]
            .as_array()
            .is_some_and(|steps| steps.len() >= 2)
    );
}

#[test]
fn probe_save_failure_rolls_back_atomically_and_can_retry() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    seed_mastery(&database, &catalog, 0.95, &[("power-rule", 0.3)]);
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    let session_id = start.session_id;
    let mut revision = start.revision;
    for _ in 0..3 {
        let submission =
            submit_tutor_answer(&database, &catalog, session_id, revision, &answer("x"))
                .expect("normal incorrect");
        revision = submission.session.revision;
    }
    let diagnosed = start_or_resume_tutor(&database, &catalog).expect("diagnosis");
    assert_eq!(diagnosed.phase, TutorPhase::Diagnosis);
    assert_eq!(
        diagnosed.active_probe,
        Some(ActiveProbe {
            concept_id: "power-rule".to_string(),
            item_id: "power-cube".to_string(),
        })
    );
    assert_eq!(diagnosed.revision, 4);
    assert_eq!(row_count(&database, "attempts"), 3);
    assert_eq!(row_count(&database, "mastery_events"), 3);
    let mastery_before = mastery_probability(&database, "power-rule").expect("mastery before");
    let session_before = session_row_by_id(&database, session_id);

    database
        .with_connection(|connection| {
            connection.execute_batch(
                "CREATE TRIGGER fail_mastery_events BEFORE INSERT ON mastery_events \
                 BEGIN SELECT RAISE(ABORT, 'forced event failure'); END;",
            )
        })
        .expect("create failing trigger");
    let failed = submit_tutor_answer(
        &database,
        &catalog,
        session_id,
        diagnosed.revision,
        &answer("x"),
    )
    .expect_err("probe save failure must roll back");
    assert!(matches!(failed, TutorSessionError::Storage(_)));
    assert_eq!(row_count(&database, "attempts"), 3);
    assert_eq!(row_count(&database, "mastery_events"), 3);
    assert_close(
        mastery_probability(&database, "power-rule").expect("mastery unchanged"),
        mastery_before,
    );
    assert_eq!(session_row_by_id(&database, session_id), session_before);
    assert_eq!(
        start_or_resume_tutor(&database, &catalog).expect("resume after failed probe"),
        diagnosed
    );

    database
        .with_connection(|connection| connection.execute_batch("DROP TRIGGER fail_mastery_events;"))
        .expect("drop failing trigger");
    let recovered = submit_tutor_answer(
        &database,
        &catalog,
        session_id,
        diagnosed.revision,
        &answer("x"),
    )
    .expect("retry probe after failure");
    assert_eq!(recovered.attempt_id, 4);
    assert!(matches!(recovered.verdict, TutorVerdict::Incorrect { .. }));
    assert_eq!(recovered.session.revision, 5);
    assert_eq!(recovered.session.phase, TutorPhase::Diagnosis);
    assert_eq!(recovered.session.probe_count, 1);
    assert_eq!(
        recovered.session.active_probe,
        Some(ActiveProbe {
            concept_id: "power-rule".to_string(),
            item_id: "direct-square".to_string(),
        })
    );
    assert_eq!(row_count(&database, "attempts"), 4);
    assert_eq!(row_count(&database, "mastery_events"), 4);
    let expected_mastery = update_mastery(
        mastery_before,
        Observation::Incorrect,
        0,
        &BktParameters::approved_defaults(),
    )
    .expect("probe BKT")
    .posterior;
    assert_close(
        mastery_probability(&database, "power-rule").expect("probe mastery"),
        expected_mastery,
    );
    let serialized = serde_json::to_value(&recovered).expect("serialize recovered probe");
    assert!(!json_has_key(&serialized, "expected"));
    assert_eq!(serialized["verdict"]["status"], "incorrect");

    let duplicate = submit_tutor_answer(
        &database,
        &catalog,
        session_id,
        diagnosed.revision,
        &answer("x"),
    )
    .expect_err("duplicate probe submission must reject");
    assert_eq!(duplicate.code(), "TUTOR_STALE_REVISION");
    assert_eq!(row_count(&database, "attempts"), 4);
    assert_eq!(session_row_by_id(&database, session_id).revision, 5);
}

#[test]
fn reteach_gap_survives_practice_mastery_update_and_reopen() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let practice = built_in_catalog().expect("practice catalog");
    let session_id;
    let saved_reteach;
    {
        let database = Database::open(&path).expect("database");
        seed_mastery(&database, &catalog, 0.95, &[("product-rule", 0.3)]);
        let start = start_or_resume_tutor(&database, &catalog).expect("start");
        session_id = start.session_id;
        assert_eq!(start.concept_id.as_deref(), Some("product-rule"));
        assert_eq!(
            start.item.as_ref().map(|item| item.id.as_str()),
            Some("product-x-sin-x")
        );
        let wrong_product = product_answer("x", "sin(x)", "1", "cos(x)", "cos(x)");
        let mut revision = start.revision;
        for _ in 0..3 {
            let submission =
                submit_tutor_answer(&database, &catalog, session_id, revision, &wrong_product)
                    .expect("third product-rule incorrect");
            revision = submission.session.revision;
        }
        let diagnosed = start_or_resume_tutor(&database, &catalog).expect("diagnosis");
        assert_eq!(diagnosed.phase, TutorPhase::Diagnosis);
        assert_eq!(diagnosed.revision, 4);
        assert_eq!(
            diagnosed.active_probe,
            Some(ActiveProbe {
                concept_id: "product-rule".to_string(),
                item_id: "product-x-exp".to_string(),
            })
        );
        let probe1 = submit_tutor_answer(
            &database,
            &catalog,
            session_id,
            diagnosed.revision,
            &answer("exp(x)"),
        )
        .expect("first product-rule probe");
        assert_eq!(probe1.session.revision, 5);
        assert_eq!(probe1.session.probe_count, 1);
        assert_eq!(
            probe1.session.active_probe,
            Some(ActiveProbe {
                concept_id: "product-rule".to_string(),
                item_id: "product-x-sin-x".to_string(),
            })
        );
        let probe2 = submit_tutor_answer(
            &database,
            &catalog,
            session_id,
            probe1.session.revision,
            &wrong_product,
        )
        .expect("second product-rule probe finds gap");
        assert_eq!(probe2.session.revision, 6);
        assert_eq!(probe2.session.phase, TutorPhase::Reteach);
        assert_eq!(probe2.session.probe_count, 2);
        assert_eq!(probe2.session.concept_id.as_deref(), Some("product-rule"));
        let reteach = probe2.session.reteach.as_ref().expect("gap reteach");
        assert_eq!(reteach.concept_id, "product-rule");
        assert_eq!(reteach.uncertainty, None);
        assert_eq!(mastery_probability(&database, "power-rule"), Some(0.95));
        saved_reteach = probe2.session;

        let practice_submission =
            submit_practice_answer(&database, &practice, "direct-square", &answer("x"))
                .expect("practice update");
        assert_eq!(practice_submission.verdict.verdict_name(), "Incorrect");
        assert!(
            mastery_probability(&database, "power-rule").expect("updated power-rule mastery")
                < 0.95
        );
    }

    let database = Database::open(&path).expect("reopen database");
    let resumed = start_or_resume_tutor(&database, &catalog)
        .expect("resume committed Reteach after independent Practice mastery update");
    assert_eq!(resumed, saved_reteach);
    assert_eq!(resumed.revision, 6);
    assert_eq!(resumed.phase, TutorPhase::Reteach);
    assert_eq!(resumed.concept_id.as_deref(), Some("product-rule"));
    let reteach = resumed.reteach.as_ref().expect("resumed reteach payload");
    assert_eq!(reteach.concept_id, "product-rule");
    assert_eq!(reteach.uncertainty, None);
    assert_eq!(
        session_row_by_id(&database, session_id)
            .reteach_decision
            .as_deref(),
        Some(r#"{"conceptId":"product-rule","uncertainty":null}"#)
    );

    let continued = continue_tutor(&database, &catalog, session_id, resumed.revision)
        .expect("continue uses current mastery for selection");
    assert_eq!(continued.revision, 7);
    assert_eq!(continued.phase, TutorPhase::Present);
    assert_eq!(continued.concept_id.as_deref(), Some("power-rule"));
    assert_eq!(
        continued.item.as_ref().map(|item| item.id.as_str()),
        Some("direct-square")
    );
    assert_eq!(continued.reteach, None);
    assert_eq!(continued.probe_count, 0);
}

#[test]
fn corrupt_session_state_returns_typed_error_without_writes() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    database
        .with_connection(|connection| {
            connection.execute(
                "UPDATE sessions SET hypotheses = 'not-json' WHERE id = ?1",
                [start.session_id],
            )?;
            Ok(())
        })
        .expect("corrupt hypotheses JSON");
    let error = start_or_resume_tutor(&database, &catalog).expect_err("corrupt session");
    assert_eq!(error.code(), "TUTOR_SESSION_CORRUPT");
    let error = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x^2 + 4*x + 4"),
    )
    .expect_err("corrupt submit");
    assert_eq!(error.code(), "TUTOR_SESSION_CORRUPT");
    assert_eq!(row_count(&database, "attempts"), 0);
    assert_eq!(row_count(&database, "mastery"), 0);
    assert_eq!(row_count(&database, "mastery_events"), 0);
    assert_eq!(latest_session_row(&database).revision, 1);
}

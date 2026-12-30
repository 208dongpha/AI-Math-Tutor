use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::params;
use tempfile::TempDir;
use tutor_core::db::Database;
use tutor_core::error::LlmError;
use tutor_core::hints::{
    HintDeliveryOptions, MAX_HINT_RESPONSE_BYTES, MAX_HINT_TEXT_CHARS, phrase_tutor_hint,
    submit_tutor_answer_with_hints,
};
use tutor_core::llm::{DEFAULT_MODEL, GenerationRequest, GenerationResult, LlmClient, ModelInfo};
use tutor_core::metrics::GenerationMetrics;
use tutor_core::session::{
    TutorHintKind, TutorHintSource, TutorPhase, TutorSessionSnapshot, localize_tutor_snapshot,
    start_or_resume_tutor, submit_tutor_answer,
};
use tutor_core::tutor::{TutorAnswers, TutorCatalog, TutorLanguage, built_in_tutor_catalog};

mod support;

type Hook = Arc<dyn Fn() + Send + Sync>;

struct FakeHintClient {
    response: Result<String, LlmError>,
    calls: AtomicUsize,
    last_request: Mutex<Option<GenerationRequest>>,
    hook: Option<Hook>,
}

impl FakeHintClient {
    fn raw(response: &str) -> Self {
        Self {
            response: Ok(response.to_string()),
            calls: AtomicUsize::new(0),
            last_request: Mutex::new(None),
            hook: None,
        }
    }

    fn error(error: LlmError) -> Self {
        Self {
            response: Err(error),
            calls: AtomicUsize::new(0),
            last_request: Mutex::new(None),
            hook: None,
        }
    }

    fn with_hook(response: &str, hook: Hook) -> Self {
        Self {
            response: Ok(response.to_string()),
            calls: AtomicUsize::new(0),
            last_request: Mutex::new(None),
            hook: Some(hook),
        }
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn last_request(&self) -> Option<GenerationRequest> {
        self.last_request.lock().ok().and_then(|slot| slot.clone())
    }
}

impl LlmClient for FakeHintClient {
    async fn available_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
        Ok(Vec::new())
    }

    fn generate(
        &self,
        request: GenerationRequest,
    ) -> impl std::future::Future<Output = Result<GenerationResult, LlmError>> + Send {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut slot) = self.last_request.lock() {
            *slot = Some(request);
        }
        let response = self.response.clone();
        let hook = self.hook.clone();
        async move {
            if let Some(hook) = hook {
                hook();
            }
            match response {
                Ok(text) => Ok(GenerationResult {
                    text,
                    metrics: GenerationMetrics {
                        output_tokens: Some(10),
                        generation_duration_ns: Some(1_000_000_000),
                        tokens_per_second: Some(10.0),
                        first_text_ms: 1,
                        total_ms: 10,
                        attempts: 1,
                    },
                }),
                Err(error) => Err(error),
            }
        }
    }
}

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
        ("u".to_string(), u.to_string()),
        ("v".to_string(), v.to_string()),
        ("uPrime".to_string(), u_prime.to_string()),
        ("vPrime".to_string(), v_prime.to_string()),
        ("result".to_string(), result.to_string()),
    ]
    .into_iter()
    .collect()
}

fn enabled_options() -> HintDeliveryOptions {
    HintDeliveryOptions {
        enabled: true,
        model: DEFAULT_MODEL.to_string(),
    }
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
    database
        .with_connection(|connection| {
            for (concept_id, probability) in &probabilities {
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

fn row_count(database: &Database, table: &str) -> i64 {
    database
        .with_connection(|connection| {
            connection.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
        })
        .expect("row count")
}

fn alphabetic_words(text: &str) -> Vec<String> {
    text.split(|character: char| !character.is_ascii_alphabetic())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

fn prepared_hint_findings(item_id: &str, text: &str) -> Vec<String> {
    let words = alphabetic_words(text);
    let lower = text.to_ascii_lowercase();
    let compact: String = lower
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect();
    let mut findings = Vec::new();
    match item_id {
        "trig-sine-derivative" => {
            for word in words {
                if word == "cos" || word == "cosine" {
                    findings.push(format!("contains {word}"));
                }
            }
        }
        "trig-cosine-derivative" => {
            for word in words {
                if word == "sin" || word == "sine" {
                    findings.push(format!("contains {word}"));
                }
            }
        }
        "exp-natural-derivative" => {
            if words.iter().any(|word| word == "exp") {
                findings.push("contains exp expression".to_string());
            }
            if lower.contains("own derivative")
                || lower.contains("fixed point")
                || lower.contains("same form")
            {
                findings.push("states self-derivative property".to_string());
            }
        }
        "log-natural-derivative" if compact.contains("1/x") => {
            findings.push("contains 1/x expression".to_string());
        }
        _ => {}
    }
    findings
}

fn assert_prepared_hint_safe(item_id: &str, text: &str) {
    let findings = prepared_hint_findings(item_id, text);
    assert!(
        findings.is_empty(),
        "{item_id} prepared hint leaks answer cues: {}",
        findings.join("; ")
    );
}

struct SkillHintCase<'a> {
    item: &'a str,
    wrong: &'a str,
    correct: &'a str,
    leak: &'a str,
}

async fn exercise_two_item_skill_hints(
    concept_id: &str,
    first: SkillHintCase<'_>,
    second: SkillHintCase<'_>,
) {
    let SkillHintCase {
        item: first_item,
        wrong: first_wrong,
        correct: first_correct,
        leak: first_leak,
    } = first;
    let SkillHintCase {
        item: second_item,
        wrong: second_wrong,
        correct: _,
        leak: second_leak,
    } = second;
    let (_directory, path) = temporary_database();
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let database = Database::open(&path).expect("database");
    seed_mastery(&database, &catalog, 0.95, &[(concept_id, 0.3)]);
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    assert_eq!(
        start.item.as_ref().map(|item| item.id.as_str()),
        Some(first_item)
    );
    let disabled = HintDeliveryOptions {
        enabled: false,
        model: DEFAULT_MODEL.to_string(),
    };
    let disabled_fake = FakeHintClient::raw(r#"{"text":"ignored"}"#);

    let first_hint_1 = submit_tutor_answer_with_hints(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer(first_wrong),
        &disabled,
        Some(&disabled_fake),
    )
    .await
    .expect("first item hint level 1");
    assert_eq!(disabled_fake.calls(), 0);
    assert_eq!(first_hint_1.session.hint_level, 1);
    let first_hint_1_text = &first_hint_1
        .session
        .hint
        .as_ref()
        .expect("prepared guiding hint")
        .text;
    assert_prepared_hint_safe(first_item, first_hint_1_text);

    let first_hint_2 = submit_tutor_answer_with_hints(
        &database,
        &catalog,
        start.session_id,
        first_hint_1.session.revision,
        &answer(first_wrong),
        &disabled,
        Some(&disabled_fake),
    )
    .await
    .expect("first item hint level 2");
    assert_eq!(disabled_fake.calls(), 0);
    assert_eq!(first_hint_2.session.hint_level, 2);
    assert_eq!(
        first_hint_2.session.hint.as_ref().map(|hint| hint.kind),
        Some(TutorHintKind::RuleReminder)
    );
    let first_hint_2_text = &first_hint_2
        .session
        .hint
        .as_ref()
        .expect("prepared rule hint")
        .text;
    assert_prepared_hint_safe(first_item, first_hint_2_text);

    let leak_response = serde_json::json!({"text": first_leak}).to_string();
    let leak_fake = FakeHintClient::raw(&leak_response);
    let fallback = phrase_tutor_hint(
        &database,
        &catalog,
        &first_hint_2.session,
        &enabled_options(),
        Some(&leak_fake),
    )
    .await;
    assert_eq!(fallback, first_hint_2.session);
    assert_eq!(leak_fake.calls(), 1);

    let reopened = Database::open(&path).expect("reopen first hints");
    let resumed_first = start_or_resume_tutor(&reopened, &catalog).expect("resume first hints");
    assert_eq!(resumed_first, first_hint_2.session);
    assert_prepared_hint_safe(
        first_item,
        &resumed_first.hint.as_ref().expect("resumed hint").text,
    );

    let rotated = submit_tutor_answer_with_hints(
        &reopened,
        &catalog,
        start.session_id,
        resumed_first.revision,
        &answer(first_correct),
        &disabled,
        Some(&disabled_fake),
    )
    .await
    .expect("correct rotates to second item");
    assert_eq!(disabled_fake.calls(), 0);
    assert_eq!(
        rotated.session.item.as_ref().map(|item| item.id.as_str()),
        Some(second_item)
    );
    assert_eq!(rotated.session.hint, None);

    let second_hint_1 = submit_tutor_answer_with_hints(
        &reopened,
        &catalog,
        start.session_id,
        rotated.session.revision,
        &answer(second_wrong),
        &disabled,
        Some(&disabled_fake),
    )
    .await
    .expect("second item hint level 1");
    assert_eq!(second_hint_1.session.hint_level, 1);
    let second_hint_1_text = &second_hint_1
        .session
        .hint
        .as_ref()
        .expect("second item guiding hint")
        .text;
    assert_prepared_hint_safe(second_item, second_hint_1_text);

    let second_hint_2 = submit_tutor_answer_with_hints(
        &reopened,
        &catalog,
        start.session_id,
        second_hint_1.session.revision,
        &answer(second_wrong),
        &disabled,
        Some(&disabled_fake),
    )
    .await
    .expect("second item hint level 2");
    assert_eq!(disabled_fake.calls(), 0);
    assert_eq!(second_hint_2.session.hint_level, 2);
    let second_hint_2_text = &second_hint_2
        .session
        .hint
        .as_ref()
        .expect("second item rule hint")
        .text;
    assert_prepared_hint_safe(second_item, second_hint_2_text);

    let second_leak_response = serde_json::json!({"text": second_leak}).to_string();
    let second_leak_fake = FakeHintClient::raw(&second_leak_response);
    let second_fallback = phrase_tutor_hint(
        &reopened,
        &catalog,
        &second_hint_2.session,
        &enabled_options(),
        Some(&second_leak_fake),
    )
    .await;
    assert_eq!(second_fallback, second_hint_2.session);
    assert_eq!(second_leak_fake.calls(), 1);

    drop(reopened);
    let reopened_again = Database::open(&path).expect("reopen second hints");
    let resumed_second =
        start_or_resume_tutor(&reopened_again, &catalog).expect("resume second hints");
    assert_eq!(resumed_second, second_hint_2.session);
    assert_prepared_hint_safe(
        second_item,
        &resumed_second.hint.as_ref().expect("resumed hint").text,
    );
}

#[tokio::test]
async fn disabled_and_missing_client_use_prepared_hints_with_zero_calls() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let item = catalog.get("algebra-expand-square").expect("algebra item");
    let guiding = item.hints.guiding_question.clone();
    let reminder = item.hints.rule_reminder.clone();
    let wrong = answer("x^2 + 2*x + 4");
    let fake = FakeHintClient::raw(r#"{"text":"ignored phrase"}"#);
    let disabled = HintDeliveryOptions {
        enabled: false,
        model: DEFAULT_MODEL.to_string(),
    };

    let second_snapshot = {
        let database = Database::open(&path).expect("database");
        let start = start_or_resume_tutor(&database, &catalog).expect("start");
        assert_eq!(start.hint_level, 0);
        assert_eq!(start.hint, None);

        let first = submit_tutor_answer_with_hints(
            &database,
            &catalog,
            start.session_id,
            start.revision,
            &wrong,
            &disabled,
            Some(&fake),
        )
        .await
        .expect("first incorrect");
        assert_eq!(fake.calls(), 0);
        assert_eq!(first.session.hint_level, 1);
        let hint = first.session.hint.as_ref().expect("first hint");
        assert_eq!(hint.level, 1);
        assert_eq!(hint.kind, TutorHintKind::GuidingQuestion);
        assert_eq!(hint.text, guiding);
        assert_eq!(hint.source, TutorHintSource::Prepared);
        let serialized = serde_json::to_value(&first.session).expect("serialize snapshot");
        assert_eq!(serialized["hint"]["kind"], "guidingQuestion");
        assert_eq!(serialized["hint"]["source"], "prepared");
        assert_eq!(serialized["hint"]["text"], guiding);
        let json_text = serialized.to_string();
        assert!(!json_text.contains(&reminder));
        assert!(!json_text.contains("workedExample"));
        assert!(!json_text.contains(&item.worked_example.answer));

        let second = submit_tutor_answer_with_hints(
            &database,
            &catalog,
            start.session_id,
            first.session.revision,
            &wrong,
            &disabled,
            Some(&fake),
        )
        .await
        .expect("second incorrect");
        assert_eq!(fake.calls(), 0);
        assert_eq!(second.session.hint_level, 2);
        let hint = second.session.hint.as_ref().expect("second hint");
        assert_eq!(hint.level, 2);
        assert_eq!(hint.kind, TutorHintKind::RuleReminder);
        assert_eq!(hint.text, reminder);
        assert_eq!(hint.source, TutorHintSource::Prepared);

        let no_client = phrase_tutor_hint::<FakeHintClient>(
            &database,
            &catalog,
            &second.session,
            &enabled_options(),
            None,
        )
        .await;
        assert_eq!(no_client, second.session);
        let blank_model = phrase_tutor_hint(
            &database,
            &catalog,
            &second.session,
            &HintDeliveryOptions {
                enabled: true,
                model: " ".to_string(),
            },
            Some(&fake),
        )
        .await;
        assert_eq!(blank_model, second.session);
        assert_eq!(fake.calls(), 0);
        second.session
    };

    let reopened = Database::open(&path).expect("reopen database");
    let resumed = start_or_resume_tutor(&reopened, &catalog).expect("resume hints");
    assert_eq!(resumed, second_snapshot);
    assert_eq!(resumed.phase, TutorPhase::Present);
    assert_eq!(resumed.hint_level, 2);
    assert_eq!(
        resumed.hint.as_ref().map(|hint| hint.text.as_str()),
        Some(reminder.as_str())
    );
    assert_eq!(
        resumed.hint.as_ref().map(|hint| hint.source),
        Some(TutorHintSource::Prepared)
    );
}

#[tokio::test]
async fn enabled_phrasing_accepts_strict_json_and_keeps_authored_formulas() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let item = catalog.get("algebra-expand-square").expect("algebra item");
    let guiding = item.hints.guiding_question.clone();
    let wrong = answer("x^2 + 2*x + 4");
    let start = start_or_resume_tutor(&database, &catalog).expect("start");

    let response = r#"{"text":"How do you expand (a + b)^2 without omitting the middle term?"}"#;
    let fake = FakeHintClient::raw(response);
    let submission = submit_tutor_answer_with_hints(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &wrong,
        &enabled_options(),
        Some(&fake),
    )
    .await
    .expect("phrased incorrect");
    assert_eq!(fake.calls(), 1);
    let request = fake.last_request().expect("request captured");
    assert_eq!(request.model, DEFAULT_MODEL);
    assert!(request.prompt.contains(&guiding));
    assert!(request.prompt.contains("strict JSON"));
    assert!(!request.prompt.contains("x^2 + 4*x + 4"));
    assert!(!request.prompt.contains("x ^ 2 + 4 * x + 4"));
    assert!(!request.prompt.contains(&item.worked_example.answer));
    assert!(!request.prompt.contains(&item.hints.rule_reminder));

    let hint = submission.session.hint.as_ref().expect("phrased hint");
    assert_eq!(hint.level, 1);
    assert_eq!(hint.kind, TutorHintKind::GuidingQuestion);
    assert_eq!(hint.source, TutorHintSource::Ollama);
    assert_eq!(
        hint.text,
        "How do you expand (a + b)^2 without omitting the middle term?"
    );
    let serialized = serde_json::to_value(&submission.session).expect("serialize snapshot");
    assert_eq!(serialized["hint"]["source"], "ollama");
    assert!(serialized["reteach"].is_null());
    assert!(!serialized.to_string().contains("workedExample"));
    assert_eq!(row_count(&database, "attempts"), 1);

    let second_fake = FakeHintClient::raw(
        r#"{"text":"Use the pattern (a + b)^2 = a^2 + 2ab + b^2 and then combine like terms."}"#,
    );
    let second = submit_tutor_answer_with_hints(
        &database,
        &catalog,
        start.session_id,
        submission.session.revision,
        &wrong,
        &enabled_options(),
        Some(&second_fake),
    )
    .await
    .expect("second phrased incorrect");
    assert_eq!(second_fake.calls(), 1);
    let hint = second.session.hint.as_ref().expect("phrased rule hint");
    assert_eq!(hint.level, 2);
    assert_eq!(hint.kind, TutorHintKind::RuleReminder);
    assert_eq!(hint.source, TutorHintSource::Ollama);
    assert_eq!(
        hint.text,
        "Use the pattern (a + b)^2 = a^2 + 2ab + b^2 and then combine like terms."
    );
    assert_eq!(
        catalog
            .get("algebra-expand-square")
            .expect("item")
            .worked_example,
        item.worked_example
    );

    let reopened = Database::open(&path).expect("reopen database");
    let resumed = start_or_resume_tutor(&reopened, &catalog).expect("resume after phrasing");
    assert_eq!(resumed.hint_level, 2);
    assert_eq!(
        resumed.hint.as_ref().map(|hint| hint.source),
        Some(TutorHintSource::Prepared)
    );
    assert_eq!(
        resumed.hint.as_ref().map(|hint| hint.text.as_str()),
        Some(item.hints.rule_reminder.as_str())
    );
}

#[tokio::test]
async fn invalid_responses_fall_back_to_prepared_with_one_call_each() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    let prepared = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x^2 + 2*x + 4"),
    )
    .expect("prepared incorrect")
    .session;
    let prepared_text = prepared.hint.as_ref().expect("prepared hint").text.clone();

    let invalid_responses = vec![
        ("malformed", "not json".to_string()),
        (
            "extra field",
            r#"{"text":"A valid enough sentence.","extra":true}"#.to_string(),
        ),
        ("missing text", r#"{"other":"A sentence."}"#.to_string()),
        ("non-string text", r#"{"text":42}"#.to_string()),
        ("empty text", r#"{"text":"   "}"#.to_string()),
        (
            "control character",
            r#"{"text":"Line one\nLine two"}"#.to_string(),
        ),
        (
            "code fence marker",
            r#"{"text":"Use `this` hint."}"#.to_string(),
        ),
        (
            "oversized JSON",
            format!("{{\"text\":\"{}\"}}", "a".repeat(MAX_HINT_RESPONSE_BYTES)),
        ),
        (
            "oversized text",
            serde_json::json!({"text": "a".repeat(MAX_HINT_TEXT_CHARS + 1)}).to_string(),
        ),
        (
            "new formula",
            r#"{"text":"Try this expansion pattern with x^3 instead."}"#.to_string(),
        ),
        (
            "removed authored formula",
            r#"{"text":"Use the binomial square pattern and combine all like terms."}"#.to_string(),
        ),
        (
            "unrecognized prose",
            r#"{"text":"The answer is obvious from the pattern here."}"#.to_string(),
        ),
        (
            "new LaTeX formula",
            r#"{"text":"Use \\frac{1}{2} to continue."}"#.to_string(),
        ),
    ];

    for (label, raw) in invalid_responses {
        let fake = FakeHintClient::raw(&raw);
        let result = phrase_tutor_hint(
            &database,
            &catalog,
            &prepared,
            &enabled_options(),
            Some(&fake),
        )
        .await;
        assert_eq!(result, prepared, "case {label} must fall back");
        assert_eq!(fake.calls(), 1, "case {label} must not retry");
        let hint = result.hint.as_ref().expect("hint");
        assert_eq!(hint.source, TutorHintSource::Prepared);
        assert_eq!(hint.text, prepared_text);
    }
}

#[tokio::test]
async fn answer_revealing_hints_fall_back_for_scalar_and_derivative_items() {
    let catalog = built_in_tutor_catalog().expect("tutor catalog");

    let (_limit_dir, limit_path) = temporary_database();
    let limit_db = Database::open(&limit_path).expect("limit database");
    seed_mastery(&limit_db, &catalog, 0.95, &[("limits-and-continuity", 0.3)]);
    let limit_start = start_or_resume_tutor(&limit_db, &catalog).expect("limit start");
    assert_eq!(
        limit_start.item.as_ref().map(|item| item.id.as_str()),
        Some("limit-removable-hole")
    );
    let limit_snapshot = submit_tutor_answer(
        &limit_db,
        &catalog,
        limit_start.session_id,
        limit_start.revision,
        &answer("0"),
    )
    .expect("limit wrong")
    .session;
    let limit_fake =
        FakeHintClient::raw(r#"{"text":"After factoring, substitute and the value is 4."}"#);
    let limit_result = phrase_tutor_hint(
        &limit_db,
        &catalog,
        &limit_snapshot,
        &enabled_options(),
        Some(&limit_fake),
    )
    .await;
    assert_eq!(limit_result, limit_snapshot);
    assert_eq!(limit_fake.calls(), 1);
    assert_eq!(
        limit_result.hint.as_ref().map(|hint| hint.source),
        Some(TutorHintSource::Prepared)
    );

    let (_derivative_dir, derivative_path) = temporary_database();
    let derivative_db = Database::open(&derivative_path).expect("derivative database");
    seed_mastery(&derivative_db, &catalog, 0.95, &[("power-rule", 0.3)]);
    let derivative_start =
        start_or_resume_tutor(&derivative_db, &catalog).expect("derivative start");
    assert_eq!(
        derivative_start.item.as_ref().map(|item| item.id.as_str()),
        Some("direct-square")
    );
    let derivative_snapshot = submit_tutor_answer(
        &derivative_db,
        &catalog,
        derivative_start.session_id,
        derivative_start.revision,
        &answer("x"),
    )
    .expect("derivative wrong")
    .session;
    let derivative_fake = FakeHintClient::raw(
        r#"{"text":"Which exponent rule applies to x^n when n = 2? The derivative is 2x."}"#,
    );
    let derivative_result = phrase_tutor_hint(
        &derivative_db,
        &catalog,
        &derivative_snapshot,
        &enabled_options(),
        Some(&derivative_fake),
    )
    .await;
    assert_eq!(derivative_result, derivative_snapshot);
    assert_eq!(derivative_fake.calls(), 1);
    assert_eq!(
        derivative_result.hint.as_ref().map(|hint| hint.source),
        Some(TutorHintSource::Prepared)
    );
}

#[tokio::test]
async fn llm_failures_fall_back_and_only_one_generate_call_is_made() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    let prepared = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x^2 + 2*x + 4"),
    )
    .expect("prepared incorrect")
    .session;

    for error in [
        LlmError::Timeout,
        LlmError::Unavailable,
        LlmError::Protocol,
        LlmError::ModelMissing,
        LlmError::RequestFailed,
        LlmError::InvalidInput("bad".to_string()),
    ] {
        let fake = FakeHintClient::error(error);
        let result = phrase_tutor_hint(
            &database,
            &catalog,
            &prepared,
            &enabled_options(),
            Some(&fake),
        )
        .await;
        assert_eq!(result, prepared);
        assert_eq!(fake.calls(), 1);
    }

    let (_submission_dir, submission_path) = temporary_database();
    let submission_db = Database::open(&submission_path).expect("submission database");
    let submission_start = start_or_resume_tutor(&submission_db, &catalog).expect("start");
    let failing_fake = FakeHintClient::error(LlmError::Timeout);
    let submission = submit_tutor_answer_with_hints(
        &submission_db,
        &catalog,
        submission_start.session_id,
        submission_start.revision,
        &answer("x^2 + 2*x + 4"),
        &enabled_options(),
        Some(&failing_fake),
    )
    .await
    .expect("submission commits with prepared fallback");
    assert_eq!(failing_fake.calls(), 1);
    assert_eq!(submission.session.hint_level, 1);
    assert_eq!(
        submission.session.hint.as_ref().map(|hint| hint.source),
        Some(TutorHintSource::Prepared)
    );
    assert_eq!(submission.verdict.verdict_name(), "Incorrect");
    assert_eq!(row_count(&submission_db, "attempts"), 1);
    assert_eq!(row_count(&submission_db, "mastery_events"), 1);
}

#[tokio::test]
async fn mock_ollama_phrase_uses_at_most_one_retry_and_falls_back() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    let prepared = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x^2 + 2*x + 4"),
    )
    .expect("prepared incorrect")
    .session;

    let server = support::MockServer::start(vec![
        support::MockResponse::json(500, "{\"error\":\"first\"}\n"),
        support::MockResponse::json(500, "{\"error\":\"second\"}\n"),
    ]);
    let client = support::test_client(&server, Duration::from_secs(5));
    let result = phrase_tutor_hint(
        &database,
        &catalog,
        &prepared,
        &enabled_options(),
        Some(&client),
    )
    .await;
    assert_eq!(result, prepared);
    assert_eq!(server.requests(), 2, "one initial attempt plus one retry");
}

#[tokio::test]
async fn mock_ollama_phrase_accepts_success_after_one_retry() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    let prepared = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x^2 + 2*x + 4"),
    )
    .expect("prepared incorrect")
    .session;
    let response_json = serde_json::json!({
        "text": "How do you expand (a + b)^2 without omitting the middle term?"
    })
    .to_string();
    let body = format!(
        "{}{}",
        support::content_frame(&response_json),
        support::done_frame(20, 1_000_000_000)
    );
    let server = support::MockServer::start(vec![
        support::MockResponse::json(500, "{\"error\":\"retry\"}\n"),
        support::MockResponse::json(200, body),
    ]);
    let client = support::test_client(&server, Duration::from_secs(5));
    let result = phrase_tutor_hint(
        &database,
        &catalog,
        &prepared,
        &enabled_options(),
        Some(&client),
    )
    .await;
    assert_eq!(server.requests(), 2);
    let hint = result.hint.as_ref().expect("hint");
    assert_eq!(hint.source, TutorHintSource::Ollama);
    assert_eq!(
        hint.text,
        "How do you expand (a + b)^2 without omitting the middle term?"
    );
}

#[tokio::test]
async fn stale_response_is_ignored_and_await_holds_no_database_lock() {
    let (_directory, path) = temporary_database();
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let wrong = answer("x^2 + 2*x + 4");
    let database = Arc::new(Database::open(&path).expect("database"));
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    let prepared = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &wrong,
    )
    .expect("first incorrect")
    .session;

    let hook_database = Arc::clone(&database);
    let hook_catalog = catalog.clone();
    let hook_session_id = prepared.session_id;
    let hook_revision = prepared.revision;
    let hook_answer = wrong.clone();
    let hook: Hook = Arc::new(move || {
        let _ = submit_tutor_answer(
            &hook_database,
            &hook_catalog,
            hook_session_id,
            hook_revision,
            &hook_answer,
        )
        .expect("hook submission while LLM call is pending");
    });
    let fake = FakeHintClient::with_hook(
        r#"{"text":"Which expansion pattern keeps the middle term?"}"#,
        hook,
    );
    let result = phrase_tutor_hint(
        database.as_ref(),
        &catalog,
        &prepared,
        &enabled_options(),
        Some(&fake),
    )
    .await;
    assert_eq!(
        result, prepared,
        "stale LLM phrasing must be ignored after revision advanced"
    );
    assert_eq!(fake.calls(), 1);
    let latest = start_or_resume_tutor(database.as_ref(), &catalog).expect("latest snapshot");
    assert_eq!(latest.revision, prepared.revision + 1);
    assert_eq!(latest.hint_level, 2);
    assert_eq!(
        latest.hint.as_ref().map(|hint| hint.source),
        Some(TutorHintSource::Prepared)
    );
    let second_text = catalog
        .get("algebra-expand-square")
        .expect("item")
        .hints
        .rule_reminder
        .clone();
    assert_eq!(
        latest.hint.as_ref().map(|hint| hint.text.as_str()),
        Some(second_text.as_str())
    );
    assert_ne!(
        result.hint.as_ref().map(|hint| hint.text.as_str()),
        Some("Which expansion pattern keeps the middle term?")
    );

    let stale_fake =
        FakeHintClient::raw(r#"{"text":"Which expansion pattern keeps the middle term?"}"#);
    let stale_before_call = phrase_tutor_hint(
        database.as_ref(),
        &catalog,
        &prepared,
        &enabled_options(),
        Some(&stale_fake),
    )
    .await;
    assert_eq!(stale_before_call, prepared);
    assert_eq!(stale_fake.calls(), 0);
}

#[tokio::test]
async fn reteach_has_no_hint_call_and_worked_example_stays_authored() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    let wrong = answer("x^2 + 2*x + 4");
    let mut revision = start.revision;
    let mut last = None;
    for _ in 0..3 {
        let submission =
            submit_tutor_answer(&database, &catalog, start.session_id, revision, &wrong)
                .expect("prepared incorrect");
        revision = submission.session.revision;
        last = Some(submission.session);
    }
    let reteach_snapshot = last.expect("reteach snapshot");
    assert_eq!(reteach_snapshot.phase, TutorPhase::Reteach);
    assert_eq!(reteach_snapshot.hint, None);
    let authored = catalog
        .get("algebra-expand-square")
        .expect("item")
        .worked_example
        .clone();
    assert_eq!(
        reteach_snapshot
            .reteach
            .as_ref()
            .map(|reteach| &reteach.worked_example),
        Some(&authored)
    );
    let fake = FakeHintClient::raw(r#"{"text":"Which expansion pattern keeps the middle term?"}"#);
    let result = phrase_tutor_hint(
        &database,
        &catalog,
        &reteach_snapshot,
        &enabled_options(),
        Some(&fake),
    )
    .await;
    assert_eq!(result, reteach_snapshot);
    assert_eq!(fake.calls(), 0);
    assert_eq!(
        result
            .reteach
            .as_ref()
            .map(|reteach| &reteach.worked_example),
        Some(&authored)
    );
}

#[tokio::test]
async fn rejects_spelled_out_scalar_answer_disguised_as_prose() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    seed_mastery(&database, &catalog, 0.95, &[("limits-and-continuity", 0.3)]);
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    assert_eq!(
        start.item.as_ref().map(|item| item.id.as_str()),
        Some("limit-removable-hole")
    );
    let snapshot = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("0"),
    )
    .expect("wrong limit")
    .session;
    let fake = FakeHintClient::raw(r#"{"text":"The answer is four."}"#);
    let result = phrase_tutor_hint(
        &database,
        &catalog,
        &snapshot,
        &enabled_options(),
        Some(&fake),
    )
    .await;
    assert_eq!(result, snapshot);
    assert_eq!(fake.calls(), 1);
    assert_eq!(
        result.hint.as_ref().map(|hint| hint.source),
        Some(TutorHintSource::Prepared)
    );
}

#[tokio::test]
async fn rejects_unicode_multiplication_derivative_answer() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    seed_mastery(&database, &catalog, 0.95, &[("power-rule", 0.3)]);
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    assert_eq!(
        start.item.as_ref().map(|item| item.id.as_str()),
        Some("direct-square")
    );
    let snapshot = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x"),
    )
    .expect("wrong derivative")
    .session;
    let fake = FakeHintClient::raw(r#"{"text":"Try 2×x."}"#);
    let result = phrase_tutor_hint(
        &database,
        &catalog,
        &snapshot,
        &enabled_options(),
        Some(&fake),
    )
    .await;
    assert_eq!(result, snapshot);
    assert_eq!(fake.calls(), 1);
    assert_eq!(
        result.hint.as_ref().map(|hint| hint.source),
        Some(TutorHintSource::Prepared)
    );
}

#[tokio::test]
async fn rejects_word_bag_answer_reconstruction_with_prepared_words() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    seed_mastery(
        &database,
        &catalog,
        0.95,
        &[("exponential-logarithmic-derivatives", 0.3)],
    );
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    assert_eq!(
        start.item.as_ref().map(|item| item.id.as_str()),
        Some("exp-natural-derivative")
    );
    let snapshot = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("0"),
    )
    .expect("wrong exponential derivative")
    .session;
    let fake = FakeHintClient::raw(
        r#"{"text":"The derivative of the natural exponential is the natural exponential."}"#,
    );
    let result = phrase_tutor_hint(
        &database,
        &catalog,
        &snapshot,
        &enabled_options(),
        Some(&fake),
    )
    .await;
    assert_eq!(result, snapshot);
    assert_eq!(fake.calls(), 1);
    assert_eq!(
        result.hint.as_ref().map(|hint| hint.source),
        Some(TutorHintSource::Prepared)
    );
}

#[tokio::test]
async fn rejects_changed_authored_formula_operator_order() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    let wrong = answer("x^2 + 2*x + 4");
    let first = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &wrong,
    )
    .expect("first wrong")
    .session;
    let second = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        first.revision,
        &wrong,
    )
    .expect("second wrong")
    .session;
    assert_eq!(second.hint_level, 2);
    let fake = FakeHintClient::raw(
        r#"{"text":"Use (a + b)^2 = b^2 + 2ab + a^2, then combine like terms."}"#,
    );
    let result = phrase_tutor_hint(
        &database,
        &catalog,
        &second,
        &enabled_options(),
        Some(&fake),
    )
    .await;
    assert_eq!(result, second);
    assert_eq!(fake.calls(), 1);
    assert_eq!(
        result.hint.as_ref().map(|hint| hint.source),
        Some(TutorHintSource::Prepared)
    );
}

#[tokio::test]
async fn rejects_lost_derivative_primes_in_product_rule_delivery() {
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let reminder = catalog
        .get("product-x-sin-x")
        .expect("product item")
        .hints
        .rule_reminder
        .clone();
    let cases = [
        (
            "both outer and final marks lost",
            "Product rule: (u*v) = u'*v + u*v.",
        ),
        (
            "outer derivative mark lost",
            "Product rule: (u*v) = u'*v + u*v'.",
        ),
        ("final v prime lost", "Product rule: (u*v)' = u'*v + u*v."),
        ("middle u prime lost", "Product rule: (u*v)' = u*v + u*v'."),
    ];
    let wrong = product_answer("x", "sin(x)", "1", "cos(x)", "cos(x)");
    let mut accepted = Vec::new();
    for (label, text) in cases {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("database");
        seed_mastery(&database, &catalog, 0.95, &[("product-rule", 0.3)]);
        let start = start_or_resume_tutor(&database, &catalog).expect("start");
        assert_eq!(
            start.item.as_ref().map(|item| item.id.as_str()),
            Some("product-x-sin-x")
        );
        let first = submit_tutor_answer(
            &database,
            &catalog,
            start.session_id,
            start.revision,
            &wrong,
        )
        .expect("first wrong");
        assert_eq!(first.session.hint_level, 1);
        let raw = serde_json::json!({ "text": text }).to_string();
        let fake = FakeHintClient::raw(&raw);
        let result = submit_tutor_answer_with_hints(
            &database,
            &catalog,
            start.session_id,
            first.session.revision,
            &wrong,
            &enabled_options(),
            Some(&fake),
        )
        .await
        .expect("second wrong with fake delivery");
        assert_eq!(fake.calls(), 1, "{label} must make exactly one call");
        let hint = result
            .session
            .hint
            .as_ref()
            .expect("prepared level two hint");
        assert_eq!(hint.level, 2, "{label}");
        assert_eq!(hint.kind, TutorHintKind::RuleReminder, "{label}");
        if hint.source != TutorHintSource::Prepared || hint.text != reminder {
            accepted.push(format!("{label}: {}", hint.text));
        }
    }
    assert!(
        accepted.is_empty(),
        "altered derivative formulas must fall back: {}",
        accepted.join("; ")
    );
}

async fn submit_limit_infinity_level_two_with_hint(text: &str) -> (TutorSessionSnapshot, usize) {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    seed_mastery(&database, &catalog, 0.95, &[("limits-and-continuity", 0.3)]);
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    assert_eq!(
        start.item.as_ref().map(|item| item.id.as_str()),
        Some("limit-removable-hole")
    );
    let wrong = answer("0");
    let first = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &wrong,
    )
    .expect("first removable-hole wrong");
    let second = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        first.session.revision,
        &wrong,
    )
    .expect("second removable-hole wrong");
    assert_eq!(second.session.hint_level, 2);
    let rotated = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        second.session.revision,
        &answer("4"),
    )
    .expect("correct removable-hole answer");
    assert_eq!(
        rotated.session.item.as_ref().map(|item| item.id.as_str()),
        Some("limit-infinity-rational")
    );
    assert_eq!(rotated.session.hint, None);
    let infinity_wrong = answer("0");
    let infinity_first = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        rotated.session.revision,
        &infinity_wrong,
    )
    .expect("first infinity wrong");
    assert_eq!(infinity_first.session.hint_level, 1);
    let raw = serde_json::json!({ "text": text }).to_string();
    let fake = FakeHintClient::raw(&raw);
    let result = submit_tutor_answer_with_hints(
        &database,
        &catalog,
        start.session_id,
        infinity_first.session.revision,
        &infinity_wrong,
        &enabled_options(),
        Some(&fake),
    )
    .await
    .expect("second infinity wrong with fake delivery");
    (result.session, fake.calls())
}

#[tokio::test]
async fn rejects_negated_limit_instruction_but_accepts_meaning_preserving_paraphrase() {
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let prepared = catalog
        .get("limit-infinity-rational")
        .expect("limit item")
        .hints
        .rule_reminder
        .clone();
    let negated = "Do not divide numerator and denominator by the highest power of x; lower-order terms tend to zero as x approaches infinity.";
    let (negated_session, negated_calls) = submit_limit_infinity_level_two_with_hint(negated).await;
    assert_eq!(negated_calls, 1);
    let negated_hint = negated_session
        .hint
        .as_ref()
        .expect("prepared fallback hint");
    assert_eq!(
        negated_hint.source,
        TutorHintSource::Prepared,
        "negated instruction must fall back"
    );
    assert_eq!(negated_hint.text, prepared);

    let positive = "Divide numerator and denominator by the highest power of x; lower-order terms approach zero as x tends to infinity.";
    let (positive_session, positive_calls) =
        submit_limit_infinity_level_two_with_hint(positive).await;
    assert_eq!(positive_calls, 1);
    let positive_hint = positive_session.hint.as_ref().expect("phrased hint");
    assert_eq!(
        positive_hint.source,
        TutorHintSource::Ollama,
        "meaning-preserving synonym paraphrase must stay accepted"
    );
    assert_eq!(positive_hint.text, positive);
}

#[tokio::test]
async fn rejects_bracketed_and_punctuation_attached_numeric_disclosures() {
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let limit_reminder = catalog
        .get("limit-removable-hole")
        .expect("removable limit item")
        .hints
        .rule_reminder
        .clone();
    let composition_reminder = catalog
        .get("composition-evaluate-at-point")
        .expect("composition item")
        .hints
        .rule_reminder
        .clone();

    let mut accepted = Vec::new();
    for suffix in [" [4]", " [4].", " [4],", " word[4]", " word4", " [7]"] {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("database");
        seed_mastery(&database, &catalog, 0.95, &[("limits-and-continuity", 0.3)]);
        let start = start_or_resume_tutor(&database, &catalog).expect("start");
        assert_eq!(
            start.item.as_ref().map(|item| item.id.as_str()),
            Some("limit-removable-hole")
        );
        let wrong = answer("2");
        let first = submit_tutor_answer(
            &database,
            &catalog,
            start.session_id,
            start.revision,
            &wrong,
        )
        .expect("first wrong");
        let response =
            serde_json::json!({ "text": format!("{limit_reminder}{suffix}") }).to_string();
        let fake = FakeHintClient::raw(&response);
        let result = submit_tutor_answer_with_hints(
            &database,
            &catalog,
            start.session_id,
            first.session.revision,
            &wrong,
            &enabled_options(),
            Some(&fake),
        )
        .await
        .expect("second wrong with fake delivery");
        assert_eq!(fake.calls(), 1, "{suffix} must make exactly one call");
        let hint = result
            .session
            .hint
            .as_ref()
            .expect("prepared level two hint");
        assert_eq!(hint.level, 2, "{suffix}");
        assert_eq!(hint.kind, TutorHintKind::RuleReminder, "{suffix}");
        if hint.source != TutorHintSource::Prepared || hint.text != limit_reminder {
            accepted.push(format!("limit{suffix}: {}", hint.text));
        }
    }

    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    seed_mastery(&database, &catalog, 0.95, &[("function-composition", 0.3)]);
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    assert_eq!(
        start.item.as_ref().map(|item| item.id.as_str()),
        Some("composition-evaluate-at-point")
    );
    let wrong = answer("13");
    let first = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &wrong,
    )
    .expect("first wrong");
    let response =
        serde_json::json!({ "text": format!("{composition_reminder} [19]") }).to_string();
    let fake = FakeHintClient::raw(&response);
    let result = submit_tutor_answer_with_hints(
        &database,
        &catalog,
        start.session_id,
        first.session.revision,
        &wrong,
        &enabled_options(),
        Some(&fake),
    )
    .await
    .expect("second wrong with fake delivery");
    assert_eq!(fake.calls(), 1);
    let hint = result
        .session
        .hint
        .as_ref()
        .expect("prepared level two hint");
    assert_eq!(hint.level, 2);
    assert_eq!(hint.kind, TutorHintKind::RuleReminder);
    if hint.source != TutorHintSource::Prepared || hint.text != composition_reminder {
        accepted.push(format!("composition [19]: {}", hint.text));
    }

    assert!(
        accepted.is_empty(),
        "unaccounted numeric text must fall back: {}",
        accepted.join("; ")
    );
}

#[test]
fn prepared_hints_audit_blocks_direct_answers_for_all_items() {
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    assert_eq!(catalog.items().len(), 24);
    let mut findings = Vec::new();
    for item in catalog.items() {
        if item.hints.guiding_question.trim().is_empty() {
            findings.push(format!("{} guiding hint empty", item.id));
        }
        if item.hints.rule_reminder.trim().is_empty() {
            findings.push(format!("{} rule hint empty", item.id));
        }
        if item
            .hints
            .guiding_question
            .eq_ignore_ascii_case(&item.hints.rule_reminder)
        {
            findings.push(format!("{} hints are identical", item.id));
        }
        for (level, text) in [
            (1, item.hints.guiding_question.as_str()),
            (2, item.hints.rule_reminder.as_str()),
        ] {
            for finding in prepared_hint_findings(&item.id, text) {
                findings.push(format!("{} L{level}: {finding}", item.id));
            }
        }
    }
    assert!(
        findings.is_empty(),
        "prepared hint answer-disclosure audit: {}",
        findings.join("; ")
    );
}

#[tokio::test]
async fn disabled_fallback_and_resume_delivery_stays_safe_for_trig_and_exp_items() {
    exercise_two_item_skill_hints(
        "trigonometric-derivatives",
        SkillHintCase {
            item: "trig-sine-derivative",
            wrong: "sin(x)",
            correct: "cos(x)",
            leak: "The derivative is cos(x).",
        },
        SkillHintCase {
            item: "trig-cosine-derivative",
            wrong: "sin(x)",
            correct: "cos(x)",
            leak: "The derivative is -sin(x).",
        },
    )
    .await;
    exercise_two_item_skill_hints(
        "exponential-logarithmic-derivatives",
        SkillHintCase {
            item: "exp-natural-derivative",
            wrong: "1",
            correct: "exp(x)",
            leak: "The derivative is exp(x).",
        },
        SkillHintCase {
            item: "log-natural-derivative",
            wrong: "ln(x)",
            correct: "1/x",
            leak: "The derivative is 1/x.",
        },
    )
    .await;
}

#[tokio::test]
async fn localized_prepared_hint_stays_safe_when_optional_phrasing_falls_back() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let item = catalog.get("algebra-expand-square").expect("algebra item");
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    let english = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x^2 + 2*x + 4"),
    )
    .expect("first wrong")
    .session;
    let localized = localize_tutor_snapshot(&catalog, &english, TutorLanguage::Vietnamese);
    assert_eq!(
        localized.hint.as_ref().map(|hint| hint.text.as_str()),
        Some(item.vi.hints.guiding_question.as_str())
    );
    let fake = FakeHintClient::raw(
        r#"{"text":"How do you expand (a + b)^2 without dropping the middle term?"}"#,
    );
    let result = phrase_tutor_hint(
        &database,
        &catalog,
        &localized,
        &enabled_options(),
        Some(&fake),
    )
    .await;
    assert_eq!(result, localized);
    assert_eq!(fake.calls(), 1);
    assert_eq!(
        result.hint.as_ref().map(|hint| hint.source),
        Some(TutorHintSource::Prepared)
    );
    let serialized = serde_json::to_string(&result).expect("localized hint json");
    assert!(!serialized.contains(&item.vi.hints.rule_reminder));
    assert!(!serialized.contains("workedExample"));
}

#[tokio::test]
async fn prepared_hint_metadata_serializes_only_current_hint() {
    let (_directory, path) = temporary_database();
    let database = Database::open(&path).expect("database");
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let start = start_or_resume_tutor(&database, &catalog).expect("start");
    let serialized_start = serde_json::to_value(&start).expect("start JSON");
    assert!(serialized_start["hint"].is_null());

    let first = submit_tutor_answer(
        &database,
        &catalog,
        start.session_id,
        start.revision,
        &answer("x^2 + 2*x + 4"),
    )
    .expect("first wrong")
    .session;
    assert_eq!(first.hint_level, 1);
    assert_eq!(
        first.hint.as_ref().map(|hint| hint.kind),
        Some(TutorHintKind::GuidingQuestion)
    );
    assert_eq!(
        first.hint.as_ref().map(|hint| hint.source),
        Some(TutorHintSource::Prepared)
    );
}

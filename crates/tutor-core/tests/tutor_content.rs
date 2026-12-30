use std::collections::BTreeSet;

use serde_json::{Value, json};

use tutor_core::practice::{PracticeVerdict, built_in_catalog};
use tutor_core::tutor::{
    MIN_ITEMS_PER_SKILL, TutorAnswers, TutorCatalog, TutorContentError, TutorGrading,
    TutorLanguage, built_in_tutor_catalog, grade_tutor_answer, parse_tutor_catalog,
};

const TUTOR_JSON: &str = include_str!("../../../content/tutor.json");

const CONCEPT_IDS: [&str; 12] = [
    "algebraic-manipulation",
    "limits-and-continuity",
    "function-composition",
    "derivative-definition",
    "power-rule",
    "sum-and-constant-rules",
    "trigonometric-derivatives",
    "exponential-logarithmic-derivatives",
    "product-rule",
    "quotient-rule",
    "chain-rule",
    "implicit-differentiation",
];

fn tutor_value() -> Value {
    serde_json::from_str(TUTOR_JSON).expect("valid tutor fixture JSON")
}

fn parse_value(value: &Value) -> Result<TutorCatalog, TutorContentError> {
    let concept_catalog = built_in_catalog().expect("built-in concept catalog");
    parse_tutor_catalog(
        &serde_json::to_string(value).expect("serialize tutor fixture"),
        &concept_catalog,
    )
}

fn item_mut<'a>(value: &'a mut Value, id: &str) -> &'a mut Value {
    value["items"]
        .as_array_mut()
        .expect("tutor items array")
        .iter_mut()
        .find(|item| item["id"] == json!(id))
        .expect("tutor fixture item")
}

fn map(pairs: &[(&str, &str)]) -> TutorAnswers {
    pairs
        .iter()
        .map(|(field, value)| ((*field).to_string(), (*value).to_string()))
        .collect()
}

fn answer(expression: &str) -> TutorAnswers {
    map(&[("answer", expression)])
}

fn product(u: &str, v: &str, u_prime: &str, v_prime: &str, result: &str) -> TutorAnswers {
    map(&[
        ("u", u),
        ("v", v),
        ("uPrime", u_prime),
        ("vPrime", v_prime),
        ("result", result),
    ])
}

fn quotient(u: &str, v: &str, u_prime: &str, v_prime: &str, result: &str) -> TutorAnswers {
    map(&[
        ("u", u),
        ("v", v),
        ("uPrime", u_prime),
        ("vPrime", v_prime),
        ("result", result),
    ])
}

fn composition(
    outer: &str,
    inner: &str,
    outer_prime: &str,
    inner_prime: &str,
    result: &str,
) -> TutorAnswers {
    map(&[
        ("outer", outer),
        ("inner", inner),
        ("outerPrime", outer_prime),
        ("innerPrime", inner_prime),
        ("result", result),
    ])
}

#[test]
fn builtin_catalog_covers_all_twelve_skills_with_reviewed_content() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");
    assert_eq!(catalog.version(), 1);
    assert_eq!(catalog.concepts().len(), 12);
    assert_eq!(
        catalog
            .concepts()
            .iter()
            .map(|concept| concept.id.as_str())
            .collect::<Vec<_>>(),
        CONCEPT_IDS
    );
    assert_eq!(catalog.items().len(), 24);

    for concept in catalog.concepts() {
        let items: Vec<_> = catalog.items_for_concept(&concept.id).collect();
        assert!(
            items.len() >= MIN_ITEMS_PER_SKILL,
            "skill {} needs at least two items",
            concept.id
        );
        let ids: BTreeSet<&str> = items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids.len(), items.len(), "item IDs must be distinct");
        let prompts: BTreeSet<String> = items
            .iter()
            .map(|item| item.prompt.to_ascii_lowercase())
            .collect();
        assert_eq!(
            prompts.len(),
            items.len(),
            "prompts must be distinct within {}",
            concept.id
        );
        for item in items {
            assert_eq!(item.concept_id, concept.id);
            assert_eq!(item.concept_name, concept.name);
            assert!(!item.title.trim().is_empty());
            assert!(!item.prompt.trim().is_empty());
            assert!(!item.hints.guiding_question.trim().is_empty());
            assert!(!item.hints.rule_reminder.trim().is_empty());
            assert!(
                !item
                    .hints
                    .guiding_question
                    .eq_ignore_ascii_case(&item.hints.rule_reminder)
            );
            assert!(!item.worked_example.title.trim().is_empty());
            assert!(!item.worked_example.prompt.trim().is_empty());
            assert!(item.worked_example.steps.len() >= 2);
            assert!(
                item.worked_example
                    .steps
                    .iter()
                    .all(|step| !step.trim().is_empty())
            );
            assert!(!item.worked_example.answer.trim().is_empty());
        }
    }
}

#[test]
fn localized_catalog_copy_is_reviewed_and_keeps_canonical_summaries() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");
    assert_eq!(catalog.version(), 1);
    assert_eq!(catalog.concepts().len(), 12);
    for concept in catalog.concepts() {
        let name = catalog
            .concept_name_in(&concept.id, TutorLanguage::Vietnamese)
            .expect("vietnamese concept name");
        let english_name = catalog
            .concept_name_in(&concept.id, TutorLanguage::English)
            .expect("english concept name");
        assert_ne!(name, english_name);
        assert_eq!(english_name, concept.name);
        assert!(!name.is_ascii());
    }
    let power_rule_name = catalog
        .concept_name_in("power-rule", TutorLanguage::Vietnamese)
        .expect("power rule vietnamese name");
    assert!(power_rule_name.contains('\u{1eaf}'));
    assert!(power_rule_name.contains('\u{0169}'));
    assert!(power_rule_name.contains('\u{1eeb}'));
    for item in catalog.items() {
        let vi = &item.vi;
        assert!(!vi.title.trim().is_empty());
        assert!(!vi.prompt.trim().is_empty());
        assert!(!vi.hints.guiding_question.trim().is_empty());
        assert!(!vi.hints.rule_reminder.trim().is_empty());
        assert!(
            !vi.hints
                .guiding_question
                .eq_ignore_ascii_case(&vi.hints.rule_reminder)
        );
        assert_eq!(
            vi.worked_example.steps.len(),
            item.worked_example.steps.len()
        );
        assert!(vi.worked_example.steps.len() >= 2);
        assert!(
            vi.worked_example
                .steps
                .iter()
                .all(|step| !step.trim().is_empty())
        );
        assert!(!vi.worked_example.title.trim().is_empty());
        assert!(!vi.worked_example.prompt.trim().is_empty());
        assert_eq!(vi.worked_example.answer, item.worked_example.answer);
        assert_ne!(vi.title, item.title);
        assert_ne!(vi.prompt, item.prompt);
        assert!(!vi.title.is_ascii());
        assert!(!vi.prompt.is_ascii());
        assert_eq!(item.summary(), item.summary_in(TutorLanguage::English));
        let english =
            serde_json::to_value(item.summary_in(TutorLanguage::English)).expect("english summary");
        let vietnamese = serde_json::to_value(item.summary_in(TutorLanguage::Vietnamese))
            .expect("vietnamese summary");
        let english_keys: BTreeSet<&str> = english
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        let vietnamese_keys: BTreeSet<&str> = vietnamese
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(english_keys, vietnamese_keys);
        assert_eq!(vietnamese["id"], item.id);
        assert_eq!(vietnamese["conceptId"], item.concept_id);
        assert_eq!(vietnamese["conceptName"], item.concept_name_vi);
        assert_eq!(vietnamese["title"], vi.title);
        assert_eq!(vietnamese["prompt"], vi.prompt);
        let text = vietnamese.to_string();
        for hidden in [
            "grading",
            "target",
            "hints",
            "workedExample",
            "guidingQuestion",
            "ruleReminder",
            vi.hints.guiding_question.as_str(),
            vi.hints.rule_reminder.as_str(),
            vi.worked_example.answer.as_str(),
        ] {
            if hidden.len() > 8 {
                assert!(
                    !text.contains(hidden),
                    "localized summary for {} leaked {hidden}",
                    item.id
                );
            }
        }
    }
    let first = catalog.get("algebra-expand-square").expect("first item");
    assert!(
        first.vi.title.contains('\u{1ec3}'),
        "representative Vietnamese title must contain the expected diacritic"
    );
    assert!(first.vi.title.contains('\u{01b0}'));
    assert_eq!(first.vi.worked_example.answer, "x^2 + 10*x + 25");
}

#[test]
fn rejects_invalid_localized_content() {
    let mut value = tutor_value();
    value["conceptNames"]["vi"]
        .as_object_mut()
        .expect("concept names")
        .remove("power-rule");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidLocalization { target, .. }) if target == "power-rule"
    ));

    let mut value = tutor_value();
    value["conceptNames"]["vi"]["power-rule"] = json!(" ");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidLocalization { target, .. }) if target == "power-rule"
    ));

    let mut value = tutor_value();
    value["conceptNames"]["vi"]["unknown-concept"] = json!("unknown");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidLocalization { target, .. }) if target == "unknown-concept"
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["vi"]["title"] = json!(" ");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidItem { item_id, message })
            if item_id == "algebra-expand-square" && message == "Vietnamese title is empty"
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["vi"]["prompt"] = json!("");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidItem { item_id, message })
            if item_id == "algebra-expand-square" && message == "Vietnamese prompt is empty"
    ));

    let mut value = tutor_value();
    let same =
        item_mut(&mut value, "algebra-expand-square")["vi"]["hints"]["guidingQuestion"].clone();
    item_mut(&mut value, "algebra-expand-square")["vi"]["hints"]["ruleReminder"] = same;
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidHints { item_id, .. }) if item_id == "algebra-expand-square"
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["vi"]["workedExample"]["steps"] = json!(["one"]);
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidWorkedExample { item_id, .. })
            if item_id == "algebra-expand-square"
    ));

    let mut value = tutor_value();
    let first_vi_prompt = item_mut(&mut value, "algebra-expand-square")["vi"]["prompt"].clone();
    item_mut(&mut value, "algebra-factor-difference")["vi"]["prompt"] = first_vi_prompt;
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidItem { item_id, message })
            if item_id == "algebra-factor-difference" && message == "duplicate Vietnamese prompt"
    ));
}

#[test]
fn preserves_the_four_existing_practice_items_and_ids() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");
    let practice = built_in_catalog().expect("built-in practice catalog");
    assert_eq!(practice.len(), 4);
    let practice_ids: Vec<&str> = practice
        .exercises()
        .iter()
        .map(|exercise| exercise.id.as_str())
        .collect();
    assert_eq!(
        practice_ids,
        [
            "direct-square",
            "product-x-sin-x",
            "quotient-sin-x-over-x",
            "composition-sin-x-squared"
        ]
    );

    for exercise in practice.exercises() {
        let item = catalog
            .get(&exercise.id)
            .unwrap_or_else(|| panic!("tutor catalog keeps {}", exercise.id));
        assert_eq!(item.concept_id, exercise.concept_id);
        assert_eq!(item.title, exercise.title);
        assert_eq!(item.prompt, exercise.prompt);
        match &item.grading {
            TutorGrading::Derivative {
                input_form,
                function,
                variable,
                outer_variable,
                interval,
                seed,
                allowed_functions,
            } => {
                assert_eq!(*input_form, exercise.input_form);
                assert_eq!(function, &exercise.function);
                assert_eq!(variable, &exercise.variable);
                assert_eq!(outer_variable, &exercise.outer_variable);
                assert_eq!(*interval, exercise.interval);
                assert_eq!(*seed, exercise.seed);
                assert_eq!(allowed_functions, &exercise.allowed_functions);
            }
            TutorGrading::Expression { .. } => {
                panic!(
                    "Practice item {} must remain derivative grading",
                    exercise.id
                )
            }
        }
    }
}

#[test]
fn every_item_grades_hand_verified_correct_and_wrong_answers() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");
    let cases = vec![
        (
            "algebra-expand-square",
            answer("x^2 + 4*x + 4"),
            answer("x^2 + 2*x + 4"),
        ),
        (
            "algebra-factor-difference",
            answer("x + 3"),
            answer("x - 3"),
        ),
        ("limit-removable-hole", answer("4"), answer("2")),
        ("limit-infinity-rational", answer("3"), answer("1")),
        ("composition-evaluate-at-point", answer("19"), answer("13")),
        (
            "composition-build-formula",
            answer("3*x + 1"),
            answer("3*x + 3"),
        ),
        (
            "derivative-definition-linear-quotient",
            answer("3"),
            answer("1"),
        ),
        (
            "derivative-definition-tangent-slope",
            answer("6"),
            answer("3"),
        ),
        ("direct-square", answer("2*x"), answer("x")),
        ("power-cube", answer("3*x^2"), answer("3*x")),
        (
            "sum-polynomial-quadratic",
            answer("6*x + 2"),
            answer("3*x + 2"),
        ),
        ("sum-cubic-constant", answer("6*x^2"), answer("6*x^3")),
        ("trig-sine-derivative", answer("cos(x)"), answer("sin(x)")),
        (
            "trig-cosine-derivative",
            answer("-sin(x)"),
            answer("sin(x)"),
        ),
        ("exp-natural-derivative", answer("exp(x)"), answer("1")),
        ("log-natural-derivative", answer("1/x"), answer("ln(x)")),
        (
            "product-x-sin-x",
            product("x", "sin(x)", "1", "cos(x)", "sin(x) + x*cos(x)"),
            product("x", "sin(x)", "1", "cos(x)", "cos(x)"),
        ),
        (
            "product-x-exp",
            answer("exp(x) + x*exp(x)"),
            answer("exp(x)"),
        ),
        (
            "quotient-sin-x-over-x",
            quotient("sin(x)", "x", "cos(x)", "1", "(x*cos(x) - sin(x))/x^2"),
            quotient("sin(x)", "x", "cos(x)", "1", "cos(x)"),
        ),
        (
            "quotient-x-squared-over-exp",
            answer("(2*x - x^2)/exp(x)"),
            answer("2*x/exp(x)"),
        ),
        (
            "composition-sin-x-squared",
            composition("sin(t)", "x^2", "cos(t)", "2*x", "cos(x^2)*2*x"),
            composition("sin(t)", "x^2", "cos(t)", "2*x", "cos(x^2)"),
        ),
        (
            "chain-exp-square",
            answer("2*x*exp(x^2)"),
            answer("exp(x^2)"),
        ),
        ("implicit-circle-slope", answer("-3/4"), answer("3/4")),
        ("implicit-product-slope", answer("-3/2"), answer("-2/3")),
    ];

    let mut seen = BTreeSet::new();
    for (item_id, correct, wrong) in cases {
        assert!(seen.insert(item_id), "duplicate case for {item_id}");
        assert!(catalog.get(item_id).is_some(), "missing item {item_id}");
        let verdict = grade_tutor_answer(&catalog, item_id, &correct)
            .unwrap_or_else(|error| panic!("{item_id} correct grade failed: {error}"));
        assert!(
            matches!(verdict, PracticeVerdict::Verified { .. }),
            "{item_id} correct answer must verify, got {verdict:?}"
        );
        let verdict = grade_tutor_answer(&catalog, item_id, &wrong)
            .unwrap_or_else(|error| panic!("{item_id} wrong grade failed: {error}"));
        assert!(
            matches!(verdict, PracticeVerdict::Incorrect { .. }),
            "{item_id} wrong answer must be Incorrect, got {verdict:?}"
        );
    }
    assert_eq!(seen.len(), 24);
    assert_eq!(seen.len(), catalog.items().len());
}

#[test]
fn expression_items_use_declared_safe_domains_and_equivalence() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");

    for (id, expected_target, expected_domain) in [
        ("limit-removable-hole", "4", (3.0, 4.0)),
        ("limit-infinity-rational", "3", (2.0, 3.0)),
        ("implicit-circle-slope", "-3/4", (1.0, 2.0)),
        ("implicit-product-slope", "-3/2", (1.0, 2.0)),
    ] {
        let item = catalog.get(id).expect("expression item");
        match &item.grading {
            TutorGrading::Expression {
                target,
                variable,
                scalar,
                domain,
                seed,
                allowed_functions,
            } => {
                assert_eq!(target.replace(' ', ""), expected_target);
                assert_eq!(variable, "x");
                assert!(*scalar);
                assert_eq!(
                    *domain,
                    tutor_core::practice::PracticeInterval {
                        lower: expected_domain.0,
                        upper: expected_domain.1,
                    }
                );
                assert_eq!(*seed, 42);
                assert!(allowed_functions.is_empty());
            }
            other => panic!("{id} must be an expression target, got {other:?}"),
        }
    }

    let limit_item = catalog.get("limit-removable-hole").expect("limit item");
    let TutorGrading::Expression { domain, .. } = &limit_item.grading else {
        panic!("limit item must use a constant expression target");
    };
    assert!(
        domain.lower > 2.0,
        "limit domain must stay away from the hole at x = 2"
    );

    for equivalent in ["-3/4", "-0.75", "-6/8"] {
        let verdict = grade_tutor_answer(&catalog, "implicit-circle-slope", &answer(equivalent))
            .expect("grade implicit slope");
        assert!(
            matches!(verdict, PracticeVerdict::Verified { .. }),
            "{equivalent} should match -3/4"
        );
    }
    let verdict = grade_tutor_answer(&catalog, "implicit-circle-slope", &answer("0.75"))
        .expect("grade wrong implicit slope");
    assert!(matches!(verdict, PracticeVerdict::Incorrect { .. }));
}

#[test]
fn grading_reports_field_errors_and_rejects_malformed_requests() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");

    assert_eq!(
        grade_tutor_answer(&catalog, "missing-item", &answer("1")),
        Err(tutor_core::tutor::TutorGradingError::UnknownItem(
            "missing-item".to_string()
        ))
    );
    assert_eq!(
        grade_tutor_answer(&catalog, "direct-square", &TutorAnswers::new()),
        Err(tutor_core::tutor::TutorGradingError::MalformedRequest(
            "missing field: answer".to_string()
        ))
    );
    assert_eq!(
        grade_tutor_answer(
            &catalog,
            "direct-square",
            &map(&[("answer", "2*x"), ("extra", "1")])
        ),
        Err(tutor_core::tutor::TutorGradingError::MalformedRequest(
            "unknown field: extra".to_string()
        ))
    );

    let verdict = grade_tutor_answer(&catalog, "direct-square", &answer("x +"))
        .expect("malformed expression still grades as Unverified");
    match verdict {
        PracticeVerdict::Unverified { field, .. } => assert_eq!(field.as_deref(), Some("answer")),
        other => panic!("expected Unverified, got {other:?}"),
    }

    let malformed_product = product("x +", "sin(x)", "1", "cos(x)", "sin(x) + x*cos(x)");
    let verdict = grade_tutor_answer(&catalog, "product-x-sin-x", &malformed_product)
        .expect("malformed decomposition grades as Unverified");
    match verdict {
        PracticeVerdict::Unverified { field, .. } => assert_eq!(field.as_deref(), Some("u")),
        other => panic!("expected Unverified, got {other:?}"),
    }

    let malformed_composition = composition("sin(t", "x^2", "cos(t)", "2*x", "cos(x^2)*2*x");
    let verdict = grade_tutor_answer(
        &catalog,
        "composition-sin-x-squared",
        &malformed_composition,
    )
    .expect("malformed composition grades as Unverified");
    match verdict {
        PracticeVerdict::Unverified { field, .. } => assert_eq!(field.as_deref(), Some("outer")),
        other => panic!("expected Unverified, got {other:?}"),
    }
}

#[test]
fn safe_summaries_exclude_private_grading_targets_hints_and_worked_examples() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");
    let expected_keys: BTreeSet<&str> = [
        "answerFields",
        "conceptId",
        "conceptName",
        "id",
        "prompt",
        "title",
    ]
    .into_iter()
    .collect();

    for item in catalog.items() {
        let summary = catalog.summary(&item.id).expect("summary for item");
        let serialized = serde_json::to_value(&summary).expect("serialize summary");
        let object = serialized.as_object().expect("summary object");
        let keys: BTreeSet<&str> = object.keys().map(String::as_str).collect();
        assert_eq!(keys, expected_keys);
        let text = serde_json::to_string(&summary).expect("summary text");
        for hidden in [
            "grading",
            "target",
            "hints",
            "workedExample",
            "guidingQuestion",
            "ruleReminder",
            "steps",
            "allowedFunctions",
            "seed",
            item.worked_example.answer.as_str(),
            item.hints.rule_reminder.as_str(),
        ] {
            if hidden.len() > 8 {
                assert!(
                    !text.contains(hidden),
                    "summary for {} leaks private content {hidden}",
                    item.id
                );
            }
        }
    }

    let direct = catalog.summary("direct-square").expect("direct summary");
    assert_eq!(direct.answer_fields, vec!["answer"]);
    let product = catalog.summary("product-x-sin-x").expect("product summary");
    assert_eq!(
        product.answer_fields,
        vec!["u", "v", "uPrime", "vPrime", "result"]
    );
    let composition = catalog
        .summary("composition-sin-x-squared")
        .expect("composition summary");
    assert_eq!(
        composition.answer_fields,
        vec!["outer", "inner", "outerPrime", "innerPrime", "result"]
    );

    let practice = built_in_catalog().expect("built-in practice catalog");
    let practice_payload =
        serde_json::to_value(practice.get("direct-square").expect("practice item"))
            .expect("serialize practice item");
    assert!(
        practice_payload.get("errorTemplates").is_none(),
        "Practice payload must stay free of internal templates"
    );
}

#[test]
fn rejects_catalog_shape_ids_references_and_coverage() {
    let concept_catalog = built_in_catalog().expect("built-in concept catalog");
    assert!(matches!(
        parse_tutor_catalog("{", &concept_catalog),
        Err(TutorContentError::InvalidJson(_))
    ));

    let mut value = tutor_value();
    value["version"] = json!(2);
    assert_eq!(
        parse_value(&value),
        Err(TutorContentError::UnsupportedVersion(2))
    );

    let mut value = tutor_value();
    value["items"] = json!([]);
    assert_eq!(parse_value(&value), Err(TutorContentError::NoItems));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["id"] = json!("Bad Id");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidId { id }) if id == "Bad Id"
    ));

    let mut value = tutor_value();
    let duplicate = value["items"][0].clone();
    value["items"]
        .as_array_mut()
        .expect("items array")
        .push(duplicate);
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::DuplicateItemId(id)) if id == "algebra-expand-square"
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["conceptId"] = json!("missing-concept");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::UnknownConcept { item_id, concept_id })
            if item_id == "algebra-expand-square" && concept_id == "missing-concept"
    ));

    let mut value = tutor_value();
    value["items"]
        .as_array_mut()
        .expect("items array")
        .retain(|item| item["conceptId"] != json!("power-rule"));
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::MissingCoverage { concept_id, item_count })
            if concept_id == "power-rule" && item_count == 0
    ));

    let mut value = tutor_value();
    value["items"]
        .as_array_mut()
        .expect("items array")
        .retain(|item| item["id"] != json!("direct-square"));
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::MissingCoverage { concept_id, item_count })
            if concept_id == "power-rule" && item_count == 1
    ));

    let mut value = tutor_value();
    let first_prompt = item_mut(&mut value, "algebra-expand-square")["prompt"].clone();
    item_mut(&mut value, "algebra-factor-difference")["prompt"] =
        json!(first_prompt.as_str().expect("prompt").to_ascii_uppercase());
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::DuplicatePrompt { concept_id, .. })
            if concept_id == "algebraic-manipulation"
    ));
}

#[test]
fn rejects_invalid_item_text_hints_and_worked_examples() {
    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["title"] = json!(" ");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidItem { item_id, message })
            if item_id == "algebra-expand-square" && message == "title is empty"
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["prompt"] = json!("");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidItem { item_id, message })
            if item_id == "algebra-expand-square" && message == "prompt is empty"
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["hints"]["guidingQuestion"] = json!(" ");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidHints { item_id, .. })
            if item_id == "algebra-expand-square"
    ));

    let mut value = tutor_value();
    let guiding = item_mut(&mut value, "algebra-expand-square")["hints"]["guidingQuestion"].clone();
    item_mut(&mut value, "algebra-expand-square")["hints"]["ruleReminder"] = guiding;
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidHints { item_id, message })
            if item_id == "algebra-expand-square" && message == "hints must be distinct"
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["hints"]["ruleReminder"] = json!("");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidHints { item_id, .. })
            if item_id == "algebra-expand-square"
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["workedExample"]["steps"] = json!(["one step"]);
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidWorkedExample { item_id, .. })
            if item_id == "algebra-expand-square"
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["workedExample"]["steps"] =
        json!(["first step", " "]);
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidWorkedExample { item_id, message })
            if item_id == "algebra-expand-square" && message == "step is empty"
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["workedExample"]["answer"] = json!("");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidWorkedExample { item_id, .. })
            if item_id == "algebra-expand-square"
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["workedExample"]["title"] = json!(" ");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidWorkedExample { item_id, .. })
            if item_id == "algebra-expand-square"
    ));
}

#[test]
fn rejects_invalid_grading_definitions() {
    let mut value = tutor_value();
    item_mut(&mut value, "power-cube")["grading"]["allowedFunctions"] = json!(["abs"]);
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "power-cube" && message.contains("unknown function abs")
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "power-cube")["grading"]["allowedFunctions"] = json!(["sqrt", "sqrt"]);
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "power-cube" && message.contains("repeats allowed function")
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "power-cube")["grading"]["variable"] = json!("sin");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "power-cube" && message.contains("invalid grammar")
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "power-cube")["grading"]["function"] = json!("x +");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "power-cube" && message.contains("invalid function")
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "power-cube")["grading"]["function"] = json!("cos(x)");
    item_mut(&mut value, "power-cube")["grading"]["allowedFunctions"] = json!(["sin"]);
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "power-cube" && message.contains("invalid function")
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "power-cube")["grading"]["interval"] =
        json!({"lower": 1.0, "upper": -1.0});
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "power-cube" && message.contains("invalid interval")
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "power-cube")["grading"]["interval"] = json!({"lower": 0.0, "upper": 0.0});
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, .. }) if item_id == "power-cube"
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "composition-sin-x-squared")["grading"]
        .as_object_mut()
        .expect("composition grading")
        .remove("outerVariable");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "composition-sin-x-squared"
                && message.contains("composition requires outerVariable")
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "power-cube")["grading"]["outerVariable"] = json!("t");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "power-cube" && message.contains("outerVariable is only allowed")
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "composition-sin-x-squared")["grading"]["outerVariable"] = json!("2t");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "composition-sin-x-squared"
                && message.contains("invalid outerVariable")
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["grading"]["target"] = json!("x +");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "algebra-expand-square" && message.contains("invalid target")
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "algebra-expand-square")["grading"]["domain"] =
        json!({"lower": 1.0, "upper": -1.0});
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "algebra-expand-square" && message.contains("invalid domain")
    ));

    let mut value = tutor_value();
    let grading = &mut item_mut(&mut value, "algebra-expand-square")["grading"];
    grading["target"] = json!("sqrt(x)");
    grading["allowedFunctions"] = json!(["sqrt"]);
    grading["domain"] = json!({"lower": -2.0, "upper": -1.0});
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "algebra-expand-square"
                && message.contains("not sufficiently defined")
    ));

    let mut value = tutor_value();
    let grading = &mut item_mut(&mut value, "power-cube")["grading"];
    grading["function"] = json!("ln(x)");
    grading["allowedFunctions"] = json!(["ln"]);
    grading["interval"] = json!({"lower": -2.0, "upper": -1.0});
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "power-cube" && message.contains("not sufficiently defined")
    ));
}

#[test]
fn scalar_flags_cover_scalar_questions_and_invalid_scalar_content_is_rejected() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");
    let mut scalar_ids = Vec::new();
    let mut formula_ids = Vec::new();
    for item in catalog.items() {
        if let TutorGrading::Expression { scalar, .. } = &item.grading {
            if *scalar {
                scalar_ids.push(item.id.as_str());
            } else {
                formula_ids.push(item.id.as_str());
            }
        }
    }
    assert_eq!(
        scalar_ids,
        [
            "limit-removable-hole",
            "limit-infinity-rational",
            "composition-evaluate-at-point",
            "derivative-definition-tangent-slope",
            "implicit-circle-slope",
            "implicit-product-slope",
        ]
    );
    assert_eq!(
        formula_ids,
        [
            "algebra-expand-square",
            "algebra-factor-difference",
            "composition-build-formula",
            "derivative-definition-linear-quotient",
        ]
    );

    let mut value = tutor_value();
    item_mut(&mut value, "limit-infinity-rational")["grading"]
        .as_object_mut()
        .expect("expression grading")
        .remove("scalar");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidJson(_))
    ));

    let mut value = tutor_value();
    item_mut(&mut value, "limit-removable-hole")["grading"]["target"] = json!("x + 4");
    assert!(matches!(
        parse_value(&value),
        Err(TutorContentError::InvalidGrading { item_id, message })
            if item_id == "limit-removable-hole"
                && message.contains("scalar target must be variable-free")
    ));
}

#[test]
fn scalar_items_reject_variable_expressions_that_are_numerically_close() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");
    let scalar_cases = [
        ("limit-removable-hole", "4 + x/10000000"),
        ("limit-infinity-rational", "3 + x/10000000"),
        ("composition-evaluate-at-point", "19 + x/10000000"),
        ("derivative-definition-tangent-slope", "6 + x/10000000"),
        ("implicit-circle-slope", "-3/4 + x/10000000"),
        ("implicit-product-slope", "-3/2 + x/10000000"),
    ];
    for (item_id, sneaky) in scalar_cases {
        let verdict = grade_tutor_answer(&catalog, item_id, &answer(sneaky))
            .unwrap_or_else(|error| panic!("{item_id} grading failed: {error}"));
        match verdict {
            PracticeVerdict::Unverified { field, message, .. } => {
                assert_eq!(
                    field.as_deref(),
                    Some("answer"),
                    "{item_id} must identify the answer field"
                );
                let lower = message.to_ascii_lowercase();
                assert!(
                    lower.contains("numeric") && lower.contains("variable"),
                    "{item_id} needs actionable scalar feedback, got {message:?}"
                );
            }
            other => {
                panic!("{item_id} must not verify variable expression {sneaky}, got {other:?}")
            }
        }
    }

    for (item_id, numeric) in [
        ("limit-infinity-rational", "6/2"),
        ("composition-evaluate-at-point", "19.0"),
        ("implicit-circle-slope", "-6/8"),
    ] {
        let verdict = grade_tutor_answer(&catalog, item_id, &answer(numeric))
            .unwrap_or_else(|error| panic!("{item_id} numeric grading failed: {error}"));
        assert!(
            matches!(verdict, PracticeVerdict::Verified { .. }),
            "{item_id} must accept variable-free arithmetic {numeric}, got {verdict:?}"
        );
    }
}

#[test]
fn scalar_variable_guidance_does_not_disclose_numeric_answer_examples() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");
    let mut findings = Vec::new();
    for item_id in ["composition-evaluate-at-point", "implicit-circle-slope"] {
        let verdict = grade_tutor_answer(&catalog, item_id, &answer("x"))
            .unwrap_or_else(|error| panic!("{item_id} grading failed: {error}"));
        match verdict {
            PracticeVerdict::Unverified { field, message, .. } => {
                if field.as_deref() != Some("answer") {
                    findings.push(format!("{item_id} identified field {field:?}"));
                }
                let lower = message.to_ascii_lowercase();
                if !(lower.contains("numeric") && lower.contains("variable")) {
                    findings.push(format!("{item_id} lacks clear guidance: {message:?}"));
                }
                if message.chars().any(|character| character.is_ascii_digit()) {
                    findings.push(format!(
                        "{item_id} guidance discloses numeric examples: {message:?}"
                    ));
                }
            }
            other => findings.push(format!("{item_id} expected Unverified, got {other:?}")),
        }
    }
    assert!(
        findings.is_empty(),
        "scalar guidance answer-disclosure regression: {}",
        findings.join("; ")
    );
}

#[test]
fn difference_quotient_simplification_accepts_h_expression_and_rejects_wrong_answer() {
    let catalog = built_in_tutor_catalog().expect("built-in tutor catalog");
    let correct = grade_tutor_answer(
        &catalog,
        "derivative-definition-linear-quotient",
        &answer("(3*(2+h)+1-7)/h"),
    )
    .expect("grade equivalent h quotient");
    assert!(
        matches!(correct, PracticeVerdict::Verified { .. }),
        "equivalent h quotient must verify, got {correct:?}"
    );
    let wrong = grade_tutor_answer(
        &catalog,
        "derivative-definition-linear-quotient",
        &answer("(3*(2+h)+1-7)"),
    )
    .expect("grade wrong h expression");
    assert!(
        matches!(wrong, PracticeVerdict::Incorrect { .. }),
        "wrong h expression must be Incorrect, got {wrong:?}"
    );
    let wrong_variable = grade_tutor_answer(
        &catalog,
        "derivative-definition-linear-quotient",
        &answer("(3*(2+x)+1-7)/x"),
    )
    .expect("grade expression with wrong variable");
    match wrong_variable {
        PracticeVerdict::Unverified { field, .. } => {
            assert_eq!(field.as_deref(), Some("answer"));
        }
        other => panic!("answer using x must be Unverified for h grammar, got {other:?}"),
    }

    let item = catalog
        .get("derivative-definition-linear-quotient")
        .expect("difference quotient item");
    match &item.grading {
        TutorGrading::Expression {
            variable, scalar, ..
        } => {
            assert_eq!(variable, "h");
            assert!(!*scalar);
        }
        other => panic!("difference quotient must use expression grading, got {other:?}"),
    }
}

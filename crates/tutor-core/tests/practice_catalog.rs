use std::collections::BTreeSet;

use serde_json::{Value, json};

use tutor_core::DisplayLanguage;
use tutor_core::practice::{
    CatalogError, Concept, ErrorId, ExerciseCatalog, InputForm, built_in_catalog,
    display_math_from_normalized, parse_catalog,
};

const CATALOG_JSON: &str = include_str!("../../../content/derivatives.json");

fn catalog_value() -> Value {
    serde_json::from_str(CATALOG_JSON).expect("valid fixture JSON")
}

fn parse_value(value: &Value) -> Result<tutor_core::practice::ExerciseCatalog, CatalogError> {
    parse_catalog(&serde_json::to_string(value).expect("serialize fixture"))
}

fn concept<'a>(catalog: &'a ExerciseCatalog, id: &str) -> &'a Concept {
    catalog
        .concepts()
        .iter()
        .find(|concept| concept.id == id)
        .expect("declared concept")
}

fn prerequisite_ids<'a>(catalog: &'a ExerciseCatalog, id: &str) -> Vec<&'a str> {
    concept(catalog, id)
        .prerequisites
        .iter()
        .map(String::as_str)
        .collect()
}

#[test]
fn builtin_catalog_has_all_four_forms_in_reproducible_order() {
    let catalog = built_in_catalog().expect("built-in catalog");
    assert_eq!(catalog.len(), 4);
    assert!(!catalog.is_empty());
    let ids: Vec<&str> = catalog
        .exercises()
        .iter()
        .map(|exercise| exercise.id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "direct-square",
            "product-x-sin-x",
            "quotient-sin-x-over-x",
            "composition-sin-x-squared"
        ]
    );
    let forms: Vec<InputForm> = catalog
        .exercises()
        .iter()
        .map(|exercise| exercise.input_form)
        .collect();
    assert_eq!(
        forms,
        [
            InputForm::Direct,
            InputForm::Product,
            InputForm::Quotient,
            InputForm::Composition
        ]
    );
    assert_eq!(
        catalog
            .concepts()
            .iter()
            .map(|concept| concept.id.as_str())
            .collect::<Vec<_>>(),
        [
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
            "implicit-differentiation"
        ]
    );
    assert_eq!(
        catalog.get("direct-square").expect("direct exercise").seed,
        42
    );
    assert_eq!(
        catalog
            .get("direct-square")
            .expect("direct exercise")
            .function_display,
        "x ^ 2"
    );
    assert_eq!(
        catalog
            .get("direct-square")
            .expect("direct exercise")
            .concept_name,
        "Power rule"
    );
    assert_eq!(
        catalog
            .get("composition-sin-x-squared")
            .expect("composition exercise")
            .outer_variable
            .as_deref(),
        Some("t")
    );
    assert_eq!(
        catalog.exercise_at(1).expect("second exercise").id,
        "product-x-sin-x"
    );
    assert_eq!(catalog, built_in_catalog().expect("reloaded catalog"));
}

#[test]
fn rejects_duplicate_and_invalid_ids_and_references() {
    let mut value = catalog_value();
    let first_exercise = value["exercises"][0].clone();
    value["exercises"]
        .as_array_mut()
        .expect("exercises")
        .push(first_exercise);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::DuplicateExerciseId(id)) if id == "direct-square"
    ));

    let mut value = catalog_value();
    let first_concept = value["concepts"][0].clone();
    value["concepts"]
        .as_array_mut()
        .expect("concepts")
        .push(first_concept);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::DuplicateConceptId(id)) if id == "algebraic-manipulation"
    ));

    let mut value = catalog_value();
    value["exercises"][0]["conceptId"] = json!("missing-concept");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::UnknownConcept { exercise_id, concept_id })
            if exercise_id == "direct-square" && concept_id == "missing-concept"
    ));

    let mut value = catalog_value();
    value["exercises"][0]["id"] = json!("Bad Id");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidId {
            kind: "exercise",
            ..
        })
    ));

    let mut value = catalog_value();
    value["concepts"][0]["id"] = json!("");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidId {
            kind: "concept",
            ..
        })
    ));
}

#[test]
fn rejects_unknown_duplicate_functions_and_invalid_grammar() {
    let mut value = catalog_value();
    value["exercises"][0]["allowedFunctions"] = json!(["abs"]);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::UnknownFunction { exercise_id, function })
            if exercise_id == "direct-square" && function == "abs"
    ));

    let mut value = catalog_value();
    value["exercises"][0]["allowedFunctions"] = json!(["sin", "sin"]);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::DuplicateFunction { exercise_id, function })
            if exercise_id == "direct-square" && function == "sin"
    ));

    let mut value = catalog_value();
    value["exercises"][0]["function"] = json!("x+");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidExercise { exercise_id, message })
            if exercise_id == "direct-square" && message.contains("invalid function")
    ));

    let mut value = catalog_value();
    value["exercises"][0]["variable"] = json!("sin");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidExercise { exercise_id, message })
            if exercise_id == "direct-square" && message.contains("invalid grammar")
    ));

    let mut value = catalog_value();
    value["exercises"][0]["function"] = json!("x + pi");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidExercise { exercise_id, message })
            if exercise_id == "direct-square" && message.contains("invalid function")
    ));
}

#[test]
fn rejects_invalid_intervals_and_missing_or_unexpected_outer_variable() {
    for (lower, upper) in [(1.0, 1.0), (2.0, -1.0)] {
        let mut value = catalog_value();
        value["exercises"][0]["interval"]["lower"] = json!(lower);
        value["exercises"][0]["interval"]["upper"] = json!(upper);
        assert!(matches!(
            parse_value(&value),
            Err(CatalogError::InvalidExercise { exercise_id, message })
                if exercise_id == "direct-square" && message.contains("invalid interval")
        ));
    }

    let mut value = catalog_value();
    value["exercises"][3]
        .as_object_mut()
        .expect("composition exercise")
        .remove("outerVariable");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidExercise { exercise_id, message })
            if exercise_id == "composition-sin-x-squared" && message.contains("outerVariable")
    ));

    let mut value = catalog_value();
    value["exercises"][0]["outerVariable"] = json!("t");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidExercise { exercise_id, message })
            if exercise_id == "direct-square" && message.contains("outerVariable")
    ));
}

#[test]
fn rejects_missing_or_empty_sections_and_unsupported_version() {
    let mut value = catalog_value();
    value["concepts"] = json!([]);
    assert!(matches!(parse_value(&value), Err(CatalogError::NoConcepts)));

    let mut value = catalog_value();
    value["exercises"] = json!([]);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::NoExercises)
    ));

    let mut value = catalog_value();
    value["version"] = json!(99);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::UnsupportedVersion(99))
    ));

    let mut value = catalog_value();
    value["version"] = json!(1);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::UnsupportedVersion(1))
    ));

    let mut value = catalog_value();
    value["version"] = json!(2);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::UnsupportedVersion(2))
    ));

    assert!(matches!(
        parse_catalog("{not json"),
        Err(CatalogError::InvalidJson(_))
    ));
}

#[test]
fn builtin_catalog_covers_derivative_prerequisite_graph_and_templates() {
    let catalog = built_in_catalog().expect("built-in catalog");
    assert_eq!(catalog.concepts().len(), 12);
    for entry in catalog.concepts() {
        assert!(
            !entry.keywords.is_empty(),
            "{} must have retrieval keywords",
            entry.id
        );
        for prerequisite in &entry.prerequisites {
            assert!(
                catalog
                    .concepts()
                    .iter()
                    .any(|candidate| candidate.id == *prerequisite),
                "{} references unknown prerequisite {}",
                entry.id,
                prerequisite
            );
        }
    }

    assert_eq!(
        prerequisite_ids(&catalog, "power-rule"),
        ["derivative-definition"]
    );
    assert_eq!(
        prerequisite_ids(&catalog, "sum-and-constant-rules"),
        ["power-rule"]
    );
    assert_eq!(
        prerequisite_ids(&catalog, "product-rule"),
        ["power-rule", "sum-and-constant-rules"]
    );
    assert_eq!(
        prerequisite_ids(&catalog, "quotient-rule"),
        ["product-rule", "power-rule"]
    );
    assert_eq!(
        prerequisite_ids(&catalog, "chain-rule"),
        ["power-rule", "function-composition"]
    );
    assert_eq!(
        prerequisite_ids(&catalog, "trigonometric-derivatives"),
        ["derivative-definition", "limits-and-continuity"]
    );
    assert_eq!(
        prerequisite_ids(&catalog, "implicit-differentiation"),
        ["chain-rule", "product-rule"]
    );
    assert!(
        concept(&catalog, "power-rule")
            .keywords
            .contains(&"power rule".to_string())
    );

    let expected_exercises = [
        ("direct-square", "power-rule", InputForm::Direct, "x^2"),
        (
            "product-x-sin-x",
            "product-rule",
            InputForm::Product,
            "x*sin(x)",
        ),
        (
            "quotient-sin-x-over-x",
            "quotient-rule",
            InputForm::Quotient,
            "sin(x)/x",
        ),
        (
            "composition-sin-x-squared",
            "chain-rule",
            InputForm::Composition,
            "sin(x^2)",
        ),
    ];
    for (exercise_id, concept_id, input_form, function) in expected_exercises {
        let exercise = catalog.get(exercise_id).expect("M3 exercise");
        assert_eq!(exercise.concept_id, concept_id);
        assert_eq!(exercise.input_form, input_form);
        assert_eq!(exercise.function, function);
        assert!(!exercise.error_templates.is_empty());
    }

    let mut seen_errors = BTreeSet::new();
    for exercise in catalog.exercises() {
        for template in &exercise.error_templates {
            seen_errors.insert(template.error_id);
            assert!(
                template.error_id.accepts_concept(&template.concept_id),
                "{} template {:?} targets {}",
                exercise.id,
                template.error_id,
                template.concept_id
            );
            assert!(
                catalog
                    .concepts()
                    .iter()
                    .any(|candidate| candidate.id == template.concept_id)
            );
            assert!(!template.expression.is_empty());
        }
    }
    assert_eq!(
        seen_errors,
        BTreeSet::from([ErrorId::E1, ErrorId::E2, ErrorId::E3, ErrorId::E4])
    );

    let direct_templates = &catalog
        .get("direct-square")
        .expect("direct exercise")
        .error_templates;
    assert!(direct_templates.iter().any(|template| {
        template.error_id == ErrorId::E4
            && template.concept_id == "power-rule"
            && template.expression == "x"
    }));
    let composition_templates = &catalog
        .get("composition-sin-x-squared")
        .expect("composition exercise")
        .error_templates;
    assert!(composition_templates.iter().any(|template| {
        template.error_id == ErrorId::E1 && template.expression == "cos(x ^ 2)"
    }));

    let serialized = serde_json::to_value(direct_templates).expect("serialize templates");
    assert_eq!(serialized[0]["errorId"], "E4");
    assert_eq!(serialized[0]["conceptId"], "power-rule");
    assert_eq!(serialized[0]["expression"], "x");
}

#[test]
fn rejects_invalid_concept_metadata_prerequisite_links_and_cycles() {
    let mut value = catalog_value();
    value["concepts"][0]["prerequisites"] = json!(["missing-concept"]);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::UnknownPrerequisite {
            concept_id,
            prerequisite_id
        }) if concept_id == "algebraic-manipulation" && prerequisite_id == "missing-concept"
    ));

    let mut value = catalog_value();
    value["concepts"][0]["prerequisites"] =
        json!(["limits-and-continuity", "limits-and-continuity"]);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::DuplicatePrerequisite {
            concept_id,
            prerequisite_id
        }) if concept_id == "algebraic-manipulation"
            && prerequisite_id == "limits-and-continuity"
    ));

    let mut value = catalog_value();
    value["concepts"][0]["keywords"] = json!([]);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidConcept {
            concept_id,
            message
        }) if concept_id == "algebraic-manipulation" && message.contains("keyword")
    ));

    let mut value = catalog_value();
    value["concepts"][0]["keywords"] = json!(["exponents", "  "]);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidConcept {
            concept_id,
            message
        }) if concept_id == "algebraic-manipulation" && message.contains("keyword")
    ));

    let mut value = catalog_value();
    value["concepts"][0]["keywords"] = json!(["exponents", "Exponents"]);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::DuplicateKeyword {
            concept_id,
            keyword
        }) if concept_id == "algebraic-manipulation"
            && keyword.eq_ignore_ascii_case("exponents")
    ));

    let mut value = catalog_value();
    value["concepts"][0]
        .as_object_mut()
        .expect("concept object")
        .remove("prerequisites");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidJson(_))
    ));

    let mut value = catalog_value();
    value["exercises"][0]
        .as_object_mut()
        .expect("exercise object")
        .remove("errorTemplates");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidJson(_))
    ));

    let mut value = catalog_value();
    value["concepts"][4]["prerequisites"] = json!(["power-rule"]);
    match parse_value(&value) {
        Err(CatalogError::PrerequisiteCycle { cycle }) => {
            assert_eq!(cycle, vec!["power-rule", "power-rule"]);
        }
        other => panic!("expected self prerequisite cycle, got {other:?}"),
    }

    let mut value = catalog_value();
    value["concepts"][4]["prerequisites"] = json!(["product-rule"]);
    match parse_value(&value) {
        Err(CatalogError::PrerequisiteCycle { cycle }) => {
            assert_eq!(cycle, vec!["power-rule", "product-rule", "power-rule"]);
        }
        other => panic!("expected power/product prerequisite cycle, got {other:?}"),
    }
}

#[test]
fn rejects_invalid_error_ids_references_templates_and_duplicate_links() {
    let mut value = catalog_value();
    value["exercises"][0]["errorTemplates"][0]["errorId"] = json!("E5");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidErrorId {
            exercise_id,
            error_id
        }) if exercise_id == "direct-square" && error_id == "E5"
    ));

    let mut value = catalog_value();
    value["exercises"][0]["errorTemplates"][0]["conceptId"] = json!("missing-skill");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::UnknownTemplateConcept {
            exercise_id,
            error_id,
            concept_id
        }) if exercise_id == "direct-square"
            && error_id == "E4"
            && concept_id == "missing-skill"
    ));

    let mut value = catalog_value();
    value["exercises"][0]["errorTemplates"][0]["errorId"] = json!("E1");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::MismatchedErrorConcept {
            exercise_id,
            error_id,
            concept_id
        }) if exercise_id == "direct-square" && error_id == "E1" && concept_id == "power-rule"
    ));

    let mut value = catalog_value();
    value["exercises"][0]["errorTemplates"][0]["expression"] = json!("x+");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidErrorTemplate {
            exercise_id,
            error_id,
            message
        }) if exercise_id == "direct-square"
            && error_id == "E4"
            && message.contains("invalid template expression")
    ));

    let mut value = catalog_value();
    value["exercises"][0]["errorTemplates"]
        .as_array_mut()
        .expect("templates")
        .push(json!({
            "errorId": "E4",
            "conceptId": "power-rule",
            "expression": " x ",
        }));
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::DuplicateErrorTemplate {
            exercise_id,
            error_id,
            concept_id,
            expression
        }) if exercise_id == "direct-square"
            && error_id == "E4"
            && concept_id == "power-rule"
            && expression == "x"
    ));

    let mut value = catalog_value();
    value["exercises"][0]["errorTemplates"] = json!([]);
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidExercise {
            exercise_id,
            message
        }) if exercise_id == "direct-square" && message.contains("error template")
    ));

    let mut value = catalog_value();
    value["exercises"][1]["errorTemplates"][0]["expression"] = json!("abs(x)");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidErrorTemplate {
            exercise_id,
            error_id,
            ..
        }) if exercise_id == "product-x-sin-x" && error_id == "E2"
    ));
}

#[test]
fn builtin_catalog_provides_vietnamese_display_metadata_for_all_concepts_and_exercises() {
    let raw = catalog_value();
    assert_eq!(raw["version"], json!(3));
    for concept in raw["concepts"].as_array().expect("concepts") {
        let name = concept["vi"]["name"].as_str().unwrap_or("").trim();
        assert!(
            !name.is_empty(),
            "concept {} needs a Vietnamese display name",
            concept["id"]
        );
    }
    for exercise in raw["exercises"].as_array().expect("exercises") {
        let title = exercise["vi"]["title"].as_str().unwrap_or("").trim();
        let prompt = exercise["vi"]["prompt"].as_str().unwrap_or("").trim();
        assert!(
            !title.is_empty(),
            "exercise {} needs a Vietnamese title",
            exercise["id"]
        );
        assert!(
            !prompt.is_empty(),
            "exercise {} needs a Vietnamese prompt",
            exercise["id"]
        );
    }
}

#[test]
fn rejects_missing_or_empty_localized_metadata() {
    let mut value = catalog_value();
    value["concepts"][0]
        .as_object_mut()
        .expect("concept object")
        .remove("vi");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidJson(_))
    ));

    let mut value = catalog_value();
    value["concepts"][0]["vi"]["name"] = json!("   ");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidConcept {
            concept_id,
            message
        }) if concept_id == "algebraic-manipulation"
            && message.contains("Vietnamese concept name")
    ));

    let mut value = catalog_value();
    value["exercises"][0]
        .as_object_mut()
        .expect("exercise object")
        .remove("vi");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidJson(_))
    ));

    let mut value = catalog_value();
    value["exercises"][0]["vi"]["title"] = json!("  ");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidExercise {
            exercise_id,
            message
        }) if exercise_id == "direct-square" && message.contains("Vietnamese title")
    ));

    let mut value = catalog_value();
    value["exercises"][0]["vi"]["prompt"] = json!("");
    assert!(matches!(
        parse_value(&value),
        Err(CatalogError::InvalidExercise {
            exercise_id,
            message
        }) if exercise_id == "direct-square" && message.contains("Vietnamese prompt")
    ));
}

#[test]
fn localized_views_are_separate_from_canonical_english_serialization() {
    let catalog = built_in_catalog().expect("built-in catalog");
    let english_views = catalog.exercises_in(DisplayLanguage::English);
    let vietnamese_views = catalog.exercises_in(DisplayLanguage::Vietnamese);
    assert_eq!(english_views.len(), 4);
    assert_eq!(vietnamese_views.len(), 4);

    for (exercise, (english, vietnamese)) in catalog
        .exercises()
        .iter()
        .zip(english_views.iter().zip(vietnamese_views.iter()))
    {
        assert_eq!(english.id, exercise.id);
        assert_eq!(english.concept_id, exercise.concept_id);
        assert_eq!(english.concept_name, exercise.concept_name);
        assert_eq!(english.title, exercise.title);
        assert_eq!(english.prompt, exercise.prompt);
        assert_eq!(english.function, exercise.function);
        assert_eq!(english.function_display, exercise.function_display);
        assert_eq!(english.input_form, exercise.input_form);
        assert_eq!(english.interval, exercise.interval);
        assert_eq!(english.seed, exercise.seed);
        assert_eq!(english.allowed_functions, exercise.allowed_functions);

        assert_eq!(vietnamese.id, exercise.id);
        assert_eq!(vietnamese.concept_id, exercise.concept_id);
        assert_eq!(vietnamese.concept_name, exercise.vi.concept_name);
        assert_eq!(vietnamese.title, exercise.vi.title);
        assert_eq!(vietnamese.prompt, exercise.vi.prompt);
        assert_ne!(vietnamese.title, exercise.title);
        assert_ne!(vietnamese.prompt, exercise.prompt);
        assert_eq!(vietnamese.function, exercise.function);
        assert_eq!(vietnamese.function_display, exercise.function_display);
        assert_eq!(vietnamese.input_form, exercise.input_form);
        assert_eq!(vietnamese.interval, exercise.interval);
        assert_eq!(vietnamese.seed, exercise.seed);
        assert_eq!(vietnamese.allowed_functions, exercise.allowed_functions);

        for view in [english, vietnamese] {
            let serialized = serde_json::to_value(view).expect("serialize localized view");
            assert!(serialized.get("vi").is_none());
            assert!(serialized.get("errorTemplates").is_none());
        }

        let canonical = serde_json::to_value(exercise).expect("serialize canonical exercise");
        assert_eq!(canonical["conceptName"], exercise.concept_name);
        assert_eq!(canonical["title"], exercise.title);
        assert_eq!(canonical["prompt"], exercise.prompt);
        assert!(canonical.get("vi").is_none());
        assert!(canonical.get("errorTemplates").is_none());
        let canonical_text = canonical.to_string();
        assert!(!canonical_text.contains(&exercise.vi.title));
        assert!(!canonical_text.contains(&exercise.vi.prompt));
    }
}

#[test]
fn display_math_uses_validated_tokens_preserves_grouping_and_avoids_raw_passthrough() {
    assert_eq!(display_math_from_normalized("2 * x"), r"2 \cdot x");
    assert_eq!(
        display_math_from_normalized("(x + 1) * (x - 1)"),
        r"(x + 1) \cdot (x - 1)"
    );
    assert_eq!(display_math_from_normalized("x ^ 2"), "x ^ 2");
    assert_eq!(display_math_from_normalized("sin(x)"), r"\sin(x)");
    assert_eq!(
        display_math_from_normalized("sqrt(x + 1)"),
        r"\operatorname{sqrt}(x + 1)"
    );
    assert_eq!(display_math_from_normalized("x / 2"), r"x \div 2");
    assert_eq!(
        display_math_from_normalized("cos(x ^ 2) * 2 * x"),
        r"\cos(x ^ 2) \cdot 2 \cdot x"
    );
    assert_eq!(display_math_from_normalized("<script>"), "");
    assert_eq!(display_math_from_normalized("x_1"), r"x\_1");
}

use serde_json::{Value, json};

use tutor_core::practice::{
    CatalogError, InputForm, built_in_catalog, display_math_from_normalized, parse_catalog,
};

const CATALOG_JSON: &str = include_str!("../../../content/derivatives.json");

fn catalog_value() -> Value {
    serde_json::from_str(CATALOG_JSON).expect("valid fixture JSON")
}

fn parse_value(value: &Value) -> Result<tutor_core::practice::ExerciseCatalog, CatalogError> {
    parse_catalog(&serde_json::to_string(value).expect("serialize fixture"))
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
        ["power-rule", "product-rule", "quotient-rule", "chain-rule"]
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
        Err(CatalogError::DuplicateConceptId(id)) if id == "power-rule"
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

    assert!(matches!(
        parse_catalog("{not json"),
        Err(CatalogError::InvalidJson(_))
    ));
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

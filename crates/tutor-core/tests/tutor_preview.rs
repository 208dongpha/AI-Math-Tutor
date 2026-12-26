use serde_json::Value;

use tutor_core::tutor::{
    TutorAnswers, TutorPreviewError, built_in_tutor_catalog, preview_tutor_answer,
};

fn map(pairs: &[(&str, &str)]) -> TutorAnswers {
    pairs
        .iter()
        .map(|(field, value)| ((*field).to_string(), (*value).to_string()))
        .collect()
}

fn answer(value: &str) -> TutorAnswers {
    map(&[("answer", value)])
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

#[test]
fn previews_direct_expression_and_guided_fields_with_katex_display() {
    let catalog = built_in_tutor_catalog().expect("tutor catalog");

    let direct = preview_tutor_answer(&catalog, "direct-square", &answer("2x")).expect("direct");
    assert_eq!(direct.item_id, "direct-square");
    assert_eq!(direct.fields.len(), 1);
    assert_eq!(direct.fields[0].field, "answer");
    assert_eq!(direct.fields[0].normalized, "2 * x");
    assert_eq!(direct.fields[0].display, r"2 \cdot x");

    let expression =
        preview_tutor_answer(&catalog, "algebra-expand-square", &answer("x^2 + 4*x + 4"))
            .expect("expression");
    assert_eq!(expression.item_id, "algebra-expand-square");
    assert_eq!(expression.fields[0].field, "answer");
    assert_eq!(expression.fields[0].normalized, "x ^ 2 + 4 * x + 4");
    assert!(expression.fields[0].display.contains("x"));
    assert!(!expression.fields[0].display.is_empty());

    let scalar = preview_tutor_answer(&catalog, "limit-removable-hole", &answer("4"))
        .expect("scalar expression");
    assert_eq!(scalar.fields[0].normalized, "4");

    let product_preview = preview_tutor_answer(
        &catalog,
        "product-x-sin-x",
        &product("x", "sin(x)", "1", "cos(x)", "sin(x) + x*cos(x)"),
    )
    .expect("product");
    assert_eq!(
        product_preview
            .fields
            .iter()
            .map(|field| field.field.as_str())
            .collect::<Vec<_>>(),
        ["u", "v", "uPrime", "vPrime", "result"]
    );
    assert_eq!(product_preview.fields[0].normalized, "x");
    assert_eq!(product_preview.fields[3].normalized, "cos(x)");
    assert_eq!(product_preview.fields[4].normalized, "sin(x) + x * cos(x)");

    let composition = preview_tutor_answer(
        &catalog,
        "composition-sin-x-squared",
        &map(&[
            ("outer", "sin(t)"),
            ("inner", "x^2"),
            ("outerPrime", "cos(t)"),
            ("innerPrime", "2*x"),
            ("result", "cos(x^2)*2*x"),
        ]),
    )
    .expect("composition");
    assert_eq!(
        composition
            .fields
            .iter()
            .map(|field| field.field.as_str())
            .collect::<Vec<_>>(),
        ["outer", "inner", "outerPrime", "innerPrime", "result"]
    );
    assert_eq!(composition.fields[0].normalized, "sin(t)");
    assert_eq!(composition.fields[3].normalized, "2 * x");
}

#[test]
fn preview_identifies_malformed_missing_and_unknown_fields() {
    let catalog = built_in_tutor_catalog().expect("tutor catalog");

    let malformed = preview_tutor_answer(
        &catalog,
        "product-x-sin-x",
        &product("x", "sin(x)", "1", "cos(", "sin(x) + x*cos(x)"),
    )
    .expect_err("malformed field");
    assert!(matches!(
        malformed,
        TutorPreviewError::InvalidExpression { .. }
    ));
    assert_eq!(malformed.code(), "INVALID_TUTOR_EXPRESSION");
    assert_eq!(malformed.field(), Some("vPrime"));

    let composition_variable = preview_tutor_answer(
        &catalog,
        "composition-sin-x-squared",
        &map(&[
            ("outer", "sin(x)"),
            ("inner", "x^2"),
            ("outerPrime", "cos(t)"),
            ("innerPrime", "2*x"),
            ("result", "cos(x^2)*2*x"),
        ]),
    )
    .expect_err("outer variable must be t");
    assert_eq!(composition_variable.code(), "INVALID_TUTOR_EXPRESSION");
    assert_eq!(composition_variable.field(), Some("outer"));

    let missing = preview_tutor_answer(&catalog, "product-x-sin-x", &map(&[("u", "x")]))
        .expect_err("missing fields");
    assert!(matches!(missing, TutorPreviewError::MalformedRequest(_)));
    assert_eq!(missing.code(), "INVALID_TUTOR_REQUEST");
    assert_eq!(missing.field(), None);

    let extra = preview_tutor_answer(
        &catalog,
        "direct-square",
        &map(&[("answer", "2x"), ("extra", "x")]),
    )
    .expect_err("unknown field");
    assert_eq!(extra.code(), "INVALID_TUTOR_REQUEST");

    let unknown =
        preview_tutor_answer(&catalog, "missing-item", &answer("2x")).expect_err("unknown item");
    assert!(matches!(unknown, TutorPreviewError::UnknownItem(_)));
    assert_eq!(unknown.code(), "TUTOR_ITEM_NOT_FOUND");
}

#[test]
fn serialized_preview_carries_only_safe_display_fields() {
    let catalog = built_in_tutor_catalog().expect("tutor catalog");
    let preview = preview_tutor_answer(&catalog, "direct-square", &answer("2x")).expect("preview");
    let value = serde_json::to_value(&preview).expect("serialize preview");
    assert_eq!(
        value,
        serde_json::json!({
            "itemId": "direct-square",
            "fields": [{
                "field": "answer",
                "normalized": "2 * x",
                "display": "2 \\cdot x"
            }]
        })
    );
    let forbidden: Vec<&str> = vec![
        "target",
        "grading",
        "hints",
        "workedExample",
        "ruleReminder",
        "guidingQuestion",
        "derivative",
    ];
    for key in forbidden {
        assert!(
            !json_has_key(&value, key),
            "preview payload must omit hidden key {key}"
        );
    }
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

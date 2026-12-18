use tutor_core::math::{
    ExpressionGrammar, MAX_EXPRESSION_LENGTH, MAX_NESTING_DEPTH, MathInputError,
    normalize_expression,
};

fn grammar() -> ExpressionGrammar {
    ExpressionGrammar::single("x", ["sqrt", "sin", "cos", "tan", "exp", "ln"])
}

fn normalized(input: &str) -> String {
    normalize_expression(input, &grammar())
        .expect("expression should normalize")
        .into_string()
}

#[test]
fn inserts_implicit_multiplication_at_unambiguous_boundaries() {
    assert_eq!(normalized("2x"), "2 * x");
    assert_eq!(normalized("x(x+1)"), "x * (x + 1)");
    assert_eq!(normalized("(x+1)(x-1)"), "(x + 1) * (x - 1)");
    assert_eq!(normalized("2(x+1)"), "2 * (x + 1)");
    assert_eq!(normalized("(x+1)x"), "(x + 1) * x");
    assert_eq!(normalized("(x+1)2"), "(x + 1) * 2");
    assert_eq!(normalized("2sin(x)"), "2 * sin(x)");
    assert_eq!(normalized("sin(x)cos(x)"), "sin(x) * cos(x)");
    assert_eq!(normalized("(x)sin(x)"), "(x) * sin(x)");
}

#[test]
fn preserves_whole_tokens_and_rejects_unknown_identifiers() {
    assert_eq!(normalized("sin(x)"), "sin(x)");
    assert!(matches!(
        normalize_expression("xsin(x)", &grammar()),
        Err(MathInputError::UnsupportedSymbol(name)) if name == "xsin"
    ));
    assert!(matches!(
        normalize_expression("sin", &grammar()),
        Err(MathInputError::MalformedSyntax(_))
    ));
    assert!(matches!(
        normalize_expression("sin()", &grammar()),
        Err(MathInputError::MalformedSyntax(_))
    ));
}

#[test]
fn converts_exponent_alias_and_decimal_comma() {
    assert_eq!(normalized("x**2"), normalized("x^2"));
    assert_eq!(normalized("2,5x"), "2.5 * x");
    assert_eq!(normalized("0,25"), "0.25");
    assert_eq!(normalized(".5x"), "0.5 * x");
    assert_eq!(normalized("1,000"), "1.000");

    for malformed in [",5", "2,", "1,2,3", "2..5", "2.5.3", ","] {
        assert!(
            matches!(
                normalize_expression(malformed, &grammar()),
                Err(MathInputError::MalformedSyntax(_))
            ),
            "{malformed} should be malformed"
        );
    }
}

#[test]
fn enforces_the_explicit_allowlist_and_function_subset() {
    let subset = ExpressionGrammar::single("x", ["sin"]);
    assert_eq!(
        normalize_expression("sin(x)", &subset)
            .expect("sin is allowed")
            .as_str(),
        "sin(x)"
    );
    assert!(matches!(
        normalize_expression("cos(x)", &subset),
        Err(MathInputError::UnsupportedSymbol(name)) if name == "cos"
    ));
    for input in ["pi", "e", "PI", "abs(x)", "x + y", "sqrt(x)", "ln(x)"] {
        assert!(
            matches!(
                normalize_expression(input, &subset),
                Err(MathInputError::UnsupportedSymbol(_))
            ),
            "{input} should be rejected by the allowlist"
        );
    }
}

#[test]
fn rejects_malformed_inputs_without_panicking() {
    let malformed = [
        "", "   ", "x+", "*x", "x * / 2", "(x+1", "x)", "()", "sin( )", "2 3", "x 2", "x,,2",
    ];
    for input in malformed {
        assert!(
            matches!(
                normalize_expression(input, &grammar()),
                Err(MathInputError::MalformedSyntax(_))
            ),
            "{input} should be malformed"
        );
    }
    assert!(matches!(
        normalize_expression("x = 1", &grammar()),
        Err(MathInputError::UnsupportedSymbol(symbol)) if symbol == "="
    ));
}

#[test]
fn enforces_length_and_nesting_limits_before_parsing() {
    let at_length_limit = format!("{}{}", "x", " ".repeat(MAX_EXPRESSION_LENGTH - 1));
    assert_eq!(
        normalize_expression(&at_length_limit, &grammar())
            .expect("512 scalars is accepted")
            .as_str(),
        "x"
    );
    let over_length_limit = format!("{}{}", "x", " ".repeat(MAX_EXPRESSION_LENGTH));
    assert!(matches!(
        normalize_expression(&over_length_limit, &grammar()),
        Err(MathInputError::InputTooLong)
    ));

    let nested_at_limit = format!(
        "{}x{}",
        "(".repeat(MAX_NESTING_DEPTH),
        ")".repeat(MAX_NESTING_DEPTH)
    );
    assert!(normalize_expression(&nested_at_limit, &grammar()).is_ok());
    let nested_over_limit = format!(
        "{}x{}",
        "(".repeat(MAX_NESTING_DEPTH + 1),
        ")".repeat(MAX_NESTING_DEPTH + 1)
    );
    assert!(matches!(
        normalize_expression(&nested_over_limit, &grammar()),
        Err(MathInputError::NestingTooDeep)
    ));
}

#[test]
fn validates_grammar_declarations() {
    let empty_variables = ExpressionGrammar::new(Vec::new(), vec![]);
    assert!(matches!(
        normalize_expression("x", &empty_variables),
        Err(MathInputError::InvalidGrammar(_))
    ));
    let reserved_variable = ExpressionGrammar::single("sin", ["sin"]);
    assert!(matches!(
        normalize_expression("x", &reserved_variable),
        Err(MathInputError::InvalidGrammar(_))
    ));
    let unsupported_function = ExpressionGrammar::single("x", ["abs"]);
    assert!(matches!(
        normalize_expression("x", &unsupported_function),
        Err(MathInputError::InvalidGrammar(_))
    ));
}

#[test]
fn exposes_canonical_text_through_display_and_as_str() {
    let expression = normalize_expression("  2x + sin(x)  ", &grammar()).expect("normalized");
    assert_eq!(expression.as_str(), "2 * x + sin(x)");
    assert_eq!(format!("{expression}"), "2 * x + sin(x)");
    assert_eq!(expression.into_string(), "2 * x + sin(x)");
}

use tutor_core::math::{
    Counterexample, Decomposition, DecompositionStage, DecompositionVerdict, Interval, MathContext,
    MathInputError, ObservedValue, UnverifiedReason, check_decomposition,
};

const TEST_SEED: u64 = 42;

fn context_on(lower: f64, upper: f64) -> MathContext {
    MathContext::new(
        "x",
        ["sqrt", "sin", "cos", "tan", "exp", "ln"],
        Interval::new(lower, upper),
        TEST_SEED,
    )
}

fn base_context() -> MathContext {
    context_on(-1.0, 1.0)
}

fn assert_verified(verdict: DecompositionVerdict) -> usize {
    match verdict {
        DecompositionVerdict::Verified { evidence } => evidence.valid_points,
        other => panic!("expected Verified, got {other:?}"),
    }
}

fn assert_incorrect(verdict: DecompositionVerdict) -> (DecompositionStage, Counterexample) {
    match verdict {
        DecompositionVerdict::Incorrect { stage, evidence } => (stage, evidence),
        other => panic!("expected Incorrect, got {other:?}"),
    }
}

fn assert_unverified(verdict: DecompositionVerdict) -> (DecompositionStage, UnverifiedReason) {
    match verdict {
        DecompositionVerdict::Unverified { stage, reason } => (stage, reason),
        other => panic!("expected Unverified, got {other:?}"),
    }
}

#[test]
fn product_accepts_valid_and_alternate_decompositions() {
    let context = base_context();
    let direct = Decomposition::product("x", "x", "1", "1", "2x");
    assert_eq!(
        assert_verified(check_decomposition("x^2", &direct, &context)),
        20
    );

    let scaled = Decomposition::product("2x", "x/2", "2", "1/2", "2x");
    assert_eq!(
        assert_verified(check_decomposition("x^2", &scaled, &context)),
        20
    );

    let constant_factor = Decomposition::product("x^2", "1", "2x", "0", "2x");
    assert_eq!(
        assert_verified(check_decomposition("x^2", &constant_factor, &context)),
        20
    );

    let trig = Decomposition::product("x", "sin(x)", "1", "cos(x)", "sin(x) + x*cos(x)");
    assert_eq!(
        assert_verified(check_decomposition("x*sin(x)", &trig, &context)),
        20
    );
}

#[test]
fn product_rejects_wrong_stages_and_invalid_components() {
    let context = base_context();

    let wrong_recomposition = Decomposition::product("x", "x+1", "1", "1", "2x+1");
    let (stage, evidence) =
        assert_incorrect(check_decomposition("x^2", &wrong_recomposition, &context));
    assert_eq!(stage, DecompositionStage::Recomposition);
    assert!(evidence.expected.is_finite());
    assert!(matches!(evidence.actual, ObservedValue::Finite(_)));

    let wrong_u = Decomposition::product("x", "x", "2", "1", "2x");
    let (stage, evidence) = assert_incorrect(check_decomposition("x^2", &wrong_u, &context));
    assert_eq!(stage, DecompositionStage::UDerivative);
    assert_eq!(evidence.actual, ObservedValue::Finite(2.0));

    let wrong_v = Decomposition::product("x", "x", "1", "2", "2x");
    let (stage, evidence) = assert_incorrect(check_decomposition("x^2", &wrong_v, &context));
    assert_eq!(stage, DecompositionStage::VDerivative);
    assert_eq!(evidence.actual, ObservedValue::Finite(2.0));

    let wrong_result = Decomposition::product("x", "x", "1", "1", "3x");
    let (stage, evidence) = assert_incorrect(check_decomposition("x^2", &wrong_result, &context));
    assert_eq!(stage, DecompositionStage::Result);
    assert!(matches!(evidence.actual, ObservedValue::Finite(_)));

    let undefined_result = Decomposition::product("x", "x", "1", "1", "sqrt(x - 2)");
    let (stage, evidence) =
        assert_incorrect(check_decomposition("x^2", &undefined_result, &context));
    assert_eq!(stage, DecompositionStage::Result);
    assert_eq!(evidence.actual, ObservedValue::Undefined);

    let malformed_result = Decomposition::product("x", "x", "1", "1", "2x +");
    let (stage, reason) =
        assert_unverified(check_decomposition("x^2", &malformed_result, &context));
    assert_eq!(stage, DecompositionStage::Result);
    assert!(matches!(
        reason,
        UnverifiedReason::Input(MathInputError::MalformedSyntax(_))
    ));

    let malformed_factor = Decomposition::product("x +", "x", "1", "1", "2x");
    let (stage, reason) =
        assert_unverified(check_decomposition("x^2", &malformed_factor, &context));
    assert_eq!(stage, DecompositionStage::Recomposition);
    assert!(matches!(
        reason,
        UnverifiedReason::Input(MathInputError::MalformedSyntax(_))
    ));
}

#[test]
fn quotient_accepts_valid_and_scaled_decompositions() {
    let context = context_on(0.5, 2.0);
    let valid = Decomposition::quotient("sin(x)", "x", "cos(x)", "1", "(cos(x)*x - sin(x))/x^2");
    assert_eq!(
        assert_verified(check_decomposition("sin(x)/x", &valid, &context)),
        20
    );

    let scaled = Decomposition::quotient(
        "2*sin(x)",
        "2*x",
        "2*cos(x)",
        "2",
        "(cos(x)*x - sin(x))/x^2",
    );
    assert_eq!(
        assert_verified(check_decomposition("sin(x)/x", &scaled, &context)),
        20
    );
}

#[test]
fn quotient_rejects_wrong_stages() {
    let context = context_on(0.5, 2.0);

    let wrong_recomposition =
        Decomposition::quotient("sin(x)", "x+1", "cos(x)", "1", "(cos(x)*x - sin(x))/x^2");
    let (stage, _) = assert_incorrect(check_decomposition(
        "sin(x)/x",
        &wrong_recomposition,
        &context,
    ));
    assert_eq!(stage, DecompositionStage::Recomposition);

    let wrong_u = Decomposition::quotient("sin(x)", "x", "sin(x)", "1", "(cos(x)*x - sin(x))/x^2");
    let (stage, _) = assert_incorrect(check_decomposition("sin(x)/x", &wrong_u, &context));
    assert_eq!(stage, DecompositionStage::UDerivative);

    let wrong_v = Decomposition::quotient("sin(x)", "x", "cos(x)", "2", "(cos(x)*x - sin(x))/x^2");
    let (stage, _) = assert_incorrect(check_decomposition("sin(x)/x", &wrong_v, &context));
    assert_eq!(stage, DecompositionStage::VDerivative);

    let wrong_result =
        Decomposition::quotient("sin(x)", "x", "cos(x)", "1", "(cos(x)*x + sin(x))/x^2");
    let (stage, evidence) =
        assert_incorrect(check_decomposition("sin(x)/x", &wrong_result, &context));
    assert_eq!(stage, DecompositionStage::Result);
    assert!(evidence.expected.is_finite());
    assert!(matches!(evidence.actual, ObservedValue::Finite(_)));
}

#[test]
fn learner_only_quotient_hole_cannot_pass_or_produce_nan() {
    let context = base_context();

    // u/v = sqrt(x)/sqrt(x) equals 1 only on the positive half of the
    // exercise interval. If learner-only holes were skipped, this would pass
    // on the remaining samples >= 8; it must be rejected instead.
    let holed =
        Decomposition::quotient("sqrt(x)", "sqrt(x)", "1/(2*sqrt(x))", "1/(2*sqrt(x))", "0");
    let (stage, evidence) = assert_incorrect(check_decomposition("1", &holed, &context));
    assert_eq!(stage, DecompositionStage::Recomposition);
    assert_eq!(evidence.actual, ObservedValue::Undefined);
    assert!(!matches!(evidence.actual, ObservedValue::Finite(value) if value.is_nan()));
    assert_eq!(evidence.actual.as_finite(), None);

    let all_undefined = Decomposition::quotient("1", "0", "0", "0", "0");
    let (stage, reason) = assert_unverified(check_decomposition("1", &all_undefined, &context));
    assert_eq!(stage, DecompositionStage::Recomposition);
    assert!(matches!(
        reason,
        UnverifiedReason::InsufficientDomain { valid_points: 0 }
    ));
}

#[test]
fn quotient_keeps_shared_exercise_singularities_out_of_exercise_domain() {
    let context = base_context();
    let decomposition =
        Decomposition::quotient("sqrt(x)", "1", "1/(2*sqrt(x))", "0", "1/(2*sqrt(x))");
    let valid_points = assert_verified(check_decomposition("sqrt(x)", &decomposition, &context));
    assert!(valid_points >= 8);
    assert!(valid_points < 20);
}

#[test]
fn composition_accepts_valid_and_alternate_decompositions() {
    let context = base_context();
    let direct = Decomposition::composition("t", "sin(t)", "x^2", "cos(t)", "2x", "cos(x^2)*2x");
    assert_eq!(
        assert_verified(check_decomposition("sin(x^2)", &direct, &context)),
        20
    );

    let alternate_inner =
        Decomposition::composition("t", "sin(t)", "x*x", "cos(t)", "2x", "cos(x*x)*2x");
    assert_eq!(
        assert_verified(check_decomposition("sin(x^2)", &alternate_inner, &context)),
        20
    );

    let outer_at_inner = Decomposition::composition("t", "t^2", "x+1", "2t", "1", "2(x+1)");
    assert_eq!(
        assert_verified(check_decomposition("(x+1)^2", &outer_at_inner, &context)),
        20
    );

    // Even when the outer placeholder reuses `x`, `h'(t)` is checked at
    // t = g(x) = x + 1, so `2x` must be evaluated at x + 1 and cannot pass as
    // 2x directly.
    let same_variable_outer = Decomposition::composition("x", "x^2", "x+1", "2x", "1", "2(x+1)");
    assert_eq!(
        assert_verified(check_decomposition(
            "(x+1)^2",
            &same_variable_outer,
            &context
        )),
        20
    );
}

#[test]
fn composition_rejects_wrong_recomposition_and_derivative_stages() {
    let context = base_context();

    let wrong_recomposition =
        Decomposition::composition("t", "t^3", "x+1", "3t^2", "1", "3(x+1)^2");
    let (stage, _) = assert_incorrect(check_decomposition(
        "(x+1)^2",
        &wrong_recomposition,
        &context,
    ));
    assert_eq!(stage, DecompositionStage::Recomposition);

    let wrong_outer = Decomposition::composition("t", "t^2", "x+1", "3t", "1", "2(x+1)");
    let (stage, evidence) =
        assert_incorrect(check_decomposition("(x+1)^2", &wrong_outer, &context));
    assert_eq!(stage, DecompositionStage::OuterDerivative);
    assert!(matches!(evidence.actual, ObservedValue::Finite(_)));

    let wrong_inner = Decomposition::composition("t", "t^2", "x+1", "2t", "2", "2(x+1)");
    let (stage, _) = assert_incorrect(check_decomposition("(x+1)^2", &wrong_inner, &context));
    assert_eq!(stage, DecompositionStage::InnerDerivative);

    let wrong_result = Decomposition::composition("t", "t^2", "x+1", "2t", "1", "3(x+1)");
    let (stage, _) = assert_incorrect(check_decomposition("(x+1)^2", &wrong_result, &context));
    assert_eq!(stage, DecompositionStage::Result);

    let wrong_outer_identifier = Decomposition::composition("t", "t^2", "x+1", "2x", "1", "2(x+1)");
    let (stage, reason) = assert_unverified(check_decomposition(
        "(x+1)^2",
        &wrong_outer_identifier,
        &context,
    ));
    assert_eq!(stage, DecompositionStage::OuterDerivative);
    assert!(matches!(
        reason,
        UnverifiedReason::Input(MathInputError::UnsupportedSymbol(symbol)) if symbol == "x"
    ));

    let malformed_outer = Decomposition::composition("t", "t^", "x+1", "2t", "1", "2(x+1)");
    let (stage, reason) =
        assert_unverified(check_decomposition("(x+1)^2", &malformed_outer, &context));
    assert_eq!(stage, DecompositionStage::Recomposition);
    assert!(matches!(
        reason,
        UnverifiedReason::Input(MathInputError::MalformedSyntax(_))
    ));
}

#[test]
fn decomposition_reports_exercise_errors_and_insufficient_domain() {
    let bad_interval = MathContext::new("x", ["sin"], Interval::new(1.0, 1.0), TEST_SEED);
    let decomposition = Decomposition::product("x", "x", "1", "1", "2x");
    let (stage, reason) =
        assert_unverified(check_decomposition("x^2", &decomposition, &bad_interval));
    assert_eq!(stage, DecompositionStage::Exercise);
    assert!(matches!(
        reason,
        UnverifiedReason::Input(MathInputError::InvalidInterval)
    ));

    let base = base_context();
    let (stage, reason) = assert_unverified(check_decomposition("x+", &decomposition, &base));
    assert_eq!(stage, DecompositionStage::Exercise);
    assert!(matches!(
        reason,
        UnverifiedReason::Input(MathInputError::MalformedSyntax(_))
    ));

    let mostly_invalid = context_on(-4.0, 1.0);
    let sqrt_decomposition =
        Decomposition::product("sqrt(x)", "1", "1/(2*sqrt(x))", "0", "1/(2*sqrt(x))");
    let (stage, reason) = assert_unverified(check_decomposition(
        "sqrt(x)",
        &sqrt_decomposition,
        &mostly_invalid,
    ));
    assert_eq!(stage, DecompositionStage::Exercise);
    assert!(matches!(
        reason,
        UnverifiedReason::InsufficientDomain { valid_points } if valid_points < 8
    ));
}

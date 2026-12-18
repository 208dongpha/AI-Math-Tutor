use tutor_core::math::{
    Counterexample, DEFAULT_ABSOLUTE_TOLERANCE, DEFAULT_RELATIVE_TOLERANCE, DerivativeVerdict,
    Interval, MathContext, MathInputError, NumericEvidence, ObservedValue, UnverifiedReason,
    check_derivative,
};

const TEST_SEED: u64 = 42;

fn base_context() -> MathContext {
    MathContext::new(
        "x",
        ["sqrt", "sin", "cos", "tan", "exp", "ln"],
        Interval::new(-1.0, 1.0),
        TEST_SEED,
    )
}

fn context_on(lower: f64, upper: f64) -> MathContext {
    MathContext::new(
        "x",
        ["sqrt", "sin", "cos", "tan", "exp", "ln"],
        Interval::new(lower, upper),
        TEST_SEED,
    )
}

fn assert_verified(verdict: DerivativeVerdict) -> NumericEvidence {
    match verdict {
        DerivativeVerdict::Verified { evidence } => evidence,
        other => panic!("expected Verified, got {other:?}"),
    }
}

fn assert_incorrect(verdict: DerivativeVerdict) -> Counterexample {
    match verdict {
        DerivativeVerdict::Incorrect { evidence } => evidence,
        other => panic!("expected Incorrect, got {other:?}"),
    }
}

#[test]
fn verifies_correct_and_equivalent_derivatives() {
    let context = base_context();
    for answer in ["2x", "x + x", "(x + x)/1", "2*x + 0*sin(x)"] {
        let evidence = assert_verified(check_derivative("x^2", answer, &context));
        assert_eq!(evidence.valid_points, 20, "answer {answer}");
    }

    let cases = [
        ("sin(x)", "cos(x)"),
        ("cos(x)", "-sin(x)"),
        ("exp(x)", "exp(x)"),
    ];
    for (function, answer) in cases {
        let evidence = assert_verified(check_derivative(function, answer, &context));
        assert!(evidence.valid_points >= 8);
    }

    let positive = context_on(0.25, 4.0);
    assert_verified(check_derivative("sqrt(x)", "1/(2*sqrt(x))", &positive));
    let log_context = context_on(0.5, 2.0);
    assert_verified(check_derivative("ln(x)", "1/x", &log_context));
    let tangent_context = context_on(-0.5, 0.5);
    assert_verified(check_derivative("tan(x)", "1/(cos(x)^2)", &tangent_context));
}

#[test]
fn rejects_incorrect_derivative_with_finite_counterexample() {
    let context = base_context();
    let first = assert_incorrect(check_derivative("x^2", "3x", &context));
    let second = assert_incorrect(check_derivative("x^2", "3x", &context));
    assert_eq!(first, second, "same seed must be deterministic");
    assert!(first.x.is_finite() && first.x > -1.0 && first.x < 1.0);
    assert!(first.expected.is_finite());
    let actual = first.actual.as_finite().expect("finite learner value");
    assert!(actual.is_finite());
    assert!((first.expected - 2.0 * first.x).abs() < 1e-12);
    assert!((actual - 3.0 * first.x).abs() < 1e-12);
    assert!((first.expected - actual).abs() > 1e-6);

    let other_seed = MathContext::new(
        "x",
        ["sqrt", "sin", "cos", "tan", "exp", "ln"],
        Interval::new(-1.0, 1.0),
        TEST_SEED + 1,
    );
    let different = assert_incorrect(check_derivative("x^2", "3x", &other_seed));
    assert_ne!(first.x, different.x, "seed must change candidate points");
}

#[test]
fn checks_absolute_and_relative_tolerance_boundaries() {
    let context = base_context();
    let absolute_inside = assert_verified(check_derivative(
        "x",
        &format!("1 + {}", DEFAULT_ABSOLUTE_TOLERANCE),
        &context,
    ));
    assert_eq!(absolute_inside.valid_points, 20);
    let absolute_outside = assert_incorrect(check_derivative(
        "x",
        &format!("1 + {}", 3.0 * DEFAULT_ABSOLUTE_TOLERANCE),
        &context,
    ));
    assert!(absolute_outside.expected.is_finite());
    assert!(matches!(absolute_outside.actual, ObservedValue::Finite(_)));

    let relative_inside = assert_verified(check_derivative("1000x", "1000 + 0.001", &context));
    assert_eq!(relative_inside.valid_points, 20);
    let relative_outside = assert_incorrect(check_derivative("1000x", "1000 + 0.002", &context));
    let actual = relative_outside
        .actual
        .as_finite()
        .expect("finite relative counterexample");
    assert!(
        (relative_outside.expected - actual).abs()
            > DEFAULT_ABSOLUTE_TOLERANCE
                + DEFAULT_RELATIVE_TOLERANCE * relative_outside.expected.abs().max(actual.abs())
    );

    let zero_inside = assert_verified(check_derivative("0", "0.000001", &context));
    assert_eq!(zero_inside.valid_points, 20);
    let zero_outside = assert_incorrect(check_derivative("0", "0.000002", &context));
    assert_eq!(zero_outside.expected, 0.0);
    assert_eq!(zero_outside.actual, ObservedValue::Finite(0.000002));
}

#[test]
fn handles_finite_domain_and_minimum_valid_samples() {
    let positive = context_on(0.25, 4.0);
    let evidence = assert_verified(check_derivative("sqrt(x)", "1/(2*sqrt(x))", &positive));
    assert_eq!(evidence.valid_points, 20);

    let partial = context_on(-1.0, 1.0);
    let partial_verdict = check_derivative("sqrt(x)", "1/(2*sqrt(x))", &partial);
    match partial_verdict {
        DerivativeVerdict::Verified { evidence } => {
            assert!(evidence.valid_points >= 8);
            assert!(evidence.valid_points < 20);
        }
        other => panic!("expected partial-domain Verified, got {other:?}"),
    }

    let mostly_invalid = context_on(-4.0, 1.0);
    match check_derivative("sqrt(x)", "1/(2*sqrt(x))", &mostly_invalid) {
        DerivativeVerdict::Unverified {
            reason: UnverifiedReason::InsufficientDomain { valid_points },
        } => assert!(valid_points < 8),
        other => panic!("expected insufficient domain, got {other:?}"),
    }

    let all_invalid = context_on(-4.0, -1.0);
    match check_derivative("sqrt(x)", "1/(2*sqrt(x))", &all_invalid) {
        DerivativeVerdict::Unverified {
            reason: UnverifiedReason::InsufficientDomain { valid_points },
        } => assert_eq!(valid_points, 0),
        other => panic!("expected empty domain, got {other:?}"),
    }
}

#[test]
fn represents_undefined_learner_value_without_nan() {
    let context = base_context();
    let evidence = assert_incorrect(check_derivative("x^2", "sqrt(x - 2)", &context));
    assert!(evidence.x.is_finite() && evidence.x > -1.0 && evidence.x < 1.0);
    assert!(evidence.expected.is_finite());
    assert_eq!(evidence.actual, ObservedValue::Undefined);
    assert_eq!(evidence.actual.as_finite(), None);
    assert!(!matches!(evidence.actual, ObservedValue::Finite(value) if !value.is_finite()));
}

#[test]
fn returns_unverified_for_input_and_context_errors() {
    let context = base_context();
    for (function, answer) in [
        ("x^2", ""),
        ("x^2", "2x +"),
        ("sqrt()", "1"),
        ("x^2", "2x + abs(x)"),
        ("x^2", "2x + y"),
    ] {
        match check_derivative(function, answer, &context) {
            DerivativeVerdict::Unverified {
                reason: UnverifiedReason::Input(_),
            } => {}
            other => panic!("expected input Unverified for {function} / {answer}, got {other:?}"),
        }
    }
    let restricted = MathContext::new("x", ["sin"], Interval::new(-1.0, 1.0), TEST_SEED);
    match check_derivative("sin(x)", "cos(x)", &restricted) {
        DerivativeVerdict::Unverified {
            reason: UnverifiedReason::Input(MathInputError::UnsupportedSymbol(symbol)),
        } => assert_eq!(symbol, "cos"),
        other => panic!("expected unsupported symbol, got {other:?}"),
    }

    let invalid_contexts = [
        MathContext::new("x", ["sin"], Interval::new(1.0, 1.0), TEST_SEED),
        MathContext::new("x", ["sin"], Interval::new(2.0, 1.0), TEST_SEED),
        MathContext::new("x", ["sin"], Interval::new(f64::NAN, 1.0), TEST_SEED),
        MathContext::new("x", ["sin"], Interval::new(-1.0, f64::INFINITY), TEST_SEED),
        MathContext::new("sin", ["sin"], Interval::new(-1.0, 1.0), TEST_SEED),
        MathContext::new("x", ["abs"], Interval::new(-1.0, 1.0), TEST_SEED),
    ];
    for invalid in invalid_contexts {
        assert!(matches!(
            check_derivative("x", "1", &invalid),
            DerivativeVerdict::Unverified {
                reason: UnverifiedReason::Input(_)
            }
        ));
    }
}

#[test]
fn does_not_accept_answers_that_only_agree_at_easy_points() {
    let wide = context_on(-2.0, 2.0);
    let counterexample = assert_incorrect(check_derivative("x^3", "3x^2 + (x-1)^2", &wide));
    assert!(counterexample.expected.is_finite());
    assert!(counterexample.actual.as_finite().is_some());
    assert!(
        (counterexample.x - 1.0).abs() > 1e-9,
        "the sampled counterexample should not rely on the shared easy point"
    );
}

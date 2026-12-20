use tutor_core::math::{
    Counterexample, Decomposition, DecompositionStage, DecompositionVerdict, DerivativeVerdict,
    Interval, MathContext, ObservedValue, UnverifiedReason, check_decomposition, check_derivative,
};

const TEST_SEED: u64 = 42;
const FIRST_SAMPLE_X: f64 = 0.483_129_757_543_646_84;
const FIRST_SAMPLE_OSCILLATION: f64 = 8.333_360_416_477_2;

fn base_context() -> MathContext {
    MathContext::new(
        "x",
        ["sqrt", "sin", "cos", "tan", "exp", "ln"],
        Interval::new(-1.0, 1.0),
        TEST_SEED,
    )
}

fn narrow_context() -> MathContext {
    MathContext::new(
        "x",
        ["sqrt", "sin", "cos", "tan", "exp", "ln"],
        Interval::new(1.0, 1.0 + 2.0 * f64::EPSILON),
        TEST_SEED,
    )
}

fn assert_r01_counterexample(evidence: Counterexample) {
    assert!((evidence.x - FIRST_SAMPLE_X).abs() < 1e-12);
    assert_eq!(evidence.expected, 0.0);
    match evidence.actual {
        ObservedValue::Finite(actual) => {
            assert!(actual.is_finite());
            assert!((actual - FIRST_SAMPLE_OSCILLATION).abs() < 1e-9);
        }
        ObservedValue::Undefined => panic!("expected a finite oscillation counterexample"),
    }
}

#[test]
fn m2_r01_direct_and_guided_results_must_match_exercise_derivative() {
    let context = base_context();
    let direct = check_derivative("0", "10*cos(100000000*x)", &context);
    match direct {
        DerivativeVerdict::Incorrect { evidence } => assert_r01_counterexample(evidence),
        other => panic!("expected direct Incorrect for M2-R01, got {other:?}"),
    }

    let product = Decomposition::product(
        "0.0000001*sin(100000000*x)",
        "1",
        "10*cos(100000000*x)",
        "0",
        "10*cos(100000000*x)",
    );
    let quotient = Decomposition::quotient(
        "0.0000001*sin(100000000*x)",
        "1",
        "10*cos(100000000*x)",
        "0",
        "10*cos(100000000*x)",
    );
    let composition = Decomposition::composition(
        "t",
        "0.0000001*sin(100000000*t)",
        "x",
        "10*cos(100000000*t)",
        "1",
        "10*cos(100000000*x)",
    );

    for (name, decomposition) in [
        ("product", product),
        ("quotient", quotient),
        ("composition", composition),
    ] {
        match check_decomposition("0", &decomposition, &context) {
            DecompositionVerdict::Incorrect { stage, evidence } => {
                assert_eq!(stage, DecompositionStage::Result, "{name} stage");
                assert_r01_counterexample(evidence);
            }
            other => panic!("expected {name} Result Incorrect for M2-R01, got {other:?}"),
        }
    }
}

#[test]
fn m2_r02_requires_eight_distinct_interior_coordinates_on_both_grading_paths() {
    let context = narrow_context();
    let direct = check_derivative("0", "10000000000000000*(x-1.0000000000000002)", &context);
    match direct {
        DerivativeVerdict::Unverified {
            reason: UnverifiedReason::InsufficientDomain { valid_points },
        } => assert_eq!(valid_points, 1),
        other => panic!("expected direct Unverified with 1 distinct point, got {other:?}"),
    }

    let product = Decomposition::product("x", "0", "1", "0", "0");
    let quotient = Decomposition::quotient("0", "1", "0", "0", "0");
    let composition = Decomposition::composition("t", "0", "x", "0", "1", "0");
    for (name, decomposition) in [
        ("product", product),
        ("quotient", quotient),
        ("composition", composition),
    ] {
        match check_decomposition("0", &decomposition, &context) {
            DecompositionVerdict::Unverified {
                stage: DecompositionStage::Exercise,
                reason: UnverifiedReason::InsufficientDomain { valid_points },
            } => assert_eq!(valid_points, 1, "{name} distinct valid points"),
            other => {
                panic!("expected {name} Exercise Unverified with 1 distinct point, got {other:?}")
            }
        }
    }
}

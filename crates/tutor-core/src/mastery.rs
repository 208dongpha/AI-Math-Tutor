//! Deterministic Bayesian Knowledge Tracing (BKT) mastery calculations.
//!
//! Parameters are centralized initial assumptions from the specification and are
//! explicitly uncalibrated. This module performs pure calculations with no clock,
//! random or database access.

use thiserror::Error;

/// Version attached to mastery events written with the approved defaults.
pub const BKT_PARAM_VERSION: &str = "bkt-v1";

/// Observation derived from a graded practice attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Observation {
    /// A `Verified` practice verdict.
    Correct,
    /// An `Incorrect` practice verdict.
    Incorrect,
}

/// Versioned BKT configuration. Defaults are the approved, uncalibrated spec values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BktParameters {
    /// Initial probability of knowing the skill before any evidence.
    pub prior: f64,
    /// Probability of learning the skill after an opportunity.
    pub learn: f64,
    /// Probability of a correct answer without knowing the skill.
    pub guess: f64,
    /// Probability of an incorrect answer while knowing the skill.
    pub slip: f64,
    /// Mastery threshold; comparisons are inclusive.
    pub mastery_threshold: f64,
}

impl BktParameters {
    /// Approved spec defaults: prior 0.3, learn 0.15, guess 0.2, slip 0.1, threshold 0.95.
    pub const fn approved_defaults() -> Self {
        Self {
            prior: 0.3,
            learn: 0.15,
            guess: 0.2,
            slip: 0.1,
            mastery_threshold: 0.95,
        }
    }

    /// Validates that all parameters are finite probabilities in `[0, 1]`.
    pub fn validate(&self) -> Result<(), MasteryError> {
        let parameters = [
            ("prior", self.prior),
            ("learn", self.learn),
            ("guess", self.guess),
            ("slip", self.slip),
            ("mastery_threshold", self.mastery_threshold),
        ];
        for (name, value) in parameters {
            if !is_probability(value) {
                return Err(MasteryError::InvalidParameter { name, value });
            }
        }
        Ok(())
    }

    /// Returns whether a probability meets the inclusive mastery threshold.
    pub fn meets_threshold(&self, probability: f64) -> Result<bool, MasteryError> {
        self.validate()?;
        validate_probability("probability", probability)?;
        Ok(probability >= self.mastery_threshold)
    }
}

impl Default for BktParameters {
    fn default() -> Self {
        Self::approved_defaults()
    }
}

/// Result of one observation and learning transition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasteryUpdate {
    /// Mastery probability before this update.
    pub prior: f64,
    /// Mastery probability after observation and learning transition.
    pub posterior: f64,
}

/// Typed BKT configuration or calculation failures.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum MasteryError {
    /// A configured BKT parameter is not a finite probability in `[0, 1]`.
    #[error("invalid BKT parameter {name}: {value}")]
    InvalidParameter {
        /// Parameter name.
        name: &'static str,
        /// Rejected value.
        value: f64,
    },
    /// A prior or comparison probability is not a finite value in `[0, 1]`.
    #[error("invalid {name} probability: {value}")]
    InvalidProbability {
        /// Probability role.
        name: &'static str,
        /// Rejected value.
        value: f64,
    },
    /// The observation likelihoods made the update undefined.
    #[error("BKT update is undefined for this parameter configuration")]
    UndefinedUpdate,
}

fn is_probability(value: f64) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}

fn validate_probability(name: &'static str, value: f64) -> Result<(), MasteryError> {
    if is_probability(value) {
        Ok(())
    } else {
        Err(MasteryError::InvalidProbability { name, value })
    }
}

/// Applies one BKT observation and learning transition deterministically.
///
/// Unhinted correct and incorrect observations use the standard observation
/// posterior followed by the learning transition. A hinted correct answer
/// (`hint_level > 0`) applies only the learning transition to the prior. A
/// hinted incorrect answer uses the standard incorrect-observation update and
/// learning transition. Invalid configuration is rejected, never clamped.
pub fn update_mastery(
    prior: f64,
    observation: Observation,
    hint_level: u32,
    parameters: &BktParameters,
) -> Result<MasteryUpdate, MasteryError> {
    parameters.validate()?;
    validate_probability("prior", prior)?;

    let hinted = hint_level > 0;
    let observed = if hinted && observation == Observation::Correct {
        prior
    } else {
        let (learned_likelihood, not_learned_likelihood) = match observation {
            Observation::Correct => (1.0 - parameters.slip, parameters.guess),
            Observation::Incorrect => (parameters.slip, 1.0 - parameters.guess),
        };
        let learned_weight = prior * learned_likelihood;
        let not_learned_weight = (1.0 - prior) * not_learned_likelihood;
        let total = learned_weight + not_learned_weight;
        if !total.is_finite() || total <= 0.0 {
            return Err(MasteryError::UndefinedUpdate);
        }
        learned_weight / total
    };

    let posterior = observed + (1.0 - observed) * parameters.learn;
    if !is_probability(posterior) {
        return Err(MasteryError::UndefinedUpdate);
    }

    Ok(MasteryUpdate { prior, posterior })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() <= 1e-12,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn approved_defaults_and_inclusive_threshold() {
        let parameters = BktParameters::approved_defaults();
        assert_eq!(parameters, BktParameters::default());
        assert_eq!(BKT_PARAM_VERSION, "bkt-v1");
        assert_eq!(parameters.prior, 0.3);
        assert_eq!(parameters.learn, 0.15);
        assert_eq!(parameters.guess, 0.2);
        assert_eq!(parameters.slip, 0.1);
        assert_eq!(parameters.mastery_threshold, 0.95);
        parameters.validate().expect("approved defaults are valid");

        assert!(parameters.meets_threshold(0.95).expect("threshold"));
        assert!(
            !parameters
                .meets_threshold(0.949_999)
                .expect("below threshold")
        );
        assert!(parameters.meets_threshold(1.0).expect("one"));
        assert!(!parameters.meets_threshold(0.0).expect("zero"));
    }

    #[test]
    fn computes_hand_calculated_unhinted_updates() {
        let parameters = BktParameters::approved_defaults();

        let correct =
            update_mastery(0.3, Observation::Correct, 0, &parameters).expect("unhinted correct");
        assert_eq!(correct.prior, 0.3);
        assert_close(correct.posterior, 291.0 / 410.0);

        let incorrect = update_mastery(0.3, Observation::Incorrect, 0, &parameters)
            .expect("unhinted incorrect");
        assert_eq!(incorrect.prior, 0.3);
        assert_close(incorrect.posterior, 57.0 / 295.0);
    }

    #[test]
    fn hinted_correct_only_learns_while_hinted_incorrect_uses_incorrect_update() {
        let parameters = BktParameters::approved_defaults();

        let hinted_correct_one =
            update_mastery(0.3, Observation::Correct, 1, &parameters).expect("hinted correct");
        let hinted_correct_two =
            update_mastery(0.3, Observation::Correct, 2, &parameters).expect("hinted correct");
        assert_close(hinted_correct_one.posterior, 0.405);
        assert_close(hinted_correct_two.posterior, 0.405);

        let unhinted_correct =
            update_mastery(0.3, Observation::Correct, 0, &parameters).expect("unhinted correct");
        assert!((unhinted_correct.posterior - hinted_correct_one.posterior).abs() > 0.1);

        let hinted_incorrect =
            update_mastery(0.3, Observation::Incorrect, 1, &parameters).expect("hinted incorrect");
        let unhinted_incorrect = update_mastery(0.3, Observation::Incorrect, 0, &parameters)
            .expect("unhinted incorrect");
        assert_close(hinted_incorrect.posterior, 57.0 / 295.0);
        assert_eq!(hinted_incorrect.posterior, unhinted_incorrect.posterior);
    }

    #[test]
    fn sequential_updates_use_the_new_prior_and_stay_in_bounds() {
        let parameters = BktParameters::approved_defaults();
        let first =
            update_mastery(0.3, Observation::Correct, 0, &parameters).expect("first update");
        let second = update_mastery(first.posterior, Observation::Incorrect, 0, &parameters)
            .expect("second update");
        assert_eq!(second.prior, first.posterior);
        assert!((0.0..=1.0).contains(&second.posterior));
        assert!(second.posterior < second.prior);

        let mut probability = 0.3;
        for index in 0..100 {
            let observation = if index % 2 == 0 {
                Observation::Correct
            } else {
                Observation::Incorrect
            };
            let update =
                update_mastery(probability, observation, 0, &parameters).expect("bounded update");
            assert!((0.0..=1.0).contains(&update.posterior));
            probability = update.posterior;
        }
    }

    #[test]
    fn rejects_invalid_configuration_and_undefined_updates() {
        let parameters = BktParameters::approved_defaults();
        for (name, invalid) in [
            ("prior", -0.1),
            ("learn", 1.1),
            ("guess", f64::NAN),
            ("slip", f64::INFINITY),
            ("mastery_threshold", 1.01),
        ] {
            let mut candidate = parameters;
            match name {
                "prior" => candidate.prior = invalid,
                "learn" => candidate.learn = invalid,
                "guess" => candidate.guess = invalid,
                "slip" => candidate.slip = invalid,
                "mastery_threshold" => candidate.mastery_threshold = invalid,
                _ => {}
            }
            assert!(matches!(
                candidate.validate(),
                Err(MasteryError::InvalidParameter { name: failing, .. }) if failing == name
            ));
        }

        for invalid in [-0.1, 1.1, f64::NAN] {
            assert!(matches!(
                update_mastery(invalid, Observation::Correct, 0, &parameters),
                Err(MasteryError::InvalidProbability { name: "prior", .. })
            ));
        }

        let zero_guess = BktParameters {
            guess: 0.0,
            ..parameters
        };
        assert_eq!(
            update_mastery(0.0, Observation::Correct, 0, &zero_guess),
            Err(MasteryError::UndefinedUpdate)
        );
        let certain_slip = BktParameters {
            slip: 1.0,
            ..parameters
        };
        assert_eq!(
            update_mastery(1.0, Observation::Correct, 0, &certain_slip),
            Err(MasteryError::UndefinedUpdate)
        );
        assert!(matches!(
            parameters.meets_threshold(1.1),
            Err(MasteryError::InvalidProbability {
                name: "probability",
                ..
            })
        ));
    }
}

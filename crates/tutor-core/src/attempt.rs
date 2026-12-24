//! Shared transactional attempt, mastery and mastery-event persistence.
//!
//! Practice and tutor submissions call this helper inside their own SQLite
//! transaction so the attempt row, BKT update and mastery event commit or roll
//! back together. The helper performs no transaction control itself.

use rusqlite::{OptionalExtension, Transaction, params};

use crate::db::map_rusqlite_error;
use crate::error::DbError;
use crate::mastery::{BKT_PARAM_VERSION, BktParameters, MasteryError, Observation, update_mastery};
use crate::practice::PracticeVerdict;

/// Candidate attempt row plus the optional mastery observation.
pub(crate) struct AttemptRecord<'a> {
    /// Skill measured by the submitted item.
    pub concept_id: &'a str,
    /// Sanitized exercise JSON stored on the attempt.
    pub exercise_json: &'a str,
    /// Submitted answer field JSON.
    pub answer_json: &'a str,
    /// Stable verdict label.
    pub verdict_name: &'a str,
    /// Verdict evidence JSON.
    pub evidence_json: &'a str,
    /// Hint level shown before this submission.
    pub hint_level: u32,
    /// Classified error hypothesis IDs, if any.
    pub error_ids: Option<&'a str>,
    /// Scored observation; `None` for `Unverified`.
    pub observation: Option<Observation>,
}

/// Storage or BKT failures from the shared attempt write.
pub(crate) enum AttemptWriteError {
    /// SQLite failed.
    Storage(DbError),
    /// BKT configuration or update failed.
    Mastery(MasteryError),
}

/// Maps a verdict to the scored BKT observation.
pub(crate) fn observation_for_verdict(verdict: &PracticeVerdict) -> Option<Observation> {
    match verdict {
        PracticeVerdict::Verified { .. } => Some(Observation::Correct),
        PracticeVerdict::Incorrect { .. } => Some(Observation::Incorrect),
        PracticeVerdict::Unverified { .. } => None,
    }
}

/// Inserts one attempt and, when scored, applies BKT and records one event.
///
/// The caller owns the surrounding transaction and must commit it only after
/// any additional state updates succeed.
pub(crate) fn insert_attempt_with_mastery(
    transaction: &Transaction<'_>,
    record: &AttemptRecord<'_>,
) -> Result<i64, AttemptWriteError> {
    let hint_level_value = i64::from(record.hint_level);
    transaction
        .execute(
            "INSERT INTO attempts \
             (concept_id, exercise, answer, verdict, evidence, hint_level, error_ids) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                record.concept_id,
                record.exercise_json,
                record.answer_json,
                record.verdict_name,
                record.evidence_json,
                hint_level_value,
                record.error_ids,
            ],
        )
        .map_err(|error| AttemptWriteError::Storage(map_rusqlite_error(error)))?;
    let attempt_id = transaction.last_insert_rowid();

    if let Some(observation) = record.observation {
        let parameters = BktParameters::approved_defaults();
        let stored_prior: Option<f64> = transaction
            .query_row(
                "SELECT probability FROM mastery WHERE concept_id = ?1",
                [record.concept_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| AttemptWriteError::Storage(map_rusqlite_error(error)))?;
        let prior = stored_prior.unwrap_or(parameters.prior);
        let update = update_mastery(prior, observation, record.hint_level, &parameters)
            .map_err(AttemptWriteError::Mastery)?;
        transaction
            .execute(
                "INSERT INTO mastery (concept_id, probability) VALUES (?1, ?2) \
                 ON CONFLICT(concept_id) DO UPDATE SET \
                 probability = excluded.probability, \
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
                params![record.concept_id, update.posterior],
            )
            .map_err(|error| AttemptWriteError::Storage(map_rusqlite_error(error)))?;
        transaction
            .execute(
                "INSERT INTO mastery_events \
                 (attempt_id, concept_id, prior, posterior, param_version) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    attempt_id,
                    record.concept_id,
                    update.prior,
                    update.posterior,
                    BKT_PARAM_VERSION,
                ],
            )
            .map_err(|error| AttemptWriteError::Storage(map_rusqlite_error(error)))?;
    }

    Ok(attempt_id)
}

//! M5 deterministic tutor session state machine and SQLite persistence.
//!
//! T2 owns start/resume, explicit restart, answer submission transitions and
//! atomic attempt/mastery/event/session commits. T3 wires bounded M4 diagnosis,
//! rotating probes, Gap/Inconclusive Reteach payloads and episode continuation.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::attempt::{
    AttemptRecord, AttemptWriteError, insert_attempt_with_mastery, observation_for_verdict,
};
use crate::classify::{ErrorHypothesis, classify_error, serialize_hypothesis_ids};
use crate::db::{Database, map_rusqlite_error};
use crate::diagnose::{
    ConceptGraph, Diagnosis, InconclusiveReason, ProbeOutcome, ProbeRecord, diagnose,
};
use crate::error::DbError;
use crate::mastery::MasteryError;
use crate::math::{DecompositionStage, NumericEvidence, UnverifiedReason};
use crate::practice::{PracticeVerdict, built_in_catalog};
use crate::tutor::{
    TutorAnswers, TutorCatalog, TutorGradingError, TutorItemSummary, TutorLanguage, TutorSelection,
    TutorSelectionError, WorkedExample, grade_tutor_answer, select_next_tutor_item,
};

/// Persisted phase of the single local tutor session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TutorPhase {
    /// Presenting the current single-skill item; `hint_level` records hints shown.
    Present,
    /// Presenting one item for the active bounded diagnosis probe.
    Diagnosis,
    /// Reviewing a gap or inconclusive diagnosis with a parallel worked example.
    Reteach,
    /// Every skill meets the inclusive mastery threshold.
    Complete,
}

impl TutorPhase {
    /// Stable database/code string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Present => "present",
            Self::Diagnosis => "diagnosis",
            Self::Reteach => "reteach",
            Self::Complete => "complete",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "present" => Some(Self::Present),
            "diagnosis" => Some(Self::Diagnosis),
            "reteach" => Some(Self::Reteach),
            "complete" => Some(Self::Complete),
            _ => None,
        }
    }
}

/// Active diagnosis probe metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveProbe {
    /// Skill being probed.
    pub concept_id: String,
    /// Item presented for that probe.
    pub item_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReteachDecision {
    concept_id: String,
    uncertainty: Option<InconclusiveReason>,
}

/// Which authored hint is currently shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TutorHintKind {
    /// First incorrect: guiding question without revealing the answer.
    GuidingQuestion,
    /// Second incorrect: concise rule reminder.
    RuleReminder,
}

/// Origin of the delivered hint text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TutorHintSource {
    /// Authored prepared content from the tutor catalog.
    Prepared,
    /// Accepted optional prose phrasing from Ollama; formulas remain authored.
    Ollama,
}

/// Current shown hint, if any; future hints are never included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TutorHint {
    /// One-based hint level currently shown (1 or 2).
    pub level: u32,
    /// Guiding question or rule reminder.
    pub kind: TutorHintKind,
    /// Delivered safe hint text.
    pub text: String,
    /// Whether text is authored content or accepted optional phrasing.
    pub source: TutorHintSource,
}

/// Safe authored Reteach payload shown after Gap or Inconclusive diagnosis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TutorReteach {
    /// Skill being reteached (identified gap) or reviewed (original exercise skill).
    pub concept_id: String,
    /// Resolved skill name.
    pub concept_name: String,
    /// `None` for an identified gap; `Some` states why a review is inconclusive.
    pub uncertainty: Option<InconclusiveReason>,
    /// Detailed parallel worked example authored for the reviewed skill.
    pub worked_example: WorkedExample,
}

/// Safe public snapshot of one committed tutor session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TutorSessionSnapshot {
    /// SQLite session row ID.
    pub session_id: i64,
    /// Optimistic revision that must be sent with the next submission.
    pub revision: u64,
    /// Loaded tutor content schema version.
    pub content_version: u32,
    /// Current persisted phase.
    pub phase: TutorPhase,
    /// Current or original single-skill concept, when known.
    pub concept_id: Option<String>,
    /// Safe summary of the presented item, when there is one.
    pub item: Option<TutorItemSummary>,
    /// Number of hints already shown for the current exercise.
    pub hint_level: u32,
    /// Incorrect attempts on the current exercise.
    pub wrong_count: u32,
    /// Completed probes in the current diagnosis episode.
    pub probe_count: u32,
    /// Active probe while phase is `Diagnosis`.
    pub active_probe: Option<ActiveProbe>,
    /// Current shown prepared hint; future hints are never serialized.
    pub hint: Option<TutorHint>,
    /// Reteach payload while phase is `Reteach`; absent in other phases.
    pub reteach: Option<TutorReteach>,
}

/// Safe public verdict returned by a tutor submission.
///
/// Incorrect feedback identifies the outcome and optional guided stage without
/// serializing M2 counterexample evidence, so authored expected answers are not
/// disclosed. Full evidence stays in SQLite; Practice keeps its existing type.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum TutorVerdict {
    /// Numerically matched; evidence carries only valid sample count.
    Verified {
        /// Numeric sample evidence.
        evidence: NumericEvidence,
    },
    /// Sampled mismatch; counterexample expected values are intentionally omitted.
    Incorrect {
        /// Guided stage when the item uses a decomposition form.
        stage: Option<DecompositionStage>,
    },
    /// The checker could not verify the submission; field feedback is retained.
    Unverified {
        /// Guided stage when the item uses a decomposition form.
        stage: Option<DecompositionStage>,
        /// Structured M2 reason.
        reason: UnverifiedReason,
        /// Learner field related to invalid input, when known.
        field: Option<String>,
        /// Safe English guidance for the UI.
        message: String,
    },
}

impl TutorVerdict {
    /// Stable verdict label matching Practice labels.
    pub fn verdict_name(&self) -> &'static str {
        match self {
            Self::Verified { .. } => "Verified",
            Self::Incorrect { .. } => "Incorrect",
            Self::Unverified { .. } => "Unverified",
        }
    }

    fn from_practice(verdict: &PracticeVerdict) -> Self {
        match verdict {
            PracticeVerdict::Verified { evidence } => Self::Verified {
                evidence: evidence.clone(),
            },
            PracticeVerdict::Incorrect { stage, .. } => Self::Incorrect { stage: *stage },
            PracticeVerdict::Unverified {
                stage,
                reason,
                field,
                message,
            } => Self::Unverified {
                stage: *stage,
                reason: reason.clone(),
                field: field.clone(),
                message: message.clone(),
            },
        }
    }
}

/// Result of one committed tutor submission.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TutorSubmission {
    /// SQLite attempt row ID.
    pub attempt_id: i64,
    /// Safe public M2/M4 verdict for the submitted answers.
    pub verdict: TutorVerdict,
    /// Committed session snapshot after the transition.
    pub session: TutorSessionSnapshot,
}

/// Typed tutor session boundary failures.
#[derive(Debug, Error)]
pub enum TutorSessionError {
    /// SQLite failure.
    #[error(transparent)]
    Storage(#[from] DbError),
    /// BKT configuration or update failure.
    #[error(transparent)]
    Mastery(#[from] MasteryError),
    /// Deterministic item selection failure.
    #[error(transparent)]
    Selection(#[from] TutorSelectionError),
    /// Answer fields failed grading request validation.
    #[error(transparent)]
    InvalidSubmission(#[from] TutorGradingError),
    /// Requested session ID is not stored.
    #[error("tutor session {session_id} does not exist")]
    UnknownSession {
        /// Requested session ID.
        session_id: i64,
    },
    /// Session was superseded by an explicit restart.
    #[error("tutor session {session_id} is inactive")]
    InactiveSession {
        /// Superseded session row ID.
        session_id: i64,
    },
    /// Stored session content version is incompatible with loaded content.
    #[error(
        "tutor session {session_id} content version {stored_version} does not match catalog version {catalog_version}; restart the session explicitly"
    )]
    ContentVersionMismatch {
        /// Session row ID.
        session_id: i64,
        /// Content version stored on the session.
        stored_version: u32,
        /// Content version of the loaded catalog.
        catalog_version: u32,
    },
    /// Submission revision does not match the stored revision.
    #[error(
        "stale tutor submission for session {session_id}: stored revision {stored_revision}, submitted revision {submitted_revision}"
    )]
    StaleRevision {
        /// Session row ID.
        session_id: i64,
        /// Revision currently stored.
        stored_revision: u64,
        /// Revision supplied by the caller.
        submitted_revision: u64,
    },
    /// Submission arrived while the session cannot accept answers.
    #[error("tutor session {session_id} is in phase {phase:?} and cannot accept an answer")]
    InvalidPhase {
        /// Session row ID.
        session_id: i64,
        /// Current persisted phase.
        phase: TutorPhase,
    },
    /// Stored session state is invalid or incomplete.
    #[error("tutor session {session_id} is corrupt: {message}")]
    CorruptSession {
        /// Session row ID.
        session_id: i64,
        /// Safe developer explanation.
        message: String,
    },
    /// Session state could not be serialized.
    #[error("tutor session data could not be serialized")]
    SerializationFailed,
}

impl TutorSessionError {
    /// Stable code returned at the Tauri boundary.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Storage(error) => error.code(),
            Self::Mastery(_) => "MASTERY_UPDATE_FAILED",
            Self::Selection(error) => error.code(),
            Self::InvalidSubmission(error) => error.code(),
            Self::UnknownSession { .. } => "TUTOR_SESSION_NOT_FOUND",
            Self::InactiveSession { .. } => "TUTOR_SESSION_INACTIVE",
            Self::ContentVersionMismatch { .. } => "TUTOR_CONTENT_VERSION_MISMATCH",
            Self::StaleRevision { .. } => "TUTOR_STALE_REVISION",
            Self::InvalidPhase { .. } => "TUTOR_INVALID_PHASE",
            Self::CorruptSession { .. } => "TUTOR_SESSION_CORRUPT",
            Self::SerializationFailed => "TUTOR_SESSION_SERIALIZATION_FAILED",
        }
    }
}

#[derive(Debug)]
struct RawSessionRow {
    id: i64,
    state: String,
    concept_id: Option<String>,
    item_id: Option<String>,
    wrong_count: i64,
    hint_level: i64,
    item_rotation: Option<String>,
    hypotheses: String,
    probe_records: String,
    active_probe: Option<String>,
    probe_count: i64,
    revision: i64,
    content_version: i64,
    reteach_decision: Option<String>,
}

#[derive(Debug, Clone)]
struct StoredSession {
    id: i64,
    phase: TutorPhase,
    concept_id: Option<String>,
    item_id: Option<String>,
    wrong_count: u32,
    hint_level: u32,
    item_rotation: Option<String>,
    hypotheses: Vec<ErrorHypothesis>,
    probe_records: Vec<ProbeRecord>,
    active_probe: Option<ActiveProbe>,
    probe_count: u32,
    revision: u64,
    content_version: u32,
    reteach_decision: Option<ReteachDecision>,
}

impl StoredSession {
    fn corrupt<T>(&self, message: impl Into<String>) -> Result<T, TutorSessionError> {
        Err(TutorSessionError::CorruptSession {
            session_id: self.id,
            message: message.into(),
        })
    }
}

type SubmissionCommit = (i64, PracticeVerdict, StoredSession);

fn read_session_row(row: &Row<'_>) -> rusqlite::Result<RawSessionRow> {
    Ok(RawSessionRow {
        id: row.get(0)?,
        state: row.get(1)?,
        concept_id: row.get(2)?,
        item_id: row.get(3)?,
        wrong_count: row.get(4)?,
        hint_level: row.get(5)?,
        item_rotation: row.get(6)?,
        hypotheses: row.get(7)?,
        probe_records: row.get(8)?,
        active_probe: row.get(9)?,
        probe_count: row.get(10)?,
        revision: row.get(11)?,
        content_version: row.get(12)?,
        reteach_decision: row.get(13)?,
    })
}

fn convert_count(session_id: i64, label: &str, value: i64) -> Result<u32, TutorSessionError> {
    u32::try_from(value).map_err(|_| TutorSessionError::CorruptSession {
        session_id,
        message: format!("{label} is out of range"),
    })
}

fn decode_session(raw: RawSessionRow) -> Result<StoredSession, TutorSessionError> {
    let session_id = raw.id;
    let phase = TutorPhase::parse(&raw.state).ok_or_else(|| TutorSessionError::CorruptSession {
        session_id,
        message: format!("unknown phase {}", raw.state),
    })?;
    let wrong_count = convert_count(session_id, "wrong_count", raw.wrong_count)?;
    let hint_level = convert_count(session_id, "hint_level", raw.hint_level)?;
    let probe_count = convert_count(session_id, "probe_count", raw.probe_count)?;
    let revision = u64::try_from(raw.revision).map_err(|_| TutorSessionError::CorruptSession {
        session_id,
        message: "revision is out of range".to_string(),
    })?;
    let content_version = convert_count(session_id, "content_version", raw.content_version)?;
    let hypotheses =
        serde_json::from_str(&raw.hypotheses).map_err(|_| TutorSessionError::CorruptSession {
            session_id,
            message: "hypotheses JSON is invalid".to_string(),
        })?;
    let probe_records = serde_json::from_str(&raw.probe_records).map_err(|_| {
        TutorSessionError::CorruptSession {
            session_id,
            message: "probe records JSON is invalid".to_string(),
        }
    })?;
    let active_probe = raw
        .active_probe
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| TutorSessionError::CorruptSession {
            session_id,
            message: "active probe JSON is invalid".to_string(),
        })?;
    let reteach_decision: Option<ReteachDecision> = raw
        .reteach_decision
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| TutorSessionError::CorruptSession {
            session_id,
            message: "reteach decision JSON is invalid".to_string(),
        })?;
    if hint_level > 2 {
        return Err(TutorSessionError::CorruptSession {
            session_id,
            message: "hint_level is out of range".to_string(),
        });
    }
    Ok(StoredSession {
        id: session_id,
        phase,
        concept_id: raw.concept_id,
        item_id: raw.item_id,
        wrong_count,
        hint_level,
        item_rotation: raw.item_rotation,
        hypotheses,
        probe_records,
        active_probe,
        probe_count,
        revision,
        content_version,
        reteach_decision,
    })
}

fn load_latest_session(
    connection: &Connection,
) -> Result<Option<StoredSession>, TutorSessionError> {
    let raw = connection
        .query_row(
            "SELECT id, state, concept_id, item_id, wrong_count, hint_level, item_rotation, \
                    hypotheses, probe_records, active_probe, probe_count, revision, \
                    content_version, reteach_decision \
             FROM sessions ORDER BY id DESC LIMIT 1",
            [],
            read_session_row,
        )
        .optional()
        .map_err(map_rusqlite_error)?;
    raw.map(decode_session).transpose()
}

fn load_active_session_id(connection: &Connection) -> Result<Option<i64>, TutorSessionError> {
    connection
        .query_row(
            "SELECT id FROM sessions ORDER BY id DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(map_rusqlite_error)
        .map_err(TutorSessionError::from)
}

fn load_session_by_id(
    connection: &Connection,
    session_id: i64,
) -> Result<Option<StoredSession>, TutorSessionError> {
    let raw = connection
        .query_row(
            "SELECT id, state, concept_id, item_id, wrong_count, hint_level, item_rotation, \
                    hypotheses, probe_records, active_probe, probe_count, revision, \
                    content_version, reteach_decision \
             FROM sessions WHERE id = ?1",
            [session_id],
            read_session_row,
        )
        .optional()
        .map_err(map_rusqlite_error)?;
    raw.map(decode_session).transpose()
}

fn load_mastery(connection: &Connection) -> Result<BTreeMap<String, f64>, TutorSessionError> {
    let mut statement = connection
        .prepare("SELECT concept_id, probability FROM mastery")
        .map_err(map_rusqlite_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
        })
        .map_err(map_rusqlite_error)?;
    let mut mastery = BTreeMap::new();
    for row in rows {
        let (concept_id, probability) = row.map_err(map_rusqlite_error)?;
        mastery.insert(concept_id, probability);
    }
    Ok(mastery)
}

fn serialize_json<T: Serialize>(value: &T) -> Result<String, TutorSessionError> {
    serde_json::to_string(value).map_err(|_| TutorSessionError::SerializationFailed)
}

fn select_probe_item(
    catalog: &TutorCatalog,
    concept_id: &str,
    previous_item_id: Option<&str>,
) -> Result<String, TutorSessionError> {
    let items: Vec<_> = catalog.items_for_concept(concept_id).collect();
    if items.is_empty() {
        return Err(TutorSelectionError::MissingContent {
            concept_id: concept_id.to_string(),
        }
        .into());
    }
    let selected = match previous_item_id
        .and_then(|previous| items.iter().position(|item| item.id == previous))
    {
        Some(index) => &items[(index + 1) % items.len()],
        None => &items[0],
    };
    Ok(selected.id.clone())
}

fn probe_count_from_records(
    records: &[ProbeRecord],
    session_id: i64,
) -> Result<u32, TutorSessionError> {
    u32::try_from(records.len()).map_err(|_| TutorSessionError::CorruptSession {
        session_id,
        message: "probe_count is out of range".to_string(),
    })
}

fn apply_selection(next: &mut StoredSession, selection: TutorSelection) {
    next.wrong_count = 0;
    next.hint_level = 0;
    next.hypotheses.clear();
    next.probe_records.clear();
    next.active_probe = None;
    next.probe_count = 0;
    next.reteach_decision = None;
    match selection {
        TutorSelection::Item {
            item_id,
            concept_id,
        } => {
            next.phase = TutorPhase::Present;
            next.concept_id = Some(concept_id);
            next.item_id = Some(item_id.clone());
            next.item_rotation = Some(item_id);
        }
        TutorSelection::Complete => {
            next.phase = TutorPhase::Complete;
            next.concept_id = None;
            next.item_id = None;
            next.item_rotation = None;
        }
    }
}

fn run_diagnosis_step(
    transaction: &Transaction<'_>,
    catalog: &TutorCatalog,
    session: &mut StoredSession,
) -> Result<(), TutorSessionError> {
    let mastery = load_mastery(transaction)?;
    let graph = ConceptGraph::from_concepts(catalog.concepts());
    let diagnosis = diagnose(
        &graph,
        &mastery,
        &session.hypotheses,
        &session.probe_records,
    );
    match diagnosis {
        Diagnosis::NextProbe { concept_id, probes } => {
            let item_id =
                select_probe_item(catalog, &concept_id, session.item_rotation.as_deref())?;
            session.probe_records = probes;
            session.probe_count = probe_count_from_records(&session.probe_records, session.id)?;
            session.phase = TutorPhase::Diagnosis;
            session.item_id = Some(item_id.clone());
            session.item_rotation = Some(item_id.clone());
            session.active_probe = Some(ActiveProbe {
                concept_id,
                item_id,
            });
            session.wrong_count = 0;
            session.hint_level = 0;
            session.reteach_decision = None;
        }
        Diagnosis::Gap { concept_id, probes } => {
            session.probe_records = probes;
            session.probe_count = probe_count_from_records(&session.probe_records, session.id)?;
            session.phase = TutorPhase::Reteach;
            session.concept_id = Some(concept_id.clone());
            session.reteach_decision = Some(ReteachDecision {
                concept_id,
                uncertainty: None,
            });
            session.item_id = None;
            session.active_probe = None;
            session.wrong_count = 0;
            session.hint_level = 0;
        }
        Diagnosis::Inconclusive { probes, reason } => {
            let original_concept =
                session
                    .concept_id
                    .clone()
                    .ok_or_else(|| TutorSessionError::CorruptSession {
                        session_id: session.id,
                        message: "inconclusive review has no original skill".to_string(),
                    })?;
            session.probe_records = probes;
            session.probe_count = probe_count_from_records(&session.probe_records, session.id)?;
            session.phase = TutorPhase::Reteach;
            session.reteach_decision = Some(ReteachDecision {
                concept_id: original_concept,
                uncertainty: Some(reason),
            });
            session.item_id = None;
            session.active_probe = None;
            session.wrong_count = 0;
            session.hint_level = 0;
        }
    }
    Ok(())
}

fn reteach_for_session(
    catalog: &TutorCatalog,
    session: &StoredSession,
) -> Result<TutorReteach, TutorSessionError> {
    let decision =
        session
            .reteach_decision
            .as_ref()
            .ok_or_else(|| TutorSessionError::CorruptSession {
                session_id: session.id,
                message: "reteach session has no committed decision".to_string(),
            })?;
    if session.concept_id.as_deref() != Some(decision.concept_id.as_str()) {
        return session.corrupt("reteach decision does not match stored concept");
    }
    let target_concept = decision.concept_id.clone();
    let (concept_name, worked_example) = catalog
        .items_for_concept(target_concept.as_str())
        .next()
        .map(|item| (item.concept_name.clone(), item.worked_example.clone()))
        .ok_or_else(|| TutorSessionError::CorruptSession {
            session_id: session.id,
            message: format!("reteach concept {target_concept} has no worked example item"),
        })?;
    Ok(TutorReteach {
        concept_id: target_concept,
        concept_name,
        uncertainty: decision.uncertainty,
        worked_example,
    })
}

fn insert_session(
    transaction: &Transaction<'_>,
    session: &StoredSession,
) -> Result<i64, TutorSessionError> {
    let hypotheses = serialize_json(&session.hypotheses)?;
    let probe_records = serialize_json(&session.probe_records)?;
    let active_probe = session
        .active_probe
        .as_ref()
        .map(serialize_json)
        .transpose()?;
    let reteach_decision = session
        .reteach_decision
        .as_ref()
        .map(serialize_json)
        .transpose()?;
    transaction
        .execute(
            "INSERT INTO sessions \
             (state, concept_id, item_id, wrong_count, hint_level, item_rotation, \
              hypotheses, probe_records, active_probe, probe_count, revision, content_version, \
              reteach_decision) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                session.phase.as_str(),
                session.concept_id.as_deref(),
                session.item_id.as_deref(),
                i64::from(session.wrong_count),
                i64::from(session.hint_level),
                session.item_rotation.as_deref(),
                hypotheses,
                probe_records,
                active_probe,
                i64::from(session.probe_count),
                i64::try_from(session.revision).map_err(|_| TutorSessionError::CorruptSession {
                    session_id: session.id,
                    message: "revision is out of range".to_string(),
                })?,
                i64::from(session.content_version),
                reteach_decision,
            ],
        )
        .map_err(map_rusqlite_error)?;
    Ok(transaction.last_insert_rowid())
}

fn update_session_row(
    transaction: &Transaction<'_>,
    updated: &StoredSession,
    expected_revision: u64,
) -> Result<bool, TutorSessionError> {
    let hypotheses_json = serialize_json(&updated.hypotheses)?;
    let probes_json = serialize_json(&updated.probe_records)?;
    let active_probe_json = updated
        .active_probe
        .as_ref()
        .map(serialize_json)
        .transpose()?;
    let reteach_decision_json = updated
        .reteach_decision
        .as_ref()
        .map(serialize_json)
        .transpose()?;
    let updated_revision =
        i64::try_from(updated.revision).map_err(|_| TutorSessionError::CorruptSession {
            session_id: updated.id,
            message: "revision is out of range".to_string(),
        })?;
    let expected_revision =
        i64::try_from(expected_revision).map_err(|_| TutorSessionError::CorruptSession {
            session_id: updated.id,
            message: "revision is out of range".to_string(),
        })?;
    let changed = transaction
        .execute(
            "UPDATE sessions SET state = ?1, concept_id = ?2, item_id = ?3, \
                wrong_count = ?4, hint_level = ?5, item_rotation = ?6, \
                hypotheses = ?7, probe_records = ?8, active_probe = ?9, \
                probe_count = ?10, revision = ?11, content_version = ?12, \
                reteach_decision = ?13, \
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
             WHERE id = ?14 AND revision = ?15",
            params![
                updated.phase.as_str(),
                updated.concept_id.as_deref(),
                updated.item_id.as_deref(),
                i64::from(updated.wrong_count),
                i64::from(updated.hint_level),
                updated.item_rotation.as_deref(),
                hypotheses_json,
                probes_json,
                active_probe_json,
                i64::from(updated.probe_count),
                updated_revision,
                i64::from(updated.content_version),
                reteach_decision_json,
                updated.id,
                expected_revision,
            ],
        )
        .map_err(map_rusqlite_error)?;
    Ok(changed == 1)
}

fn create_session_in_transaction(
    transaction: &Transaction<'_>,
    catalog: &TutorCatalog,
) -> Result<StoredSession, TutorSessionError> {
    let mastery = load_mastery(transaction)?;
    let selection = select_next_tutor_item(catalog, &mastery, None)?;
    let (phase, concept_id, item_id, item_rotation) = match selection {
        TutorSelection::Item {
            item_id,
            concept_id,
        } => (
            TutorPhase::Present,
            Some(concept_id),
            Some(item_id.clone()),
            Some(item_id),
        ),
        TutorSelection::Complete => (TutorPhase::Complete, None, None, None),
    };
    let mut session = StoredSession {
        id: 0,
        phase,
        concept_id,
        item_id,
        wrong_count: 0,
        hint_level: 0,
        item_rotation,
        hypotheses: Vec::new(),
        probe_records: Vec::new(),
        active_probe: None,
        probe_count: 0,
        revision: 1,
        content_version: catalog.version(),
        reteach_decision: None,
    };
    let session_id = insert_session(transaction, &session)?;
    session.id = session_id;
    Ok(session)
}

fn ensure_content_version(
    session: &StoredSession,
    catalog: &TutorCatalog,
) -> Result<(), TutorSessionError> {
    if session.content_version != catalog.version() {
        return Err(TutorSessionError::ContentVersionMismatch {
            session_id: session.id,
            stored_version: session.content_version,
            catalog_version: catalog.version(),
        });
    }
    Ok(())
}

fn build_snapshot(
    catalog: &TutorCatalog,
    session: &StoredSession,
) -> Result<TutorSessionSnapshot, TutorSessionError> {
    let item = match session.item_id.as_deref() {
        Some(item_id) => {
            let item = catalog
                .get(item_id)
                .ok_or_else(|| TutorSessionError::CorruptSession {
                    session_id: session.id,
                    message: format!("current item {item_id} is missing from content"),
                })?;
            if session.phase == TutorPhase::Present
                && session.concept_id.as_deref() != Some(item.concept_id.as_str())
            {
                return session.corrupt("current item does not match stored concept");
            }
            Some(item.summary())
        }
        None if session.phase == TutorPhase::Present => {
            return session.corrupt("present session has no current item");
        }
        None => None,
    };

    if session.phase == TutorPhase::Diagnosis {
        let probe =
            session
                .active_probe
                .as_ref()
                .ok_or_else(|| TutorSessionError::CorruptSession {
                    session_id: session.id,
                    message: "diagnosis session has no active probe".to_string(),
                })?;
        let probe_item = item
            .as_ref()
            .ok_or_else(|| TutorSessionError::CorruptSession {
                session_id: session.id,
                message: "diagnosis session has no probe item".to_string(),
            })?;
        if probe.item_id != probe_item.id || probe.concept_id != probe_item.concept_id {
            return session.corrupt("active probe does not match presented item");
        }
        if session.concept_id.is_none() {
            return session.corrupt("diagnosis session has no original skill");
        }
    }
    if session.phase == TutorPhase::Reteach
        && (session.item_id.is_some() || session.active_probe.is_some())
    {
        return session.corrupt("reteach session must not carry an active item or probe");
    }
    let reteach = if session.phase == TutorPhase::Reteach {
        Some(reteach_for_session(catalog, session)?)
    } else {
        None
    };
    let hint = prepared_hint_for_session(catalog, session)?;

    Ok(TutorSessionSnapshot {
        session_id: session.id,
        revision: session.revision,
        content_version: session.content_version,
        phase: session.phase,
        concept_id: session.concept_id.clone(),
        item,
        hint_level: session.hint_level,
        wrong_count: session.wrong_count,
        probe_count: session.probe_count,
        active_probe: session.active_probe.clone(),
        hint,
        reteach,
    })
}

/// Projects only the currently visible learner-facing snapshot strings into
/// the requested display language.
///
/// Item IDs, answer fields, session state, grading and persisted attempt JSON
/// stay canonical. Only the active item summary, the currently revealed
/// prepared hint, or an already-authorized Reteach payload are replaced;
/// future hints and unauthorized worked examples are never added.
pub fn localize_tutor_snapshot(
    catalog: &TutorCatalog,
    snapshot: &TutorSessionSnapshot,
    language: TutorLanguage,
) -> TutorSessionSnapshot {
    if language == TutorLanguage::English {
        return snapshot.clone();
    }
    let mut localized = snapshot.clone();
    if let Some(item) = &snapshot.item
        && let Some(summary) = catalog.summary_in(&item.id, language)
    {
        localized.item = Some(summary);
    }
    if let Some(hint) = &snapshot.hint
        && hint.source == TutorHintSource::Prepared
        && let Some(item) = snapshot
            .item
            .as_ref()
            .and_then(|item| catalog.get(&item.id))
    {
        let hints = item.hints_in(language);
        let text = match hint.kind {
            TutorHintKind::GuidingQuestion => hints.guiding_question.clone(),
            TutorHintKind::RuleReminder => hints.rule_reminder.clone(),
        };
        localized.hint = Some(TutorHint {
            text,
            ..hint.clone()
        });
    }
    if let Some(reteach) = &snapshot.reteach {
        let concept_name = catalog
            .concept_name_in(&reteach.concept_id, language)
            .map(str::to_owned);
        let worked_example = catalog
            .items_for_concept(&reteach.concept_id)
            .next()
            .map(|item| item.worked_example_in(language).clone());
        if let (Some(concept_name), Some(worked_example)) = (concept_name, worked_example) {
            localized.reteach = Some(TutorReteach {
                concept_name,
                worked_example,
                ..reteach.clone()
            });
        }
    }
    localized
}

fn prepared_hint_for_session(
    catalog: &TutorCatalog,
    session: &StoredSession,
) -> Result<Option<TutorHint>, TutorSessionError> {
    match session.hint_level {
        0 => Ok(None),
        1 | 2 => {
            if session.phase != TutorPhase::Present {
                return session.corrupt("hint level is only valid in present phase");
            }
            let item_id =
                session
                    .item_id
                    .as_deref()
                    .ok_or_else(|| TutorSessionError::CorruptSession {
                        session_id: session.id,
                        message: "hinted session has no current item".to_string(),
                    })?;
            let item = catalog
                .get(item_id)
                .ok_or_else(|| TutorSessionError::CorruptSession {
                    session_id: session.id,
                    message: format!("hinted item {item_id} is missing from content"),
                })?;
            let (kind, text) = if session.hint_level == 1 {
                (
                    TutorHintKind::GuidingQuestion,
                    item.hints.guiding_question.clone(),
                )
            } else {
                (
                    TutorHintKind::RuleReminder,
                    item.hints.rule_reminder.clone(),
                )
            };
            Ok(Some(TutorHint {
                level: session.hint_level,
                kind,
                text,
                source: TutorHintSource::Prepared,
            }))
        }
        _ => session.corrupt("hint level is out of range"),
    }
}

/// Starts a new local session or resumes the latest compatible committed session.
///
/// A stored content version mismatch returns a typed error without modifying
/// the session, attempts or mastery; call [`restart_tutor_session`] to start a
/// new session explicitly.
pub fn start_or_resume_tutor(
    database: &Database,
    catalog: &TutorCatalog,
) -> Result<TutorSessionSnapshot, TutorSessionError> {
    let session = database.with_connection_error(
        |connection| -> Result<StoredSession, TutorSessionError> {
            if let Some(existing) = load_latest_session(connection)? {
                ensure_content_version(&existing, catalog)?;
                return Ok(existing);
            }
            let transaction = connection.transaction().map_err(map_rusqlite_error)?;
            let created = create_session_in_transaction(&transaction, catalog)?;
            transaction.commit().map_err(map_rusqlite_error)?;
            Ok(created)
        },
    )?;
    build_snapshot(catalog, &session)
}

/// Starts a new session row explicitly without deleting prior history.
///
/// Existing session rows, attempts, mastery and mastery events are preserved.
pub fn restart_tutor_session(
    database: &Database,
    catalog: &TutorCatalog,
) -> Result<TutorSessionSnapshot, TutorSessionError> {
    let session = database.with_connection_error(
        |connection| -> Result<StoredSession, TutorSessionError> {
            let transaction = connection.transaction().map_err(map_rusqlite_error)?;
            let created = create_session_in_transaction(&transaction, catalog)?;
            transaction.commit().map_err(map_rusqlite_error)?;
            Ok(created)
        },
    )?;
    build_snapshot(catalog, &session)
}

/// Continues from a Reteach snapshot into normal selection and resets the episode.
///
/// Only the active `Reteach` phase is accepted. Stale/inactive/content-mismatched
/// requests reject before writing; no attempts or mastery events are created.
pub fn continue_tutor(
    database: &Database,
    catalog: &TutorCatalog,
    session_id: i64,
    submitted_revision: u64,
) -> Result<TutorSessionSnapshot, TutorSessionError> {
    let updated = database.with_connection_error(
        |connection| -> Result<StoredSession, TutorSessionError> {
            let transaction = connection.transaction().map_err(map_rusqlite_error)?;
            let current = load_session_by_id(&transaction, session_id)?
                .ok_or(TutorSessionError::UnknownSession { session_id })?;
            if load_active_session_id(&transaction)? != Some(session_id) {
                return Err(TutorSessionError::InactiveSession { session_id });
            }
            ensure_content_version(&current, catalog)?;
            if current.revision != submitted_revision {
                return Err(TutorSessionError::StaleRevision {
                    session_id,
                    stored_revision: current.revision,
                    submitted_revision,
                });
            }
            if current.phase != TutorPhase::Reteach {
                return Err(TutorSessionError::InvalidPhase {
                    session_id,
                    phase: current.phase,
                });
            }
            let next_revision = current.revision.checked_add(1).ok_or_else(|| {
                TutorSessionError::CorruptSession {
                    session_id,
                    message: "revision overflow".to_string(),
                }
            })?;
            let mastery = load_mastery(&transaction)?;
            let selection =
                select_next_tutor_item(catalog, &mastery, current.item_rotation.as_deref())?;
            let mut next = current.clone();
            next.revision = next_revision;
            apply_selection(&mut next, selection);
            if !update_session_row(&transaction, &next, current.revision)? {
                return Err(TutorSessionError::StaleRevision {
                    session_id,
                    stored_revision: current.revision,
                    submitted_revision,
                });
            }
            transaction.commit().map_err(map_rusqlite_error)?;
            Ok(next)
        },
    )?;
    build_snapshot(catalog, &updated)
}

fn classify_tutor_hypotheses(
    item_id: &str,
    answers: &TutorAnswers,
    verdict: &PracticeVerdict,
) -> Vec<ErrorHypothesis> {
    if !matches!(verdict, PracticeVerdict::Incorrect { .. }) {
        return Vec::new();
    }
    let Ok(catalog) = built_in_catalog() else {
        return Vec::new();
    };
    let Some(exercise) = catalog.get(item_id) else {
        return Vec::new();
    };
    classify_error(exercise, answers, verdict)
}

fn map_attempt_write_error(error: AttemptWriteError) -> TutorSessionError {
    match error {
        AttemptWriteError::Storage(error) => TutorSessionError::Storage(error),
        AttemptWriteError::Mastery(error) => TutorSessionError::Mastery(error),
    }
}

fn next_session_after_verdict(
    transaction: &Transaction<'_>,
    catalog: &TutorCatalog,
    current: &StoredSession,
    hypotheses: Vec<ErrorHypothesis>,
    verdict: &PracticeVerdict,
    is_probe: bool,
) -> Result<StoredSession, TutorSessionError> {
    let next_revision =
        current
            .revision
            .checked_add(1)
            .ok_or_else(|| TutorSessionError::CorruptSession {
                session_id: current.id,
                message: "revision overflow".to_string(),
            })?;
    let mut next = current.clone();
    next.revision = next_revision;

    if is_probe {
        let probe =
            current
                .active_probe
                .as_ref()
                .ok_or_else(|| TutorSessionError::CorruptSession {
                    session_id: current.id,
                    message: "diagnosis session has no active probe".to_string(),
                })?;
        let outcome = match verdict {
            PracticeVerdict::Verified { .. } => ProbeOutcome::Correct,
            PracticeVerdict::Incorrect { .. } => ProbeOutcome::Incorrect,
            PracticeVerdict::Unverified { .. } => ProbeOutcome::Unverified,
        };
        next.probe_records.push(ProbeRecord {
            concept_id: probe.concept_id.clone(),
            outcome,
        });
        next.probe_count = probe_count_from_records(&next.probe_records, next.id)?;
        next.hint_level = 0;
        next.wrong_count = 0;
        next.item_id = None;
        next.active_probe = None;
        run_diagnosis_step(transaction, catalog, &mut next)?;
        return Ok(next);
    }

    match verdict {
        PracticeVerdict::Verified { .. } => {
            let mastery = load_mastery(transaction)?;
            let selection = select_next_tutor_item(catalog, &mastery, current.item_id.as_deref())?;
            apply_selection(&mut next, selection);
        }
        PracticeVerdict::Incorrect { .. } => {
            let wrong_count = current.wrong_count.checked_add(1).ok_or_else(|| {
                TutorSessionError::CorruptSession {
                    session_id: current.id,
                    message: "wrong_count overflow".to_string(),
                }
            })?;
            if wrong_count >= 3 {
                next.phase = TutorPhase::Diagnosis;
                next.item_id = None;
                next.wrong_count = 0;
                next.hint_level = 0;
                next.hypotheses = hypotheses;
                next.probe_records.clear();
                next.active_probe = None;
                next.probe_count = 0;
                run_diagnosis_step(transaction, catalog, &mut next)?;
            } else {
                let hint_level = current.hint_level.checked_add(1).ok_or_else(|| {
                    TutorSessionError::CorruptSession {
                        session_id: current.id,
                        message: "hint_level overflow".to_string(),
                    }
                })?;
                if hint_level > 2 {
                    return current.corrupt("hint_level exceeds two hints");
                }
                next.phase = TutorPhase::Present;
                next.wrong_count = wrong_count;
                next.hint_level = hint_level;
                next.hypotheses.clear();
                next.probe_records.clear();
                next.active_probe = None;
                next.probe_count = 0;
            }
        }
        PracticeVerdict::Unverified { .. } => {}
    }
    Ok(next)
}

/// Grades and commits one tutor answer atomically against the current revision.
///
/// Stale/duplicate revisions, wrong phases and incompatible content reject
/// before any write. The attempt, mastery/event (for scored verdicts) and
/// session revision commit together; any failure rolls all four back.
pub fn submit_tutor_answer(
    database: &Database,
    catalog: &TutorCatalog,
    session_id: i64,
    submitted_revision: u64,
    answers: &TutorAnswers,
) -> Result<TutorSubmission, TutorSessionError> {
    let (attempt_id, verdict, updated) =
        database.with_connection_error(
            |connection| -> Result<SubmissionCommit, TutorSessionError> {
                let transaction = connection.transaction().map_err(map_rusqlite_error)?;
                let current = load_session_by_id(&transaction, session_id)?
                    .ok_or(TutorSessionError::UnknownSession { session_id })?;
                if load_active_session_id(&transaction)? != Some(session_id) {
                    return Err(TutorSessionError::InactiveSession { session_id });
                }
                ensure_content_version(&current, catalog)?;
                if current.revision != submitted_revision {
                    return Err(TutorSessionError::StaleRevision {
                        session_id,
                        stored_revision: current.revision,
                        submitted_revision,
                    });
                }
                let (item_id, is_probe) =
                    match current.phase {
                        TutorPhase::Present => {
                            let item_id = current.item_id.clone().ok_or(
                                TutorSessionError::CorruptSession {
                                    session_id,
                                    message: "present session has no current item".to_string(),
                                },
                            )?;
                            (item_id, false)
                        }
                        TutorPhase::Diagnosis => {
                            let probe = current.active_probe.as_ref().ok_or(
                                TutorSessionError::CorruptSession {
                                    session_id,
                                    message: "diagnosis session has no active probe".to_string(),
                                },
                            )?;
                            let item_id = current.item_id.clone().ok_or(
                                TutorSessionError::CorruptSession {
                                    session_id,
                                    message: "diagnosis session has no probe item".to_string(),
                                },
                            )?;
                            if probe.item_id != item_id {
                                return Err(TutorSessionError::CorruptSession {
                                    session_id,
                                    message: "active probe does not match current item".to_string(),
                                });
                            }
                            (item_id, true)
                        }
                        phase => {
                            return Err(TutorSessionError::InvalidPhase { session_id, phase });
                        }
                    };
                let item = catalog
                    .get(&item_id)
                    .ok_or(TutorSessionError::CorruptSession {
                        session_id,
                        message: format!("current item {item_id} is missing from content"),
                    })?;
                if is_probe {
                    let probe =
                        current
                            .active_probe
                            .as_ref()
                            .ok_or(TutorSessionError::CorruptSession {
                                session_id,
                                message: "diagnosis session has no active probe".to_string(),
                            })?;
                    if probe.concept_id != item.concept_id {
                        return Err(TutorSessionError::CorruptSession {
                            session_id,
                            message: "probe item does not match active probe skill".to_string(),
                        });
                    }
                } else if current.concept_id.as_deref() != Some(item.concept_id.as_str()) {
                    return Err(TutorSessionError::CorruptSession {
                        session_id,
                        message: "current item does not match stored concept".to_string(),
                    });
                }

                let verdict = grade_tutor_answer(catalog, &item_id, answers)?;
                let hypotheses = classify_tutor_hypotheses(&item_id, answers, &verdict);
                let error_ids = serialize_hypothesis_ids(&hypotheses)
                    .map_err(|_| TutorSessionError::SerializationFailed)?;
                let exercise_json = serialize_json(&item.summary())?;
                let answer_json = serialize_json(answers)?;
                let evidence_json = serialize_json(&verdict)?;
                let attempt = AttemptRecord {
                    concept_id: item.concept_id.as_str(),
                    exercise_json: exercise_json.as_str(),
                    answer_json: answer_json.as_str(),
                    verdict_name: verdict.verdict_name(),
                    evidence_json: evidence_json.as_str(),
                    hint_level: if is_probe { 0 } else { current.hint_level },
                    error_ids: error_ids.as_deref(),
                    observation: observation_for_verdict(&verdict),
                };
                let attempt_id = insert_attempt_with_mastery(&transaction, &attempt)
                    .map_err(map_attempt_write_error)?;

                let updated = next_session_after_verdict(
                    &transaction,
                    catalog,
                    &current,
                    hypotheses,
                    &verdict,
                    is_probe,
                )?;
                if !update_session_row(&transaction, &updated, current.revision)? {
                    return Err(TutorSessionError::StaleRevision {
                        session_id,
                        stored_revision: current.revision,
                        submitted_revision,
                    });
                }
                transaction.commit().map_err(map_rusqlite_error)?;
                Ok((attempt_id, verdict, updated))
            },
        )?;
    let session = build_snapshot(catalog, &updated)?;
    Ok(TutorSubmission {
        attempt_id,
        verdict: TutorVerdict::from_practice(&verdict),
        session,
    })
}

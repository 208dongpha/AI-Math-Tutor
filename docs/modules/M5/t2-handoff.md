# M5 T2 handoff: tutor session transitions, persistence and resume

Date: 2026-12-22.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m5-tutor`.
Base: `490304a` (`docs(session): approve m5 tutor content and assign persistence`).
Schema migration commit: `b7766bf5b0e715326e45f1195b984db70994d609`.
Shared transaction helper commit: `28dc04620e8173d96dc49f7636997443e7c59b17`.
T2 session feature commit: `95abdcd65bca015fc4bb44b98fbd4a02147bc21c`.
Status: T2 complete and ready for Codex review before T3; T3 not started; M5 remains `BUILD` and is not `DONE` or merged.

## Scope completed

T2 implements the approved M5 session/persistence layer only. It does not wire
`diagnose`, probe progression, `Gap`/`Inconclusive`, `NextProbe`, Reteach or
LLM hint phrasing; those remain T3/T4/T6 work.

### Additive schema v2 migration (`b7766bf`)

- `SCHEMA_VERSION` is now `2`. Opening a v1 database runs one transactional
  `ALTER TABLE` migration; opening a fresh database runs v1 creation and the
  additive v2 migration in one transaction before setting `user_version = 2`.
- Existing `sessions.state` carries the persisted phase (`present`, `diagnosis`,
  `reteach`, `complete`). Existing `concept_id`, `wrong_count` and `probe_count`
  remain. New columns added to `sessions`:
  `item_id`, `hint_level`, `item_rotation`, `hypotheses`, `probe_records`,
  `active_probe`, `revision`, `content_version`.
- Legacy v1 session rows receive safe defaults (`item_id NULL`, `hint_level 0`,
  `item_rotation NULL`, `hypotheses "[]"`, `probe_records "[]"`,
  `active_probe NULL`, `revision 0`, `content_version 0`).
- `migrates_v1_schema_additively_and_preserves_history` seeds a real v1 schema
  with attempts, mastery, mastery events, session, document and chunk rows,
  opens it through `Database::open`, and verifies all history plus new defaults.
- Desktop health test now tracks `tutor_core::SCHEMA_VERSION` instead of
  hardcoding version 1.

### Shared atomic attempt helper (`28dc046`)

- New private `crates/tutor-core/src/attempt.rs` extracts the attempt insert,
  BKT read/update and `mastery_events` insert used by Practice.
- `practice.rs` now calls the shared helper inside its own transaction; all
  existing Practice/mastery/rollback/legacy tests remain green with no behavior
  change.
- The helper performs no transaction control; callers commit only after all
  state updates. Tutor tests force failures in both `mastery_events` and the
  session update to prove attempt/mastery/event/session rollback together.

### Tutor session core (`95abdcd`)

New `crates/tutor-core/src/session.rs` plus public re-exports:

- `start_or_resume_tutor(database, catalog)`: reads the latest session row and
  returns a committed `TutorSessionSnapshot`, or creates a new session in one
  transaction using the T1 selector (fresh profile starts algebraic
  manipulation; all mastered creates `Complete`). Resume restores phase, item,
  hint level, wrong count, probe count, active probe, revision and content
  version. The latest compatible session is the only active session.
- `restart_tutor_session(database, catalog)`: explicit restart inserts a new
  session row using current mastery, resets session revision to 1, and preserves
  all prior session rows, attempts, mastery and mastery events.
- `submit_tutor_answer(database, catalog, session_id, revision, answers)`:
  validates active session, content version, revision, phase and item before any
  write; grades with T1 `grade_tutor_answer`; commits the attempt, scored BKT
  mastery/event, and session transition atomically.
- `TutorSessionSnapshot` is the safe public view (`sessionId`, `revision`,
  `contentVersion`, `phase`, `conceptId`, safe `TutorItemSummary`, `hintLevel`,
  `wrongCount`, `probeCount`, `activeProbe`). It never serializes targets,
  grading definitions, hints, worked examples, hypotheses or probe records.
- `TutorSubmission` returns `attemptId`, `verdict` and the committed snapshot.
- Typed `TutorSessionError` codes include `TUTOR_SESSION_NOT_FOUND`,
  `TUTOR_SESSION_INACTIVE`, `TUTOR_CONTENT_VERSION_MISMATCH`,
  `TUTOR_STALE_REVISION`, `TUTOR_INVALID_PHASE`, `TUTOR_SESSION_CORRUPT`,
  `TUTOR_SESSION_SERIALIZATION_FAILED`, delegated storage/mastery/selection/
  request codes.

### T2 transition behavior

| Event | T2 persisted decision |
| --- | --- |
| Fresh start / resume / restart | New session revision 1; selection uses current mastery; latest row resumes. |
| Unverified | Attempt saved with current hint level; no mastery/event; same item, hint level and wrong count; revision increments. |
| Correct | Attempt recorded with the hint level already shown; BKT applies that level (hinted correct only learns); selection reruns with updated mastery and current item as rotation previous; counters/hypotheses/probes reset; `Complete` phase if all skills meet threshold. |
| First Incorrect | Attempt recorded with previous hint level (0), BKT incorrect + event, `wrong_count=1`, `hint_level=1` (guiding question available), same item, revision increments. |
| Second Incorrect | Attempt recorded with previous hint level (1), BKT incorrect + event, `wrong_count=2`, `hint_level=2` (rule reminder available), same item, revision increments. |
| Third Incorrect | Attempt recorded with previous hint level (2), BKT incorrect + event, phase `Diagnosis`, item cleared, exercise counters reset, answer hypotheses stored, probe records empty, probe count 0, active probe null, revision increments. Diagnosis call/probes remain T3. |
| Stale / duplicate / inactive / wrong phase / incompatible content / malformed request | Rejected before any write with typed error; session and learning history unchanged. |
| Save failure during commit | Trigger failures roll back attempt, mastery, mastery event and session revision; same revision/draft retries successfully once storage recovers. |
| Content version mismatch | Start/resume and submit return `TUTOR_CONTENT_VERSION_MISMATCH` without writes; explicit restart creates a new session row while preserving old sessions and attempts/mastery/events. |

For the four reused Practice items with reviewed E1-E4 templates, third-incorrect
hypotheses are classified from the submitted answer and persisted as JSON in
`hypotheses` (and error IDs in `attempts.error_ids`). The other 20 tutor items
currently have no reviewed error templates in content, so their hypothesis list
is empty; this is recorded as a T3/content limitation rather than invented
classification.

## Verification evidence

Focused session tests: `crates/tutor-core/tests/tutor_session.rs` (10 tests):
`start_commits_safe_snapshot_and_resume_after_reopen`,
`unverified_keeps_exercise_and_counters_without_mastery_update`,
`incorrect_hints_and_third_incorrect_persist_diagnosis_state`,
`third_incorrect_stores_answer_hypotheses_for_reviewed_practice_item`,
`correct_applies_hint_aware_bkt_rotates_items_and_resumes`,
`completion_starts_or_enters_complete_phase_and_resumes`,
`stale_and_duplicate_submissions_reject_before_writing`,
`failed_saves_roll_back_all_rows_and_allow_draft_retry`,
`content_mismatch_requires_explicit_restart_preserving_learning_history`,
`corrupt_session_state_returns_typed_error_without_writes`.

Final workspace gates on the pushed feature tree (`D:\DevTools\Logs\M5-t2-session-rust-gates.txt`
and `D:\DevTools\Logs\M5-t2-final-frontend-gates.txt`):

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 160 passed; 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Rust breakdown (160 total, 0 failed): desktop unit 8; `tutor-core` unit 36
(including additive v1 migration test); diagnosis 8; error classification 8;
llm mock 21; m4 evaluation 5; math checker 7; math decomposition 9; math
normalization 8; math review regressions 2; practice catalog 9; practice core 5;
practice mastery 6; tutor content 13; tutor selection 5; tutor session 10.

Static boundary audit (`D:\DevTools\Logs\M5-t2-boundary-audit.txt`): production
`session.rs`, `attempt.rs` and `db.rs` have zero `.unwrap(`/`.expect(`, no Tauri,
network, LLM or async runtime references; `Cargo.toml`/`Cargo.lock` unchanged
since base `3e582e4`. No dependency was added.

## Changed files

- `crates/tutor-core/src/db.rs` (schema v2 additive migration and migration test),
  `src-tauri/src/commands.rs` (health test tracks `SCHEMA_VERSION`).
- `crates/tutor-core/src/attempt.rs` (new shared attempt/mastery helper),
  `crates/tutor-core/src/practice.rs` (uses helper).
- `crates/tutor-core/src/session.rs` (new), `crates/tutor-core/src/classify.rs`
  (`ErrorHypothesis` Deserialize for stored session state),
  `crates/tutor-core/src/lib.rs` (module/re-exports).
- `crates/tutor-core/tests/tutor_session.rs` (new).
- `docs/modules/M5/t2-handoff.md`, `docs/STATUS.md`.

## Limitations and next action

- T2 only: `diagnose`, NextProbe, probe progression, sixth-probe/Gap,
  `Inconclusive`, `NoHypotheses` behavior, Reteach/Continue, `continue_tutor`,
  real hint text delivery/T4 LLM phrasing, T5 preview/Tauri/UI and T6 native QA
  are `NOT RUN` and not claimed. `TutorPhase::Reteach` and `ActiveProbe` exist
  for the persisted schema/interface but are not transitioned in T2.
- Only the four reused Practice items currently have reviewed error templates;
  other items store empty hypotheses until T3/content work addresses them.
- BKT is uncalibrated; numerical verification is not proof; no learner
  improvement claim. Tests use temporary SQLite files only, no live Ollama.
- Untracked Owner files `1.ipynb` and `run.md` were preserved untouched.
- Independent review belongs to Codex; final sign-off/merge remains with the
  Owner/Tech Lead. Next action: Codex review of T2 (`b7766bf`, `28dc046`,
  `95abdcd`) before T3. Developer pauses here.

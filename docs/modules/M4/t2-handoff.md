# M4 T2 handoff: BKT calculations and atomic mastery persistence

Date: 2026-12-20.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m4-learner-model`.
Base: `1364474` (`docs(core): approve m4 t1 remediation`), after T1 approval.
Status: T2 complete and ready for Codex review; T3-T5 not started; M4 remains BUILD.

## Scope completed

T2 adds deterministic Bayesian Knowledge Tracing (BKT) calculations and integrates
eligible Practice submissions into one SQLite transaction with the attempt row, current
mastery row and mastery event.

- Pure BKT module `crates/tutor-core/src/mastery.rs`:
  - Centralized approved defaults (`BktParameters::approved_defaults()` / `Default`):
    prior `0.3`, learn `0.15`, guess `0.2`, slip `0.1`, mastery threshold `0.95`.
  - `BKT_PARAM_VERSION = "bkt-v1"` written to every mastery event.
  - `Observation::{Correct, Incorrect}` and
    `update_mastery(prior, observation, hint_level, parameters) -> MasteryUpdate`.
  - Unhinted correct/incorrect uses standard observation posterior then learning
    transition; hinted-correct (`hint_level > 0`) applies only the learning transition
    to prior; hinted-incorrect uses the incorrect-observation update then learning;
    threshold comparison is inclusive (`>= 0.95`).
  - Invalid/non-finite/out-of-range parameters or prior probabilities and undefined
    zero-denominator updates return typed `MasteryError`; no silent clamping.
- Persistence in `crates/tutor-core/src/practice.rs`:
  - `submit_practice_answer` keeps the existing signature and delegates with
    `hint_level = 0`. New `submit_practice_answer_with_hint` exposes hint level for
    future M5/core callers without changing Tauri/UI.
  - One transaction inserts the attempt with its preserved `hint_level` and
    `error_ids = NULL` (T3 classification not implemented), reads the existing mastery
    probability or uses the configured prior `0.3`, computes the BKT update, upserts
    `mastery`, inserts the `mastery_events` row (`attempt_id`, concept, prior,
    posterior, `bkt-v1`) and commits.
  - `Unverified` attempts commit only the attempt; mastery and mastery_events remain
    unchanged and no event is created.
  - Legacy M3 attempts are preserved untouched. No backfill or synthetic mastery event
    is created; the first new eligible M4 attempt for a concept starts from configured
    prior `0.3`.
  - A SQLite error or mastery failure inside the transaction rolls back all attempt,
    mastery and event writes together.
- Database helper `Database::with_connection_error` in `crates/tutor-core/src/db.rs`
  preserves typed domain/database errors for the transaction while existing
  `with_connection` callers remain unchanged. `map_rusqlite_error` is `pub(crate)` for
  the practice transaction mapping. No schema migration or dependency was added.
- `PracticeError::Mastery(#[from] MasteryError)` provides code
  `MASTERY_UPDATE_FAILED` for a mastery update failure; normal DB errors keep existing
  `DB_*` codes. No UI/Tauri/RAG/LLM changes.

## Tests and evidence

New focused tests (logs `D:\DevTools\Logs\M4-t2-focused-tests.txt`):

- `mastery::tests` (5 unit tests): approved defaults/version and inclusive `0.95`
  threshold; hand-computed unhinted correct `291/410` (~`0.7097560975609756`) and
  incorrect `57/295` (~`0.19322033898305084`); hinted-correct `0.405` vs unhinted;
  hinted-incorrect uses incorrect update; sequential bounded updates; invalid
  configuration/probability and degenerate updates return `MasteryError`.
- `crates/tutor-core/tests/practice_mastery.rs` (6 integration tests):
  1. `correct_and_incorrect_attempts_update_mastery_and_record_events` — sequential
     prior/posterior values, event fields, `bkt-v1`, attempt verdict/hint/error_ids.
  2. `unverified_attempt_saves_attempt_without_mastery_change_or_event` — fresh and
     existing mastery stay unchanged; attempt still saved with hint preserved.
  3. `hinted_attempts_preserve_hint_level_and_apply_approved_rules` — verified `0.405`
     for hint 1 and incorrect `57/295` for hint 2, attempt hint levels and events.
  4. `reopen_preserves_mastery_events_and_uses_stored_prior` — close/reopen preserves
     rows/version; next attempt reads reopened mastery prior.
  5. `rollback_leaves_no_partial_attempt_mastery_or_event_rows` — a trigger aborting
     `mastery_events` insert leaves zero rows when fresh and unchanged rows when prior
     state exists; removing the trigger allows atomic success.
  6. `legacy_m3_attempts_remain_untouched_without_backfilled_mastery_or_events` — raw
     M3 rows survive reopen unchanged; no mastery/events are invented; new attempt id 3
     starts at prior `0.3` and records the only event.

Full final workspace gates (log `D:\DevTools\Logs\M4-t2-final-gates-20261220.txt`):

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 109 tests passed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Rust breakdown (109 total, 0 failed): desktop 8; `tutor-core` unit 34 (5 new mastery
unit tests); `llm_mock` 21; `math_checker` 7; `math_decomposition` 9;
`math_normalization` 8; `math_review_regressions` 2; `practice_catalog` 9;
`practice_core` 5; `practice_mastery` 6. Frontend remains 71 tests in 8 files.

## Changed files

- `crates/tutor-core/src/mastery.rs` — new pure BKT module and unit tests.
- `crates/tutor-core/tests/practice_mastery.rs` — new persistence/BKT integration tests.
- `crates/tutor-core/src/practice.rs` — transaction integration, hint entry point,
  `PracticeError::Mastery`.
- `crates/tutor-core/src/db.rs` — typed connection helper and crate-visible error mapper.
- `crates/tutor-core/src/lib.rs` — export mastery API and hint submission wrapper.
- `docs/modules/M4/test-plan.md` — spec-derived M4 QA plan with AC/failure-path matrix.
- `docs/modules/M4/t2-handoff.md`, `docs/STATUS.md` — T2 handoff and state.

## Explicitly not in T2 / open issues / next action

- No T3 runtime E1-E4 classification (`error_ids` remains NULL), no T4 diagnosis, no
  T5 scenario evaluation/report, no hint generation/UI, no RAG/LLM/session state machine
  and no database schema migration were implemented.
- BKT defaults remain uncalibrated initial assumptions; mastery probabilities are model
  estimates, not validated measures of real learner ability.
- No known T2 blockers. Review note: `submit_practice_answer_with_hint` is the intended
  core seam for M5 hint levels; all existing Practice/Tauri callers continue to submit
  unhinted attempts through `submit_practice_answer` (`hint_level = 0`).
- Next action after Codex T2 review: T3 — E1-E4 template classification against saved
  attempts using M2 numerical policy.

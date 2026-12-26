# M5 T3 handoff: diagnosis probes, Reteach and continue

Date: 2026-12-26.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m5-tutor`.
Base: `4fd80317058ab9566055ba4e894541cd37b9a65e` (`docs(session): approve m5 persistence and assign diagnosis`).
T3 feature commit: `960d53a464bffba540beea8772b56a91a2c9fdc4`.
Review request commit: `db018df2fc4d9f123a93f23f440a28589398480b`.
Schema v3 commit: `19f33ecdaa251835d9c39729155bd0591632bf9b`.
R01 fix commit: `4579c0e456611b021cd5af42279400d58092a4b9`.
Status: T3 R01 review correction complete and ready for Codex re-review before T4; T4 not started; M5 remains `BUILD` and is not `DONE` or merged.

## Scope completed

T3 wires the approved M4 diagnosis and Reteach loop into the T2 session state machine without adding T4 hint delivery, T5 Tauri/UI or schema changes.

- `crates/tutor-core/src/diagnose.rs`: added `ConceptGraph::from_concepts(&[Concept])`; `from_catalog` delegates to it. Existing diagnosis behavior/tests are unchanged.
- `crates/tutor-core/src/session.rs`:
  - **Third Incorrect starts diagnosis immediately** using the answer hypotheses and empty probe history. The original attempt already committed by T2 is outside the six-probe budget.
    - Non-empty hypotheses -> `Diagnosis` with the first `NextProbe` item presented.
    - Empty/unusable hypotheses -> `Reteach` reviewing the original skill with `uncertainty: "noHypotheses"` and an authored parallel worked example.
  - **Probe presentation/rotation**: `select_probe_item` chooses the next item in content order for the active skill, rotating past the previous content item when repeating the same skill. `TutorPhase::Diagnosis` snapshots include `active_probe { concept_id, item_id }`, the safe probe item summary, `probe_count` managed by completed probes, hint level 0 and wrong count 0. The original exercise skill stays in `concept_id` during diagnosis so inconclusive review can return to it.
  - **Probe submissions**: `submit_tutor_answer` accepts `Diagnosis` with a valid active probe. Each submission records one attempt with hint level 0, appends one ordered `ProbeRecord` (`Correct` / `Incorrect` / `Unverified`) and consumes one budget slot including Unverified. Verified/Incorrect probe outcomes update BKT once at hint level zero and record one mastery event; Unverified creates no mastery row/event. The session then calls `diagnose` again with updated mastery, original hypotheses and ordered probe history. No nested diagnosis or hint progression occurs in Diagnosis.
  - **NextProbe**: presents the next rotating probe item and persists `active_probe`, `probe_records`, `probe_count`, revision and item rotation atomically with the attempt/mastery/event transaction.
  - **Gap**: transitions to `Reteach` with target `concept_id` set to the diagnosed gap skill, `uncertainty: null`, preserved probe evidence, item cleared/active probe cleared, and a `TutorReteach` payload containing the skill ID/name and authored `worked_example`.
  - **Inconclusive (`NoHypotheses` or `BudgetExhausted`)**: transitions to `Reteach` reviewing the original exercise skill, with `uncertainty` set to the `InconclusiveReason` and the authored worked example for that original skill. `BudgetExhausted` is reached on the sixth completed probe; `Unverified` probes consume slots without mastery updates.
  - **Reteach reconstruction**: on restart/resume, the Reteach payload is reconstructed deterministically from persisted hypotheses, ordered probes, current mastery and target concept; regular `Present`/`Diagnosis`/`Complete` snapshots serialize `reteach: null` and never include worked examples, targets, hints, hypotheses or probe records.
  - **`continue_tutor(database, catalog, session_id, revision)`**: accepts only active `Reteach`, validates content version/revision, runs normal selection with updated mastery and rotation, increments revision, resets `wrong_count`, `hint_level`, hypotheses, probe records, probe count and active probe, and transitions to `Present` or `Complete`. It writes no attempts/mastery/events; stale/duplicate/inactive/wrong-phase requests reject before writes.
  - **Atomicity/protection**: probe and normal submissions share the T2 attempt/mastery/event transaction and conditional revision update. A forced `mastery_events` failure during a probe rolls back the attempt, mastery, event, probe record, probe count and session revision; the same revision/draft retries after recovery. Stale/duplicate probe and continue submissions are rejected before writes.
  - Public exports added: `TutorReteach`, `continue_tutor`; `TutorSessionSnapshot` now has `reteach: Option<TutorReteach>` and active `ActiveProbe` data. Existing safe `TutorVerdict` redaction continues to apply to probe submissions.

### T3 behavior summary

| Situation | Persisted next state |
| --- | --- |
| Third Incorrect, empty hypotheses | `Reteach` original skill, `uncertainty: NoHypotheses`, probe count 0, no probes. |
| Third Incorrect with reviewed hypotheses | `Diagnosis`, first probe item for hypothesis skill, `probe_count: 0`, `active_probe` set. |
| Probe Correct/Incorrect | Attempt + one hint-zero BKT update/event, one ordered probe record, slot consumed; then `NextProbe`, `Gap` or `BudgetExhausted`. |
| Probe Unverified | Attempt only (no mastery/event), one `Unverified` probe record, slot consumed; then diagnose again. |
| Gap | `Reteach` identified skill, authored worked example, `uncertainty: null`, probe history preserved until continue. |
| Inconclusive | `Reteach` original skill with `NoHypotheses` or `BudgetExhausted` uncertainty and worked example. |
| Continue from Reteach | Normal selection, episode reset, revision increment; or `Complete` if all skills mastered. |

## T3 review correction — M5-T3-R01 (`19f33ec`, `4579c0e`)

**Cause fixed:** Reteach recovery previously re-ran M4 `diagnose` against the
current `mastery` table, which Practice can mutate independently. A committed Gap
could therefore turn into a new `NextProbe` on resume and return `CorruptSession`.

**Persistence and reconstruction:**
- Schema version is now `3` with additive migration
  `MIGRATION_V2_TO_V3`: nullable `sessions.reteach_decision` stores the committed
  terminal decision as JSON `{conceptId, uncertainty}`. Gap stores `uncertainty:
  null`; Inconclusive stores `noHypotheses` or `budgetExhausted`.
- `run_diagnosis_step` records the decision atomically in the same session UPDATE
  as the terminal Gap/Inconclusive transition and probe evidence. Normal selection,
  continue, and NextProbe clear it; Reteach snapshots reconstruct target,
  uncertainty and authored worked example solely from this persisted decision,
  never from mutable mastery.
- `continue_tutor` still loads current mastery for subsequent normal selection;
  the cross-mode regression confirms that after Practice lowers `power-rule`, the
  saved product-rule Gap resumes unchanged and continue selects `power-rule` /
  `direct-square` using the updated mastery.
- Existing data is preserved: v1 and v2 migration tests keep all prior rows/values.
  Legacy v2 Reteach rows receive a null decision rather than an invented outcome;
  they remain preserved and require explicit restart if resumed.

**Atomic rollback:** In the sixth-probe Gap test, a forced `sessions` UPDATE failure
on probe 6 leaves attempts at 8, mastery events at 6, the session in its prior
`Diagnosis` state with `reteach_decision = NULL`, and probe state unchanged. Retry
with the same revision commits probe record, mastery/event, terminal decision and
revision together.

**Red evidence at `db018df`** (`D:\DevTools\Logs\M5-t3-r01-red-db018df.txt`):
the new cross-mode test `reteach_gap_survives_practice_mastery_update_and_reopen`
failed with `CorruptSession { session_id: 1, message: "reteach session still expects
a probe" }` after the real Practice `direct-square` update and reopen.

**Green evidence after `19f33ec` + `4579c0e`**
(`D:\DevTools\Logs\M5-t3-r01-green-focused.txt`): db tests 19/19 and
`tutor_session` tests 18/18 passed, including Gap/Inconclusive decision persistence,
Practice-interleaved resume, v1/v2 migration preservation and terminal rollback.

## Verification evidence

Focused `tutor_session` suite (`crates/tutor-core/tests/tutor_session.rs`, 18 tests):

- Preserved T2 coverage (updated where T3 intentionally changes third-incorrect behavior): safe snapshot/start/resume, Unverified, Correct hint-aware BKT/rotation, hints, completion, stale/duplicate submissions, rollback, content mismatch/restart, corrupt state, safe submission redaction, Practice evidence, and hypotheses storage.
- New T3 coverage:
  - `third_incorrect_without_hypotheses_reteaches_original_skill_and_continue_resets`: NoHypotheses + worked example + stale/duplicate/invalid continue + reset/rotation.
  - `probes_rotate_apply_hint_zero_bkt_and_gap_on_sixth_probe`: 3 normal attempts + 6 probes, rotation sequence, Unverified probes 2/5 without mastery events, expected hint-zero BKT mastery/events on probe attempts 4/6/7/9, Gap on sixth probe for `derivative-definition`, Reteach payload, reopen/resume, stale continue and continue reset. Events = attempts `[1,2,3,4,6,7,9]` (7 events for 9 attempts).
  - `diagnosis_budget_exhaustion_reviews_original_skill_with_uncertainty`: hypothesis `trigonometric-derivatives`, original skill `chain-rule`, Unverified probes do not update mastery, 6 probes end in `BudgetExhausted` Reteach for original skill with worked example, safe JSON, reopen/resume. Events = attempts `[1,2,3,4,6,8,9]`.
  - `probe_save_failure_rolls_back_atomically_and_can_retry`: failed `mastery_events` trigger leaves attempts/events/mastery/probe state/revision unchanged; retry succeeds; duplicate stale probe rejected; public probe verdict has no `expected`.
  - `reteach_gap_survives_practice_mastery_update_and_reopen`: product-rule Gap decision persisted; real Practice `direct-square` Incorrect lowers power-rule; reopen/resume returns identical Gap snapshot; continue uses updated mastery for `power-rule` selection; decision JSON verified.
  - `incorrect_hints_and_third_incorrect_enter_inconclusive_reteach` and `third_incorrect_stores_answer_hypotheses_for_reviewed_practice_item`: updated for T3 diagnosis/reteach states, including persisted NoHypotheses decision, probe selection rotation and stored hypotheses.
  - BudgetExhausted test now also performs an independent Practice mastery update before reopen, verifies the persisted `budgetExhausted` decision and identical resumed snapshot.

Final workspace gates on the pushed fixed tree:

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 169 passed; 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Logs: final R01 Rust gates/tests
`D:\DevTools\Logs\M5-t3-r01-final-rust-gates.txt`, frontend gates
`D:\DevTools\Logs\M5-t3-r01-final-frontend-gates.txt`, boundary audit
`D:\DevTools\Logs\M5-t3-r01-boundary-audit.txt`; red/green focused evidence
`D:\DevTools\Logs\M5-t3-r01-red-db018df.txt` and
`D:\DevTools\Logs\M5-t3-r01-green-focused.txt`.

Rust breakdown (169 total, 0 failed): desktop unit 8; `tutor-core` unit 37
(including v1 and v2 migration tests); diagnosis 8; error classification 8;
llm mock 21; m4 evaluation 5; math checker 7; math decomposition 9; math
normalization 8; math review regressions 2; practice catalog 9; practice core 5;
practice mastery 6; tutor content 13; tutor selection 5; tutor session 18.

Static boundary audit: production `session.rs`, `attempt.rs`, `db.rs` and
`diagnose.rs` have zero runtime `.unwrap(`/`.expect(` and no Tauri/network/LLM/async
runtime references; `Cargo.toml`/`Cargo.lock` unchanged; no dependency was added.

## Changed files

- `crates/tutor-core/src/diagnose.rs` (`ConceptGraph::from_concepts`).
- `crates/tutor-core/src/db.rs` (additive schema v3 `reteach_decision` +
  v1/v2 migration coverage).
- `crates/tutor-core/src/session.rs` (T3 diagnosis/probe/Reteach/continue, safe
  payloads and R01 persisted terminal decision).
- `crates/tutor-core/src/lib.rs` (exports `TutorReteach`, `continue_tutor`).
- `crates/tutor-core/tests/tutor_session.rs` (18 tests including T3 and R01
  cross-mode coverage).
- `docs/modules/M5/t3-handoff.md`, `docs/modules/M5/test-plan.md`, `docs/STATUS.md`.

## Limitations and next action

- T3 only: T4 prepared/optional LLM hint delivery and phrasing, T5
  `preview_tutor_answer`/Tauri/UI, and T6 native Windows QA/walkthrough are `NOT RUN`
  and not claimed. T3 persists hint levels and probe/item snapshots but does not
  deliver prepared hint text or call Ollama; those remain T4.
- Only the four reused Practice items currently carry reviewed error templates, so
  third incorrect on the other 20 content items produces empty hypotheses and immediate
  `NoHypotheses` uncertainty Reteach (covered by tests); content/template expansion is
  outside T3.
- Reteach worked example selection is deterministic: the first authored item in content
  order for the target concept (identified gap skill or original skill for inconclusive
  review). Its authored answer is intentionally exposed only in the Reteach payload.
- BKT is uncalibrated and numerical checking is not proof; no learner-improvement claim.
  Untracked Owner files `1.ipynb` and `run.md` were preserved untouched.
- Independent review belongs to Codex; final sign-off/merge remains with Owner/Tech Lead.
  Next action: Codex re-review of T3 R01 fixes `19f33ec` and `4579c0e` (with
  `960d53a`) before T4. Developer pauses here.

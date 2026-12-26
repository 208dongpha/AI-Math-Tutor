# M5 T3 handoff: diagnosis probes, Reteach and continue

Date: 2026-12-26.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m5-tutor`.
Base: `4fd80317058ab9566055ba4e894541cd37b9a65e` (`docs(session): approve m5 persistence and assign diagnosis`).
T3 feature commit: `960d53a464bffba540beea8772b56a91a2c9fdc4`.
Status: T3 complete and ready for Codex review before T4; T4 not started; M5 remains `BUILD` and is not `DONE` or merged.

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

## Verification evidence

Focused `tutor_session` suite (`crates/tutor-core/tests/tutor_session.rs`, 17 tests):

- Preserved T2 coverage (updated where T3 intentionally changes third-incorrect behavior): safe snapshot/start/resume, Unverified, Correct hint-aware BKT/rotation, hints, completion, stale/duplicate submissions, rollback, content mismatch/restart, corrupt state, safe submission redaction, Practice evidence, and hypotheses storage.
- New T3 coverage:
  - `third_incorrect_without_hypotheses_reteaches_original_skill_and_continue_resets`: NoHypotheses + worked example + stale/duplicate/invalid continue + reset/rotation.
  - `probes_rotate_apply_hint_zero_bkt_and_gap_on_sixth_probe`: 3 normal attempts + 6 probes, rotation sequence, Unverified probes 2/5 without mastery events, expected hint-zero BKT mastery/events on probe attempts 4/6/7/9, Gap on sixth probe for `derivative-definition`, Reteach payload, reopen/resume, stale continue and continue reset. Events = attempts `[1,2,3,4,6,7,9]` (7 events for 9 attempts).
  - `diagnosis_budget_exhaustion_reviews_original_skill_with_uncertainty`: hypothesis `trigonometric-derivatives`, original skill `chain-rule`, Unverified probes do not update mastery, 6 probes end in `BudgetExhausted` Reteach for original skill with worked example, safe JSON, reopen/resume. Events = attempts `[1,2,3,4,6,8,9]`.
  - `probe_save_failure_rolls_back_atomically_and_can_retry`: failed `mastery_events` trigger leaves attempts/events/mastery/probe state/revision unchanged; retry succeeds; duplicate stale probe rejected; public probe verdict has no `expected`.
  - `incorrect_hints_and_third_incorrect_enter_inconclusive_reteach` and `third_incorrect_stores_answer_hypotheses_for_reviewed_practice_item`: updated for T3 diagnosis/reteach states, including probe selection rotation and persisted hypotheses.

Final workspace gates on the pushed T3 feature tree:

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 167 passed; 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Logs: `D:\DevTools\Logs\M5-t3-rust-gates.txt`,
`D:\DevTools\Logs\M5-t3-frontend-gates.txt`,
`D:\DevTools\Logs\M5-t3-boundary-audit.txt`.
Rust breakdown (167 total, 0 failed): desktop unit 8; `tutor-core` unit 36;
diagnosis 8; error classification 8; llm mock 21; m4 evaluation 5; math checker 7;
math decomposition 9; math normalization 8; math review regressions 2; practice
catalog 9; practice core 5; practice mastery 6; tutor content 13; tutor selection
5; tutor session 17.

Static boundary audit: production `session.rs`, `attempt.rs`, `db.rs` and
`diagnose.rs` have zero runtime `.unwrap(`/`.expect(` and no Tauri/network/LLM/async
runtime references; `Cargo.toml`/`Cargo.lock` unchanged; no dependency was added.
The frontend `node_modules` directory was absent when gates first ran; restored with
`npm ci` (231 packages, 0 vulnerabilities, lockfile unchanged), then all frontend gates
passed.

## Changed files

- `crates/tutor-core/src/diagnose.rs` (`ConceptGraph::from_concepts`).
- `crates/tutor-core/src/session.rs` (T3 diagnosis/probe/Reteach/continue and safe payloads).
- `crates/tutor-core/src/lib.rs` (exports `TutorReteach`, `continue_tutor`).
- `crates/tutor-core/tests/tutor_session.rs` (17 tests including T3 coverage).
- `docs/modules/M5/t3-handoff.md`, `docs/STATUS.md`.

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
  Next action: Codex review of T3 `960d53a` before T4. Developer pauses here.

# M4 T4 handoff: bounded stepwise prerequisite diagnosis

Date: 2026-12-20.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m4-learner-model`.
Base: `a5e222e` (`docs(core): approve m4 diagnosis contract`).
Status: T4 complete and ready for Codex review; T5 not started; M4 remains BUILD.

## Scope completed

T4 implements the Owner-approved pure stepwise diagnosis contract over the validated
12-concept prerequisite DAG, using current mastery, T3 error hypotheses and explicit
per-session probe history. No DB, session state machine, UI or question content was
added.

- New pure module `crates/tutor-core/src/diagnose.rs`:
  - `MAX_DIAGNOSIS_PROBES = 6`.
  - `ConceptGraph::from_catalog(&ExerciseCatalog)` builds an immutable prerequisite
    map from the validated catalog concepts (T1 already validates IDs, references and
    acyclicity).
  - `ProbeOutcome::{Correct, Incorrect, Unverified}`, ordered
    `ProbeRecord { concept_id, outcome }`, `InconclusiveReason::{NoHypotheses,
    BudgetExhausted}` and tagged `Diagnosis::{NextProbe, Gap, Inconclusive}` with full
    `probes: Vec<ProbeRecord>` history; no question/prompt text is returned.
  - `diagnose(graph, mastery, error_hypotheses, probe_history)`:
    - Empty hypotheses (or no graph-declared hypothesis concept) return
      `Inconclusive { reason: NoHypotheses }` with the supplied history and no new
      probe.
    - Hypotheses are sorted in T3 `(error_id, concept_id)` order; the first branch
      keeps priority until Gap or budget exhaustion (later hypotheses are not switched
      to after the first consumes the budget).
    - Incorrect outcomes are counted cumulatively per concept; Correct does not erase
      earlier Incorrect evidence; Unverified adds no correctness evidence.
    - Every completed probe in `probe_history`, including Unverified, consumes one of
      six question slots. Fewer than two Incorrect for the active concept returns
      `NextProbe` when history has fewer than six records and
      `Inconclusive(BudgetExhausted)` at six.
    - Once the active concept has two Incorrect outcomes, it returns `Gap` only if all
      direct prerequisites have mastery `>= 0.95` (inclusive). Otherwise diagnosis
      selects the direct prerequisite below `0.95` with the lowest mastery, ties
      broken by concept ID, using missing mastery = approved prior `0.3`, and applies
      the same two-Incorrect rule recursively to that prerequisite.
    - Every result returns the complete ordered history supplied to the call;
      `NextProbe.concept_id` names the next skill only, with its outcome absent until
      the following call. The function does not mutate mastery or invent outcomes;
      callers apply T2 BKT after each response and call again.
- `crates/tutor-core/src/lib.rs` exports `ConceptGraph`, `Diagnosis`,
  `InconclusiveReason`, `MAX_DIAGNOSIS_PROBES`, `ProbeOutcome`, `ProbeRecord` and
  `diagnose`.

## Tests and evidence

New focused tests (`crates/tutor-core/tests/diagnosis.rs`, 8 tests; log
`D:\DevTools\Logs\M4-t4-focused-tests.txt`):

1. `no_hypotheses_returns_inconclusive_without_selecting_a_probe` — full supplied
   history preserved, `NoHypotheses`.
2. `hypotheses_follow_t3_order_and_first_branch_keeps_priority` — unsorted and
   same-error hypothesis ordering, first-branch Gap even with another hypothesis, and
   first-branch budget exhaustion without switching to the second hypothesis.
3. `two_cumulative_incorrect_outcomes_are_required_and_correct_does_not_reset` —
   one Incorrect needs another probe, Correct does not erase earlier Incorrect,
   Unverified adds no evidence, two cumulative Incorrects yield Gap.
4. `prerequisite_selection_uses_inclusive_threshold_lowest_mastery_tie_and_missing_prior`
   — `0.95` mastered, `0.949999` unmet, lowest mastery selected, equal-mastery concept-ID
   tie (`function-composition` before `power-rule`), missing mastery uses `0.3`.
5. `prerequisite_descent_is_recursive_and_gap_can_complete_at_sixth_probe` — chain-rule
   -> function-composition -> algebraic-manipulation descent with two Incorrect required
   at every level and Gap exactly on probe 6.
6. `six_question_budget_counts_unverified_and_handles_boundaries` — five records returns
   NextProbe, sixth Unverified yields BudgetExhausted, Gap on the sixth record wins,
   unmet prerequisite at six yields BudgetExhausted.
7. `updated_mastery_across_calls_changes_prerequisite_selection_and_reaches_gap` —
   caller applies T2 BKT after each probe; correct prerequisite answers raise mastery
   above `0.95`, shifting NextProbe selection and eventually returning Gap at four
   probes; verifies diagnose does not mutate mastery.
8. `results_return_full_ordered_history_and_repeat_deterministically` — full history
   preserved, repeated calls identical, prerequisite descent after unrelated history
   records.

Full final workspace gates (log `D:\DevTools\Logs\M4-t4-final-gates-20261220.txt`):

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 125 tests passed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Rust breakdown (125 total, 0 failed): desktop 8; `tutor-core` unit 34;
`error_classification` 8; `diagnosis` 8; `llm_mock` 21; `math_checker` 7;
`math_decomposition` 9; `math_normalization` 8; `math_review_regressions` 2;
`practice_catalog` 9; `practice_core` 5; `practice_mastery` 6. Frontend remains
71 tests in 8 files.

## Changed files

- `crates/tutor-core/src/diagnose.rs` — new pure T4 diagnosis module.
- `crates/tutor-core/src/lib.rs` — module declaration and public exports.
- `crates/tutor-core/tests/diagnosis.rs` — new focused deterministic T4 tests.
- `docs/modules/M4/test-plan.md` — status note reference.
- `docs/modules/M4/t4-handoff.md`, `docs/STATUS.md` — T4 handoff and state.

## Explicitly not in T4 / open notes / next action

- No T5 scenario evaluation/baseline/report, no DB/session persistence, no UI state
  machine, no question content/exercise additions, no LLM/RAG/schema migration and no
  BKT/mastery behavior changes were implemented.
- A `Gap` remains a model conclusion from numerical mastery and probe evidence, not
  proof of a misconception; every returned Gap satisfies the two-Incorrect rule and
  direct-prerequisite threshold check.
- T4 returns concept IDs only. M5 must supply one-skill question content for returned
  concepts; the current M3 catalog has exercises for four of the twelve concepts, so
  that content coverage remains a separate approved M5/content task.
- No known T4 blockers. Next action after Codex T4 review: T5 reproducible scenario
  comparison against the prerequisite-only baseline and final M4 QA/docs.

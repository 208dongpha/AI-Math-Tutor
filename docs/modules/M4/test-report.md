# M4: learner model and diagnosis test report

Date: 2026-12-20 (UTC final QA gate run started `2026-12-20T12:47:25Z`).
QA executor: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Tested product code SHA: `46bc953bcc11eaf523ba209ffdaf41eb9760cd96` on
`feat/m4-learner-model` (T5 scenario/harness/evidence commit; final docs follow in a
docs-only commit).
Approved design and task history: design `186fb8b` approved in
[design-approval.md](design-approval.md); T1 approved at `072afec` after remediation
(original `0e28133`, finding [review-t1.md](review-t1.md)); T2 approved at `7e431ab`
([review-t2.md](review-t2.md)); T3 approved at `64e677a` ([review-t3.md](review-t3.md));
T4 contract approved at `a5e222e` and implementation approved at `2d1a28f`
([review-t4.md](review-t4.md)).
Branch: `feat/m4-learner-model`.
Sources: approved [design](design.md), [design approval](design-approval.md),
[test plan](test-plan.md), [AI Tutor specification](../../spec/AI_TUTOR_SPEC.md)
sections 5, 6, 11, 13, 14 and 15, and [AGENTS.md](../../../AGENTS.md).
Environment: Windows 11 Pro 22631, AMD Ryzen 5 4600H, 15.4 GiB RAM, Rust 1.100.1,
Cargo 1.100.1, Node 24.16.0, npm 11.15.0. No live Ollama, network or model call is used
by any M4 test or evaluation command.

This report is Developer/QA execution evidence, not independent approval. Codex
independent review and Owner/Tech Lead sign-off remain required; M4 is in `REVIEW` and
not `DONE`.

## 1. Acceptance criteria

| ID | Status | Command / steps | Actual result |
| --- | --- | --- | --- |
| M4-AC1 | PASS | `cargo test --locked -p tutor-core --test practice_catalog`; `cargo test --locked -p ai-math-tutor-desktop`; logs `M4-t1-catalog-tests.txt`, `M4-t1-r01-focused-tests.txt`, `M4-t1-r01-final-gates-20261220.txt` | Catalog tests **9 passed**, desktop tests **8 passed**. Schema v2 requires concept prerequisites/keywords and exercise E1-E4 `errorTemplates`; the 12-concept derivative DAG preserves all four M3 exercises and rejects invalid/duplicate IDs, unknown/duplicate prerequisite links, duplicate keywords, prerequisite cycles (self and multi-node), invalid error IDs, mismatched error/concept links, malformed template expressions, duplicate normalized templates, required-field omissions and unsupported versions. Tauri boundary test serializes `list_practice_exercises()` and confirms `errorTemplates` is absent from all four UI records while `built_in_catalog()` retains templates (M4-T1-R01 resolved). |
| M4-AC2 | PASS | `cargo test --locked -p tutor-core --lib mastery::tests`; `cargo test --locked -p tutor-core --test practice_mastery`; logs `M4-t2-focused-tests.txt`, `M4-t2-final-gates-20261220.txt` | Mastery unit tests **5 passed**; persistence integration tests **6 passed**. Approved defaults prior .3, learn .15, guess .2, slip .1, inclusive threshold .95 and `bkt-v1` are centralized. Hand-computed unhinted correct 0.3 → 291/410 (~0.7097560975609757) and incorrect 0.3 → 57/295 (~0.19322033898305084) verified; hinted-correct → 0.405 (learning only); hinted-incorrect → 57/295 with preserved hint level; invalid/degenerate parameters return typed `MasteryError` without clamping. Unverified leaves mastery/events unchanged; first eligible attempt uses stored prior or configured prior; attempt + mastery + mastery_event are one SQLite transaction; trigger-forced failure leaves zero partial rows on fresh DB and unchanged rows with prior state; reopen preserves everything; legacy M3 rows survive untouched with no backfill and first new attempt uses prior .3. |
| M4-AC3 | PASS | `cargo test --locked -p tutor-core --test error_classification`; `cargo test --locked -p tutor-core --test practice_core --test practice_mastery`; logs `M4-t3-focused-tests.txt`, `M4-t3-final-gates-20261220.txt` | Classification tests **8 passed**; existing Practice tests **5 + 6 passed**. Only `Incorrect` verdicts produce hypotheses; `Verified`, `Unverified`, missing and malformed expressions return none. Direct `answer` and guided final `result` are compared to every exercise template with M2's shared sample generator, grammar, distinct interior-point counting, tolerance `1e-6`/`1e-6` and minimum 8 valid points; `x+0`, `1*x`, `x*1` and reordered `sin(x) - cos(x)*x` match numerically; disallowed functions and out-of-domain/undefined points do not. All distinct matches are retained in stable `(error_id, concept_id)` order; no match serializes to SQL `NULL`, matches persist as JSON arrays (`["E4"]`, `["E2"]`, `["E1","E2","E3"]`) in the existing transaction and survive reopen. Hypotheses are documented and tested as hypotheses, never confirmed misconceptions. |
| M4-AC4 | PASS | `cargo test --locked -p tutor-core --test diagnosis`; T5 scenario run `cargo run --locked -p tutor-core --example m4_eval`; logs `M4-t4-focused-tests.txt`, `M4-t4-final-gates-20261220.txt`, `M4-t5-eval-run.txt` | Diagnosis tests **8 passed**; all 20 T5 scenarios executed within six probes. Pure `diagnose(graph, mastery, error_hypotheses, probe_history)` returns `NextProbe`, `Gap { concept_id, probes }` or `Inconclusive { probes, reason: NoHypotheses | BudgetExhausted }`, with full ordered history. Empty hypotheses → NoHypotheses (S11); T3 hypothesis ordering/priority and same-error concept-ID tie (S03/S04/S14 etc.); cumulative Incorrect with Correct no-reset (S08/S12/S20); Unverified consumes budget (S09/S20/S16); two Incorrect required for every Gap; inclusive `0.95` threshold and `0.949999` descent (S14/S15); lowest-mastery prerequisite with concept-ID tie and missing mastery `0.3` (S05/S07/S19); recursive descent to Gap at probe six (S07); updated BKT mastery across calls changes prerequisite selection (S13); deterministic repeated calls verified. |
| M4-AC5 | PASS | `cargo test --locked -p tutor-core --test m4_evaluation` (5 passed); `cargo run --locked -p tutor-core --example m4_eval` and `-- --check` (both exit 0); `eval/m4/evidence.json`, `eval/m4/evidence.md`; log `M4-t5-focused-tests.txt`, `M4-t5-eval-run.txt` | Exactly **20** hand-authored synthetic scenarios with explicit `startingConceptId`, full graph, prior mastery, hypotheses, scripted per-concept outcome queues and expected labels. Harness validates count/IDs/graph/references/queues, reports missing or exhausted scripts as `FixtureError` (never synthesizes outcomes), applies T2 BKT between probes (Unverified unchanged), compares M4 with the prerequisite-only baseline on identical queues/budget/rules, and emits deterministic evidence (`--check` confirms up to date). Measured results: **M4** exact gap 15/17 (88.2%), exact outcome 18/20 (90.0%), total probes 78, mean 3.90/20, inconclusive 5/20 (25.0%); **baseline** exact gap 9/17 (52.9%), exact outcome 11/20 (55.0%), total probes 69, mean 3.45/20, inconclusive 4/20 (20.0%). Baseline wins S10 and S17; M4 matches more labels in this synthetic set while baseline uses fewer mean probes. No learner-improvement claim is made. |

## 2. T5 scenario evaluation evidence

Artifacts: [scenarios.json](../../../eval/m4/scenarios.json) (20 hand-authored cases;
expected labels authored independently of implementation output),
[evidence.json](../../../eval/m4/evidence.json), [evidence.md](../../../eval/m4/evidence.md),
harness [harness.rs](../../../eval/m4/harness.rs), example
[`m4_eval.rs`](../../../crates/tutor-core/examples/m4_eval.rs), tests
[`m4_evaluation.rs`](../../../crates/tutor-core/tests/m4_evaluation.rs).

### Baseline definition and trade-offs

The prerequisite-only baseline starts at each scenario's explicit `startingConceptId`
(the original exercise concept) and ignores `errorHypotheses`. Otherwise it uses the
same scripted per-concept outcome queues, the same T2 BKT updates after each probe
(Unverified leaves mastery unchanged), the same six-question budget, the same two
cumulative Incorrect gap rule, inclusive `0.95` mastery threshold, lowest-mastery
prerequisite descent with concept-ID ties and missing mastery `0.3`. This isolates the
effect of error-hypothesis prioritization against mastery-only prerequisite traversal.
Trade-offs: baseline may reach the gap faster when the original exercise concept is
already the gap (S06/S19) and can beat M4 when the hypothesis is wrong (S10/S17); it
ignores classification information and can waste the budget on the original exercise
concept when a different hypothesis concept is the real gap (S02/S03/S04/S13/S18).
It is a synthetic comparison baseline, not a second learner model.

### Aggregate metrics (explicit denominators)

- `exact_gap`: count of expected-Gap scenarios whose predicted Gap concept matches;
  denominator = 17 expected-Gap scenarios.
- `exact_outcome`: count of all 20 scenarios whose terminal Gap/Inconclusive result
  matches the hand-authored expected label (Gap concept or Inconclusive reason);
  denominator = 20 scenarios.
- `mean_probes`: total completed probes divided by 20 scenarios.
- `inconclusive`: count of scenarios whose predicted terminal result is Inconclusive;
  denominator = 20 scenarios.

| Algorithm | Exact gap matches / expected gaps | Exact outcome matches / 20 | Total probes | Mean probes / 20 | Inconclusive / 20 |
| --- | --- | --- | --- | --- | --- |
| M4 model | 15/17 (88.2%) | 18/20 (90.0%) | 78 | 3.90 | 5/20 (25.0%) |
| Prerequisite-only baseline | 9/17 (52.9%) | 11/20 (55.0%) | 69 | 3.45 | 4/20 (20.0%) |

The measured output shows higher exact-match counts for M4 on these synthetic scenarios
but lower mean probes for the baseline; baseline also wins S10 and S17. No claim beyond
these measured numbers is made, and synthetic cases do not prove learner improvement.

### Per-case evidence

| ID | Expected (hand-authored) | M4 predicted | M4 probes (n) | M4 exact | Baseline predicted | Baseline probes (n) | Baseline exact |
| --- | --- | --- | --- | --- | --- | --- | --- |
| S01 | Gap power-rule | Gap power-rule | 2 | yes | Gap power-rule | 2 | yes |
| S02 | Gap function-composition | Gap function-composition | 4 | yes | Gap product-rule | 4 | no |
| S03 | Gap product-rule | Gap product-rule | 2 | yes | Gap trigonometric-derivatives | 2 | no |
| S04 | Gap product-rule | Gap product-rule | 2 | yes | Gap quotient-rule | 2 | no |
| S05 | Gap function-composition | Gap function-composition | 4 | yes | Gap function-composition | 4 | yes |
| S06 | Gap power-rule | Gap power-rule | 4 | yes | Gap power-rule | 2 | yes |
| S07 | Gap algebraic-manipulation | Gap algebraic-manipulation | 6 | yes | Gap algebraic-manipulation | 6 | yes |
| S08 | Gap product-rule | Gap product-rule | 6 | yes | Gap product-rule | 6 | yes |
| S09 | Inconclusive budgetExhausted | Inconclusive budgetExhausted | 6 | yes | Inconclusive budgetExhausted | 6 | yes |
| S10 | Gap power-rule | Inconclusive budgetExhausted | 6 | no | Gap power-rule | 2 | yes |
| S11 | Inconclusive noHypotheses | Inconclusive noHypotheses | 0 | yes | Gap algebraic-manipulation | 2 | no |
| S12 | Gap product-rule | Gap product-rule | 3 | yes | Gap quotient-rule | 2 | no |
| S13 | Gap product-rule | Gap product-rule | 4 | yes | Inconclusive budgetExhausted | 6 | no |
| S14 | Gap chain-rule | Gap chain-rule | 2 | yes | Gap chain-rule | 2 | yes |
| S15 | Gap power-rule | Gap power-rule | 4 | yes | Gap function-composition | 2 | no |
| S16 | Inconclusive budgetExhausted | Inconclusive budgetExhausted | 6 | yes | Inconclusive budgetExhausted | 6 | yes |
| S17 | Gap trigonometric-derivatives | Inconclusive budgetExhausted | 6 | no | Gap trigonometric-derivatives | 2 | yes |
| S18 | Gap power-rule | Gap power-rule | 2 | yes | Inconclusive budgetExhausted | 6 | no |
| S19 | Gap sum-and-constant-rules | Gap sum-and-constant-rules | 4 | yes | Gap sum-and-constant-rules | 2 | yes |
| S20 | Gap product-rule | Gap product-rule | 5 | yes | Gap power-rule | 3 | no |

Full probe sequences/outcomes per case are in
[`eval/m4/evidence.md`](../../../eval/m4/evidence.md) and
[`eval/m4/evidence.json`](../../../eval/m4/evidence.json). Fixture-error tests confirm
missing queues and exhausted queues return typed `FixtureError` instead of synthesizing
outcomes; scenario validation confirms exactly 20 cases and rejects 19.

## 3. Mandatory failure-path matrix

| ID | Status | Evidence |
| --- | --- | --- |
| M4-FP-01 | PASS | `practice_catalog` 9 tests (duplicate/unknown refs, cycles, invalid error IDs/templates/version, M3 exercise preservation); Tauri desktop test `practice_exercise_ui_payload_omits_internal_error_templates` confirms UI payload lacks `errorTemplates` while core retains templates. |
| M4-FP-02 | PASS | `mastery::tests::rejects_invalid_configuration_and_undefined_updates`: non-finite/out-of-range params, invalid prior and zero-denominator updates return `MasteryError`, no clamping; eligible persistence atomically rolls back on failure. |
| M4-FP-03 | PASS | `practice_mastery::unverified_attempt_saves_attempt_without_mastery_change_or_event`: fresh DB attempts 1/mastery 0/events 0, existing mastery unchanged and no event for Unverified; T5 S09/S16 exercise budget-only behavior. |
| M4-FP-04 | PASS | `mastery::tests::hinted_correct_only_learns_while_hinted_incorrect_uses_incorrect_update` (0.405 vs 291/410); `practice_mastery::hinted_attempts_preserve_hint_level_and_apply_approved_rules` stores hint 1 and event 0.405. |
| M4-FP-05 | PASS | Same hinted tests: hint 2 incorrect stores hint level 2, standard incorrect update 57/295 and `bkt-v1` event. |
| M4-FP-06 | PASS | `practice_mastery::legacy_m3_attempts_remain_untouched_without_backfilled_mastery_or_events`: raw legacy rows 1-2 unchanged after reopen/new attempt; mastery/events only for new attempt 3; T3 classification leaves legacy `error_ids` null (no backfill). |
| M4-FP-07 | PASS | `practice_mastery::rollback_leaves_no_partial_attempt_mastery_or_event_rows`: trigger abort on `mastery_events` leaves 0/0/0 rows on fresh DB, leaves prior 1/1/1 unchanged on existing state, then succeeds after trigger removal. |
| M4-FP-08 | PASS | `practice_mastery::reopen_preserves_mastery_events_and_uses_stored_prior` and `error_classification::persists_hypothesis_ids_with_attempts_and_reopen_preserves_them`: attempts, mastery, events, verdict/error IDs and `bkt-v1` survive reopen; next prior reads stored mastery. |
| M4-FP-09 | PASS | `mastery::tests::approved_defaults_and_inclusive_threshold` (`0.95` true, `0.949999` false); `diagnosis` scenario tests and T5 S14/S15 confirm exact threshold behavior. |
| M4-FP-10 | PASS | `error_classification` 8 tests: single matches all four forms, multiple matches stable order, Unknown/no match SQL NULL, equivalent forms match, Verified/Unverified/malformed no hypotheses, allowed-function/domain boundaries, persisted IDs; hypotheses never labelled confirmed misconceptions. |
| M4-FP-11 | PASS | `diagnosis` 8 tests + T5 20 scenarios: stable concept-ID tie, two-Incorrect rule, inclusive threshold, recursive descent, Unverified budget, exact sixth-probe Gap/Inconclusive, full history, deterministic repeatability. |
| M4-FP-12 | PASS | T5 harness 5 tests + evidence: exactly 20 hand-labeled scenarios, baseline defined at `startingConceptId` ignoring hypotheses, explicit denominators, deterministic JSON/Markdown (`--check` up to date), baseline wins S10/S17 and lower mean probes reported, no learner-improvement or superiority claim. |

## 4. Commands actually run and quality gates

Focused task logs:

| Task | Command | Log | Actual result |
| --- | --- | --- | --- |
| T1 | `cargo test --locked -p tutor-core --test practice_catalog` | `D:\DevTools\Logs\M4-t1-catalog-tests.txt` | 9 passed |
| T1 remediation | `cargo test --locked -p ai-math-tutor-desktop`; focused format | `D:\DevTools\Logs\M4-t1-r01-focused-tests.txt` | 8 desktop tests passed; 9 catalog tests passed |
| T2 | `cargo test --locked -p tutor-core --lib mastery::tests`; `... --test practice_mastery` | `D:\DevTools\Logs\M4-t2-focused-tests.txt` | 5 unit + 6 integration passed |
| T3 | `cargo test --locked -p tutor-core --test error_classification` | `D:\DevTools\Logs\M4-t3-focused-tests.txt` | 8 passed; practice_core 5, practice_mastery 6 passed |
| T4 | `cargo test --locked -p tutor-core --test diagnosis` | `D:\DevTools\Logs\M4-t4-focused-tests.txt` | 8 passed |
| T5 | `cargo test --locked -p tutor-core --test m4_evaluation` | `D:\DevTools\Logs\M4-t5-focused-tests.txt` | 5 passed |
| T5 evidence | `cargo run --locked -p tutor-core --example m4_eval` then `-- --check` | `D:\DevTools\Logs\M4-t5-eval-run.txt` | wrote evidence (20 scenarios), check reported up to date; both exit 0 |

Final full workspace gates on tested tree (`46bc953`, log
`D:\DevTools\Logs\M4-t5-final-gates-20261220.txt`; UTC start
`2026-12-20T12:47:25Z`):

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 130 tests passed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (Vite chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Rust breakdown (130 total, 0 failed): desktop 8; `tutor-core` unit 34 (including 5
mastery unit tests); `diagnosis` 8; `error_classification` 8; `llm_mock` 21;
`m4_evaluation` 5; `math_checker` 7; `math_decomposition` 9; `math_normalization` 8;
`math_review_regressions` 2; `practice_catalog` 9; `practice_core` 5;
`practice_mastery` 6. Frontend remains 71 tests in 8 files.

Static boundary audit (`D:\DevTools\Logs\M4-t5-boundary-audit.txt`):
`crates/tutor-core/src/{mastery,classify,diagnose}.rs` production sections have 0
`.unwrap(`, 0 `.expect(` and 0 Tauri/reqwest/tokio/ollama/std::net references; no
Cargo.toml or Cargo.lock change since `e4b3e86`.

## 5. Limitations and NOT RUN items

- BKT defaults (`prior .3`, `learn .15`, `guess .2`, `slip .1`, threshold `.95`) are
  uncalibrated initial assumptions, not validated estimates of real learner ability.
- `Verified` remains numerical evidence on 20 seeded points, not a symbolic proof;
  tolerances `1e-6` absolute/relative are uncalibrated.
- The 20 T5 scenarios are synthetic and scripted; they evaluate algorithm behavior and
  do not prove learner improvement or general superiority over the baseline. The
  baseline wins S10/S17 and uses fewer mean probes in this set, which is reported
  without hiding.
- T4 returns concept IDs only; M5 must supply one-skill question content. The current
  M3 catalog has exercises for four of the twelve concepts, so expanding real probe
  content remains an approved M5/content task.
- No T5/UI/session state machine, no M5 hints/tutoring, no RAG, no LLM/network/Ollama
  calls and no database schema migration were added in M4. Desktop UI was not changed
  by M4; native UI checks for M4 are out of scope and **NOT RUN**.
- CI for the final T5/docs commit is not recorded in this local report; independent
  Codex review and Owner/Tech Lead sign-off remain required, and M4 is not `DONE`.

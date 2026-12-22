# M4 T5 handoff and final QA: scenario comparison and M4 review readiness

Date: 2026-12-20.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m4-learner-model`.
Base: `e4b3e86` (`docs(core): approve m4 t4 diagnosis`), after T4 approval.
T5 code/evidence commit: `46bc953bcc11eaf523ba209ffdaf41eb9760cd96`.
Status: T5 and M4 final QA/docs complete; M4 set to `REVIEW`, next actor Codex.
M4 is not merged and not `DONE`.

## T5 deliverables

- `eval/m4/scenarios.json` — exactly 20 deterministic synthetic scenarios (S01-S20)
  with explicit `startingConceptId`, full validated 12-concept graph, prior mastery,
  error hypotheses, scripted per-concept outcome queues and hand-authored expected
  Gap/Inconclusive labels. Expected labels were written manually from scenario intent
  and never generated from implementation output.
- `eval/m4/harness.rs` — dependency-free Rust harness:
  - Validates exactly 20 unique scenarios, graph equality with the validated catalog,
    concept references, mastery probabilities, non-empty outcome queues and expected
    labels.
  - Drives approved T4 `diagnose` one step at a time. Each `NextProbe(concept_id)`
    consumes that concept's next scripted queue outcome, appends a `ProbeRecord`,
    applies T2 BKT updates (Correct/Incorrect; Unverified unchanged), and calls
    `diagnose` again. Missing or exhausted queues return typed `FixtureError`, never
    synthesized outcomes.
  - Prerequisite-only baseline starts at the scenario's `startingConceptId` (original
    exercise concept), ignores error hypotheses, and otherwise uses the same outcome
    queues, BKT updates, six-question budget, two-cumulative-Incorrect Gap rule,
    inclusive 0.95 threshold, lowest-mastery/concept-ID prerequisite descent and
    missing mastery 0.3.
  - Emits deterministic per-case JSON/Markdown and aggregate metrics with explicit
    denominators.
- `eval/m4/evidence.json`, `eval/m4/evidence.md` — reproducible generated evidence
  including probe sequences/outcomes, counts, exact-match flags, aggregates and
  interpretation limits.
- `crates/tutor-core/examples/m4_eval.rs` — runs the harness and writes evidence, or
  `--check` validates committed evidence is up to date.
- `crates/tutor-core/tests/m4_evaluation.rs` — 5 deterministic tests for scenario
  validation/count, deterministic evaluation, baseline definition, scripted
  queue/BKT behavior, and missing/exhausted fixture errors.

## Measured T5 results (20 scenarios; denominators explicit)

Expected labels: 17 Gap scenarios, 3 Inconclusive scenarios.

| Algorithm | Exact gap matches / expected gaps | Exact outcome matches / 20 | Total probes | Mean probes / 20 | Inconclusive / 20 |
| --- | --- | --- | --- | --- | --- |
| M4 model | 15/17 (88.2%) | 18/20 (90.0%) | 78 | 3.90 | 5/20 (25.0%) |
| Prerequisite-only baseline | 9/17 (52.9%) | 11/20 (55.0%) | 69 | 3.45 | 4/20 (20.0%) |

Honest interpretation: M4 matches more hand-authored labels on this synthetic set,
while baseline uses fewer mean probes and wins S10 (wrong hypothesis) and S17 (first
branch consumes budget while baseline starts at the true gap). These are synthetic
algorithm measurements; they do not prove learner improvement and do not justify a
general superiority claim.

## Commands and exact outputs

T5 focused tests (`D:\DevTools\Logs\M4-t5-focused-tests.txt`):

```text
cargo test --locked -p tutor-core --test m4_evaluation
running 5 tests
... 5 passed; 0 failed
```

T5 evidence generation (`D:\DevTools\Logs\M4-t5-eval-run.txt`):

```text
cargo run --locked -p tutor-core --example m4_eval
wrote ...\eval/m4/evidence.json and ...\eval/m4/evidence.md (20 scenarios)
exit 0

cargo run --locked -p tutor-core --example m4_eval -- --check
eval/m4 evidence is up to date (20 scenarios)
exit 0
```

Final workspace gates on tested code tree `46bc953` (`D:\DevTools\Logs\M4-t5-final-gates-20261220.txt`):

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 130 tests passed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Rust breakdown (130 total, 0 failed): desktop 8; `tutor-core` unit 34;
`diagnosis` 8; `error_classification` 8; `llm_mock` 21; `m4_evaluation` 5;
`math_checker` 7; `math_decomposition` 9; `math_normalization` 8;
`math_review_regressions` 2; `practice_catalog` 9; `practice_core` 5;
`practice_mastery` 6. Frontend remains 71 tests in 8 files.

Static boundary audit (`D:\DevTools\Logs\M4-t5-boundary-audit.txt`): mastery.rs,
classify.rs and diagnose.rs production sections have zero `.unwrap(`/`.expect(` and zero
Tauri/reqwest/tokio/ollama/std::net references; Cargo.toml/Cargo.lock unchanged since
`e4b3e86`.

## Documentation completed

- `docs/modules/M4/test-report.md` — PASS/FAIL/NOT RUN per M4-AC1..AC5 and
  M4-FP-01..FP-12, exact commands/actual outputs, environment, commit metadata, T5
  per-case evidence, baseline definition/trade-offs and limitations.
- `docs/modules/M4/walkthrough.md` — English walkthrough with all seven AGENTS sections
  and interview questions.
- `docs/modules/M4/t5-handoff.md` (this file), `docs/STATUS.md` (`REVIEW`, next actor
  Codex), `README.md` status/links/structure refreshed, `docs/modules/M4/test-plan.md`
  final status note.
- Earlier handoffs `t1-handoff.md`..`t4-handoff.md` and review records remain intact.

## Changed files for T5 and final QA

- `eval/m4/scenarios.json`, `eval/m4/harness.rs`, `eval/m4/evidence.json`,
  `eval/m4/evidence.md` (new).
- `crates/tutor-core/examples/m4_eval.rs`, `crates/tutor-core/tests/m4_evaluation.rs`
  (new).
- `docs/modules/M4/test-report.md`, `docs/modules/M4/walkthrough.md`,
  `docs/modules/M4/t5-handoff.md` (new).
- `docs/modules/M4/test-plan.md`, `README.md`, `docs/STATUS.md` (updated).

## Limitations and next action

- BKT defaults are uncalibrated assumptions; synthetic scenarios do not prove learner
  improvement; numerical grading is not symbolic proof.
- T4 returns concept IDs only; M5 must supply one-skill question content. The current
  catalog has 4 of 12 concepts with exercises, so M5/content expansion is a separate
  approved task.
- No M4 UI/session state machine, hints, RAG, LLM/network calls, schema migration or
  native M4 UI check; all out of scope/NOT RUN.
- Untracked Owner files `1.ipynb` and `run.md` preserved untouched; no merge/DONE.
- Next action: Codex independent review of M4 T5/final QA and overall M4 branch, then
  Owner/Tech Lead sign-off/merge decision. CI for the final docs commit is not yet
  recorded locally.

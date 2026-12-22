# M4: Learner model and diagnosis

## What this module does

M4 turns saved Practice attempts into a deterministic learner model. It stores concept
prerequisites and typical wrong-answer patterns in local content, updates a mastery
estimate for each concept using Bayesian Knowledge Tracing (BKT), and matches wrong
answers to E1-E4 error hypotheses. When a learner is stuck, a pure stepwise diagnosis
selects one skill to probe at a time, requires two cumulative wrong probes before
naming a gap whose prerequisites are already mastered, and stops after six questions
with an explicit inconclusive result. A fixed suite of twenty synthetic scenarios
compares this diagnosis with a simpler mastery-only baseline; it is algorithm evidence,
not proof that real learners improve.

## How it works

```mermaid
flowchart LR
    CONTENT["content/derivatives.json v2\n12 concepts + E1-E4 templates"] --> VALIDATE["T1 validate catalog\nIDs, refs, duplicates, DAG cycles, templates"]
    VALIDATE --> GRAPH["ConceptGraph\nprerequisites for diagnosis"]
    VALIDATE --> CATALOG["ExerciseCatalog\nM3 exercises + templates"]
    ATTEMPT["Practice submission"] --> GRADE["M2 numerical grade"]
    GRADE --> BKT["T2 BKT update\ntransaction: attempt + mastery + event"]
    GRADE --> CLASSIFY["T3 classify Incorrect\nonly matching E1-E4 hypotheses"]
    ATTEMPT --> ERRIDS[("attempts.error_ids\nJSON IDs or NULL")]
    CLASSIFY --> ERRIDS
    BKT --> MASTERY[("mastery / mastery_events")]
    GRAPH --> DIAG["T4 stepwise diagnose\nNextProbe | Gap | Inconclusive"]
    MASTERY --> DIAG
    CLASSIFY --> DIAG
    PROBES["Explicit probe_history\nProbeRecord outcomes"] --> DIAG
    DIAG --> NEXT["NextProbe: caller asks one skill\napplies T2 BKT + appends outcome"]
    NEXT --> DIAG
    EVAL["T5 eval/m4\n20 hand-labeled scenarios"] --> DIAG
    EVAL --> BASE["Prerequisite-only baseline\nstart at startingConceptId"]
    BASE --> METRICS["Per-case JSON/MD + aggregates"]
    DIAG --> METRICS
```

The catalog is validated before any content is served. Each concept has direct
prerequisites and retrieval keywords, and each exercise keeps its M3 single-skill
`conceptId` plus internal E1-E4 `errorTemplates`; the templates are never serialized to
the React UI. Practice grading remains M2's numerical checker. When an attempt is
eligible (`Verified` becomes Correct; `Incorrect` becomes Incorrect), the attempt row,
current mastery row and `bkt-v1` mastery event are written in one SQLite transaction.
Wrong attempts are compared numerically with every template using M2's seeded sampler
and tolerance; every distinct match is stored as a stable JSON error-ID array and no
match is stored as SQL `NULL`. Diagnosis is a pure function over the prerequisite
graph, mastery map, hypotheses and explicit session probe history. The caller asks the
returned concept as a one-skill question, applies BKT after the response, appends the
`ProbeRecord`, and calls diagnosis again. The T5 harness drives both M4 and a
prerequisite-only baseline with the same scripted per-concept outcome queues and emits
reproducible per-case and aggregate evidence.

## Main files

| Path | Purpose |
| --- | --- |
| `content/derivatives.json` | Schema v2 derivative catalog: 12 concepts with prerequisites/keywords and four M3 exercises with internal E1-E4 templates |
| `crates/tutor-core/src/practice.rs` | T1 catalog parsing/validation and template normalization; T3 persists `error_ids` in the attempt transaction; templates skip UI serialization |
| `crates/tutor-core/src/lib.rs` | Exports M4 mastery, classification, diagnosis and practice APIs |
| `crates/tutor-core/src/mastery.rs` | T2 pure deterministic BKT calculations, approved defaults, `bkt-v1`, hint/Unverified/threshold rules and typed errors |
| `crates/tutor-core/src/db.rs` | T2 typed connection helper for atomic attempt/mastery/event transactions |
| `crates/tutor-core/src/math.rs` | M2 shared seeded sampler/tolerance plus T3 expression-to-expression numerical equivalence |
| `crates/tutor-core/src/classify.rs` | T3 E1-E4 `ErrorHypothesis`/`classify_error` over Incorrect attempts and stable error-ID serialization |
| `crates/tutor-core/src/diagnose.rs` | T4 pure stepwise `diagnose`, `ConceptGraph`, `ProbeRecord`, `Diagnosis` and six-probe contract |
| `crates/tutor-core/tests/practice_catalog.rs` | T1 schema/graph/template validation and M3 preservation tests |
| `crates/tutor-core/tests/practice_mastery.rs` | T2 hand-computed BKT, hint/Unverified, atomic rollback, reopen and legacy M3 tests |
| `crates/tutor-core/tests/error_classification.rs` | T3 single/multiple/Unknown, equivalent-form, domain, Unverified and persistence/reopen tests |
| `crates/tutor-core/tests/diagnosis.rs` | T4 ordering, cumulative evidence, threshold/tie, recursive descent, budget, BKT-updated mastery and repeatability tests |
| `eval/m4/scenarios.json` | Exactly 20 deterministic synthetic scenarios with explicit `startingConceptId` and hand-authored expected labels |
| `eval/m4/harness.rs` | Deterministic Rust T5 runner: scenario validation, scripted outcome queues, BKT updates, baseline, metrics and Markdown renderer |
| `eval/m4/evidence.json`, `eval/m4/evidence.md` | Reproducible per-case and aggregate evaluation evidence |
| `crates/tutor-core/examples/m4_eval.rs` | Command-line entry point to generate or `--check` the T5 evidence |
| `crates/tutor-core/tests/m4_evaluation.rs` | T5 exactly-20, baseline, queue/BKT, fixture-error and determinism tests |
| `src-tauri/src/commands.rs` | Thin Practice commands plus regression proving `errorTemplates` is absent from the UI payload |
| `docs/modules/M4/design.md`, `design-approval.md`, `test-plan.md`, `test-report.md` | Approved design/decisions, QA plan and execution evidence |
| `docs/modules/M4/t1-handoff.md` … `t5-handoff.md`, `review-t1.md` … `review-t4.md` | Durable task handoffs and independent review records |
| `docs/modules/M4/walkthrough.md` | This English Owner-facing explanation |

## Technical decisions

- **Extend content schema rather than hardcode concepts.** Schema v2 puts prerequisites,
  keywords, exercise concept links and E1-E4 templates in reviewed JSON validated before
  serving; alternative code constants would be harder to review and change. T1 rejects
  duplicates, unknown references, invalid error IDs, mismatched error/concept links,
  malformed template expressions and cycles. The four M3 exercises and all their
  existing fields remain valid.
- **Keep templates internal to Rust.** `PracticeExercise.error_templates` is marked
  `#[serde(skip_serializing)]` after review finding M4-T1-R01, so the Tauri
  exercise-list payload omits the typical wrong answers while core classification
  retains them. A separate UI DTO would also work but was larger.
- **Pure BKT with approved, uncalibrated defaults.** `BktParameters` centralizes prior
  `0.3`, learn `0.15`, guess `0.2`, slip `0.1`, inclusive threshold `0.95` and
  `bkt-v1`. Unhinted correct/incorrect uses the observation posterior then learning;
  hinted-correct applies only learning; hinted-incorrect uses the incorrect update and
  preserves the hint level; Unverified creates no event. Invalid values are rejected
  with `MasteryError` rather than silently clamped.
- **One transaction and no legacy backfill.** An attempt, mastery upsert and mastery
  event share one SQLite transaction (rollback via trigger leaves no partial rows).
  Existing M3 attempts stay untouched with no invented hint/error/mastery data; a first
  new eligible M4 attempt uses configured prior `0.3`.
- **Expression equivalence is not derivative checking.** T3 adds
  `check_expression_equivalence` in M2's module, reusing the seeded sample generator,
  distinct inner-point counting, grammar and `1e-6`/`1e-6` tolerance. Calling derivative
  checking would compare a derivative to a derivative and answer the wrong question.
  Only `Incorrect` attempts are classified; all distinct matches are kept in stable
  `(error_id, concept_id)` order; unknown/no match persists as SQL `NULL`.
- **Stepwise pure diagnosis instead of a hidden state machine.** After the Owner
  approved the T4 contract, `diagnose` returns `NextProbe`, `Gap` or `Inconclusive` with
  full explicit history. Hypotheses keep T3 priority; two cumulative Incorrect probes
  are required for any Gap; Correct does not erase earlier Incorrect; every probe
  including Unverified consumes one of six budget slots; a Gap requires all direct
  prerequisites `>= 0.95`; otherwise descent chooses the lowest-mastery prerequisite
  with concept-ID tie break and missing mastery `0.3`. This keeps M5/M6/baseline callers
  in control of question content and BKT persistence.
- **Hand-labeled scenarios and an explicit baseline.** Expected labels in
  `eval/m4/scenarios.json` were authored by hand, never generated from code. The
  baseline starts at each case's `startingConceptId` (original exercise concept) and
  ignores hypotheses, while sharing outcome queues, BKT updates, budget and gap rules.
  This isolates the value of error-hypothesis prioritization; trade-offs are documented
  in the test report. A dependency-free Rust example (no new crate/dependency, no
  network or model) emits stable JSON/Markdown evidence and supports `--check`.
- **No UI, session machine, hints, RAG or LLM in M4.** M4 ends at deterministic core
  model/diagnosis/evaluation; M5 owns question content, hints and tutoring state.
  M4 exercises exist for four of twelve concepts, so M5 content expansion is required
  before interactive diagnosis for all concepts.

## How to run and verify

Set the D-drive toolchain environment from
[M1 environment](../M1/environment.md) in a PowerShell shell, then run from the
repository root:

```powershell
$env:CARGO_HOME = 'D:\DevTools\Rust\cargo'
$env:RUSTUP_HOME = 'D:\DevTools\Rust\rustup'
$env:NPM_CONFIG_CACHE = 'D:\DevTools\Caches\npm'
$env:TEMP = 'D:\DevTools\Temp'
$env:TMP = 'D:\DevTools\Temp'
$env:PATH = 'D:\DevTools\Rust\cargo\bin;' + $env:PATH

cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
npm run lint
npm run typecheck
npm run build
npm test
```

Expected at M4 T5 QA time: all commands exit 0; `cargo test` runs **130 tests**
(desktop 8; `tutor-core` unit 34; diagnosis 8; error_classification 8; llm_mock 21;
m4_evaluation 5; math_checker 7; math_decomposition 9; math_normalization 8;
math_review_regressions 2; practice_catalog 9; practice_core 5; practice_mastery 6)
with 0 failures; `npm test` runs 71 tests in 8 files; Vite build has only the existing
chunk-size advisory. Reproduce or verify the T5 scenario evidence:

```powershell
cargo test --locked -p tutor-core --test m4_evaluation          # 5 passed
cargo run --locked -p tutor-core --example m4_eval               # writes eval/m4/evidence.{json,md}
cargo run --locked -p tutor-core --example m4_eval -- --check    # "eval/m4 evidence is up to date (20 scenarios)"
```

Focused task commands:

```powershell
cargo test --locked -p tutor-core --test practice_catalog        # 9 passed
cargo test --locked -p tutor-core --lib mastery::tests           # 5 passed
cargo test --locked -p tutor-core --test practice_mastery        # 6 passed
cargo test --locked -p tutor-core --test error_classification    # 8 passed
cargo test --locked -p tutor-core --test diagnosis               # 8 passed
cargo test --locked -p ai-math-tutor-desktop                     # 8 passed
```

Measured T5 output is recorded in [test-report.md](test-report.md) and
[`eval/m4/evidence.md`](../../../eval/m4/evidence.md). On the 20 synthetic cases:
M4 exact gap `15/17` (88.2%), exact outcome `18/20` (90.0%), mean probes `3.90/20`,
inconclusive `5/20` (25.0%); baseline exact gap `9/17` (52.9%), exact outcome `11/20`
(55.0%), mean probes `3.45/20`, inconclusive `4/20` (20.0%). Baseline wins S10 and
S17; M4 matches more hand-authored labels in this set while baseline uses fewer mean
probes. These are synthetic algorithm measurements, not learner outcomes.

## Limits and remaining issues

- BKT parameters are uncalibrated initial assumptions; mastery numbers are model
  estimates, not validated measures of real learner ability.
- `Verified` in M2/M3 remains numerical evidence on 20 seeded points, not symbolic
  proof; tolerances `1e-6` absolute/relative remain uncalibrated.
- T5 scenarios are hand-made and scripted; they test deterministic decision behavior,
  not real learners, and do not establish that M4 improves learning. The baseline wins
  two scenarios and uses fewer mean probes overall; no general superiority claim is
  made.
- T4 returns concept IDs only. M5 must provide one-skill question content; the current
  catalog covers 4 of 12 concepts, so expanding probe content is required before
  interactive diagnosis across the full graph.
- M4 did not add UI, session state machine, hints, retrieval/RAG, LLM calls or a schema
  migration; those remain later modules. Native desktop UI checks for M4 are not
  applicable/NOT RUN; the existing M3 UI still works with M4's additive core changes.
- M4 is in `REVIEW` on `feat/m4-learner-model`; independent Codex review and
  Owner/Tech Lead sign-off are still required. M4 is not merged and not `DONE`.

## Possible interview questions

1. **What does BKT estimate, and why are the numbers not real ability?**
   BKT tracks a probability that the learner knows a skill, updating it from correct or
   incorrect observations and a learning transition. The defaults (`prior 0.3`, `learn
   0.15`, `guess 0.2`, `slip 0.1`, threshold `0.95`) are initial, uncalibrated
   assumptions. They make the algorithm deterministic and explainable, but would need
   real learner validation before being treated as ability estimates.

2. **Why only classify `Incorrect` attempts, and why is a hypothesis not a diagnosis?**
   A verified answer is not an error pattern, and an unverified or malformed answer
   cannot be compared reliably. For an incorrect answer we compare it numerically with
   known wrong-answer templates; matching one or more templates proposes E1-E4
   hypotheses. A single wrong answer is only a clue, so diagnosis must collect probe
   evidence before naming a gap.

3. **Why not use the derivative checker to compare an answer with a template?**
   `check_derivative` compares an answer with the derivative of an exercise function.
   Comparing two answer expressions numerically needs a separate equivalence function
   that reuses M2's seeded sample points, grammar and tolerance. The shared historical
   expression-equivalence helper does that directly and requires at least eight distinct
   valid interior samples so an all-undefined template cannot match vacuously.

4. **How does stepwise diagnosis decide which skill to probe next?**
   It starts from the first error-hypothesis concept in T3 `(error_id, concept_id)` order
   and keeps that branch until a Gap or budget exhaustion. It asks that concept until
   there are two cumulative Incorrect outcomes (Correct does not erase one; Unverified
   only uses a question slot). A candidate becomes a Gap only if every direct
   prerequisite has mastery `>= 0.95`; otherwise it descends to the lowest-mastery
   prerequisite below `0.95`, breaking ties by concept ID and using prior `0.3` when
   mastery is missing. After six completed probes without a Gap it returns
   `Inconclusive(BudgetExhausted)`.

5. **What did the 20-scenario comparison actually show?**
   On hand-authored synthetic scenarios driven by the same scripted outcomes and BKT
   updates, M4 matched 15/17 expected Gap labels and 18/20 exact outcomes versus 9/17
   and 11/20 for the mastery-only baseline, while baseline used fewer mean probes (3.45
   vs 3.90) and won S10/S17 where the hypothesis was wrong or the starting concept was
   the true gap. The honest conclusion is that hypothesis priority helps on these
   synthetic cases but can waste probes on a wrong hypothesis; the small synthetic set
   is not evidence of real learner improvement.

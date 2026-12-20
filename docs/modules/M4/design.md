# M4 Learner model and diagnosis

Status: proposed. Tech Lead approval is required before BUILD.
Author: Codex, Architect and Reviewer.
Branch: `feat/m4-learner-model`.
Sources: [AI Tutor specification](../../spec/AI_TUTOR_SPEC.md), sections 5, 6, 11, 13, 14 and 15; [AGENTS.md](../../../AGENTS.md).

## 1. Goal and scope

M4 turns saved M3 attempts into a deterministic learner model. It loads a prerequisite graph, updates Bayesian Knowledge Tracing (BKT) mastery, classifies likely E1–E4 errors from exercise templates, and selects diagnostic probes. Rust remains responsible for all state and diagnosis decisions. This is an applied AI system component with explicit evaluation evidence, not model training.

M4 does not add LLM hints, the tutoring state machine, retrieval, or new UI. M5 owns tutoring and hints. M6 owns RAG. A small local evaluation corpus and report are part of M4 so its algorithm can be discussed with measured evidence.

## 2. Acceptance criteria

| ID | Observable result | Evidence |
| --- | --- | --- |
| M4-AC1 | The local concept graph validates IDs, references and acyclicity. | Graph tests for valid, missing-reference, duplicate-ID and cycle inputs. |
| M4-AC2 | Each eligible attempt updates BKT with configured parameters and records an event. | Deterministic unit tests for correct, incorrect, hinted-correct and Unverified outcomes, including transaction rollback. |
| M4-AC3 | Error classification returns all matching E1–E4 hypotheses, or Unknown. | Tests against template answers, including multiple matches and no match. One wrong response alone must not be treated as a confirmed misconception. |
| M4-AC4 | Diagnosis selects probes using error hypotheses and prerequisite mastery, then returns a gap or Inconclusive within six probes. | Focused ordering/budget tests and the fixed scenario suite. |
| M4-AC5 | The learner model is evaluated against a reproducible baseline. | Twenty labeled scenarios with per-case evidence and aggregate exact-gap accuracy, probe count and inconclusive rate compared with prerequisite-only traversal. |

## 3. Data model and migration

Extend the validated derivative content schema to add concept prerequisites and keywords, exercise skill/concept linkage, and exercise-specific typical incorrect-answer templates for E1–E4. Keep the four M3 exercises valid and add enough concepts/templates to cover the specified derivative prerequisite map. Reject unknown concepts, duplicate links, invalid error IDs, malformed template expressions and graph cycles before serving content.

Use the existing `mastery` and `mastery_events` tables. Define `param_version` as a stable value such as `bkt-v1`. A single database transaction must insert the attempt, write the current mastery probability, and append a mastery event for every concept updated by that attempt. A rollback leaves none of those writes behind. Do not create a mastery event for an Unverified attempt.

For a first eligible attempt, use the configured prior as the previous mastery. Store the posterior after the observation and learning transition in both the mastery row and event. Existing M3 attempts are valid history. Migration/backfill behavior for attempts predating M4 must be deterministic and covered by tests. Do not silently assign old attempts an incorrect hint level or error hypothesis.

## 4. Proposed core interfaces

Add focused modules under `crates/tutor-core/src`, for example `graph.rs`, `mastery.rs`, `classify.rs` and `diagnose.rs`. Keep public interfaces small and reuse M2 verdict evidence, M3 catalog types and the existing DB transaction boundary.

```text
ConceptGraph::load(concepts) -> Result<ConceptGraph, GraphError>
update_mastery(prior, observation, parameters) -> MasteryUpdate
classify_error(template_set, exercise, attempt) -> Vec<ErrorHypothesis>
diagnose(graph, mastery, error_hypotheses, probe_history, budget=6) -> Diagnosis

Observation = Correct | Incorrect
Diagnosis = Gap { concept_id, probes } | Inconclusive { probes, reason }
```

The database path owns persistence. Pure calculation functions accept explicit values and return results without hidden clock, random or global configuration. Error templates compare the saved response with the known incorrect method using M2's numeric checking policy on the exercise's fixed interval and seed.

## 5. BKT and hint rules

Use the spec defaults in versioned configuration: prior (P(L_0)=0.3), learn (P(T)=0.15), guess (P(G)=0.2), slip (P(S)=0.1), and mastery threshold (0.95). Keep parameters centralized and attach their version to each mastery event.

- Unverified leaves mastery unchanged and creates no mastery event.
- An unhinted correct or incorrect response uses the standard BKT observation posterior, then applies the learning transition.
- A correct answer after a hint applies only the learning transition to the prior. It does not apply a correct-observation likelihood.
- A hinted incorrect answer uses the incorrect observation update unless the approved spec says otherwise. Preserve the hint level on the attempt.
- Clamp only through mathematically valid probability updates; reject invalid configuration rather than silently repairing it.

Tests must verify numerical results against hand-computed fixtures and bounds. Threshold comparison is inclusive at (0.95). These BKT parameters are initial assumptions and are not calibrated. Do not claim they estimate real learner ability until validation data exists.

## 6. Error hypotheses and diagnosis

E1 is a missing inner derivative, E2 is a product or quotient rule error, E3 is a trigonometric sign error, and E4 is a power rule error. Each exercise template lists typical incorrect expressions. Compare the learner's saved expression to every template for that exercise. Return every match. Return Unknown when none match. These are hypotheses, never a diagnosis from a single answer.

Diagnosis order:

1. Order candidate concepts implicated by the error hypotheses first.
2. Within prerequisite candidates, inspect the direct prerequisites and select the lowest mastery probability first.
3. Each probe measures exactly one skill. Two incorrect probes for one concept establish a candidate gap.
4. Descend through the graph until a gap is found whose direct prerequisites meet the mastery threshold.
5. Stop at six questions and return Inconclusive if there is no clear gap.

Keep probe history explicit and deterministic. An Unverified response does not count as a correct or incorrect probe. Test ties with a stable concept-ID ordering so reruns produce the same probe sequence.

## 7. Evaluation plan for AI engineering evidence

Add `eval/m4/scenarios.json` with exactly twenty labeled synthetic scenarios. Each case records the graph, prior mastery, error hypotheses, probe outcomes and expected gap or Inconclusive result. Keep development fixtures separate from any later held-out evaluation set. These scenarios evaluate algorithm behavior; they do not establish learner improvement.

Run two algorithms on identical cases:

- **M4 model:** prioritize error hypotheses, then prerequisite mastery, with the six-probe budget.
- **Baseline:** traverse prerequisites using mastery only, without error classification.

Record for each scenario the expected and predicted gap, exact match, probe sequence and count, and whether the run was inconclusive. Aggregate exact-gap accuracy, mean probes, and inconclusive rate for both algorithms. The report must state denominator and output evidence, and must not invent a claim that M4 beats baseline. If the small synthetic set produces no improvement, report that result and discuss the limitation.

Prefer a dependency-free deterministic Rust harness that emits stable JSON/Markdown evidence. Add Python only if the existing Rust test/report path cannot cleanly produce the required comparison. Do not add a model or call Ollama for M4 evaluation.

## 8. Task breakdown

| Task | Deliverable | Verification |
| --- | --- | --- |
| T1 | Content schema extension and prerequisite graph validation | Catalog tests preserve M3 content and reject bad references/cycles. |
| T2 | BKT calculation and atomic attempt/mastery/event persistence | Hand-computed tests, hint/Unverified tests, reopen and rollback tests. |
| T3 | E1–E4 template classification | Single/multiple/Unknown hypothesis tests and M2 numeric comparison cases. |
| T4 | Bounded prerequisite diagnosis | Ordering, tie, two-probe gap, mastered-prerequisite and six-question exhaustion tests. |
| T5 | Scenario comparison, QA and documentation | Twenty case evidence log, baseline metrics, test report, seven-section English walkthrough. |

Each task is a focused English Conventional Commit. Run the six required workspace gates before every push. Deterministic tests do not use Ollama or network access.

## 9. Risks and decisions

- **BKT defaults are uncalibrated.** Use them as versioned starting parameters and label output as an estimate.
- **Synthetic scenarios can overstate quality.** Publish per-case evidence, use a separate held-out set in a later evaluation step, and make no learner-outcome claims.
- **Legacy M3 attempts have no mastery event.** Preserve them. Apply a documented deterministic bootstrap rule or leave mastery at the prior until new eligible evidence arrives. The Developer must not invent historical hint values.
- **Multiple matches are possible.** Retain all hypotheses and let diagnosis prioritize them; do not force one label.
- **Spec tie-breaking details are incomplete.** This design proposes stable concept-ID order after equal mastery and requires Tech Lead approval.

Required Tech Lead review covers the content schema extension, the hinted-incorrect BKT rule, legacy attempt bootstrap behavior, and deterministic tie-breaking. Any change to BKT parameters or diagnosis limits requires a design revision.

## 10. References

- [AI Tutor specification](../../spec/AI_TUTOR_SPEC.md), sections 5–7, 11, 13–15.
- [M3 Practice design](../M3/design.md).
- [M3 attempt persistence and test evidence](../M3/test-report.md).

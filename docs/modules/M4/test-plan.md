# M4: learner model test plan

Status: active spec- and design-derived QA plan; execution evidence belongs in `test-report.md`.
Author: QA, DeepSeek V4.1 Flash 1214 (OpenCode).
Branch: `feat/m4-learner-model`.
Sources: [AI Tutor specification](../../spec/AI_TUTOR_SPEC.md) sections 5, 6, 11, 13, 14 and 15;
[AGENTS.md](../../../AGENTS.md); approved [design](design.md) at `186fb8b`;
[design approval](design-approval.md); T1 approval at `072afec` in
[review-t1.md](review-t1.md); M3 test evidence.

This plan is written from the approved specification and design, not from the
implementation. It covers deterministic Rust/model logic and local SQLite persistence.
M4 does not call Ollama or the network and does not add UI, hints, retrieval or LLM work.
T2/T3/T4/T5 implementation and execution evidence are recorded in their task handoffs
and `test-report.md`; M4 is in `REVIEW` pending review and sign-off.

## 1. Test classification and commands

| Category | Scope | External dependency | Gate |
| --- | --- | --- | --- |
| Deterministic `tutor-core` unit/integration tests | Catalog/prerequisite validation, BKT math and hints, threshold, typed errors, attempt/mastery/event transactions, legacy rows, reopen, rollback | None; temporary databases only | Mandatory |
| Tauri boundary tests | Practice commands and UI payload serialization (T1 remediation regression) | Temporary local SQLite file | Mandatory |
| Workspace quality gates | Rust formatting, clippy, workspace tests, frontend lint/typecheck/build, frontend tests | No live model | Mandatory before every push |
| Static boundary review | Core owns BKT, classification and diagnosis decisions; no Tauri/UI dependency; no runtime `unwrap()`/`expect()`; no Ollama/network in M4 code | None | Mandatory |
| Evaluation harness (T5) | Twenty labeled scenarios, two algorithms, per-case JSON/Markdown evidence and aggregate metrics | None; deterministic Rust preferred | Mandatory for M4-AC5 |
| Documentation review | Test plan/report, English walkthrough with seven sections, accurate limits and no learner-outcome overclaims | None | Mandatory for T5 |

Commands to run for each completed feature and for final QA:

```powershell
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
npm run lint
npm run typecheck
npm run build
npm test
```

Set the D-drive toolchain paths from [M1 environment](../M1/environment.md) in each
build shell. Focused commands may be used during development but do not replace the
full gates.

## 2. Acceptance criteria and verification matrix

### M4-AC1 (T1) — content schema and prerequisite graph validation

- **Type:** Deterministic catalog tests plus Tauri boundary serialization test.
- **Planned checks (implemented and approved at T1):**
  1. Schema version 2 preserves all four M3 exercises (IDs, forms, functions, variables,
     outer variable, intervals, seeds, allowed functions) and covers the derivative
     prerequisite graph (12 concepts with prerequisites and keywords).
  2. Reject invalid/duplicate IDs, unknown prerequisite/concept references, duplicate
     prerequisite/keyword links, empty keywords, prerequisite cycles including
     self-cycles, invalid E1-E4 IDs, mismatched error-concept links, malformed or
     disallowed template expressions, duplicate normalized template links, empty template
     lists, missing schema fields and unsupported catalog versions.
  3. Error templates remain available in the core catalog for classification but are
     absent from the serialized Tauri exercise-list payload sent to React (M4-T1-R01).

### M4-AC2 (T2) — BKT calculation and atomic attempt/mastery/event persistence

- **Type:** Deterministic pure BKT unit tests and temporary-SQLite integration tests.
- **Approved configuration and rules:**
  - Centralized versioned configuration `bkt-v1`: prior `P(L0) = 0.3`, learn
    `P(T) = 0.15`, guess `P(G) = 0.2`, slip `P(S) = 0.1`, mastery threshold `0.95`.
  - These values are initial uncalibrated assumptions, not claims of real learner
    ability.
  - Unhinted correct/incorrect: standard BKT observation posterior followed by the
    learning transition `P(Lnext) = P(L|obs) + (1 - P(L|obs)) * learn`.
  - Hinted correct (`hint_level > 0`): learning transition applied to prior only; no
    correct-observation likelihood.
  - Hinted incorrect (`hint_level > 0`): incorrect-observation posterior followed by the
    learning transition; preserve the hint level on the attempt row.
  - Unverified: persist the attempt (if submitted through Practice) but leave mastery
    unchanged and create no mastery event.
  - Threshold comparison is inclusive at `0.95` (`>=`).
  - Invalid parameter/probability configuration is rejected with a typed error; no
    silent clamping/repair of invalid input.
- **Planned checks:**
  1. Hand-computed BKT fixtures: from prior `0.3`, unhinted correct yields observation
     posterior `27/41` and learning-transition posterior `291/410`
     (~`0.7097560975609756`); unhinted incorrect yields observation posterior `3/59`
     and learning-transition posterior `57/295` (~`0.19322033898305084`).
  2. Hinted-correct from prior `0.3` yields `0.3 + 0.7 * 0.15 = 0.405` with no
     correct-observation likelihood; hinted-incorrect yields the standard incorrect
     update result; both preserve the submitted `hint_level` on the attempt row.
  3. Sequential updates for the same concept use the stored mastery probability as the
     next prior; a first eligible attempt for a concept with no mastery row uses the
     configured prior `0.3`.
  4. Unverified attempts leave existing mastery unchanged and create no mastery event;
     on a fresh database an Unverified attempt leaves mastery/events empty.
  5. Threshold boundary tests: `0.95` is mastered, just below `0.95` is not, and values
     around `0`/`1` behave; invalid threshold/probability is rejected.
  6. Invalid configuration tests cover non-finite and out-of-range `prior`, `learn`,
     `guess`, `slip`, `threshold`, invalid `prior` argument and degenerate
     zero-denominator updates; each returns a typed `MasteryError` without clamping.
  7. Eligible submission inserts one `attempts` row (`hint_level` preserved,
     `error_ids = NULL` because T3 classification is not implemented), one mastery row
     with the posterior probability, and one `mastery_events` row
     (`attempt_id`, `concept_id`, `prior`, `posterior`, `param_version = "bkt-v1"`) in a
     single SQLite transaction.
  8. Transaction rollback test: force a failure after attempt/mastery writes (for
     example a SQLite trigger aborting `mastery_events` insert) and prove attempts,
     mastery and mastery_events are unchanged (zero partial rows on a fresh database;
     prior rows unchanged when one already exists), then remove the fault and verify the
     transaction succeeds.
  9. Reopen test: close and reopen the SQLite file and confirm attempts, mastery,
     mastery_events and `param_version` survive; a subsequent eligible attempt uses the
     reopened mastery prior.
  10. Legacy M3 history test: pre-existing M3 attempt rows without mastery rows/events
      remain untouched (verdict, answer, exercise snapshot, hint level and `error_ids`
      unchanged); no backfill event is invented; the first new eligible M4 attempt starts
      from configured prior `0.3` and records an event only for itself.
  11. Production M4 code uses no `.unwrap()`/`.expect()` on runtime input and keeps BKT
      pure/deterministic without hidden clock, random or global state.

### M4-AC3 (T3, planned) — E1-E4 template classification

- **Type:** Deterministic classification tests using M2 numerical policy.
- **Planned checks:**
  1. Return all matching E1-E4 hypotheses for an exercise's saved response; multiple
     matches are retained; no match returns Unknown.
  2. Compare saved response against templates on the exercise's fixed interval and seed
     with M2's numeric tolerance policy; malformed/unverified responses do not create
     hypotheses.
  3. A single wrong answer is a hypothesis, never a confirmed misconception; T3 does
     not update mastery directly outside the attempt transaction rules.
  4. Tests cover direct, product, quotient and composition templates, including
     alternative equivalent expressions and template expressions with allowed functions.

### M4-AC4 (T4, planned) — bounded prerequisite diagnosis

- **Type:** Deterministic stepwise diagnosis tests and fixed scenario fixtures.
- **Approved interface:** `diagnose(graph, mastery, error_hypotheses, probe_history)` returns
  `NextProbe { concept_id, probes }`, `Gap { concept_id, probes }`, or
  `Inconclusive { probes, reason }`. `ProbeRecord` contains `concept_id` and
  `Correct | Incorrect | Unverified`; history is only this diagnostic session and is
  returned in full. Caller applies BKT after each response and invokes diagnosis again.
- **Planned checks:**
  1. Empty hypotheses return `Inconclusive(NoHypotheses)` without selecting a new probe.
  2. Hypothesis concepts follow stable T3 `(error_id, concept_id)` ordering; the first
     branch keeps priority until Gap or budget exhaustion.
  3. A concept needs two cumulative Incorrect probe outcomes to be a Gap candidate;
     Correct does not reset prior Incorrect evidence. Unverified adds no evidence but
     consumes one of six questions.
  4. A candidate is returned as Gap only when every direct prerequisite has mastery
     `>= 0.95`. Otherwise descend to the lowest-mastery direct prerequisite below `0.95`,
     breaking ties by concept ID; missing mastery is `0.3`. Apply the same two-Incorrect
     rule recursively to prerequisites.
  5. With fewer than six completed probes, return exactly one `NextProbe`; after six
     completed probes without a Gap, return `Inconclusive(BudgetExhausted)`. The caller
     updates mastery with T2 BKT after each answer and passes the updated map on the next
     call.
  6. Repeated calls with the same graph, mastery, hypotheses and history produce the
     same result; no hidden state or invented outcomes.

### M4-AC5 (T5, planned) — scenario evaluation against baseline

- **Type:** Reproducible harness over exactly twenty labeled synthetic scenarios.
- **Planned checks:**
  1. `eval/m4/scenarios.json` contains exactly twenty cases with graph, prior mastery,
     hypotheses, probe outcomes and expected Gap/Inconclusive; development fixtures stay
     separate from any later held-out set.
  2. Drive the same stepwise API for the M4 model (hypothesis-prioritized) and
     prerequisite-only baseline on identical cases. After each scripted outcome, apply
     the T2 BKT update and pass updated mastery plus appended probe history to the next
     call.
  3. Emit per-case expected/predicted gap, exact match, probe sequence/count and
     inconclusive flag; aggregate exact-gap accuracy with denominator, mean probes and
     inconclusive rate for both algorithms.
  4. Report measured numbers without inventing claims that M4 beats baseline, and state
     that synthetic scenarios do not prove learner improvement.

## 3. Mandatory failure-path matrix

| ID | Failure scenario | Trigger | Expected |
| --- | --- | --- | --- |
| M4-FP-01 | Invalid content/graph or leaked templates | Invalid schema/refs/cycles/error IDs/templates; Tauri list serialization | Typed `CatalogError`; built-in content fails closed; UI payload has no `errorTemplates` while core retains them |
| M4-FP-02 | Invalid BKT configuration/probability | Non-finite/out-of-range parameter, invalid prior, zero-denominator update | Typed `MasteryError`; no silent clamp/repair; no partial attempt/mastery/event persistence |
| M4-FP-03 | Unverified attempt mutates mastery | Malformed answer submitted on fresh or existing mastery | Attempt saved per Practice contract; mastery unchanged; zero new `mastery_events`; fresh DB stays without mastery row |
| M4-FP-04 | Hinted-correct gets observation likelihood | Correct answer with `hint_level > 0` | Only learning transition from prior; NOT standard correct posterior; hint level stored on attempt |
| M4-FP-05 | Hinted-incorrect ignores observation or loses hint | Incorrect answer with `hint_level > 0` | Standard incorrect-observation update + learning transition; hint level stored on attempt |
| M4-FP-06 | Legacy M3 history altered/backfilled | Existing attempts rows with no mastery rows/events | Attempts unchanged; no synthesized events/error hypotheses/hint changes; mastery starts at prior only on new eligible attempt |
| M4-FP-07 | Partial transaction on failure | Trigger aborts `mastery_events` insert after attempt/mastery write | Rollback leaves attempts/mastery/events at prior counts and values; later unlocked/retry succeeds atomically |
| M4-FP-08 | Persistence lost on reopen | Close/reopen database after eligible and Unverified attempts | Attempts, mastery posterior, events and `bkt-v1` version survive; next prior reads stored mastery |
| M4-FP-09 | Inclusive threshold off-by-one | Probability exactly `0.95` vs just below | `0.95` mastered (`true`), just below not mastered (`false`); invalid probabilities rejected |
| M4-FP-10 | T3 classifier over-confirms or hides matches | Template matches multiple/one/none; malformed answer | Retain all matching hypotheses; Unknown when none; single wrong answer remains hypothesis; no confirmed misconception from one response |
| M4-FP-11 | T4 diagnosis exceeds budget/tie unstable | Ties, mastered/unmastered prerequisites, Unverified probes, six probes exhausted | Stable concept-ID tie break; two incorrect probes required for gap; inclusive threshold; Inconclusive at budget; deterministic sequence |
| M4-FP-12 | T5 evaluation misrepresents results | Twenty synthetic cases including baseline wins/losses | All cases reported with denominator; no invented improvement or learner-outcome claim |

## 4. Evidence required in `docs/modules/M4/test-report.md`

QA must record:

1. Tested commit SHA, branch, UTC timestamp, QA agent, OS and tool versions.
2. Per acceptance criterion `M4-AC1`..`M4-AC5` and failure path `M4-FP-01`..`M4-FP-12`:
   `PASS`, `FAIL` or `NOT RUN`, exact command/steps and actual output.
3. BKT hand calculations and numeric results, hint/verdict outcomes, threshold boundary,
   transaction rollback counts, reopen evidence and legacy-history row evidence.
4. Exact workspace gate commands, exit codes, Rust and frontend test counts, and log
   paths.
5. T5 per-case scenario output and aggregate metrics with explicit denominators and
   baseline comparison.
6. Limitations: uncalibrated parameters (not real ability estimates), `Verified`
   numerical evidence is not symbolic proof, synthetic scenarios do not prove learning
   gains, no live Ollama/network used for M4.
7. Statement that QA report is not independent approval; Codex review and Owner/Tech Lead
   sign-off remain required, and M4 is not `DONE`.

## 5. Definition of Done for M4 QA

- All M4 acceptance criteria and failure paths are `PASS` with actual evidence, or any
  `FAIL` is reported with `ID, severity, steps, expected, actual, commit`.
- All required workspace gates pass on the pushed branch.
- `test-plan.md`, `test-report.md`, English `walkthrough.md` (all seven required
  sections), README/status updates and T5 evaluation artifacts are accurate.
- Independent review by Codex and Owner/Tech Lead sign-off remain required; QA does not
  approve its own implementation, merge, or mark M4 `DONE`.

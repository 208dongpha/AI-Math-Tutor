# M4 T3 handoff: E1-E4 error hypothesis classification

Date: 2026-12-20.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m4-learner-model`.
Base: `53f793f` (`docs(core): approve m4 t2 implementation`), after T2 approval.
Status: T3 complete and ready for Codex review; T4-T5 not started; M4 remains BUILD.

## Scope completed

T3 adds deterministic E1-E4 error hypothesis classification against exercise
`ErrorTemplate`s using M2's existing numerical comparison policy, and persists matched
hypothesis IDs on the attempt without changing the atomic attempt/mastery/event
transaction or legacy history.

- Shared expression equivalence in `crates/tutor-core/src/math.rs`:
  - Added `ExpressionVerdict::{Equivalent, Different, Unverified}` and
    `check_expression_equivalence(expected, actual, context)`.
  - Reuses the M2 seeded sampler (`sample_points`), interior-coordinate rule,
    `within_tolerance` absolute/relative tolerance (`1e-6` each), distinct-coordinate
    counting, `MIN_VALID_SAMPLES = 8` domain threshold and `ParsedExpression` grammar.
  - Expression-to-expression equivalence is computed directly from evaluations, not by
    calling derivative checking. `Equivalent` requires at least eight distinct finite
    expected template points and all in-tolerance finite actual values; a mismatch or
    undefined learner value at a finite template point is `Different`; malformed input
    or fewer than eight valid expected points is `Unverified` (never a vacuous match).
- Classification in `crates/tutor-core/src/classify.rs`:
  - `ErrorHypothesis { error_id, concept_id }` is explicitly a hypothesis, never a
    confirmed misconception.
  - `classify_error(exercise, answers, verdict)` only classifies
    `PracticeVerdict::Incorrect`. `Verified`, `Unverified`, missing and malformed
    expressions return no hypotheses.
  - Direct exercises compare the submitted `answer`; guided product/quotient/composition
    exercises compare the submitted final `result` against every template using the
    exercise's variable, allowed functions, interval, seed and grammar.
  - All distinct matching `(error_id, concept_id)` hypotheses are retained in stable
    `(error_id, concept_id)` ordering; equivalent mathematical forms match numerically.
  - No match (Unknown) is an empty list. `serialize_hypothesis_ids` returns `None` for
    Unknown and a JSON array of unique error IDs in stable order otherwise (for example
    `["E4"]` or `["E1","E2","E3"]`).
- Persistence in `crates/tutor-core/src/practice.rs`:
  - Classification runs before the existing transaction and its serialized IDs are
    inserted in the same attempt insert (`error_ids = NULL` for Unknown/no hypothesis);
    the approved attempt + mastery + mastery_event transaction and BKT logic are
    unchanged.
  - Legacy M3 rows are untouched: no backfill, no error IDs invented for old attempts.
  - Existing `practice_core`/`practice_mastery` tests were updated only where a direct
    incorrect answer `x` now correctly stores the E4 hypothesis; rollback, Unverified,
    legacy and BKT behavior tests still pass unchanged.

## Tests and evidence

New focused tests (`crates/tutor-core/tests/error_classification.rs`, 8 tests; log
`D:\DevTools\Logs\M4-t3-focused-tests.txt`):

1. `classifies_single_template_matches_for_all_four_exercises` — E4 direct, E2 product,
   E2 quotient, E1 composition and JSON `["E4"]` serialization.
2. `retains_all_matching_hypotheses_in_stable_order` — multiple matching templates in
   shuffled order yield deduplicated E1/E2/E3 hypotheses in stable order; repeated
   calls identical; Unknown serializes as `None`.
3. `equivalent_forms_match_numerically_and_no_match_is_unknown` — `x+0`, `1*x`, `x*1`
   match E4; reordered `sin(x) - cos(x)*x` matches E3; unrelated `3*x` returns Unknown.
4. `expression_equivalence_reuses_m2_policy_and_domain_rules` — 20-point equivalent
   matches, tolerance boundary (`x + 1e-7` equivalent, `x + 0.001` different), undefined
   learner at finite template point -> `Different` with `ObservedValue::Undefined`,
   `sqrt(x)` on `[-1,1]` yields exactly 8 valid positive points -> Equivalent, fully
   negative interval -> `Unverified { valid_points: 0 }`.
5. `verified_unverified_and_malformed_inputs_never_produce_hypotheses`.
6. `respects_allowed_functions_and_domain_boundaries` — undefined learner at finite
   template point, exactly 8 valid positive samples, fully out-of-domain template, and
   disallowed `tan(x)` on the product grammar.
7. `persists_hypothesis_ids_with_attempts_and_reopen_preserves_them` — Verified/
   Unverified/Unknown store SQL `NULL`; direct `x` stores `["E4"]`; product `cos(x)`
   stores `["E2"]`; mastery events remain 4 (Unverified creates none); reopen preserves
   all attempt error IDs and mastery/event counts.
8. `persists_multiple_hypothesis_ids_in_stable_order` — custom validated catalog with
   E1/E2/E3 templates all matching `cos(x)` stores `["E1","E2","E3"]` and survives
   reopen.

Focused existing regression runs: `practice_core` 5 passed, `practice_mastery` 6 passed.

Full final workspace gates (log `D:\DevTools\Logs\M4-t3-final-gates-20261220.txt`):

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 117 tests passed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Rust breakdown (117 total, 0 failed): desktop 8; `tutor-core` unit 34; `llm_mock` 21;
`math_checker` 7; `math_decomposition` 9; `math_normalization` 8;
`math_review_regressions` 2; `practice_catalog` 9; `practice_core` 5;
`practice_mastery` 6; `error_classification` 8. Frontend remains 71 tests in 8 files.

## Changed files

- `crates/tutor-core/src/math.rs` — shared seeded expression-equivalence helper and
  `ExpressionVerdict`.
- `crates/tutor-core/src/classify.rs` — new E1-E4 hypothesis classifier and JSON ID
  serialization.
- `crates/tutor-core/src/practice.rs` — persist attempt `error_ids` in existing
  transaction.
- `crates/tutor-core/src/lib.rs` — export classifier and expression-equivalence API.
- `crates/tutor-core/tests/error_classification.rs` — new T3 focused tests.
- `crates/tutor-core/tests/practice_core.rs`, `practice_mastery.rs` — updated expected
  `error_ids` for direct incorrect `x` now E4.
- `docs/modules/M4/test-plan.md` (status note), `t3-handoff.md`, `docs/STATUS.md`.

## Explicitly not in T3 / open notes / next action

- No T4 diagnosis, T5 scenario evaluation/report, UI, LLM, RAG, hints, catalog content
  changes, schema migration, backfill or BKT/mastery logic changes were implemented.
- Hypotheses are not confirmed misconceptions; one wrong answer never constitutes a
  diagnosis. T3 stores only the matched error ID list (JSON array) or SQL `NULL` for
  Unknown; concept details remain available from templates/core classification.
- No known T3 blockers. Review note: guided exercises classify their submitted final
  `result` field against the result-shaped templates; direct exercises classify
  `answer`.
- Next action after Codex T3 review: T4 bounded prerequisite diagnosis using these
  hypotheses and mastery values.

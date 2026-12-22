# M4 T1 handoff: derivative content schema and prerequisite graph

Date: 2026-12-20.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m4-learner-model`.
Starting approval commit: `d204c40` (`docs(core): record m4 design approval`).
Status: T1 complete; review finding M4-T1-R01 fixed and ready for Codex re-review; T2-T5 not started.
Base for remediation: `9ebd240` (`docs(core): record m4 t1 review finding`).

## Scope completed

T1 extends the validated derivative catalog with concept prerequisite and keyword
metadata plus exercise-specific E1-E4 incorrect-answer templates, and validates the
resulting prerequisite DAG before content is served.

- Catalog schema version bumped from `1` to `2`. The extended fields are required, so
  missing `prerequisites`, `keywords` or `errorTemplates` fail JSON parsing; version `1`
  is rejected as an unsupported catalog version.
- `Concept` now carries `prerequisites` (ordered direct prerequisite concept IDs) and
  `keywords` (retrieval keywords).
- `PracticeExercise` keeps `conceptId` as the single skill/concept measured by the
  exercise and now carries `errorTemplates`.
- Each error template has `errorId` (`E1`..`E4`), `conceptId` (the concept implicated
  when the learner response matches) and `expression` (validated through the same M2
  grammar/normalizer for the exercise variable and allowed functions; stored in
  canonical normalized form).
- Error template concept links are checked against the specification mapping:
  E1 -> `chain-rule`; E2 -> `product-rule` or `quotient-rule`;
  E3 -> `trigonometric-derivatives`; E4 -> `power-rule`.

## Derivative prerequisite graph in `content/derivatives.json`

The catalog now contains the 12-concept derivative graph (approximate spec target of
12 concepts), preserving the four M3 concepts and exercises:

| Concept ID | Direct prerequisites | Keywords (examples) |
| --- | --- | --- |
| `algebraic-manipulation` | none | exponents, expanding, factoring, fractions |
| `limits-and-continuity` | `algebraic-manipulation` | limit, continuity, difference quotient |
| `function-composition` | `algebraic-manipulation` | composition, inner function, outer function |
| `derivative-definition` | `limits-and-continuity` | difference quotient, tangent slope, rate of change |
| `power-rule` | `derivative-definition` | power rule, exponent, monomial |
| `sum-and-constant-rules` | `power-rule` | sum rule, constant multiple, linearity |
| `trigonometric-derivatives` | `derivative-definition`, `limits-and-continuity` | sine, cosine, tangent, trigonometric derivative |
| `exponential-logarithmic-derivatives` | `derivative-definition`, `limits-and-continuity` | exponential, natural logarithm, e, ln |
| `product-rule` | `power-rule`, `sum-and-constant-rules` | product rule, differentiate product, two factors |
| `quotient-rule` | `product-rule`, `power-rule` | quotient rule, numerator, denominator |
| `chain-rule` | `power-rule`, `function-composition` | chain rule, inner derivative, composite function |
| `implicit-differentiation` | `chain-rule`, `product-rule` | implicit, dy/dx, related variables |

All four M3 exercises remain valid with unchanged IDs, titles, prompts, forms,
functions, variables, outer variable, intervals, seeds and allowed functions:
`direct-square` (`power-rule`, direct, `x^2`), `product-x-sin-x` (`product-rule`,
product, `x*sin(x)`), `quotient-sin-x-over-x` (`quotient-rule`, quotient, `sin(x)/x`)
and `composition-sin-x-squared` (`chain-rule`, composition with outer `t`, `sin(x^2)`).
They now declare exercise-specific templates covering all four error IDs; for example
`direct-square` has an E4 template `x` (the Owner's counterexample answer) and
`composition-sin-x-squared` has an E1 template `cos(x ^ 2)` (missing inner derivative).

## Validation added

`parse_catalog` now rejects, with typed `CatalogError` variants and stable
`CONTENT_CATALOG_INVALID` code:

- invalid concept/exercise IDs and duplicate concept/exercise IDs (existing behavior);
- empty concept names, empty keyword lists, empty keywords and duplicate keywords
  (case-insensitive within a concept);
- duplicate direct prerequisite links and unknown prerequisite references;
- prerequisite cycles, including self-cycles, via deterministic DFS that returns the
  cycle path (repeated starting concept at the end);
- unknown exercise concept links (existing behavior) and empty exercise template lists;
- invalid error IDs outside `E1`..`E4`, unknown template concept references and
  error/concept category mismatches;
- malformed or disallowed template expressions (same M2 normalization/allowlist rules)
  and duplicate normalized template links for the same error/concept pair.

## Changed files

- `content/derivatives.json` — schema version 2; 12 concepts with prerequisites and
  keywords; E1-E4 templates on the four M3 exercises.
- `crates/tutor-core/src/practice.rs` — `ErrorId`, `ErrorTemplate`, extended `Concept`
  and `PracticeExercise`, typed validation errors, prerequisite graph validation,
  template validation, catalog version 2.
- `crates/tutor-core/src/lib.rs` — export `ErrorId` and `ErrorTemplate`.
- `crates/tutor-core/tests/practice_catalog.rs` — updated content expectations and
  focused deterministic tests for graph coverage, invalid metadata/links, cycles,
  invalid error IDs/references/templates, duplicate normalized templates, required
  schema fields and M3 exercise preservation.
- `crates/tutor-core/src/practice.rs` (remediation) — `PracticeExercise.error_templates`
  marked `#[serde(skip_serializing)]`; core field remains available for Rust-side
  classification.
- `src-tauri/src/commands.rs` (remediation) — boundary regression test
  `practice_exercise_ui_payload_omits_internal_error_templates`.
- `docs/STATUS.md`, `docs/modules/M4/t1-handoff.md` — T1 handoff, remediation state and
  record.

## M4-T1-R01 remediation (2026-12-20)

Codex review record: [review-t1.md](review-t1.md) at base `9ebd240`.
Finding M4-T1-R01 (major): `PracticeExercise.error_templates` serialized through the
Tauri `list_practice_exercises` command into the React payload, exposing internal
typical incorrect-answer patterns.

Fix (smallest serialization change, no new UI DTO):

- `PracticeExercise.error_templates` in `crates/tutor-core/src/practice.rs` now has
  `#[serde(skip_serializing)]`. The public Rust field and core catalog still retain all
  templates for classification; serialization of the exercise list (and attempt
  snapshots) omits `errorTemplates` from the frontend payload. Templates and catalog
  scope are otherwise unchanged.
- Regression test `practice_exercise_ui_payload_omits_internal_error_templates` in
  `src-tauri/src/commands.rs` serializes the real `list_practice_exercises()` result
  with `serde_json`, confirms all four exercise payloads lack `errorTemplates` (and the
  serialized payload text does not contain the key), and confirms
  `built_in_catalog()` still has non-empty templates including `direct-square`'s E4
  `power-rule` template `x`.

Focused remediation tests (log `D:\DevTools\Logs\M4-t1-r01-focused-tests.txt`):

```text
cargo fmt --all -- --check                              exit 0 after formatting
cargo test --locked -p ai-math-tutor-desktop            8 passed, 0 failed
cargo test --locked -p tutor-core --test practice_catalog  9 passed, 0 failed
```

## Tests and gates actually run

Focused test (log `D:\DevTools\Logs\M4-t1-catalog-tests.txt`):

```text
cargo test --locked -p tutor-core --test practice_catalog
running 9 tests
... all 9 passed; 0 failed
```

Full final workspace gates (log `D:\DevTools\Logs\M4-t1-r01-final-gates-20261220.txt`):

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 98 tests passed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Rust breakdown (98 total, 0 failed): desktop 8; `tutor-core` unit 29; `llm_mock` 21;
`math_checker` 7; `math_decomposition` 9; `math_normalization` 8;
`math_review_regressions` 2; `practice_catalog` 9; `practice_core` 5. Frontend remains
71 tests in 8 files.

## Explicitly not in T1 / remaining issues

- No T2 BKT calculation or attempt/mastery/event transaction, no T3 runtime error
  classification, no T4 diagnosis, no T5 scenario evaluation/report, no hint or UI
  changes, and no database schema change were implemented.
- T1 keeps the existing four exercises and single-skill `conceptId` link; it adds
  error-template concept links rather than a separate skill table. T3 can consume
  `ErrorTemplate` directly.
- No known T1 blockers. Review question for Codex: whether the 12-concept derivative
  graph and the per-exercise template set are sufficient for T3/T4 or whether later
  tasks need additional diagnostic exercises.
- Next task: T2 — BKT calculation and atomic attempt/mastery/event persistence per
  `docs/modules/M4/design.md`.

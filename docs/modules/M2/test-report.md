# M2: checker test report

Date: 2026-12-18 (UTC initial QA `2026-12-18T14:12:34Z`; review remediation
`2026-12-18T14:31:02Z`).
QA executor: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA executor for M2.
Tested product code SHA: `26054e3dce14f478ecc9a2e8599e717bb636ed7d` on
`feat/m2-math-checker` for the review remediation recorded in section 5. Sections 1-4
preserve the pre-review baseline evidence at
`b40ea07870a5f1e56b6c1209697261866ba32536`.
Branch: `feat/m2-math-checker`.
Sources: approved [design](design.md) at `eae7722`,
[approval history](design-approval.md), [test plan](test-plan.md) and
[AI Tutor specification](../../spec/AI_TUTOR_SPEC.md) sections 2, 3, 4, 13 and 15.
Environment: Windows 11 Pro 22631, AMD Ryzen 5 4600H, 15.4 GiB RAM, Rust 1.100.1,
Cargo 1.100.1, Node 24.16.0, npm 11.15.0, no live service used by the deterministic
tests.

This report is Developer/QA execution evidence, not independent approval. Codex
independent review and Owner/Tech Lead sign-off remain required; M2 is not `DONE`.

## 1. Acceptance criteria

| ID | Status | Command / steps | Actual result |
| --- | --- | --- | --- |
| M2-AC1 | PASS | `cargo test --locked -p tutor-core --test math_normalization` | 8 passed, 0 failed. Covers implicit multiplication (`2x`, `x(x+1)`, `(x+1)(x-1)`, `2(x+1)`, `(x+1)x`, `(x+1)2`, `2sin(x)`, `sin(x)cos(x)`), whole-token rejection of `xsin(x)`, `**`/`^`, decimal comma (`2,5` to `2.5`, `,5`/`2,`/`1,2,3` rejected, `1,000` = `1.000` not thousands), allowlist/function subset/constants, malformed syntax, 512-scalar and 32-depth boundaries, and grammar validation. |
| M2-AC2 | PASS | `cargo test --locked -p tutor-core --test math_checker` plus `cargo test --locked -p tutor-core --lib math::tests` | 7 checker tests + 2 unit tests passed. Covers `Verified` for correct/equivalent forms across all six approved functions, finite counterexamples for incorrect answers, deterministic seed-42 sampling (20 interior points; first pin `0.48312975754364684`), tolerance boundaries, domain filtering, minimum 8 valid points, undefined learner value -> explicit `Undefined`, input/context `Unverified`, and easy-point-only agreement rejection. |
| M2-AC3 | PASS | `cargo test --locked -p tutor-core --test math_decomposition` | 9 passed, 0 failed. Covers product, quotient and composition valid/alternate decompositions, wrong recomposition/component/result stages, invalid component syntax, quotient holes and shared singularities, outer derivative at `g(x)`, and exercise/domain errors. |
| M2-AC4 | PASS | Static boundary audit (`D:\DevTools\Logs\M2-t4-boundary-audit-20261218.txt`) plus workspace gates | `math.rs` contains no `tauri`, `reqwest`, `tokio`, `ollama`, `std::net`, HTTP, `.unwrap(` or `.expect(` matches; `exmex = "=0.21.0"` with `partial` is in `Cargo.toml` and locked in `Cargo.lock` at 0.21.0. Workspace gates below all exited 0; 79 Rust tests passed and 62 frontend tests passed. |

### Domain regression evidence required by the Owner

- **Learner-only quotient hole cannot pass or produce NaN**:
  `learner_only_quotient_hole_cannot_pass_or_produce_nan` uses `f = 1`, `u = sqrt(x)`,
  `v = sqrt(x)`, component derivatives matching where defined and result `0` on the
  `[-1, 1]` interval/seed 42. It returns `Incorrect` at stage `Recomposition` with
  `ObservedValue::Undefined`, not `Verified`. A quotient with denominator `0` at every
  sampled point returns `Unverified { stage: Recomposition, reason:
  InsufficientDomain { valid_points: 0 } }`.
- **Shared singularity stays excluded by exercise domain**:
  `quotient_keeps_shared_exercise_singularities_out_of_exercise_domain` uses
  `f = sqrt(x)` on `[-1, 1]` with quotient `sqrt(x)/1`; exercise-invalid negative samples
  are excluded before decomposition checks and the valid positive samples verify
  (`8 <= valid_points < 20`).
- **Undefined actual is explicit, not NaN**:
  `represents_undefined_learner_value_without_nan` answers `sqrt(x - 2)` for `f = x^2`
  and confirms `actual == ObservedValue::Undefined`, `as_finite() == None`; no finite
  evidence contains `NaN`/infinity. Decomposition tests also check undefined result
  evidence.
- **Outer derivatives are checked at `g(x)`**:
  `composition_accepts_valid_and_alternate_decompositions` includes both `h(t)=sin(t)`,
  `g(x)=x^2` and the regression `h(x)=x^2`, `g(x)=x+1`, submitted `h'(x)=2x`,
  `g'(x)=1`, result `2(x+1)`. The first two pass with `Verified` only because `2x` is
  evaluated at `t = x + 1 = g(x)`; wrong outer derivatives fail at stage
  `OuterDerivative`.

## 2. Mandatory failure-path matrix

| ID | Status | Evidence |
| --- | --- | --- |
| M2-FP-01 | PASS | `enforces_the_explicit_allowlist_and_function_subset`, `preserves_whole_tokens_and_rejects_unknown_identifiers`, `validates_grammar_declarations`: `pi`, `e`, `PI`, `abs`, `cos` outside subset and `xsin(x)` return `UnsupportedSymbol`/`InvalidGrammar`; checker maps input errors to `Unverified`, never a false `Incorrect`/`Verified`. |
| M2-FP-02 | PASS | `rejects_malformed_inputs_without_panicking`, `product_rejects_wrong_stages_and_invalid_components`, `composition_rejects_wrong_recomposition_and_derivative_stages`: empty/whitespace, dangling operators, unmatched/empty parentheses, bad commas and malformed components return structured `MalformedSyntax`; no panic. |
| M2-FP-03 | PASS | `enforces_length_and_nesting_limits_before_parsing`: 512 scalars accepted and 513 returns `InputTooLong`; nesting 32 accepted and 33 returns `NestingTooDeep`. |
| M2-FP-04 | PASS | `returns_unverified_for_input_and_context_errors`, `decomposition_reports_exercise_errors_and_insufficient_domain`: equal/reversed/NaN/infinite intervals and invalid variable/function declarations return `Unverified` with `InvalidInterval`/`InvalidGrammar`. |
| M2-FP-05 | PASS | `handles_finite_domain_and_minimum_valid_samples`, `represents_undefined_learner_value_without_nan`: `sqrt(x)` on mostly/all-negative intervals returns `Unverified` with `valid_points < 8` or `0`; undefined learner at a valid expected point returns `Incorrect` with explicit `Undefined`. |
| M2-FP-06 | PASS | Product/quotient/composition stage tests: wrong recomposition, wrong `u'`, `v'`, `outer_prime`, `inner_prime` and wrong final result return `Incorrect` with the corresponding `DecompositionStage` and finite/undefined counterexample; bad outer identifier `x` when outer variable is `t` returns `Unverified` at `OuterDerivative`. |
| M2-FP-07 | PASS | `learner_only_quotient_hole_cannot_pass_or_produce_nan`: partial learner-only domain hole is rejected at `Recomposition` as `Incorrect` with `Undefined`; fully undefined quotient is `Unverified` with 0 valid points. Neither returns `Verified`. |
| M2-FP-08 | PASS | `checks_absolute_and_relative_tolerance_boundaries`, `does_not_accept_answers_that_only_agree_at_easy_points`: absolute/relative just-inside accepted, just-outside `Incorrect`; `3x^2 + (x-1)^2` against derivative of `x^3` fails at a sampled point away from the shared easy point. |

## 3. Commands actually run for final QA

Full log: `D:\DevTools\Logs\M2-t4-final-gates-20261218.txt`.

```text
git rev-parse HEAD                                                b40ea07870a5f1e56b6c1209697261866ba32536
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 79 tests passed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (chunk-size advisory only)
npm test                                                          exit 0, 62 tests passed in 6 files
powershell ... scripts\measure-m1-ram.ps1 -SelfTest                exit 0
```

Rust breakdown: desktop unit tests 5; `tutor-core` unit tests 29 (including 2 M2 math
sampling/threshold tests); `llm_mock` 21; `math_checker` 7; `math_decomposition` 9;
`math_normalization` 8. M2 adds 26 Rust tests over the M1 baseline of 53.
Frontend tests remain 62 in 6 files. Focused logs:
`M2-t1-math-normalization-tests.txt`, `M2-t2-math-checker-tests.txt`,
`M2-t3-math-decomposition-tests.txt`, `M2-t1-gates-20261218.txt`,
`M2-t2-gates-20261218.txt`, `M2-t3-gates-20261218.txt`.

Development note: the first monolithic decomposition implementation exceeded the default
debug test-thread stack; it was split into product/quotient/composition helper functions
before commit `b40ea07`. The committed suite passes with the default test stack.

## 4. Limitations and NOT RUN items

- `Verified` is numerical evidence on 20 seeded points, not a symbolic proof; two
  expressions can agree at those samples while differing elsewhere. Tolerances `1e-6`
  absolute and relative are approved but uncalibrated.
- Expression semantics inherit pinned `exmex` 0.21 precedence (for example unary minus
  binding tighter than exponentiation); M2 does not add a symbolic engine.
- Only the six approved functions (`sqrt`, `sin`, `cos`, `tan`, `exp`, `ln`), single
  exercise variables and the fixed limits are supported; constants, extra functions and
  alternate locales are rejected. `1,000` is treated as decimal `1.000`, not a thousands
  separator.
- M2 is core-only: no Tauri command, React UI, exercise content, database write, mastery
  update or E1-E4 misconception classification was added.
- Native desktop/UI/live Ollama checks are out of M2 scope and were **NOT RUN**; all M2
  tests are deterministic offline Rust tests. CI for this branch/commit is recorded
  after push, not claimed here.
- Independent review by Codex and Owner/Tech Lead sign-off remain outstanding; this
  report is not module sign-off and does not mark M2 `DONE`.

## 5. Independent review remediation (M2-R01 and M2-R02)

Review record: `docs/modules/M2/review.md` at commit `238a07b` returned M2 to `BUILD`
with two independently reproduced blocker false acceptances. Fix commit:
`26054e3dce14f478ecc9a2e8599e717bb636ed7d` on `feat/m2-math-checker`.

| Finding | Status after fix | Regression and actual result |
| --- | --- | --- |
| M2-R01 | PASS (pending re-review) | `m2_r01_direct_and_guided_results_must_match_exercise_derivative` in `crates/tutor-core/tests/math_review_regressions.rs`. Direct `check_derivative` remains `Incorrect` at x=0.48312975754364684, expected 0, actual 8.3333604164772. Guided product, quotient and composition with the review's high-frequency small-amplitude factors now all return `Incorrect` at stage `Result` with expected 0 and the finite actual oscillation, instead of `Verified`. |
| M2-R02 | PASS (pending re-review) | `m2_r02_requires_eight_distinct_interior_coordinates_on_both_grading_paths` uses interval `(1, 1 + 2*f64::EPSILON)`, seed 42, exercise 0 and the review answer. Direct returns `Unverified { reason: InsufficientDomain { valid_points: 1 } }`; product, quotient and composition guided checks return `Unverified { stage: Exercise, reason: InsufficientDomain { valid_points: 1 } }`, never `Verified`. |

### Fix summary

- **M2-R01:** Guided grading retains recomposition, component derivative checks and the
  component-rule result check, and now also compares the submitted result with the
  exercise derivative computed from the original function for product, quotient and
  composition (`check_result_against_exercise_derivative`). Component-rule checks alone
  could accept values whose tiny high-frequency factors were inside value tolerance while
  the final derivative was not the derivative of the original exercise.
- **M2-R02:** Both direct `check_derivative` and guided `exercise_valid_points` require
  strictly interior finite coordinates and deduplicate coordinates via
  `push_distinct_coordinate`. Only distinct valid interior coordinates count toward the
  minimum of 8; narrow intervals whose 20 draws collapse to one coordinate return
  `Unverified` with `valid_points: 1`.

### Test-first and final gate evidence

- Red before fix (`cargo test --locked -p tutor-core --test math_review_regressions`,
  log `D:\DevTools\Logs\M2-r01-r02-red-20261218.txt`): 2 failed, 0 passed. R01 failed at
  `expected product Result Incorrect for M2-R01, got Verified { evidence: NumericEvidence
  { valid_points: 20 } }`; R02 failed at `expected direct Unverified with 1 distinct
  point, got Verified { evidence: NumericEvidence { valid_points: 20 } }`.
- Green after fix (`D:\DevTools\Logs\M2-r01-r02-green-regressions-20261218.txt`): 2
  regression tests passed.
- Final full gates after fix (`D:\DevTools\Logs\M2-r01-r02-gates-20261218.txt`): all exit
  0 — `cargo fmt --all -- --check`; `cargo clippy --locked --workspace --all-targets -- -D
  warnings`; `cargo test --locked --workspace` **81 passed, 0 failed** (M1 53 + M2 28:
  2 unit + 8 normalization + 7 checker + 9 decomposition + 2 review regressions); `npm
  run lint`; `npm run typecheck`; `npm run build` (chunk-size advisory only); `npm test`
  **62 passed in 6 files**; RAM sampler `-SelfTest`.
- Boundary audit after fix (`D:\DevTools\Logs\M2-r01-r02-boundary-audit-20261218.txt`):
  no forbidden dependencies or production `.unwrap()`/`.expect()` in `math.rs`.

### Remaining limits after remediation

All prior limits remain: `Verified` is numerical evidence on seeded samples, not proof;
tolerances are uncalibrated; `exmex` precedence is inherited; M2 is core-only with no
Tauri/UI/database/Ollama integration. Native desktop/UI/live checks were **NOT RUN**.
Codex re-review and Owner/Tech Lead sign-off are required; M2 is not `DONE`.

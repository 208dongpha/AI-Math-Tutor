# M2: checker test plan

Status: active spec-derived QA plan; execution evidence belongs in `test-report.md`.
Author: QA, DeepSeek V4.1 Flash 1214 (OpenCode), reassigned by Kai on 2026-12-18.
Branch: `feat/m2-math-checker`.
Sources: [AI Tutor specification](../../spec/AI_TUTOR_SPEC.md), sections 2, 3, 4, 13
and 15; [AGENTS.md](../../../AGENTS.md); approved [design](design.md) at `eae7722`;
[design approval and history](design-approval.md).

This plan is written from the specification and approved design, not from the
implementation. It covers deterministic Rust checks in `tutor-core`; M2 has no live
Ollama, network, Tauri, database-write or UI requirement.

## 1. Test classification and commands

| Category | Scope | External dependency | Gate |
| --- | --- | --- | --- |
| Deterministic `tutor-core` tests | Normalization/allowlist/limits, seeded derivative verdicts, decomposition verdicts, finite evidence and domain edge cases | None; no Ollama, network, Tauri or learner data | Mandatory |
| Workspace quality gates | Rust formatting, clippy, workspace tests, frontend lint/typecheck/build | No live model | Mandatory before every push |
| Static boundary review | `tutor-core` owns checker logic; no Tauri/UI dependency, no new renderer or database/LLM call in M2 | None | Mandatory for M2-AC4 |
| Documentation review | Test plan/report, English walkthrough with the seven required sections, accurate limits | None | Mandatory for T4 |

Commands to run for each completed feature and for final QA:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run lint
npm run typecheck
npm run build
```

Focused Rust checks may be run during development with
`cargo test -p tutor-core math`; they do not replace the full gates.

## 2. Acceptance criteria and verification matrix

### M2-AC1 — normalization and grammar boundary

- **Type:** Deterministic unit tests.
- **Planned checks:**
  1. Implicit multiplication insertion at approved boundaries: `2x`, `x(x+1)`,
     `(x+1)(x-1)`, `2(x+1)`, `(x+1)x`, and `(x+1)2` produce equivalent parsed expressions.
  2. Whole-token scanning: `sin(x)` stays a function call; `2sin(x)` multiplies the call;
     `xsin(x)` is rejected as an unsupported identifier rather than split into `x*sin(x)`.
  3. `**` is accepted as the exponent operator alias and evaluates the same as `^`.
  4. Decimal comma is accepted only between digits (`2,5` = `2.5`); `,5`, `2,` and
     malformed `1,2,3` are rejected. `1,000` is read as decimal `1.000`, never as a
     thousands separator; locale/grouping guesses are unsupported.
  5. The explicit grammar allowlist accepts only the declared variable(s), numeric
     literals, parentheses and the arithmetic operators plus approved functions from
     `sqrt`, `sin`, `cos`, `tan`, `exp`, `ln`. Constants (`pi`, `e`), extra functions,
     unknown identifiers, assignment/comparison and unsupported punctuation are rejected.
  6. Malformed inputs (`""`, whitespace, `x+`, `(x+1`, `x)`, `2..5`, `sin()`) return
     structured `MalformedSyntax`/input errors, never a panic.
  7. Limits: input length 512 Unicode scalar values and 32 nested parentheses are accepted
     at the boundary where valid and rejected above with distinct limit errors. Deep
     nesting and long tokens cannot overflow the stack or hang.
  8. Normalized expression output is stable, readable English/ASCII text suitable for a
     later UI renderer; M2 does not add a second renderer.

### M2-AC2 — derivative verdicts, sampling and evidence

- **Type:** Deterministic unit tests with fixed seeds and intervals.
- **Planned checks:**
  1. Correct derivative returns `Verified` with numeric evidence showing 20 valid
     candidate points, for example `f = x^2`, answer `2*x`; equivalent forms such as
     `x+x`, `2x` and `(x+x)/1` also return `Verified` on a domain where they are defined.
  2. Clearly incorrect derivative returns `Incorrect` with a finite counterexample
     `{ x, expected, actual }` inside the interval, and expected/actual differ beyond the
     approved `atol = 1e-6`, `rtol = 1e-6` policy. A deterministic seed repeats the same
     verdict and point.
  3. Pointwise comparison is `|expected - actual| <= atol + rtol * max(|expected|,
     |actual|)`. Tests cover the absolute boundary around expected zero, the relative
     boundary at larger values, just-inside/at tolerance acceptance and just-outside
     rejection; both tolerance constants are documented as uncalibrated.
  4. Exactly 20 candidate points are generated uniformly in the open interval
     `(lower, upper)` from the fixed seed; no endpoint is sampled; changing the seed
     changes candidate points while keeping the verdict deterministic per seed. Only
     distinct finite interior coordinates count as valid samples, and fewer than 8
     distinct valid coordinates return `Unverified` on both grading paths.
  5. A sample is valid when the exercise function and its derivative are finite there.
     If the learner answer is undefined or non-finite at a valid expected point, the
     verdict is `Incorrect` with that point as counterexample. The actual evidence
     represents the undefined/non-finite observation explicitly (for example an
     `Undefined`/`None` value, never `NaN` or infinity inside numeric fields).
  6. If fewer than 8 valid expected samples remain and no counterexample was found,
     result is `Unverified` for insufficient domain coverage; `Verified` requires at
     least 8 valid in-tolerance points. Tests cover below-minimum and at/above-minimum
     fixtures (for example `sqrt(x)` or `ln(x)` over mostly negative and mostly positive
     intervals) and verify no vacuous `Verified`.
  7. Out-of-domain exercise functions (for example `sqrt(x)` on an entirely negative
     interval) return `Unverified`, not panic or `Incorrect`.
  8. Syntax errors, unknown identifiers/functions, empty/over-limit input, excessive
     nesting, invalid/non-finite/reversed interval/context and unsupported
     differentiation return `Unverified` at the checker boundary, never `Verified` or a
     false `Incorrect`.
  9. Difficult regressions: answers that agree at selected easy points but differ
     elsewhere (for example an extra term vanishing at an easy point) must not pass a
     fixed-seed fixture; documented wording says `Verified` is a numerical match, not
     symbolic proof.

### M2-AC3 — guided product, quotient and composition checks

- **Type:** Deterministic unit tests across all decomposition variants.
- **Common policy checks:**
  1. All comparisons use the same approved seed, interval, finite-value handling and
     tolerance policy as derivative checking, counting only distinct finite interior
     coordinates. For every decomposition type the final result is checked against both
     the applicable component rule and the derivative of the original exercise.
  2. Invalid/unsupported expressions or inadequate sample coverage at any stage return
     `Unverified` with a stage-specific reason; sampled mismatches return `Incorrect`
     with a stage-specific reason and finite counterexample evidence so M3 can explain
     which part needs revision.
  3. M2 does not infer E1-E4 misconception labels or write mastery/attempt data.
- **Product (`u`, `v`, `u'`, `v'`, `result`):**
  4. Numerically verify recomposition `u * v` against the exercise function, then `u'`
     against the derivative of `u`, `v'` against the derivative of `v`, then submitted
     result against `u'*v + u*v'`.
  5. Valid alternate splits are accepted without string matching (for example
     `x*x`, `2x * x/2`, and a constant-factor split for `x^2`).
  6. Incorrect recomposition, incorrect `u'`, incorrect `v'` and incorrect final result
     each return `Incorrect` naming the corresponding stage.
- **Quotient (`u`, `v`, `u'`, `v'`, `result`):**
  7. Verify `u / v` against exercise, both component derivatives, and result against
     `(u'*v - u*v') / v^2`; accept valid equivalent scalings such as multiplying `u` and
     `v` by the same constant.
  8. Reject incorrect recomposition, component derivative or rule result with stage
     evidence.
  9. Denominator-zero/excluded-point policy: a shared domain singularity where the
     exercise itself is not valid is excluded; points where the denominator is zero
     are not counted as passing evidence; a quotient undefined at every sampled point
     returns `Unverified`, never `Verified`.
  10. Domain regression: a learner-only hole (an undefined/denominator-zero point created
      by the learner's decomposition where the exercise function is defined) cannot make
      an incorrect quotient pass. Tests construct a decomposition matching on the
      remaining points but violating the exercise domain or result, and require
      `Incorrect` or `Unverified` — never `Verified`.
- **Composition (`outer`, `inner`, `outer_prime`, `inner_prime`, `result`):**
  11. Verify `outer(inner(x))` numerically equals the exercise function; reject a bad
      recomposition with its stage.
  12. Differentiate the outer expression with respect to its declared outer input
      variable. Validate the submitted `outer_prime` at `t = g(x)` (the inner value),
      not at raw sample `x`. Regression fixture: an outer derivative correct as a
      function of `t` must pass when evaluated at `g(x)` and fail if mistakenly compared
      at `x`.
  13. Verify `inner_prime` against the inner derivative with respect to the exercise
      variable, then compare submitted result with `outer_prime(g(x)) * inner_prime(x)`.
      Incorrect outer derivative, inner derivative or result returns `Incorrect` with
      the matching stage.
  14. Valid alternate decompositions (for example different but equivalent inner/outer
      pairs where the domain agrees) are accepted; invalid component syntax returns
      `Unverified`.

### M2-AC4 — boundary and deterministic evidence

- **Type:** Static review plus workspace gates.
- **Planned checks:**
  1. `crates/tutor-core/src/math.rs` is exported from `lib.rs`; `tutor-core` has no
     `tauri`, network, Ollama, database or learner-data dependency for M2.
  2. `exmex` is pinned to `0.21.0` with the `partial` feature and locked in `Cargo.lock`.
  3. Production math code uses no `.unwrap()`/`.expect()` on learner/runtime input.
  4. All M2 tests are deterministic with fixed seeds and intervals, use no live service,
     and pass with Ollama stopped. Static search confirms no network or Tauri import in
     `math.rs`.
  5. Full workspace gates above exit 0; test counts and command outputs are captured in
     the report.

## 3. Mandatory failure-path matrix

| ID | Failure scenario | Trigger | Expected |
| --- | --- | --- | --- |
| **M2-FP-01** | Unsupported symbol/function/constant | `pi`, `e`, `abs(x)`, `sin` outside exercise allowlist, `xsin(x)` | Structured `UnsupportedSymbol` input error; checker result `Unverified`; no panic |
| **M2-FP-02** | Malformed syntax | Empty input, unbalanced parentheses, dangling operator, bad comma, `sin()` | Structured `MalformedSyntax` error; checker `Unverified`; no false `Incorrect` |
| **M2-FP-03** | Limits exceeded | 513+ scalars; nesting depth 33+ | Distinct input-limit error; no overflow/hang/panic |
| **M2-FP-04** | Invalid interval/context | Non-finite bounds, equal/reversed bounds, unsupported variable/function declaration | Structured invalid-interval/context error; `Unverified` |
| **M2-FP-05** | Domain gaps / out-of-domain | `sqrt(x)` or `ln(x)` on mostly/all invalid intervals; answer undefined at a valid point | `Unverified` below 8 valid expected points; `Incorrect` with explicit undefined actual (no `NaN`) when expected is finite and learner is undefined |
| **M2-FP-06** | Decomposition mismatch | Wrong `u*v != f`, wrong component derivative, wrong final rule result, bad composition recomposition or wrong outer derivative at `g(x)` | `Incorrect` with the failing stage and finite counterexample evidence |
| **M2-FP-07** | Learner-only quotient hole | Decomposition undefined/zero-denominator only because of learner's `u`/`v` where exercise is valid, including all-sampled-points undefined | Never `Verified`; `Incorrect` for sampled violation or `Unverified` for all-points/inadequate coverage |
| **M2-FP-08** | Numerical near-miss | Answer just inside and just outside tolerance; wrong answer agreeing at easy points | Boundary-accurate verdict; no false acceptance; `Verified` wording remains numerical |
| **M2-FP-09** | Guided result mismatches original exercise derivative (review M2-R01) | High-frequency small-amplitude factors whose product is within tolerance of `f=0`, components match, but submitted result matches only the component rule | `Incorrect` at `Result` against the original exercise derivative for product, quotient and composition; direct path remains `Incorrect` |
| **M2-FP-10** | Too few distinct interior coordinates (review M2-R02) | Narrow interval such as `(1, 1 + 2*f64::EPSILON)` where all 20 draws collapse to one representable interior point | `Unverified` with `InsufficientDomain { valid_points: 1 }` on direct and all guided decomposition paths; never count duplicate coordinates as 20 valid points |

## 4. Evidence required in `docs/modules/M2/test-report.md`

QA must record:

1. Tested commit SHA, branch, UTC timestamp, QA agent, OS and tool versions.
2. Per acceptance criterion `M2-AC1`..`M2-AC4` and failure path `M2-FP-01`..`M2-FP-08`:
   `PASS`, `FAIL` or `NOT RUN`, exact command/steps and actual output.
3. Red-before-fix evidence for regression tests where a defect is fixed.
4. Exact workspace gate commands and exit codes, Rust and frontend test counts.
5. A note that `Verified` is numerical evidence on seeded samples, not a proof, and that
   tolerance values remain uncalibrated.
6. Limitations and items not run (for example native UI/live model checks are out of
   scope for M2).

## 5. Definition of Done for M2 QA

- All M2 acceptance criteria and failure paths are `PASS` with actual evidence, or any
  `FAIL` is reported with `ID, severity, steps, expected, actual, commit`.
- All required workspace gates pass on the pushed branch.
- `test-report.md` and the English `walkthrough.md` (all seven required sections) are
  accurate and complete; `README.md` is updated if setup or behavior changed.
- Independent review by Codex and Owner/Tech Lead sign-off remain required; QA does not
  approve its own implementation or mark M2 `DONE`.

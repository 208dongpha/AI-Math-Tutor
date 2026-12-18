# M2: Checker

## What this module does

M2 adds a deterministic math checker to `tutor-core` for single-variable derivative
exercises. It cleans up learner notation such as `2x`, `**` and decimal commas behind an
explicit list of allowed variables and functions. It then compares a submitted derivative
with the exercise derivative at seeded sample points and returns `Verified`, `Incorrect`
with a counterexample, or `Unverified`. It also checks guided product, quotient and
composition steps so a later practice screen can say which part needs revision. The
checker uses Rust and the pinned `exmex` crate only; it does not call an LLM, the network,
Tauri or the database, and it reports numerical evidence rather than a symbolic proof.

## How it works

```mermaid
flowchart LR
    IN["Learner text"] --> NORMAL["Normalize and validate\nlexer allowlist, limits, implicit *"]
    NORMAL --> PARSE["exmex FlatEx parse"]
    PARSE --> SAMPLE["Seed 42 / math seed\n20 points in (lower, upper)"]
    SAMPLE --> DERIV["Differentiate exercise\nexmex partial"]
    DERIV --> CMP["Compare expected vs learner\nfinite check + tolerance"]
    NORMAL --> DECOMP["Guided decomposition\nproduct / quotient / composition"]
    DECOMP --> STAGES["Recomposition, components, result\nstage-specific verdict"]
    CMP --> OUT["DerivativeVerdict\nVerified / Incorrect / Unverified"]
    STAGES --> OUT2["DecompositionVerdict\nwith stage + reason"]
```

The normalizer scans tokens itself instead of handing raw learner text to `exmex`. It
enforces the 512-scalar and 32-parenthesis limits first, rejects unknown identifiers,
constants and functions outside the exercise subset, converts decimal commas only between
digits, rewrites `**` as `^`, and inserts `*` only at unambiguous token boundaries. The
resulting canonical text is then parsed and checked with `exmex` 0.21.

For derivative checking, the exercise function and its `exmex` derivative decide which of
the 20 candidate points are valid. Only distinct finite coordinates strictly inside the
interval count; a narrow interval whose draws collapse to fewer than 8 distinct valid
coordinates returns `Unverified`. If the learner expression is finite and within the
approved absolute/relative tolerance at every distinct valid point and at least 8 exist,
the result is `Verified`. A finite mismatch, or an undefined learner value where the
expected derivative is finite, returns `Incorrect` with a concrete counterexample. An
undefined learner value is stored as `ObservedValue::Undefined`, never as `NaN`. Input
errors, unsupported differentiation and too few distinct valid points return
`Unverified`.

Guided decomposition checks each rule stage. Product checks `u*v` against the exercise,
then `u'`, `v'` and `u'*v + u*v'`. Quotient checks `u/v`, both components and
`(u'*v - u*v') / v^2`. Composition parses `outer` and `outer_prime` with the declared
`outer_variable`, checks `outer(inner(x))`, evaluates `outer_prime` at `t = inner(x)`
(not at the raw sample `x`), checks `inner_prime`, and compares
`outer_prime(inner(x)) * inner_prime(x)` with the result. For all three decomposition
types the submitted final result must also match the derivative of the original exercise,
not only the rule derived from the submitted, tolerance-accepted components. Each
failure carries a `DecompositionStage` so M3 can explain which step failed.

## Main files

| Path | Purpose |
| --- | --- |
| `crates/tutor-core/src/math.rs` | Lexer, normalizer, grammar/context validation, seeded sampler, derivative checker, decomposition checker, verdict/evidence types |
| `crates/tutor-core/src/lib.rs` | Exports the math module and public M2 API from `tutor-core` |
| `crates/tutor-core/Cargo.toml` | Pins `exmex = "=0.21.0"` with the `partial` feature |
| `Cargo.lock` | Locks `exmex` 0.21.0 and its transitive dependencies |
| `crates/tutor-core/tests/math_normalization.rs` | Normalization, allowlist, malformed syntax and limit tests |
| `crates/tutor-core/tests/math_checker.rs` | Derivative verdicts, tolerance boundaries, domains, deterministic sampling and undefined evidence |
| `crates/tutor-core/tests/math_decomposition.rs` | Product, quotient and composition stages, alternate splits, holes and outer-derivative regressions |
| `crates/tutor-core/tests/math_review_regressions.rs` | Review M2-R01 original-derivative result check and M2-R02 distinct interior-coordinate regressions across direct and guided paths |
| `docs/modules/M2/design.md`, `design-approval.md` | Approved design and reassignment history |
| `docs/modules/M2/test-plan.md`, `test-report.md` | Spec-derived QA plan and actual execution evidence |
| `docs/modules/M2/walkthrough.md` | This English Owner-facing explanation |

## Technical decisions

- **Explicit lexical boundary before `exmex`.** `exmex` recognises more functions,
  constants and syntax than the learner contract. A custom scanner validates identifiers
  against the exercise allowlist and only then calls `exmex`, so constants such as `pi`/`e`
  and unsupported functions cannot leak in. Only `sqrt`, `sin`, `cos`, `tan`, `exp` and
  `ln` are available, and an exercise may expose a subset.
- **Deterministic sampling.** `SplitMix64` draws 20 points strictly inside the finite
  interval using 53-bit cells with a half-cell offset. Seed 42 produces first point
  `0.48312975754364684` on `(-1, 1)`, and the same seed and inputs repeat the same verdict
  and counterexample. Duplicate coordinates from rounding on very narrow intervals are
  counted once; fewer than 8 distinct valid interior coordinates return `Unverified`.
- **Original-derivative result check.** Guided grading retains recomposition and component
  derivative checks, applies the component rule, and additionally compares the final
  result with the derivative of the original exercise. This prevents tiny, high-frequency
  factor discrepancies accepted by value tolerance from hiding a wrong final derivative
  (review M2-R01).
- **Distinct-coordinate domain count.** Both direct and guided grading count distinct
  finite interior coordinates, not raw draw iterations, so an interval with only one
  representable interior point cannot accumulate 20 duplicate "valid points" (review
  M2-R02).
- **Numerical, not symbolic.** Comparison is
  `|expected - actual| <= atol + rtol * max(|expected|, |actual|)` with approved
  `atol = rtol = 1e-6`. These tolerance constants are documented as uncalibrated.
  `Verified` means a numerical match on the seeded samples, not a proof of identity.
- **Domain and evidence honesty.** A sample is valid for an expected derivative when the
  function and its derivative are finite there. Learner values that are undefined or
  non-finite at a valid expected point become `ObservedValue::Undefined` in the
  counterexample; numeric evidence never stores `NaN` or infinity.
- **Quotient holes.** Exercise-domain singularities (for example `sqrt(x)` at negative
  samples) are excluded before decomposition checks. At an exercise-valid point, a
  denominator-zero or otherwise undefined learner quotient is not silently skipped: a
  partial learner-only hole is an `Incorrect` counterexample at `Recomposition`, and a
  quotient undefined at every sampled point is `Unverified` with zero valid points. This
  prevents a learner decomposition such as `sqrt(x)/sqrt(x)` on `[-1, 1]` from passing by
  throwing away half the interval.
- **Declared outer variable.** Composition requires `outer_variable` (for example `t`) so
  `outer` and `outer_prime` are parsed against the outer input variable, while `inner` and
  `result` use the exercise variable `x`. Even if the outer variable is also named `x`,
  the submitted outer derivative is evaluated at `t = g(x)`, preventing an accidental raw
  `x` comparison.
- **Small helper functions per decomposition kind.** The final implementation splits
  product, quotient and composition checks into separate helpers; this keeps debug test
  stacks small and keeps each rule readable.
- **No new UI or data layer.** M2 returns typed Rust values and canonical normalized text
  only. There is no Tauri command, React component, database write, mastery update or
  E1-E4 classification yet.

## How to run and verify

Run the deterministic gates from the repository root (PowerShell on Windows; set
`CARGO_HOME`/`RUSTUP_HOME` on D as described in
[environment.md](../M1/environment.md)):

```powershell
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
npm run lint
npm run typecheck
npm run build
npm test
powershell -ExecutionPolicy Bypass -File scripts\measure-m1-ram.ps1 -SelfTest
```

Expected result at the time of this walkthrough: all commands exit 0; `cargo test` runs
81 tests (53 from M1 plus 28 M2 tests, including the two review regressions) with 0
failures; `npm test` runs 62 tests in 6 files; Vite completes with only its existing
chunk-size advisory. Focused commands:

```powershell
cargo test --locked -p tutor-core --test math_normalization       # 8 passed
cargo test --locked -p tutor-core --test math_checker             # 7 passed
cargo test --locked -p tutor-core --test math_decomposition       # 9 passed
cargo test --locked -p tutor-core --test math_review_regressions  # 2 passed
cargo test --locked -p tutor-core --lib math::tests               # 2 passed
```

Remediation evidence log: `D:\DevTools\Logs\M2-r01-r02-gates-20261218.txt`. Static
boundary audit: `D:\DevTools\Logs\M2-r01-r02-boundary-audit-20261218.txt`. The test report
records per-criterion actual results, review remediation evidence and limitations.

## Limits and remaining issues

- Numerical sampling can miss a difference between two expressions that agrees at the 20
  seeded points; `Verified` is not a symbolic proof. Tolerances remain uncalibrated.
- The grammar inherits `exmex` 0.21 operator precedence. In particular `exmex` gives unary
  operators higher priority than binary operators (`-2^2` behaves as `(-2)^2`), and M2 does
  not replace that parser with a custom symbolic engine.
- One exercise variable per `MathContext`; constants, extra functions, thousands
  separators and locale guessing are unsupported. `1,000` is decimal `1.000`, not one
  thousand.
- M2 has no UI, Tauri command, practice flow, persistence or error-type classification;
  those belong to M3-M5. M2 is core-only and awaiting Codex independent review and
  Owner/Tech Lead sign-off; it is not `DONE`.
- No native desktop/UI or live Ollama run is part of M2 verification.

## Possible interview questions

1. **Why not let the LLM grade the derivative?**
   The LLM is useful for wording hints and explanations, but grading must be deterministic
   and repeatable. M2 keeps verdicts in Rust using an allowlisted parser, differentiation
   and seeded numeric comparison; the LLM is not involved.

2. **Why is `Verified` not a proof?**
   We compare values at 20 deterministic sample points. Two different expressions can
   agree at those finite points and differ elsewhere, so the result is strong numerical
   evidence for the exercise interval, not symbolic identity. The docs and API wording say
   so explicitly.

3. **How do you prevent implicit multiplication from corrupting function names?**
   The lexer reads identifiers as whole tokens first. It validates the whole identifier
   against the exercise's allowed variables/functions, so `sin(x)` stays a call and
   `xsin(x)` is rejected as an unknown identifier instead of being split into `x*sin(x)`.
   Multiplication is inserted only between valid adjacent token types.

4. **What happens when the learner expression is undefined at a sample?**
   If the expected derivative is finite at a valid point and the learner answer is
   undefined or non-finite, that is an `Incorrect` counterexample with
   `ObservedValue::Undefined`, not `NaN`. For guided quotients, a learner-only hole cannot
   be skipped to make a decomposition pass; all-points undefined is `Unverified`, and a
   partial hole is rejected at recomposition.

5. **Why check `outer_prime` at `g(x)`?**
   A composition `h(g(x))` has derivative `h'(g(x)) * g'(x)`. The submitted outer
   derivative is a function of the outer variable `t`, so it must be evaluated at
   `t = g(x)`, not at raw `x`. A regression test uses `h(t)=t^2`, `g(x)=x+1` so evaluating
   `2t` at `x+1` verifies `(x+1)^2`; evaluating at raw `x` would incorrectly reject or
   accept.

# M2: mathematical checker design

Status: proposed; Tech Lead approval is required before BUILD.
Author: Codex, Architect and Reviewer.
Branch: `feat/m2-math-checker`.
Sources: [AI Tutor specification](../../spec/AI_TUTOR_SPEC.md), sections 2, 3, 4, 13 and 15; [AGENTS.md](../../../AGENTS.md).

## 1. Scope and acceptance

M2 adds deterministic expression handling and derivative checking to `tutor-core`. It normalizes the supported learner notation, parses expressions against an explicit allowlist, differentiates the exercise function, compares the learner's answer at seeded points in the exercise interval, and verifies guided product, quotient and composition work. Rust owns every verdict. No LLM, database writes, exercise selection, tutoring UI, error diagnosis, or mastery updates are part of this module; those belong to later modules.

| ID | Observable result | Required evidence |
| --- | --- | --- |
| M2-AC1 | Supported notation is normalized and disallowed, malformed or over-limit expressions are rejected without panic. | Focused normalization/parser tests for implicit multiplication, `**`, decimal comma, allowlists, syntax and limits. |
| M2-AC2 | A well-formed derivative submission returns `Verified`, `Incorrect` with a counterexample, or `Unverified` according to the spec. | Deterministic seeded tests for correct, incorrect, equivalent, syntactically invalid and out-of-domain inputs; domain and minimum-valid-point cases. |
| M2-AC3 | Product, quotient and composition decompositions accept mathematically valid equivalent decompositions and reject incorrect parts. | Tests for recomposition and each claimed derivative/result; no string-equality check. |
| M2-AC4 | The checker runs inside `tutor-core` without Tauri, Ollama, network access, or learner data. | Workspace build and deterministic Rust test evidence; static dependency-boundary review. |

`Verified` means a numerical match on the sampled points, not a proof. The API and documentation must retain that distinction. Existing KaTeX prose rendering in M1 remains a renderer; M2 returns normalized expression text for a later UI to display and does not add a second renderer.

## 2. Proposed interfaces

Add `crates/tutor-core/src/math.rs`, export it from `lib.rs`, and add the pinned `exmex` 0.21 dependency with its `partial` feature. The implementation may adjust concrete Rust names to match the existing crate style while preserving these behaviors:

```text
normalize_expression(input, grammar) -> Result<NormalizedExpression, MathInputError>
check_derivative(function, answer, context) -> DerivativeVerdict
check_decomposition(function, decomposition, context) -> DecompositionVerdict

MathContext {
  variable: allowed exercise variable,
  allowed_functions: exercise-approved function names,
  interval: finite lower and upper bounds,
  seed: deterministic sample seed
}

DerivativeVerdict =
  Verified { evidence: Numeric { valid_points } }
| Incorrect { evidence: Counterexample { x, expected, actual } }
| Unverified { reason }
```

The expression grammar is an explicit boundary. It accepts the exercise-declared variable(s), exercise-approved functions, numeric literals, parentheses, and the arithmetic operators supported by the spec. The initial function set follows the already tested M1/spec set: `sqrt`, `sin`, `cos`, `tan`, `exp`, and `ln`; an exercise may expose only a subset. Constants and additional functions are rejected unless declared by the exercise contract. The parser must not inherit extra operators, identifiers, or constants merely because `exmex` recognizes them.

`MathInputError` distinguishes unsupported symbol, malformed syntax, invalid interval, and exceeded input/depth limits. Those are input/parser failures and produce `Unverified` at the checker result boundary; they must not become a false `Incorrect` verdict. The implementation returns structured values without panicking on learner input. Counterexamples include only finite numeric values.

For decompositions, use explicit variants for product (`u`, `v`, `u_prime`, `v_prime`, `result`), quotient (same fields), and composition (`outer`, `inner`, `outer_prime`, `inner_prime`, `result`). A product or quotient is valid only if recomposition matches the exercise function numerically. A composition is valid only if substituting the inner expression into the outer expression matches the exercise function. Then verify the submitted component derivatives and the combined result according to the applicable rule. Keep validation results specific enough for M3 to explain which part needs revision, without adding M3 presentation copy here.

## 3. Normalization, parsing and numeric policy

1. Enforce a maximum input length and nesting depth before parsing. Proposed limits are 512 Unicode scalar values and 32 nested parentheses; these are deliberately below M1's diagnostic text limits and need Tech Lead approval.
2. Normalize `**` to the exponent operator accepted by the locked parser. Treat comma as a decimal separator only when it occurs between digits (`2,5` becomes `2.5`); reject other commas. Thousands separators and locale guessing are not supported.
3. Insert implicit multiplication only at unambiguous token boundaries: number/variable/closing-parenthesis followed by variable/open-parenthesis, and closing-parenthesis followed by a numeric literal. A whitelisted function identifier followed by `(` remains a function call. The scanner must preserve identifiers as whole tokens so `sin` cannot be split or rewritten as a variable product.
4. Validate every identifier against the context allowlist before invoking `exmex`. Parsing and differentiation use `exmex` 0.21's expression and `partial` APIs; no custom symbolic engine is introduced.
5. Draw exactly 20 deterministic sample points uniformly within the finite exercise interval, excluding endpoints. Use one stable seeded RNG algorithm and record the seed in test fixtures. The proposed default absolute and relative tolerances are both `1e-6`; comparison is `|expected - actual| <= atol + rtol * max(|expected|, |actual|)`. These tolerance values require Tech Lead approval because the spec does not give numerical values.
6. A sample is valid when the exercise expression and its derivative are finite there. If the submitted answer is undefined or non-finite at a sample where the expected derivative is finite, that is a counterexample. If fewer than 8 valid expected samples remain and no counterexample was found, return `Unverified` for insufficient domain coverage. Return `Verified` only when at least 8 valid samples are within both tolerances.
7. Any definite mismatch at a valid expected point returns `Incorrect` with that counterexample. A parse error, disallowed symbol, invalid interval, unsupported differentiation, or insufficient valid points returns `Unverified`, never `Verified`.

The seeded comparison is a numerical test and can still miss a difference between expressions. Tests must include expressions that agree at selected easy points but differ elsewhere, and documentation must never describe this as symbolic proof.

## 4. Decomposition verification

### Product

Numerically verify `u * v` against the exercise function. Verify `u'` against the derivative of `u`, and `v'` against the derivative of `v`. Compute `u' * v + u * v'` and compare it with the learner's result. Do not require the learner to choose a canonical split.

### Quotient

Numerically verify `u / v` against the exercise function on points where all relevant expressions are defined. Verify each submitted component derivative, then compare `(u' * v - u * v') / v^2` against the submitted result. Points where the denominator is zero are excluded from equivalence evidence; a quotient undefined at every sampled point is `Unverified`.

### Composition

Numerically verify `h(g(x))` against the exercise function. Verify `h'(t)` by differentiating the outer expression with respect to its declared input variable, and verify `g'(x)` against the inner derivative. Compare `h'(g(x)) * g'(x)` with the submitted result. Accept any valid decomposition, not only a prescribed textual form.

All comparisons use the same approved seed, interval, finite-value handling and tolerance policy as derivative checking. For each stage, an invalid expression or inadequate sample coverage is `Unverified`; a sampled mismatch is `Incorrect`. M2 does not infer an E1-E4 misconception; that classification belongs to M4.

## 5. Implementation tasks and commits

Each item is independently testable. The Developer may combine adjacent tasks only when one focused commit remains reviewable.

| Task | Proposed commit | Exit evidence |
| --- | --- | --- |
| T1: expression normalization and grammar validation | `feat(math): normalize learner expressions` | Unit tests for supported implicit multiplication forms, decimal comma, `**`, allowlists, malformed tokens and limits. |
| T2: expression evaluation and seeded derivative checker | `feat(math): check derivatives numerically` | Unit tests for all three verdicts, equivalent forms, deterministic sampling, finite-domain filtering, counterexamples and tolerance boundaries. |
| T3: guided decomposition checking | `feat(math): verify guided derivative steps` | Tests for valid alternate decompositions and incorrect recompositions, component derivatives and final results across product, quotient and composition. |
| T4: QA plan, independent test report and walkthrough | `docs(math): document checker verification` | Spec-derived test plan/report with actual commands and results; English walkthrough with all seven required sections. |

No Tauri command, React view, exercise content, database schema, or UI language changes are planned in M2. If later integration needs a public interface adjustment, update this design and obtain approval before expanding scope.

## 6. Verification plan

Mandatory workspace gates before every push:

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run lint
npm run typecheck
npm run build
```

Focused Rust coverage must also verify:

- Correct derivative, clearly incorrect derivative with a finite counterexample, and equivalent answers such as `2*x` and `x+x`.
- Syntax error, unknown identifier/function, empty/over-limit input, excessive nesting, invalid/non-finite interval and a function undefined on most or all sample points.
- Implicit products (`2x`, `x(x+1)`, `(x+1)(x-1)`), exponent alias, decimal comma and multiplication around a whitelisted function call.
- Stable results for a fixed seed, 20 candidate samples, at least 8 valid samples for `Verified`, and `Unverified` below that minimum.
- Absolute/relative tolerance boundaries and a wrong answer that must never be accepted under the fixed sample fixtures.
- Product, quotient and composition recomposition with alternate but equivalent decompositions, and incorrect component/result derivatives.

Tests use only local fixed inputs and deterministic randomness. They must run with Ollama stopped and no network. QA records real output per acceptance criterion and the required failure-path scenarios; no benchmark or correctness claim is inferred from a build alone.

## 7. Risks and decisions for Tech Lead

1. **Tolerance values are absent from the spec.** Recommendation: start with `atol = 1e-6` and `rtol = 1e-6`, explicitly test their boundaries and keep them documented as uncalibrated. A looser tolerance increases false acceptance; a tighter tolerance can reject equivalent forms because of floating-point error.
2. **Input limits are absent from the spec.** Recommendation: accept the proposed 512-character and 32-level limits for predictable parsing time and a simple user error. Increase only with measured need.
3. **Decimal comma may be ambiguous in future syntax.** Recommendation: allow it only inside a numeric literal and reject every other comma; no thousands separator support.
4. **Random numeric comparison cannot prove identity.** Recommendation: keep the 20 seeded samples and minimum 8 valid checks from the spec, expose evidence, use difficult regression fixtures and retain `Verified` wording as numeric evidence only.
5. **`exmex` recognizes more syntax than the learner contract.** Recommendation: lexical allowlist before parsing, with exact crate version pinned and all required operators/functions tested. The crate API documents `parse`, `eval`, and `Differentiate::partial` behind the `partial` feature; the Developer must verify the locked API during BUILD.

Required Tech Lead decisions: approve the proposed tolerance values, input/depth limits, decimal-comma rule, deterministic sampling policy, and decomposition feedback granularity. A request to change the spec's numerical method or expand this module's UI/content scope returns this proposal to DESIGN for revision.

## 8. References checked

- [AI Tutor specification, M2 and mathematical checker](../../spec/AI_TUTOR_SPEC.md).
- [`exmex` 0.21.0 `Differentiate::partial` API](https://docs.rs/exmex/0.21.0/exmex/trait.Differentiate.html).
- [`exmex` 0.21.0 documentation](https://docs.rs/exmex/0.21.0/exmex/).

These references confirm the documented parser/evaluator/differentiation surface. They do not establish that the proposed implementation compiles or that a tolerance has been calibrated.

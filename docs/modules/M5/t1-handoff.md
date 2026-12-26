# M5 T1 handoff: tutor content, selection and grading

Date: 2026-12-22.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m5-tutor`.
Base: `3e582e4` (`docs(session): record m5 design approval and assign t1`).
Test plan commit: `ceca8271588194040847f9ffb9b1999dedb78fbb`.
Initial T1 code/content commit: `e0d5fb26561addb67c386de9cac73727bebeb3ab`.
Review request commit: `1d95740cf28d2105de3d06b4c158f6d9754c06de`.
R01 fix commit: `c60c020b275d4faaa51907b6e3b16b3f700ee645`.
R02 fix commit: `1a5b284d5ceaff0ff851e439be2df0e15c9e0eae`.
Review closure commit: `4d3c660c876472d6495abb9ef4dba3d7a307ec88`.
R03 fix commit: `2f75900b1970fe2f0f272a35858b4eb656b91709`.
Status: T1 review corrections R01, R02 and R03 are complete and ready for
Codex re-review; T2 not started; M5 remains `BUILD` and is not `DONE` or merged.
The Owner/Tech Lead locally corrected `docs/STATUS.md` Next actor to DeepSeek
for R03; the accompanying docs commit returns Next actor to Codex.

## Scope completed

T1 implements the approved content and selection layer from
[design](design.md) without T2-T6 session, persistence, diagnosis wiring, hint
delivery, Tauri or UI changes.

- `content/tutor.json` — schema version 1 with 24 reviewed single-skill items:
  - Exactly two distinct items for each of the 12 validated skills.
  - Every item has a title, prompt, two distinct non-empty prepared hints
    (guiding question then rule reminder) and a parallel worked example with
    title, prompt, three detailed steps and an answer.
  - Preserves the four existing Practice item IDs and fields:
    `direct-square`, `product-x-sin-x`, `quotient-sin-x-over-x`,
    `composition-sin-x-squared`.
  - Derivative items declare input form, function, variable/outer variable,
    finite interval, seed and allowed functions. Existing guided product,
    quotient and composition items retain their M3 forms; other derivative items
    use direct answer fields.
  - Prerequisite, definition, composition, limit and implicit items use
    author-verified expression/constant targets and declared domains. Limit items
    target authored constants on domains away from singularities (for example
    the removable hole item targets `4` on `3 < x < 4`), never sampling the
    original limit function near the singularity. Implicit items ask for the
    slope at a specified point as a constant target.
- `crates/tutor-core/src/tutor.rs` (new module, re-exported from `lib.rs`):
  - `TutorCatalog` is built against the already validated concept graph in
    `content/derivatives.json` so concepts/prerequisites have one source of
    truth. `built_in_tutor_catalog()` and `parse_tutor_catalog()` validate
    before serving any item.
  - Typed `TutorContentError` rejects invalid JSON, unsupported version, empty
    content, invalid/duplicate item IDs, unknown concepts, fewer than two items
    per skill, duplicate prompts within a skill, invalid titles/prompts, invalid
    grading declarations, duplicate/empty hints and empty/insufficient worked
    examples. Grading validation checks allowed functions, grammar, variable and
    outer variable, finite ordered interval/domain, function/target
    normalization, and that authored targets/functions are sufficiently defined
    on their declared domain through M2's numerical policy.
  - `select_next_tutor_item(catalog, mastery, previous_item_id)` chooses the
    lowest-mastery skill below inclusive `0.95` whose direct prerequisites are
    all at least `0.95`, using prior `0.3` for missing values and ascending
    concept ID for ties. Fresh profiles select algebraic manipulation; all
    skills at threshold return `TutorSelection::Complete` to offer Practice.
    Missing content returns typed `MissingContent`. Items rotate in content
    order within the selected skill and never repeat back-to-back.
  - `grade_tutor_answer(catalog, item_id, answers)` is deterministic and
    database-free for T1. Derivative items use M2 `check_derivative` /
    `check_decomposition`; expression targets use M2/M4 numerical equivalence
    with the declared domain. Missing/unknown fields return typed request errors;
    malformed learner expressions return `Unverified` with the related field.
  - `TutorItemSummary` is the only serializable public item view and contains
    only ID, concept, title, prompt and answer field names. `TutorItem` itself is
    not serializable; targets, grading definitions, hints and worked examples
    are excluded from summaries and Practice payloads remain unchanged.
- `crates/tutor-core/tests/tutor_content.rs` and
  `crates/tutor-core/tests/tutor_selection.rs` — deterministic T1 tests.

## T1 review corrections

- **R01 (`c60c020`) — scalar answers must be variable-free numeric expressions.**
  Expression items now carry an explicit `scalar` flag in `content/tutor.json` and
  the validated `TutorGrading::Expression` type. The six scalar items (two limits,
  point evaluation, tangent slope and two implicit slopes) require variable-free
  targets and learner answers. A syntactically valid answer containing the declared
  variable now returns `Unverified` with `field: "answer"` and actionable numeric
  expression guidance before M2 equivalence runs, so tolerance-scale terms cannot
  gain `Verified`. Numeric arithmetic (`-6/8`, `6/2`, `19.0`), formula exercises and
  M2 tolerances remain unchanged. The four formula-expression items are explicitly
  non-scalar and retain variable grammar.
- **R02 (`1a5b284`) — difference quotient grammar matches the prompt.**
  `derivative-definition-linear-quotient` now declares answer variable `h` instead
  of `x`. The equivalent quotient `(3*(2+h)+1-7)/h` verifies, the wrong expression
  `(3*(2+h)+1-7)` is `Incorrect`, and an x-based expression is rejected as
  `Unverified` with answer-field feedback. The item remains a formula simplification
  exercise (`scalar: false`).
- **R03 (`2f75900`) — scalar guidance must not disclose numeric examples.**
  Removed `-6/8` and `19.0` from `scalar_variable_unverified` feedback because those
  values are correct answers for `implicit-circle-slope` and
  `composition-evaluate-at-point`. Feedback remains `Unverified` with
  `field: "answer"` and clear variable-free numeric-expression instructions, while
  accepted arithmetic and grading checks are unchanged. Added a regression covering
  both items and asserting the guidance contains no numeric examples.

## Verification evidence

Review red/green evidence:

- **Red at `b4b9592`** (`D:\DevTools\Logs\M5-t1-review-red-b4b9592.txt`):
  `cargo test --locked -p tutor-core --test tutor_content` exited 101 with
  9 passed, 2 failed:
  - R01 regression: `limit-removable-hole must not verify variable expression
    4 + x/10000000, got Verified { evidence: NumericEvidence { valid_points: 20 } }`.
    The loop covers all six scalar items and preserves numeric arithmetic;
    it stopped at the first panic during the red run.
  - R02 regression: `equivalent h quotient must verify, got Unverified { stage:
    None, reason: Input(UnsupportedSymbol("h")), field: Some("answer"), message:
    "The expression could not be checked: unsupported symbol: h." }`.
- **R01 green after `c60c020`** (`D:\DevTools\Logs\M5-t1-r01-green.txt`):
  `tutor_content` 11 passed, 0 failed; workspace fmt/clippy/test exited 0
  (`FMT_EXIT=0 CLIPPY_EXIT=0 TEST_EXIT=0`).
- **R02 red at `c60c020`**
  (`D:\DevTools\Logs\M5-t1-r02-red-c60c020.txt`):
  `difference_quotient_simplification_accepts_h_expression_and_rejects_wrong_answer`
  failed with the same `UnsupportedSymbol("h")` Unverified verdict; exit 101.
- **R02 green after `1a5b284`** (`D:\DevTools\Logs\M5-t1-r02-green.txt`):
  `tutor_content` 12 passed, 0 failed.
- **R03 red at `4d3c660`** (`D:\DevTools\Logs\M5-t1-r03-red-4d3c660.txt`):
  `scalar_variable_guidance_does_not_disclose_numeric_answer_examples` failed with
  both item findings: `composition-evaluate-at-point` and `implicit-circle-slope`
  guidance disclosed numeric examples (`for example -6/8 or 19.0`); exit 101.
- **R03 green after `2f75900`** (`D:\DevTools\Logs\M5-t1-r03-green.txt`):
  `tutor_content` 13 passed, 0 failed.

Final fixed-tree Rust gates
(`D:\DevTools\Logs\M5-t1-r03-final-rust-gates.txt`):

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 149 passed; 0 failed
new T1 coverage: tutor_content 13, tutor_selection 5, tutor unit 1
```

All 24 items were hand-checked in
`every_item_grades_hand_verified_correct_and_wrong_answers`: every authored
correct answer returns `Verified` and every curated wrong answer returns
`Incorrect`. Tests also cover coverage/IDs/prompts, preserved Practice IDs,
M2/M4 grading forms, limit/implicit safe constant targets and domains,
equivalent/wrong expression answers, malformed fields, all validation failure
categories, scalar flags and variable-free scalar enforcement for every scalar
item, h-grammar difference-quotient regression, selection fresh profile / ties /
prior / inclusive threshold / all-mastered / every-skill rotation,
missing-content typed error and safe summary payload keys.

Full workspace gates:

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 149 tests passed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Logs: final R03 Rust gates and tests
`D:\DevTools\Logs\M5-t1-r03-final-rust-gates.txt`; final R03 frontend gates
`D:\DevTools\Logs\M5-t1-r03-final-frontend-gates.txt`; review red/green logs
listed above; prior review logs remain under `M5-t1-*` (148 tests at `7f5ccb1`,
145 tests at initial `e0d5fb2`).

Static boundary audit (`D:\DevTools\Logs\M5-t1-r03-boundary-audit.txt`):
production `tutor.rs` (before `#[cfg(test)]`) has zero `.unwrap(`/`.expect(` and
no Tauri, network, LLM or async runtime references; `Cargo.toml`/`Cargo.lock`
unchanged since base `3e582e4`. No new dependency was added. All existing
Practice and M2-M4 tests remain green; the four built-in Practice
exercises/IDs are preserved.

## Changed files

- `content/tutor.json` (new; scalar flags and R02 `h` grammar update).
- `crates/tutor-core/src/tutor.rs` (new; R01 scalar validation/feedback, R03
  disclosure-safe guidance), `crates/tutor-core/src/lib.rs` (module and re-exports).
- `crates/tutor-core/tests/tutor_content.rs` (new; R01/R02/R03 regressions added),
  `crates/tutor-core/tests/tutor_selection.rs` (new).
- `docs/modules/M5/test-plan.md`, `docs/modules/M5/t1-handoff.md` (new/updated).
- `docs/STATUS.md` (updated for T1 handoff, local Next actor correction and review
  re-request).

## Limitations and next action

- T1 only: no session state machine, SQLite migration/transactions, hint
  delivery, diagnosis/reteaching integration, Tauri commands or Tutor UI; T2-T6
  are `NOT RUN` and not claimed. T5 preview work must reuse the same scalar
  variable-free validation to stay consistent with grading.
- Numerical verification is evidence on seeded sample points, not symbolic
  proof; BKT defaults remain uncalibrated; no learner-improvement claim.
- Limit/implicit targets are constant answers so grading never samples near a
  singularity; authored content targets/domains/steps were hand-reviewed by the
  Developer, and independent review is still required.
- Independent review belongs to Codex; final sign-off/merge remains with the
  Owner/Tech Lead. Untracked Owner files `1.ipynb` and `run.md` were preserved
  untouched.
- Next action: Codex re-review of R03 fix `2f75900` (with R01/R02 closed)
  before T2. `docs/STATUS.md` Next actor was locally corrected to DeepSeek for
  R03 and this handoff returns it to Codex. Developer pauses here.

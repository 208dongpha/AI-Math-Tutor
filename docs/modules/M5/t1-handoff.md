# M5 T1 handoff: tutor content, selection and grading

Date: 2026-12-22.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m5-tutor`.
Base: `3e582e4` (`docs(session): record m5 design approval and assign t1`).
Test plan commit: `ceca8271588194040847f9ffb9b1999dedb78fbb`.
T1 code/content commit: `e0d5fb26561addb67c386de9cac73727bebeb3ab`.
Status: T1 complete and ready for Codex independent review; T2 not started; M5
remains `BUILD` and is not `DONE` or merged.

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

## Verification evidence

Focused/workspace Rust tests (`D:\DevTools\Logs\M5-t1-cargo-test.txt`):

```text
cargo test --locked --workspace                                   exit 0
145 passed; 0 failed across all Rust targets
new T1 coverage: tutor_content 9, tutor_selection 5, tutor unit 1
```

All 24 items were hand-checked in
`every_item_grades_hand_verified_correct_and_wrong_answers`: every authored
correct answer returns `Verified` and every curated wrong answer returns
`Incorrect`. Tests also cover coverage/IDs/prompts, preserved Practice IDs,
M2/M4 grading forms, limit/implicit safe constant targets and domains,
equivalent/wrong expression answers, malformed fields, all validation failure
categories, selection fresh profile / ties / prior / inclusive threshold /
all-mastered / every-skill rotation, missing-content typed error and safe
summary payload keys.

Full workspace gates:

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 145 tests passed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Logs: Rust fmt/clippy `D:\DevTools\Logs\M5-t1-rust-gates.txt`; Rust tests
`D:\DevTools\Logs\M5-t1-cargo-test.txt`; frontend gates
`D:\DevTools\Logs\M5-t1-frontend-gates.txt`; focused first run
`D:\DevTools\Logs\M5-t1-focused-tests-01.txt`.

Static boundary audit (`D:\DevTools\Logs\M5-t1-boundary-audit.txt`): production
`tutor.rs` (before `#[cfg(test)]`) has zero `.unwrap(`/`.expect(` and no Tauri,
network, LLM or async runtime references; `Cargo.toml`/`Cargo.lock` unchanged
since base `3e582e4`. No new dependency was added. All existing Practice and
M2-M4 tests remain green; the four built-in Practice exercises/IDs are
preserved.

## Changed files

- `content/tutor.json` (new).
- `crates/tutor-core/src/tutor.rs` (new), `crates/tutor-core/src/lib.rs`
  (module and re-exports).
- `crates/tutor-core/tests/tutor_content.rs`,
  `crates/tutor-core/tests/tutor_selection.rs` (new).
- `docs/modules/M5/test-plan.md`, `docs/modules/M5/t1-handoff.md` (new).
- `docs/STATUS.md` (updated for T1 handoff/review).

## Limitations and next action

- T1 only: no session state machine, SQLite migration/transactions, hint
  delivery, diagnosis/reteaching integration, Tauri commands or Tutor UI; T2-T6
  are `NOT RUN` and not claimed.
- Numerical verification is evidence on seeded sample points, not symbolic
  proof; BKT defaults remain uncalibrated; no learner-improvement claim.
- Limit/implicit targets are constant answers so grading never samples near a
  singularity; authored content targets/domains/steps were hand-reviewed by the
  Developer, and independent review is still required.
- Independent review belongs to Codex; final sign-off/merge remains with the
  Owner/Tech Lead. Untracked Owner files `1.ipynb` and `run.md` were preserved
  untouched.
- Next action: Codex independent review of the M5 test plan, T1 content and
  core implementation (`e0d5fb2`) before T2. Developer pauses here.

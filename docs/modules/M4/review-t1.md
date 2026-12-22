# M4 T1 independent review

Date: 2026-12-20.
Reviewer: Codex, Architect and Reviewer.
Reviewed commit: `072afeca390e8281c9ba55ff1555b7ebfa646c55` (T1 remediation).
Base: `d204c40` (approved M4 design).
Branch: `feat/m4-learner-model`.
Verdict: approved after remediation; no open blocker or major finding for T1.

## Standards

No hard violation found in the reviewed T1 diff. The implementation keeps catalog validation and business logic in `tutor-core`, adds no dependency, and preserves the existing M3 exercise definitions.

## Spec

### M4-T1-R01 — major, resolved: internal error-answer templates were exposed to the React UI

- **Evidence:** `PracticeExercise` derives `Serialize` and now includes `error_templates` in `crates/tutor-core/src/practice.rs` (around line 180). The Tauri command `list_practice_exercises` returns `Vec<PracticeExercise>` directly (`src-tauri/src/commands.rs`, around line 116), so every exercise's typical incorrect answers are included in the frontend response.
- **Impact:** These templates are intended for Rust-side error classification. Sending them to the UI exposes the answer patterns before classification and crosses the spec's boundary that Rust owns correctness and diagnosis decisions. The UI has no need for this field.
- **Required fix:** Keep templates available to Rust classification while omitting them from the serialized exercise-list response, or introduce a UI DTO that contains only display fields. Add a regression test at the command/serialization boundary proving that `errorTemplates` is absent from the UI payload while the core catalog retains it.

**Resolution at `072afec`:** `PracticeExercise.error_templates` has `#[serde(skip_serializing)]`, and the Tauri boundary test serializes the real exercise-list command result, asserts all four UI records omit `errorTemplates`, and confirms the core catalog still retains the templates. The chosen fix leaves existing exercise snapshot fields unchanged and does not change catalog content.

## Verification

- `git diff --check d204c40..0e28133` — passed.
- `cargo test --locked -p tutor-core --test practice_catalog` — passed, 9 tests.
- `cargo test --locked -p ai-math-tutor-desktop practice_exercise_ui_payload_omits_internal_error_templates` — passed, 1 test.
- `git diff --check 9ebd240..072afeca390e8281c9ba55ff1555b7ebfa646c55` — passed.
- DeepSeek's full-workspace gate results are recorded in `docs/modules/M4/t1-handoff.md`; this review independently reran the focused catalog suite only.
- The four M3 exercise IDs, prompts, forms, functions, variables, intervals, seeds and allowed-function sets remain unchanged in `content/derivatives.json`; only catalog metadata and error templates were added.

## Next step

T1 is approved. DeepSeek may prepare the spec-derived M4 test plan and begin T2 BKT calculation and atomic attempt/mastery/event persistence. M4 remains in BUILD and is not DONE.

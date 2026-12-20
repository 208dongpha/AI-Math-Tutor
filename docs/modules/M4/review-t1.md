# M4 T1 independent review

Date: 2026-12-20.
Reviewer: Codex, Architect and Reviewer.
Reviewed commit: `0e28133decae216ae299dd47d77755e20a199d99`.
Base: `d204c40` (approved M4 design).
Branch: `feat/m4-learner-model`.
Verdict: changes required; do not begin T2 until the major finding is fixed and re-reviewed.

## Standards

No hard violation found in the reviewed T1 diff. The implementation keeps catalog validation and business logic in `tutor-core`, adds no dependency, and preserves the existing M3 exercise definitions.

## Spec

### M4-T1-R01 — major: internal error-answer templates are exposed to the React UI

- **Evidence:** `PracticeExercise` derives `Serialize` and now includes `error_templates` in `crates/tutor-core/src/practice.rs` (around line 180). The Tauri command `list_practice_exercises` returns `Vec<PracticeExercise>` directly (`src-tauri/src/commands.rs`, around line 116), so every exercise's typical incorrect answers are included in the frontend response.
- **Impact:** These templates are intended for Rust-side error classification. Sending them to the UI exposes the answer patterns before classification and crosses the spec's boundary that Rust owns correctness and diagnosis decisions. The UI has no need for this field.
- **Required fix:** Keep templates available to Rust classification while omitting them from the serialized exercise-list response, or introduce a UI DTO that contains only display fields. Add a regression test at the command/serialization boundary proving that `errorTemplates` is absent from the UI payload while the core catalog retains it.

## Verification

- `git diff --check d204c40..0e28133` — passed.
- `cargo test --locked -p tutor-core --test practice_catalog` — passed, 9 tests.
- DeepSeek's full-workspace gate results are recorded in `docs/modules/M4/t1-handoff.md`; this review independently reran the focused catalog suite only.
- The four M3 exercise IDs, prompts, forms, functions, variables, intervals, seeds and allowed-function sets remain unchanged in `content/derivatives.json`; only catalog metadata and error templates were added.

## Next step

DeepSeek fixes M4-T1-R01, adds the boundary regression test, reruns required gates, commits and pushes the fix, then sends a Herdr handoff for re-review. T2 remains pending.

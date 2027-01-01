# M5 T6 review-fix handoff: Practice localization (R01) and Tutor draft retention (R02)

Date: 2027-01-01.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `main` (main-only policy; no topic branch created).
Reviewed findings: [review-t6.md](review-t6.md) (`M5-T6-R01`, `M5-T6-R02`).
Product commits already on `main`:

- `3bbf28e` — `feat(ui): localize practice exercises and render authored math` (R01)
- `746b504` — `fix(ui): preserve tutor drafts across language changes` (R02)

Status: R01 and R02 are implemented with regression tests; workspace gates pass on the exact review-fix tree `746b504`. Native Windows/WebView2 recheck of both screens requested by the review is **NOT RUN** in this Linux gate session and remains required before sign-off. M5 remains **not DONE**; Codex independent re-review and Owner/Tech Lead sign-off remain required.

## Resolved findings

### M5-T6-R01 (major) — Practice still showed English

Resolution:

- `content/derivatives.json` version 3 now carries required reviewed Vietnamese display metadata: `vi.name` for all 12 concepts and `vi.title`/`vi.prompt` for all 4 exercises. `SUPPORTED_CATALOG_VERSION` moved from 2 to 3 so version-2 catalogs are rejected by validation; English concept/title/prompt, IDs, functions, intervals, seeds, allowed functions and grading definitions are unchanged.
- Core `PracticeExercise` keeps canonical English fields for grading and persisted `attempts.exercise` snapshots. The new safe `PracticeExerciseView` projection (`PracticeExercise::view_in` / `ExerciseCatalog::exercises_in`) serves localized concept/title/prompt; `vi` metadata and `errorTemplates` never serialize to the frontend.
- `list_practice_exercises` accepts optional `language` (`None`/`"en"` default, `"vi"` supported, others return `INVALID_INPUT`) and returns the safe localized view. `src/api.ts` sends the active language; `PracticeView` reloads the catalog on language change, keeps the selected exercise/draft/preview/confirmation, and renders authored title/prompt math through `formatAuthoredMath` + KaTeX/MathML.
- Regression tests:
  - Rust `practice_catalog`: 12 passed, covering Vietnamese metadata for all concepts/exercises, rejection of missing/empty/malformed localized metadata and version 2, separate localized view vs canonical English serialization.
  - Rust desktop/Tauri: 18 passed, including `practice_catalog_localizes_all_exercises_and_persists_canonical_attempts` (all 4 exercises in both languages, safe payload without hidden fields, `INVALID_INPUT` for unsupported language, canonical stored `attempts.exercise` after a Verified Vietnamese-era submission with no `vi` metadata).
  - Frontend `PracticeView.test.tsx`: all 4 exercises verified in Vietnamese and English with localized concept/title/prompt and KaTeX/MathML; switching language with draft `2x`, preview and confirmation keeps the exercise, draft, preview and confirmation in both directions.

### M5-T6-R02 (major) — switching languages discarded Tutor input

Resolution:

- `TutorView` still reloads the localized snapshot on language changes, but computes `preserveDraft` using `sameTutorPosition` (same `sessionId`, `revision`, `phase` and `item?.id`). When it matches, draft, preview and confirmation are preserved and step focus is not moved; only previewing is reset and the pending preview request is invalidated. When the position changes (new item/revision/phase), draft state is cleared and focus is restored, so a new item cannot inherit old answers. Restart/continue/submit behavior remains unchanged.
- Regression tests in `TutorView.test.tsx`:
  - `preserves the Tutor draft, preview and confirmation across language switches in both directions` — English draft `x^2 + 4*x + 4`, preview and confirmation survive EN -> VI -> EN on the same snapshot/revision/item with `start_or_resume_tutor` calls `en`, `vi`, `en`.
  - `does not carry a Tutor draft onto a new item returned after a language switch` — Vietnamese reload returning revision 2 item `algebra-factor-difference` renders an empty Answer field.
- Full frontend suite: 112 passed in 10 files.

## Catalog version and compatibility notes

- **Practice catalog**: `content/derivatives.json` and `SUPPORTED_CATALOG_VERSION` are **3**. The schema now requires localized display metadata; version-2 files are intentionally rejected. Stored Practice attempts persist canonical exercise snapshots and are unaffected; no SQLite migration was added or needed.
- **Tutor catalog**: remains version **1** and `content/tutor.json` is unchanged by these fixes.

## Quality gates (exact tree `746b504`)

Environment: Linux Ubuntu 26.04 with isolated user-space/temporary toolchains (rustc/cargo 1.101.0, Node 24.24.0, npm 11.21.3, Clang 21 with extracted GTK/WebKitGTK dev packages). Evidence: [evidence/t6-r01-r02-gates.txt](evidence/t6-r01-r02-gates.txt).

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 210 Rust tests passed, 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm test                                                          exit 0, 112 frontend tests passed in 10 files
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
```

Rust test breakdown (210): 18 desktop, 39 tutor-core unit, diagnosis 8, error classification 8, LLM mock 21, M4 evaluation 5, math checker 7, math decomposition 9, math normalization 8, math review regressions 2, practice catalog 12, practice core 5, practice mastery 6, tutor content 15, tutor hints 20, tutor preview 3, tutor selection 5, tutor session 19.

## Product files changed by the fixes

`content/derivatives.json`; `crates/tutor-core/src/{language,lib,practice,tutor}.rs`; `crates/tutor-core/tests/practice_catalog.rs`; `src-tauri/src/commands.rs`; `src/api.ts`; `src/components/{PracticeView,TutorView}.tsx`; `src/components/{PracticeView,TutorView}.test.tsx`; `src/App.test.tsx`.

## Documentation updated in the follow-up docs commit

- [design.md](design.md): T6 review-fix addendum (Practice localization, catalog version 3, Tutor draft retention).
- [test-plan.md](test-plan.md): M5-AC7 checks derived from `review-t6.md`.
- [test-report.md](test-report.md): updated AC/failure-path evidence and section 8 review-fix verification/gates.
- [walkthrough.md](walkthrough.md): bilingual Practice behavior, draft retention, version decision, manual verification steps and expected counts.
- [evidence/t6-r01-r02-gates.txt](evidence/t6-r01-r02-gates.txt): gate log summary.
- `README.md`, `docs/modules/M5/t6-handoff.md`, `docs/STATUS.md`.

## Limitations and next action

- Native Windows/WebView2 recheck of the Practice screen (R01) and Tutor language switching with drafts (R02) is **NOT RUN** in this Linux environment. The review asked to recheck both screens natively after regression tests and gates; Owner/Codex must perform that recheck before sign-off.
- No new scope or architecture change beyond the review-mandated display projection and draft retention was introduced; Tutor grading/DB/optional-LLM paths are unchanged.
- Next action: Codex independent re-review of `3bbf28e`, `746b504` and this evidence, followed by native recheck and Owner/Tech Lead sign-off. M5 is not marked `DONE`.

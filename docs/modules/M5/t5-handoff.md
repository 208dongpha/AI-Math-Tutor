# M5 T5 handoff: Tutor Tauri commands and Dusk interface

Date: 2026-12-26.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m5-tutor`.
Base: `0c90558` (`docs(session): approve m5 hints and assign tutor interface`).
Preview commit: `6bdd8c98c903cef839ea530c566acc3eef91cde8`.
Tauri command commit: `d8533df7d465515e36fa1e4c68918aa50f8e0830`.
Tutor UI commit: `ff0e0d163d212cbd53ed362277608c51da62851b`.
Status: T5 complete and ready for Codex review before T6; T6 native walkthrough/QA not started; M5 remains `BUILD` and is not `DONE` or merged.

## Scope completed

T5 exposes the T1-T4 deterministic tutoring loop through thin Tauri commands
and an accessible English Dusk Tutor view alongside the existing Practice
view. Business rules remain in `tutor-core`; the desktop shell only maps
requests/errors and the frontend renders safe snapshot fields.

### Core preview (`6bdd8c9`)

`crates/tutor-core/src/tutor.rs` adds:

- `TutorPreview { item_id, fields }` where each field reuses the safe
  `FieldPreview { field, normalized, display }` shape from Practice.
- `TutorPreviewError` with `TUTOR_ITEM_NOT_FOUND`, `INVALID_TUTOR_REQUEST` and
  field-aware `INVALID_TUTOR_EXPRESSION` codes plus `field()`.
- `preview_tutor_answer(catalog, item_id, answers)`: validates the item's named
  answer fields, normalizes each learner expression with the item's T1
  grammar/variables (including composition outer variable), and returns
  KaTeX-safe display text (`display_math_from_normalized`) without serializing
  targets, grading definitions, hints or worked examples.

Focused tests in `crates/tutor-core/tests/tutor_preview.rs` (3):
preview forms for direct/expression/scalar/product/composition and display
text; malformed/missing/extra/unknown-item field errors with field identity;
and exact serialized safe preview shape with hidden keys absent.

### Tauri commands (`d8533df`)

`src-tauri/src/commands.rs` adds thin commands and registers them in
`src-tauri/src/lib.rs`:

- `preview_tutor_answer(item_id, answers)` -> `TutorPreview`/field-aware
  `ApiError`.
- `start_or_resume_tutor()` -> `TutorSessionSnapshot`.
- `restart_tutor_session()` -> new `TutorSessionSnapshot` explicitly preserving
  prior session/attempt/mastery history.
- `submit_tutor_answer(session_id, revision, answers)` -> `TutorSubmission`.
  Uses `tutor_core::submit_tutor_answer` with prepared hints only, so disabling
  or stopping Ollama performs zero model calls. Rust resolves the current item,
  phase and shown hint level from committed session state.
- `continue_tutor(session_id, revision)` -> `TutorSessionSnapshot` from
  Reteach.

Database work runs in short `spawn_blocking` tasks using the existing shared
SQLite slot; preview and catalog validation stay synchronous. `ApiError`
mapping preserves stable `{ code, message, field? }` error codes and never
includes hidden targets, raw prompts/templates or counterexample evidence.

Boundary tests added in `commands.rs` (4, bringing desktop unit tests to 12):

- `tutor_preview_command_is_field_aware_and_safe`: direct preview, malformed
  `vPrime` field error identity/serialization, missing fields, unknown item,
  no hidden keys in preview.
- `tutor_commands_return_safe_snapshots_offline_hints_and_continue_flow`:
  safe start/submission snapshot keys, no hidden target/rule/worked-example
  payload leakage, incorrect verdict without counterexample/evidence, prepared
  guiding hint then prepared rule reminder with source `prepared`, stale
  revision rejection with no extra attempt, third-incorrect Reteach worked
  example, stale continue rejection, and successful continue reset.
- `tutor_commands_cover_diagnosis_probes_reteach_and_continue`: seeded
  product-rule session enters Diagnosis on third incorrect with active probe
  `product-x-exp`, rotates probe to `product-x-sin-x`, reaches Gap Reteach for
  `product-rule` with authored worked example, then continues to Present with
  episode reset.
- `tutor_restart_recovers_legacy_v2_reteach_and_content_mismatch`:
  legacy-v2-shaped Reteach row with `reteach_decision = NULL` returns
  `TUTOR_SESSION_CORRUPT` without modifying history; explicit restart creates a
  new session while preserving old row/attempt/mastery/event rows and reopens to
  the restarted session. A stored content-version mismatch returns
  `TUTOR_CONTENT_VERSION_MISMATCH`, preserves learning history and also
  recovers through explicit restart.

The existing `db.rs` v1/v2 migration tests remain green, including legacy v2
Reteach rows preserving their null decision.

### Accessible English Dusk Tutor view (`ff0e0d1`)

New `src/components/TutorView.tsx`, typed API bridge in `src/api.ts`/`src/types.ts`,
and `Tutor` navigation entry alongside Practice in `src/App.tsx`:

- **Start/resume:** loads `start_or_resume_tutor` with loading/error states.
- **KaTeX preview and confirmation:** each answer field requires `Preview`
  then `Confirm formulas` before `Check answer` is enabled; previews render
  through existing `MathText` KaTeX (`htmlAndMathml`, `trust: false`) and show
  normalized text. Any edit immediately clears preview, confirmation, field
  errors, stale action errors and old feedback.
- **Field-aware errors and focus:** preview/submission validation errors map to
  the highlighted input with `aria-invalid`, `aria-describedby`, a field alert,
  and focus moved to the first invalid field. Feedback is announced through
  live regions and focus moves to the feedback heading; step headings receive
  focus after recovery/continue/restart transitions. `focusAndReveal` uses
  `focus({ preventScroll: true })` plus guarded `scrollIntoView({ block:
  "nearest" })` for narrow screens.
- **Stale and duplicate request handling:** duplicate in-flight submissions are
  blocked; a stale backend submission (`TUTOR_STALE_REVISION`) preserves the
  draft and offers `Reload latest session`; older preview responses are ignored
  after an edit; save failures preserve the draft/preview and offer
  `Retry saving attempt`.
- **Offline prepared hints:** only current `snapshot.hint` renders
  (`Hint 1 of 2` guiding question / `Hint 2 of 2` rule reminder) with the
  `Prepared offline hint` source label. No Ollama call is made by T5 commands.
- **Probes, Reteach, Continue and completion:** Diagnosis phase shows
  `Diagnosis probe` progression; gap Reteach shows authored worked-example
  prompt, ordered steps and answer; Inconclusive/no-hypothesis Reteach states
  the uncertainty in English; Continue calls `continue_tutor`; Complete offers
  `Go to Practice`.
- **Restart recovery:** `TUTOR_SESSION_CORRUPT` (legacy v2 Reteach without a
  committed decision) and `TUTOR_CONTENT_VERSION_MISMATCH` show safe English
  guidance and an explicit `Restart session` action that preserves history.
- **Dusk styling/narrow layout:** reuses existing Dusk tokens/hero/panel styles,
  adds tutor card/hint/feedback/reteach/complete styles without starfield
  background images on reading/form surfaces, `scroll-margin-top`, visible
  focus outlines, and single-column fields/padding adjustments under 720px.
  Practice view and its command/UI tests are unchanged.

Frontend tests added: `src/components/TutorView.test.tsx` (10 tests covering
the flows above), `src/App.test.tsx` Tutor navigation integration test, and
`src/styles.test.ts` Tutor surface/narrow-layout assertions. Total frontend:
9 test files, 83 tests, all passing.

## Verification evidence

Focused feature gates and final workspace gates (all exit 0):

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 197 passed; 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
npm test                                                          exit 0, 83 tests passed in 9 files
```

Per-feature logs:

- Preview: `D:\DevTools\Logs\M5-t5-preview-rust-gates.txt`,
  `M5-t5-preview-frontend-gates.txt` (193 Rust tests at that point).
- Commands: `D:\DevTools\Logs\M5-t5-commands-rust-gates.txt`,
  `M5-t5-commands-frontend-gates.txt` (197 Rust tests at that point).
- UI: `D:\DevTools\Logs\M5-t5-ui-rust-gates.txt`,
  `M5-t5-ui-frontend-gates.txt` (197 Rust + 83 frontend tests).
- Boundary: `D:\DevTools\Logs\M5-t5-boundary-audit.txt`.

Rust breakdown (197 total, 0 failed): desktop unit 12 (including 4 new Tauri
tutor boundary tests); `tutor-core` unit 39; diagnosis 8; error classification
8; llm mock 21; m4 evaluation 5; math checker 7; math decomposition 9; math
normalization 8; math review regressions 2; practice catalog 9; practice core
5; practice mastery 6; tutor content 13; tutor hints 19; tutor preview 3;
tutor selection 5; tutor session 18.

Static boundary audit: production `tutor.rs`, `hints.rs`, `session.rs` and
`src-tauri/src/commands.rs` have zero runtime `.unwrap(`/`.expect(`, no direct
network/Ollama/async-runtime dependency in core, and no dependency manifest or
lockfile changes (`Cargo.toml`/`Cargo.lock`/`package.json`/`package-lock.json`
unchanged). Business rules stay in `tutor-core`; Tauri commands are thin.

## Changed files

- `crates/tutor-core/src/tutor.rs`, `crates/tutor-core/src/lib.rs` (safe
  `TutorPreview`, field-aware `TutorPreviewError`, `preview_tutor_answer` and
  exports).
- `crates/tutor-core/tests/tutor_preview.rs` (3 new preview tests).
- `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs` (Tauri tutor commands,
  error mappings, task helpers and 4 boundary tests).
- `src/types.ts`, `src/api.ts`, `src/messages.ts` (Tutor safe types, command
  bridge, English error guidance).
- `src/components/TutorView.tsx`, `src/components/TutorView.test.tsx` (Tutor UI
  and 10 tests).
- `src/components/Icons.tsx`, `src/App.tsx`, `src/App.test.tsx` (Tutor
  navigation alongside Practice and integration test).
- `src/styles.css`, `src/styles.test.ts` (Dusk Tutor styles, focus/scroll
  margins, narrow layout and CSS assertions).
- `docs/modules/M5/t5-handoff.md`, `docs/STATUS.md`.

## Limitations and next action

- T5 automated coverage uses Rust boundary tests with temporary SQLite files and
  Vitest/jsdom with mocked Tauri invoke. Native Windows/WebView2 window checks and
  the complete native session walkthrough remain T6 work and are `NOT RUN`.
- Tauri `submit_tutor_answer` uses prepared authored hints only (zero model
  calls when Ollama is stopped/disabled). T4's optional bounded Ollama phrasing
  API remains available in `tutor-core::hints`; T5 adds no UI toggle/network wait,
  and T4 recorded live-Ollama acceptance rates as unmeasured.
- Legacy v2 migration itself is covered by the existing `db.rs` v2 migration
  test; the Tauri boundary test exercises the migrated legacy-v2 Reteach shape
  (null committed decision) and explicit restart through commands. Restart
  preserves prior sessions/attempts/mastery/events and requires an explicit user
  action by design.
- Numerical verdicts remain evidence on seeded samples, not symbolic proof;
  BKT estimates are uncalibrated and no learner-improvement claim is made.
- Untracked Owner files `1.ipynb` and `run.md` were preserved untouched.
- Independent review belongs to Codex; final sign-off/merge belongs to Owner/Tech
  Lead. Next action: Codex review of T5 (`6bdd8c9`, `d8533df`, `ff0e0d1`) before
  T6. Developer pauses before T6.

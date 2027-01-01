# M5 T6 re-review fix handoff: pending Tutor mutation and language race (R03)

Date: 2027-01-01.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `main` (main-only policy; no topic branch created).
Reviewed finding: [review-t6.md](review-t6.md) `M5-T6-R03` (major), independent re-review of `3bbf28e`/`746b504` with handoff `cd34a7c`.
Product commit on `main`: `1cfc1f8` — `fix(ui): keep latest tutor language during pending mutations`.
Status: R03 is fixed with fail-first deferred tests and a gated fake-client Rust test; all workspace gates pass on `1cfc1f8`. Native Windows/WebView2 recheck remains **NOT RUN** on this Linux gate host and is still required before sign-off. M5 remains **not DONE**; Codex independent re-review and Owner/Tech Lead sign-off remain required.

## Problem reproduced before the fix

On pre-fix tree `746b504`, new `TutorView.test.tsx` tests using deferred promises produced **3 failed | 22 passed (25)** (`npm test -- src/components/TutorView.test.tsx`):

- pending submit resolving after the Vietnamese language refresh left English title/content and an empty Answer field (`keeps the latest language, draft and feedback when a pending submit resolves after the language refresh`);
- stale English restart response overwrote the Vietnamese restarted session;
- stale English continue response overwrote the Vietnamese next item.

Exact failure output: [evidence/t6-r03-failing-tests.txt](evidence/t6-r03-failing-tests.txt).

## Resolution in `1cfc1f8`

- `TutorView` now tracks the language of the loaded snapshot (`snapshotLanguageRef`), a monotonically increasing load sequence (`loadSequenceRef`), the live language ref, and the active language refresh (`pendingLoadRef`).
- `restartSession`, `submitCurrent` and `continueSession` capture `requestLanguage`. If the current language still matches on resolution, their response installs normally. If the language changed while pending, the newer semantic snapshot position is recorded and the component reconciles with the latest language:
  - keep an already current-language snapshot at the same (or newer) position;
  - wait for an active current-language refresh of that position, or start one;
  - when a refresh returns an older session id or revision than the known semantic snapshot, ignore it and reload the latest revision.
- A submit whose verdict keeps the retry draft (Incorrect or Unverified on the same unchanged exercise) explicitly restores the submitted answer values, so the draft survives a language refresh that cleared state earlier. Verified answers and position changes still clear answers, preview and confirmation as before.
- Normal `TutorView` language-switch behavior, draft/preview/confirmation retention and new-item clearing remain in place. No grading, persistence, schema, LLM or catalog contract changed.
- Backend contract test added in `src-tauri/src/commands.rs`: `tutor_phrasing_commits_before_awaiting_model_and_language_refresh_sees_committed_revision` uses a gated fake `LlmClient` to block optional phrasing after commit, then verifies a concurrent Vietnamese resume sees committed revision 2, wrong count 1, hint level 1 and localized prepared hint; after release the submission returns revision 2 and both EN/VI projections localize correctly (fake called once, one attempt stored).

## Regression coverage added

Frontend `TutorView.test.tsx` (5 new tests; total 117 frontend tests):

1. pending submit, language refresh resolves first — final Vietnamese content, editable incorrect draft, attempt feedback, no stale confirmation, Check answer disabled;
2. pending submit resolves before language refresh — same final assertions;
3. stale older language refresh after newer committed submission — older revision ignored and a second Vietnamese refresh at revision 2 applied;
4. stale restart response after language refresh — Vietnamese restarted session preserved;
5. stale continue response after language refresh — Vietnamese next item preserved and draft cleared.

Existing new-item clearing test remains green. Rust desktop tests increased from 18 to 19 with the gated fake `LlmClient` test.

## Workspace gates on `1cfc1f8`

Environment: Linux Ubuntu 26.04 with isolated user-space/temporary toolchains (rustc/cargo 1.101.0, Node 24.24.0, npm 11.21.3, Clang 21 resource files with extracted GTK/WebKitGTK dev packages). Evidence: [evidence/t6-r03-gates.txt](evidence/t6-r03-gates.txt).

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 211 Rust tests passed, 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm test                                                          exit 0, 117 frontend tests passed in 10 files
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
```

Rust breakdown (211): 19 desktop, 39 tutor-core unit, diagnosis 8, error classification 8, LLM mock 21, M4 evaluation 5, math checker 7, math decomposition 9, math normalization 8, math review regressions 2, practice catalog 12, practice core 5, practice mastery 6, tutor content 15, tutor hints 20, tutor preview 3, tutor selection 5, tutor session 19.

## Changed files (product commit `1cfc1f8`)

`src/components/TutorView.tsx`; `src/components/TutorView.test.tsx`; `src-tauri/src/commands.rs`.

## Documentation updates in the follow-up docs commit

- [design.md](design.md): R03 review-fix addendum (coordination model, draft policy, backend boundary).
- [test-plan.md](test-plan.md): M5-AC8 checks derived from `review-t6.md`.
- [test-report.md](test-report.md): updated AC/failure-path rows and section 9 R03 evidence/gates.
- [walkthrough.md](walkthrough.md): updated race handling, expected counts and limitations.
- [evidence/t6-r03-failing-tests.txt](evidence/t6-r03-failing-tests.txt), [evidence/t6-r03-gates.txt](evidence/t6-r03-gates.txt).
- `docs/modules/M5/t6-handoff.md`, `README.md`, `docs/STATUS.md`.

## Limitations and next action

- Native Windows/WebView2 recheck of R01/R02/R03 remains **NOT RUN** in this Linux environment; Owner/Codex must perform it before sign-off.
- Optional phrasing live accepted behavior remains a recorded prior limitation; this fix uses deterministic gated/deferred tests with fake client and mocked invoke.
- Next action: Codex independent re-review of `1cfc1f8` and this evidence, then Owner/Tech Lead sign-off. Notify Codex via Herdr when ready; M5 is not marked `DONE`.

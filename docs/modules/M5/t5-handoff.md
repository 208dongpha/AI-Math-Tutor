# M5 T5 handoff: Tutor Tauri commands, review fixes, brand icon and bilingual Riptide shell

Date: 2026-12-26.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m5-tutor`.
Base: `0c90558` (`docs(session): approve m5 hints and assign tutor interface`).
Preview commit: `6bdd8c98c903cef839ea530c566acc3eef91cde8`.
Tauri command commit: `d8533df7d465515e36fa1e4c68918aa50f8e0830`.
Tutor UI commit: `ff0e0d163d212cbd53ed362277608c51da62851b`.
Brand icon commit: `3c097dce5f92982da16e7d5b71c2d62407e86fb4`.
Optional phrasing backend commit: `1fe46d4563db836358e57da97e5dda35747c174a`.
R01-R03 frontend commit: `d589e29df54765ce37d0d4f9974ff57c45676180`.
Bilingual Riptide chat shell / collapse commit: `611912418000beac0f2aeafcea72e9f86a433497`.
Status: T5 baseline and R01-R03 fixes passed Codex review. The Owner icon request and chat-first bilingual shell / persistent sidebar collapse / Riptide replacement are integrated on `main` at `91ac25a` (2026-12-27). T6 native walkthrough/QA was subsequently completed and is recorded in [t6-handoff.md](t6-handoff.md), [test-report.md](test-report.md) and [walkthrough.md](walkthrough.md); M5 remains under independent review and is not `DONE`. Final sign-off remains with the Owner/Tech Lead.

## Scope completed

T5 exposes the T1-T4 deterministic tutoring loop through thin Tauri commands and a Dusk-derived accessible Tutor view alongside Practice. Post-review work fixed R01-R03 and applied the Owner's brand icon and UI/theme direction changes. Business rules remain in `tutor-core`; the desktop shell maps requests/errors and renders safe snapshot fields.

### Core preview, Tauri commands and baseline Tutor UI (`6bdd8c9`, `d8533df`, `ff0e0d1`)

- `tutor-core` provides safe `TutorPreview` fields, field-aware `TutorPreviewError` and `preview_tutor_answer` using T1 grammar/variables and KaTeX-safe display text without exposing hidden targets, grading definitions, hints or worked examples.
- Tauri commands `preview_tutor_answer`, `start_or_resume_tutor`, `restart_tutor_session`, `submit_tutor_answer` and `continue_tutor` return safe snapshots/field-aware errors, enforce stale revisions and preserve history on explicit restart. Database work runs in short `spawn_blocking` tasks using the shared SQLite slot; core content/target/worked-example payloads are not serialized to the UI.
- Baseline Tutor UI provides start/resume, KaTeX preview and confirmation, field-aware errors/focus, stale/duplicate request handling, prepared offline hints, Diagnosis probes, worked-example Reteach, Continue, Complete and explicit restart recovery with responsive styling.

### Codex review fixes R01-R03 (`1fe46d4`, `d589e29`)

- **R01 previous-outcome scope:** `TutorView` tracks whether the submitted exercise is unchanged (same `present`/`diagnosis` phase and item ID). Only an unchanged exercise sets field errors, invalid targets or draft-retained copy; progression announces `Previous probe outcome · Attempt #N` or `Previous attempt outcome · Attempt #N` separately, clears the draft/errors and focuses the new step heading. Covered rotated probe, terminal Reteach and same-item retry, including keeping Unverified field errors only for the same item and not copying previous Incorrect stage targeting onto a rotated probe.
- **R02 authored math typography:** new `src/authoredMath.ts` `formatAuthoredMath` converts authored ASCII catalog math (including fractions and primes) to LaTeX for consistent KaTeX/MathML rendering while raw strings remain untouched for grading/T4 validation. `MathText` supports inline math and span-based block containers; `TutorView` renders prompts, hints, worked-example steps and answers through the formatter inside valid block/inline containers. Tests assert real catalog content with KaTeX and MathML and valid HTML nesting.
- **R03 optional T4 phrasing reachable:** Tauri `submit_tutor_answer` accepts default-off `phraseHints` and selected supported model, resolves the database via a shared slot that releases the mutex across the LLM await, and only calls `submit_tutor_answer_with_phrasing`/`submit_tutor_answer_with_hints` with `OllamaClient` when enabled for a supported model. Disabled/none and unsupported-model paths make zero calls and return prepared hints. `App` owns default-off `phraseHints` state and passes selected model/toggle to `TutorView`; the toggle defaults off and forwards exactly one submission with safe fallback and stale-revision guards. Deterministic Rust tests cover disabled zero calls, enabled accepted Ollama source, unsafe fallback and stale revision; frontend tests cover payload/default-off/opt-in behavior.
- Red baseline evidence for R01-R03 at `adf83fa`: `D:\DevTools\Logs\M5-t5-r01-r03-red-adf83fa.txt` (11 failed, 25 passed across 3 files before fixes). Bundle privacy check: `D:\DevTools\Logs\M5-t5-r-fixes-bundle-boundary.txt` (no catalog file, target, hint or worked-example strings in `dist`; only a `workedExample` property accessor). Private `content/tutor.json` is read in tests only via `node:fs`, never imported by production frontend code.

### Brand mark icon (`3c097dc`)

- Copied the Owner-provided `D:\DevTools\Apps\AI Math Tutor\brand-mark.ico` byte-for-byte to `src-tauri/icons/icon.ico` (SHA-256 matched) and configured `bundle.icon = ["icons/icon.ico"]` with a repo-relative path; no machine-specific path is committed.
- Tauri build/window codegen consumes the exact 7-entry ICO; `src-tauri/src/lib.rs` includes icon/config invariant tests. An alternate-target executable build contained all 7 ICO payloads (verification log: `D:\DevTools\Logs\M5-t5-icon-executable-verification.txt`). The running preview process from before this change was left untouched; icon updates apply on the next launch.

### Owner UI scope: chat-first shell, Vietnamese default/English switch, sidebar collapse, Riptide (`6119124`)

- **Chat-first shell:** default view is `Chat` with a central conversation log, local welcome message, Tutor/Practice shortcuts and a future-M6 composer placeholder. Enter sends, Shift+Enter inserts a newline, empty drafts are disabled, and sending appends a user message plus a local reply explaining that document ingestion, retrieval and citations arrive in M6. No chat backend/upload/network call is made. M6 scope is unchanged.
- **Bilingual vi/en:** new `src/i18n.tsx` provider/dictionary defaults to Vietnamese (`vi`) when no preference is stored, persists choice at `ai-math-tutor.language`, sets `document.documentElement.lang` before first paint (via `index.html` script) and on switch, and provides accessible language selectors in the sidebar and Settings. Shell navigation/statuses/diagnostics/Settings, Practice, Tutor and stable error guidance (plus `formatRate`) translate; `describeError(error, language)` keeps English default for standalone callers. Authored catalog content remains the reviewed English content data in M5.
- **Persistent desktop sidebar collapse:** desktop widths `>= 721px` collapse to a `72px` icon rail; navigation buttons keep accessible names/tooltips; model and language selectors remain labelled/usable; state persists at `ai-math-tutor.sidebar-collapsed`. The toggle is a native keyboard button with `aria-expanded`, `aria-controls` and changing labels. Mobile `<= 720px` keeps the compact brand rail + slide-in drawer/backdrop/Escape behavior; the desktop collapse button is hidden and collapsed layout rules do not affect the drawer.
- **Motion accessibility:** restrained transitions/chat-entry animation; existing `@media (prefers-reduced-motion: reduce)` resets animation/transition durations and delays.
- **Riptide supersedes Dusk:** replaced Dusk tokens with Riptide deep navy/near-black base, ocean blue/cyan/teal flowing gradients, bright readable text and restrained accents across the chat-first shell, topbar/sidebar, chat marks/user bubble/composer fade, Tutor and Practice in both dark and accessible light sea-mist variants. Theme toggle/storage behavior is retained. Gradients are static layered CSS gradients; no `backdrop-filter`, blur filters, animated background positions or decorative starfield animation. Full token table and contrast/performance rules are documented in the `Owner-approved T5 scope addendum (2026-12-26)` in [design.md](design.md).

## Verification evidence

Final workspace gates after the Owner UI/Riptide checkpoint (all exit 0):

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 201 tests passed; 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm test -- --run                                                 exit 0, 105 tests passed in 10 files (Codex independent rerun)
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
```

Latest logs:

- `D:\DevTools\Logs\Codex-M5-riptide-independent-frontend-review.txt` (Codex independent rerun on the exact current tree: lint, typecheck, test and build exit 0; 105 tests passed in 10 files).
- `D:\DevTools\Logs\M5-t5-riptide-ui-shell-frontend-gates.txt` (earlier DeepSeek checkpoint run: lint, typecheck, test and build exit 0; 104 tests passed in 10 files).
- `D:\DevTools\Logs\M5-t5-riptide-ui-shell-rust-gates.txt` (DeepSeek Rust gates: fmt, clippy and test exit 0; 201 tests passed).

Focused frontend coverage added/updated for this checkpoint:

- `src/App.test.tsx`: Vietnamese default shell/switch/persistence and `document.lang`; translated error guidance; chat-first shell, Enter/Shift+Enter, disabled empty send and no backend chat calls; desktop collapse ARIA/persistence/keyboard/model selector; restored saved collapse preference; existing flows updated to stored English + Overview navigation where diagnostics require it.
- `src/components/PracticeView.test.tsx`, `src/components/TutorView.test.tsx`: Vietnamese surface rendering and Tutor phrasing default-off label; existing R01-R03 tests remain green.
- `src/styles.test.ts`: Riptide chat layout/composer, desktop collapse/icon rail, preserved mobile drawer, restrained motion/reduced-motion and Tutor narrow/reading-surface rules.
- `src/theme-palette.test.ts`: Riptide dark/light token values, gradient definitions for both themes, removal of `--dusk-`, readable contrast for text/muted/accent/highlight/borders/primary buttons, shared Tutor/Practice surface tokens, gradient placement and absence of expensive filters/animations/starfield effects.
- `src/theme.test.ts`: pre-paint theme script remains the first inline script and still passes (language pre-paint script follows it).

Earlier evidence retained: R01-R03 red baseline, bundle boundary and icon executable verification logs listed above; per-feature baseline logs `M5-t5-preview-rust-gates.txt`, `M5-t5-preview-frontend-gates.txt`, `M5-t5-commands-rust-gates.txt`, `M5-t5-commands-frontend-gates.txt`, `M5-t5-ui-rust-gates.txt`, `M5-t5-ui-frontend-gates.txt`, `M5-t5-boundary-audit.txt`.

Static boundary: business rules stay in `tutor-core`; Tauri commands are thin; no dependency manifest/lockfile changes; production frontend does not import `content/tutor.json`; no machine-specific icon paths.

## Changed files in the latest checkpoint (`6119124`)

- `index.html`: Vietnamese default `lang`, pre-paint language script (after the existing theme script).
- `src/i18n.tsx` (new): vi/en dictionary/provider, default/persistence, translation helper.
- `src/components/ChatView.tsx` (new): chat-first conversation log, welcome/local replies, future-M6 composer placeholder.
- `src/messages.ts`: bilingual error guidance and rate formatting.
- `src/App.tsx`, `src/App.test.tsx`: Chat default view, language sidebar/Settings controls, persistent desktop collapse and accessible rail, generated localized labels, updated/new tests.
- `src/components/TutorView.tsx`, `src/components/TutorView.test.tsx`, `src/components/PracticeView.tsx`, `src/components/PracticeView.test.tsx`: translated UI chrome/error guidance, Vietnamese tests, preserved R01-R03 behavior and raw authored content.
- `src/components/Icons.tsx`: Chat/collapse/expand icons.
- `src/styles.css`, `src/styles.test.ts`, `src/theme-palette.test.ts`: Riptide tokens/gradients (dark + light), chat/collapse/responsive styles, motion/reduced-motion and visual tests.
- `docs/modules/M5/design.md`, `docs/modules/M5/t5-handoff.md`, `docs/modules/M5/test-plan.md`, `docs/STATUS.md`: scope addendum/token documentation and handoff/status updates (docs checkpoint commit follows code commit `6119124`).

## Limitations and next action

- At the T5 checkpoint the T6 native Windows/WebView2 walkthrough and native screenshots were `NOT RUN`; T6 subsequently completed them (see [t6-handoff.md](t6-handoff.md), [test-report.md](test-report.md) and `docs/modules/M5/evidence/`). Existing M1/M3 historical screenshots were not modified.
- Riptide implementation follows the Owner's written palette/gradient direction and the token table above; pixel-level matching to a separate reference image file is not claimed.
- Authored catalog content (concept names, titles, prompts, hints, worked examples) remained English content data at the T5 checkpoint; this was superseded during T6 by the Owner's requirement to localize Tutor learner-facing authored content through core catalog display metadata. See [t6-handoff.md](t6-handoff.md) and the T6 addendum in [design.md](design.md).
- Chat/conversation is local-only shell behavior; document ingestion, retrieval, grounding and citations remain M6 work. Chat messages reset on view unmount.
- Optional Ollama phrasing was implemented and tested at T5 with deterministic clients/default-off offline path; T6 live local Ollama validation exercised the enabled safe-fallback path, while accepted live phrasing remains unobserved and T4 live acceptance rates remain unmeasured.
- Legacy migration/restart preservation and numerical/BKT limitations from the baseline T5 handoff remain unchanged; numerical verdicts are seeded-sample evidence, not symbolic proofs, and mastery estimates make no learner-improvement claim.
- Untracked Owner files `1.ipynb` and `run.md` remain untouched. The Owner's main-only policy is recorded in [AGENTS.md](../../../AGENTS.md); the feature branch has been deleted after integration.
- Independent review belongs to Codex; final sign-off belongs to the Owner/Tech Lead. T5 review is clear. Next action: T6 native Windows/WebView2 walkthrough, screenshots and live optional-Ollama validation on `main`. Developer pauses before T6.

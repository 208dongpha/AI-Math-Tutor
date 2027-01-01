# M5 Tutor design

Proposed for Kai's approval. Implements [spec sections 4–7, 11 and 13](../../spec/AI_TUTOR_SPEC.md) on top of M4. Acceptance requires a complete learning loop with the LLM disabled.

## Decisions for approval

1. Add a Tutor view alongside free Practice. Start with the lowest mastery below 0.95 whose direct prerequisites are all at least 0.95. Use prior 0.3 for missing values and concept ID for ties. Fresh profiles start at algebraic manipulation. Rotate exercises within a skill, avoiding immediate repeats. When all skills meet threshold, show completion and offer Practice.
2. Cover all twelve skills with at least two distinct, reviewed single-skill items each, including prepared hints and a worked parallel example. Keep the four existing Practice items and IDs. Use M2 grading for derivative forms. For prerequisites use author-verified expression targets and the M4 equivalence checker on a declared domain. For example, ask for the value of a specific limit as a constant. For implicit differentiation use a specified point and ask for the slope there. Never infer a limit by sampling near a singularity. Review targets, domains and worked solutions by hand before release.
3. Resume one local session after restart. Use an additive versioned SQLite migration for the current item, phase, hint level, item rotation, hypotheses, ordered probe records, active probe, revision and content version. Preserve M3/M4 data. Incompatible content requires explicit session restart without deleting learning history.

## Transitions

| Event | Rust decision |
| --- | --- |
| Start or resume | Return a committed snapshot. Present the selected exercise and require KaTeX preview and confirmation after edits. |
| Checking → Unverified | Keep the same exercise, hints and wrong count. Ask for a rewrite. No mastery change. |
| Checking → Correct | Apply M4 once using the hint level already shown. Select again using updated mastery and clear exercise counters. |
| First or second Incorrect | Record with the previous hint level. Show a guiding question, then a rule reminder. Return to the same item. |
| Third Incorrect | Use that answer's hypotheses and start diagnosis with empty probe history. The original attempt is outside the six-probe budget. |
| NextProbe | Present one item for that skill, rotating on repeats. Each completed probe consumes one slot including Unverified. Apply BKT only to scored outcomes at hint level zero. Call M4 again with updated mastery. Never start nested diagnosis. |
| Gap or Inconclusive | Reteach the identified skill or review the original skill with uncertainty stated. Show a detailed parallel example. Continue with normal selection and reset the episode. |

## Interfaces and failure handling

- Rust owns transitions in `tutor-core`. Proposed commands `start_or_resume_tutor`, `preview_tutor_answer`, `submit_tutor_answer` and `continue_tutor` return public snapshots or field-aware API errors. Submit accepts session ID, revision and confirmed fields. Rust resolves item, phase and hint level. Never serialize hidden targets, templates or future hints.
- Extract the existing attempt write into a shared transaction helper. Commit attempt, mastery, event and session revision together. Reject stale or duplicate submissions before writing. On save failure preserve the draft and allow retry. Resume from committed state after interruption.
- Prepared content works immediately with zero model calls when disabled. Optional Ollama phrasing uses the existing timeout and at most one retry across the request. Accept only strict bounded JSON with a single text field. Keep formulas and worked steps authored. Reject invalid, empty or answer-revealing hints and fall back to prepared content. Ignore stale responses. No network wait inside a transaction. Retrieval and document citations belong to M6.
- English, keyboard-accessible Dusk UI with existing math rendering. Announce feedback, restore focus and keep the current step visible on narrow screens.

## Delivery and evidence

| Task | Verification required |
| --- | --- |
| T1 Content and selection | Validate coverage, targets, domains, ties, fresh profile, rotation, all-mastered and missing content. |
| T2 Session and persistence | Table-driven transitions, hint-aware BKT, rollback, duplicate submit, migration and reopen at each phase. |
| T3 Diagnosis and reteaching | Trace Gap, no hypotheses and exhausted budget, including a sixth-probe Gap and Unverified. Verify one event per eligible submission. |
| T4 Hint delivery | Fake client checks disabled zero calls, timeout, malformed JSON, stale replies, fallback and retry ceiling. |
| T5 Tauri and Tutor UI | Verify payload boundaries, confirmation, field errors, keyboard navigation, responsive layout and preserved Practice behavior. |
| T6 QA and walkthrough | Demonstrate a complete native Windows session with Ollama stopped, including restart, both hints, diagnosis, reteaching and next item. Record DB evidence, quality gates, limitations and seven-section walkthrough. |

Main risks are inaccurate authored mathematics, repeated questions inflating confidence and model text revealing answers. Keep authored content independently reviewable, log repeated item IDs and treat numerical verdicts and BKT estimates as limited evidence. No claim of learner improvement.

## Owner-approved T5 scope addendum (2026-12-26)

This addendum records Owner/Tech Lead decisions made after the initial M5 design approval. It keeps T1-T4 core behavior and T6 QA requirements intact, and narrows no safety or acceptance requirement.

### Chat-first shell

- The default view is `Chat`, a central conversation area plus a future-RAG composer placeholder. It keeps `Tutor`, `Practice`, `Overview`, `Connection check` and `Settings` reachable from the persistent workspace navigation.
- The composer is local-only in M5: Enter sends, Shift+Enter adds a line, empty drafts cannot be sent, and a local reply explains that document processing, retrieval and citations arrive in M6. There is no M6 ingestion/retrieval backend, upload, citation claim or network call in this shell.
- Chat keeps the existing cardless information hierarchy while adopting the Riptide palette below. Reading and composer surfaces stay free of decorative starfields.

### Vietnamese default and English switch

- UI chrome defaults to Vietnamese (`vi`) with no stored preference and switches to English (`en`) through accessible controls in the sidebar and Settings. The choice persists locally at `ai-math-tutor.language`; `document.documentElement.lang` is set before first paint and updated on switch.
- Shell navigation, statuses, diagnostics, Settings, Practice, Tutor and stable error guidance translate between Vietnamese and English. The earlier T5 limitation that authored catalog strings remain English was superseded by the Owner's T6 requirement: Tutor learner-facing authored content (item/concept title, prompt, prepared hints and Reteach worked-example text) is localized through core catalog display metadata; see the T6 localization addendum below. The remaining Practice authored-copy limitation was superseded by Codex review finding M5-T6-R01: Practice concept/title/prompt display copy is localized through `content/derivatives.json` `vi` metadata; see the T6 review-fix addendum below.
- All existing English UI behavior and tests remain covered by explicitly selecting stored English; new tests cover the Vietnamese default and switching.

### Persistent desktop sidebar collapse

- On desktop widths (`min-width: 721px`) an accessible toggle collapses the sidebar to an icon-only `72px` rail. Each navigation button keeps an accessible name and tooltip; the state persists locally at `ai-math-tutor.sidebar-collapsed`. The model and language selectors remain available and labelled in the rail.
- At `max-width: 720px` the existing compact brand rail and slide-in drawer with backdrop and Escape close behavior remain in force; the desktop collapse control is hidden and collapsed layout rules do not apply to the drawer.
- The toggle is a native keyboard-operable button with `aria-expanded`, `aria-controls` and changing labels ("Collapse sidebar"/"Expand sidebar", Vietnamese equivalents).
- Collapse, navigation and chat entry use restrained CSS transitions/animations. The existing `@media (prefers-reduced-motion: reduce)` rules collapse animation and transition durations and delays.

### Riptide palette supersedes Dusk

The Owner replaced the Dusk purple/pink visual direction with **Riptide**: deep navy/near-black base, ocean blue and cyan/teal flowing gradients, bright readable text and restrained accents. Riptide applies consistently to the chat-first shell, sidebar, Tutor and Practice through shared CSS tokens in both the default dark theme and the accessible light sea-mist variant. The theme toggle and `ai-math-tutor.theme` persistence remain unchanged.

| Token | Dark value | Light value | Role |
| --- | --- | --- | --- |
| `--riptide-abyss` | `#050b16` | alias `--bg: #eef8fc` | Deep navy/near-black base |
| `--riptide-surface` | `#0b1a2b` | `#ffffff` | Panels, chat composer, reading cards |
| `--riptide-sidebar` | `#071321` | `#e0f2f9` | Topbar and sidebar base |
| `--riptide-raised` | `#12304a` | `#d7edf7` | Inputs, secondary buttons, elevated surfaces |
| `--riptide-ocean` | `#38bdf8` | `#0369a1` | Primary accent and focus outlines |
| `--riptide-cyan` | `#22d3ee` | `--accent-highlight: #0e7490` | Secondary highlight and hint/incorrect borders |
| `--riptide-teal` | `#2dd4bf` | `--ok: #0f766e` | Success/verified and ocean/teal gradient stop |
| `--riptide-text` | `#eef8ff` | `#062033` | Bright readable primary text |
| `--riptide-muted` | `#a9c4d8` | `#365a70` | Secondary text with >= 4.5 contrast |
| `--riptide-border` | `#3f6f8f` | `#487690` | Visible interactive borders with >= 3 contrast |
| `--accent-strong` | `#7dd3fc` | `#075985` | Code and strong accent text |
| `--warn` / `--danger` | `#f6c177` / `#fb8fa3` | `#8a4b08` / `#b91c1c` | Restrained alert colors |
| `--primary-bg` / `--on-primary` | `#38bdf8` / `#04121d` | `#0369a1` / `#ffffff` | Primary button fill and text |
| `--gradient-riptide` | `linear-gradient(112deg, #0b4f7a, #0e7490, #0891b2, #14b8a6, #2dd4bf)` | `linear-gradient(112deg, #7dd3fc, #67e8f9, #5eead4, #99f6e4)` | Flowing ocean/cyan/teal hero gradient |
| `--gradient-riptide-soft` | Navy base with ocean/teal radial glows | Sea-mist base with ocean/teal radial glows | App shell background |
| `--gradient-riptide-sidebar` | Vertical ocean/teal wash over sidebar | Vertical ocean/teal wash over sidebar | Topbar, sidebar, user chat bubble |
| `--gradient-riptide-fade` | Dark fade to composer | Light fade to composer | Sticky composer bottom fade |

Gradient performance and accessibility rules:

- Gradients are static CSS layered linear/radial gradients. No `backdrop-filter`, `filter: blur`, animated background positions, per-frame gradients or decorative starfield animation is used.
- Shell, topbar, sidebar, chat marks, user chat bubble, composer fade and the shared Practice/Tutor hero gradient consume the tokens above. Form, preview, result and math reading surfaces stay flat and readable in both themes.
- `src/theme-palette.test.ts` verifies Riptide token values, both-theme gradient definitions, removal of `--dusk-` tokens, shared Tutor/Practice surface tokens, readable contrast for text/muted/accent/highlight/borders/primary buttons, absence of expensive filters/animations and gradient placement. `src/styles.test.ts` verifies collapse, responsive drawer, chat layout, reduced-motion and motion constraints.
- Existing M1/M3 screenshots are historical evidence and were not modified; T6 native snapshots and localization evidence are added separately under `docs/modules/M5/evidence/` and documented in [test-report.md](test-report.md) and [t6-handoff.md](t6-handoff.md). Riptide implementation follows the Owner's written palette and gradient direction; pixel-level matching to a separate reference image file is not claimed.

### Test and boundary impact

- New/updated Vitest coverage: default Vietnamese shell and language switch/persistence, translated error guidance, Vietnamese Practice and Tutor surfaces, chat-first local composer (Enter, Shift+Enter, disabled empty send, no backend commands), collapsed sidebar ARIA/persistence/keyboard/model selector, saved collapse preference, Riptide palette/gradient and reduced-motion CSS. Independent Codex rerun on the exact current tree recorded 105 tests passed in 10 files (`D:\DevTools\Logs\Codex-M5-riptide-independent-frontend-review.txt`); the earlier DeepSeek checkpoint run recorded 104 tests passed in 10 files (`D:\DevTools\Logs\M5-t5-riptide-ui-shell-frontend-gates.txt`).
- Production bundle boundary remains unchanged: private `content/tutor.json` is not imported by production frontend code; catalog-driven tests read it only through `node:fs` in test files. `npm run build` succeeds with the existing Vite chunk-size advisory only.
- Rust business logic and Tauri command contracts are unchanged by the UI/Riptide checkpoint; the full Rust fmt/clippy/test gates were rerun before push.

## T6 QA, native walkthrough and Tutor content localization addendum (2026-12-30)

This addendum records the Owner's direct T6 requirement and the completed QA scope without marking the module `DONE`.

### Vietnamese Tutor authored content

- When Vietnamese is selected, Tutor learner-facing authored content must also be Vietnamese: item and concept title/prompt, prepared hints and Reteach worked-example text/labels. English remains canonical for persisted content and behavior; formulas, item IDs and grading definitions remain unchanged.
- `content/tutor.json` stays a core-only catalog bundled by `tutor-core`. It now carries reviewed Vietnamese display copy (`conceptNames.vi` for 12 concepts and per-item `vi.title`, `vi.prompt`, `vi.hints`, `vi.workedExample` for 24 items). Production frontend code does not import the catalog or copy authored hints/worked examples into its bundle.
- Core keeps `TutorItem::summary()` and persisted `attempts.exercise` serialization canonical English. `localize_tutor_snapshot` produces a display-only projection for the safe snapshot boundary: it localizes only the currently presented item summary, an already-revealed prepared hint (`source=prepared`) and an already-authorized Reteach payload. It never adds future hints, unauthorized worked examples, grading targets or hypotheses.
- Tauri tutor commands (`start_or_resume_tutor`, `restart_tutor_session`, `submit_tutor_answer`, `continue_tutor`) accept optional `language` (`"en"` default, `"vi"` supported; other values return `INVALID_INPUT`) and apply the projection after the existing core/DB/optional-LLM flow. The existing frontend `Language` state drives these calls; `TutorView` reloads its snapshot when language changes. No locale was threaded through grading, SQLite persistence or optional-LLM validation.
- `src/authoredMath.ts` adds Unicode letter/mark word-boundary handling so Vietnamese prose is not split into accidental single-letter KaTeX variables while authored math still renders as KaTeX/MathML.
- **Content version decision:** `content/tutor.json` and `SUPPORTED_TUTOR_CATALOG_VERSION` remain **1**. Version 1 marks schema/session compatibility for item IDs, grading, selection and state semantics; Vietnamese strings are additive validated display metadata and do not change persisted attempt shape or session fields. Existing content-version-1 sessions remain compatible with no migration/forced restart; existing mismatch/restart tests still pass unchanged. A future change to grading/selection/item semantics must bump the version and exercise that restart path.
- Regression coverage on the final code tree: Rust catalog localization validation/malformed rejection, safe projection/canonical attempts/hidden-key checks, localized phrasing fallback and Tauri command localization; frontend Vietnamese/English authored item, hint, Reteach, language switch and Unicode authored-math tests. Native verification at commit `988f4f0` confirmed vi/en rendering, canonical English DB attempts, restart/resume and no hidden payload fields; see [test-report.md](test-report.md), [walkthrough.md](walkthrough.md) and [t6-handoff.md](t6-handoff.md).

### Final T6 verification summary

- Native offline walkthrough (base `9ad7e03`, Ollama stopped, fresh `tutor.sqlite3`): start/resume, preview/confirm, real scalar Unverified rewrite, both prepared hints, third-incorrect Inconclusive Reteach, Gap Reteach with rotated probes, next items and two mid-session app restarts. Final DB: 1 session, 23 attempts (14 Verified, 8 Incorrect, 1 Unverified), 6 mastery rows, 22 mastery events, revision 26, content_version 1, integrity ok.
- Optional local Ollama phrasing live run (`phrasing.sqlite3`): default-off confirmed; enabled local `qwen3.5:4b` call returned HTTP 200 but strict validation safely fell back to prepared text; accepted live phrasing not observed.
- Final gates on `988f4f0`: `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace` (206 passed, 0 failed), `npm run lint`, `npm run typecheck`, `npm test -- --run` (108 passed in 10 files), `npm run build` all exit 0 (existing Vite chunk-size advisory only).
- T6 remains Developer/QA execution evidence, not independent approval. Codex review and Owner/Tech Lead sign-off remain required; M5 is not `DONE`.

## T6 review-fix addendum (2027-01-01)

This addendum records resolution of Codex findings M5-T6-R01 and M5-T6-R02 in [review-t6.md](review-t6.md). It does not mark M5 `DONE` and does not replace independent review.

### Practice display localization (R01)

- `content/derivatives.json` version **3** carries required reviewed Vietnamese display metadata: `vi.name` for all 12 concepts and `vi.title` / `vi.prompt` for all 4 exercises. `SUPPORTED_CATALOG_VERSION` is 3; version-2 catalogs are rejected by validation. English concept/title/prompt, exercise IDs, functions, intervals, seeds, allowed functions and grading definitions are unchanged.
- Core `PracticeExercise` retains canonical English fields for grading and persisted `attempts.exercise` snapshots. A separate safe `PracticeExerciseView` projection serves localized concept/title/prompt through `list_practice_exercises(language)` (optional `"en"` default, `"vi"` supported, other values `INVALID_INPUT`). Internal `vi` metadata and `errorTemplates` never serialize to the UI.
- `PracticeView` requests the active UI language, keeps the selected exercise, draft, preview and confirmation when the language changes, and renders authored title/prompt math through `formatAuthoredMath` + KaTeX/MathML.
- Practice grading and stored attempt snapshots remain canonical English. No SQLite migration or persisted-attempt shape change was needed.

### Tutor draft retention across language switch (R02)

- `TutorView` still reloads its localized snapshot when the language changes, but preserves the draft, preview and confirmation when the returned snapshot is the same session, revision, phase and item. It clears draft state and restores step focus only when that position changes (new item, phase or revision), or on restart/continue/submit paths as before.
- Regression tests cover English -> Vietnamese -> English with draft, preview and confirmation retained, and a Vietnamese reload that returns a new item where the previous draft is cleared and not inherited.

### T6 review-fix addendum R03 (2027-01-01)

This addendum records resolution of Codex re-review finding M5-T6-R03 in [review-t6.md](review-t6.md), product commit `1cfc1f8`.

- **Root cause:** With optional hint phrasing enabled, the Tauri submit command commits the new session revision before awaiting the local model, then returns a snapshot localized in the language of the original request. A concurrent language switch called `startOrResumeTutor` for the new language and observed the committed revision first; its newer revision cleared the draft. When the pending English submission later resolved, the component assumed the retry draft was still present and installed its English-localized snapshot unconditionally, overwriting the selected Vietnamese view and leaving the answer field empty.
- **Coordination model:** `TutorView` tracks the language of the loaded snapshot, a monotonically increasing load sequence and any pending language refresh. Submit, restart and continue each capture their request language. On resolution, if the current UI language still matches, the response installs normally. If the language changed while the mutation was pending, the component records the newer semantic session position and reconciles with the latest language: it keeps an already current-language snapshot at that position, waits for an active current-language load, or starts one. Stale refresh responses with an older session id or revision are ignored and refetched instead of regressing state.
- **Draft policy:** A submit result whose verdict keeps the draft (Incorrect or Unverified on the same exercise) restores the submitted answer values explicitly, so the normal retry draft survives a language refresh that cleared state earlier. Verified answers and position changes still clear the draft, preview and confirmation.
- **Backend boundary:** Core still commits attempts before awaiting optional phrasing and the Tauri command still localizes its response with its request language; the frontend owns latest-language reconciliation. No grading, persistence, schema or LLM contract changed. A gated fake `LlmClient` test in `src-tauri/src/commands.rs` pins the commit-before-await order and confirms a current-language resume observes the committed revision.

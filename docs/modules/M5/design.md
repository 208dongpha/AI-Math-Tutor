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
- Shell navigation, statuses, diagnostics, Settings, Practice, Tutor and stable error guidance translate between Vietnamese and English. Authored catalog strings (concept names, titles, prompts, hints and worked examples) remain the reviewed English content data in M5; translating catalog data is out of scope for this UI checkpoint.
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
- Existing screenshots are historical M1/M3 evidence and were not regenerated for this checkpoint; native T6 screenshots/walkthrough remain pending. Riptide implementation follows the Owner's written palette and gradient direction; pixel-level matching to a separate reference image file is not claimed.

### Test and boundary impact

- New/updated Vitest coverage: default Vietnamese shell and language switch/persistence, translated error guidance, Vietnamese Practice and Tutor surfaces, chat-first local composer (Enter, Shift+Enter, disabled empty send, no backend commands), collapsed sidebar ARIA/persistence/keyboard/model selector, saved collapse preference, Riptide palette/gradient and reduced-motion CSS. Independent Codex rerun on the exact current tree recorded 105 tests passed in 10 files (`D:\DevTools\Logs\Codex-M5-riptide-independent-frontend-review.txt`); the earlier DeepSeek checkpoint run recorded 104 tests passed in 10 files (`D:\DevTools\Logs\M5-t5-riptide-ui-shell-frontend-gates.txt`).
- Production bundle boundary remains unchanged: private `content/tutor.json` is not imported by production frontend code; catalog-driven tests read it only through `node:fs` in test files. `npm run build` succeeds with the existing Vite chunk-size advisory only.
- Rust business logic and Tauri command contracts are unchanged by the UI/Riptide checkpoint; the full Rust fmt/clippy/test gates were rerun before push.

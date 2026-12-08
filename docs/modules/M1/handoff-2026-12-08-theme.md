# M1 handoff: English conversion, themes, fonts and command wiring

Date: 2026-12-08.
Developer and QA executor: DeepSeek V4.1 Flash 1017.
Coordinator and independent reviewer: Codex.
Branch: `main` (Owner-authorized M1 exception).
State: BUILD. This document is a scoped handoff for independent review, not M1 sign-off.

## Scope completed

1. The current project is English: interface, errors, tests, README, specification and
   documentation. Historical Vietnamese prose is preserved only as clearly labelled
   translations or git history.
2. Status and label text is plain typography with no border, pill, frame or background.
3. Dark and Light themes exist, with local persistence, OS-preference default and a
   pre-paint application of the saved choice.
4. Typography uses bundled Inter for interface/controls and Source Serif 4 for reading
   text, with Cascadia/system monospace for formulas, code and metrics. No runtime font
   request is made.
5. The Owner changed the palette from navy to fully monochrome black-white during this
   work; the current [UI contract](ui-design.md) records the final tokens.
6. The three Tauri foundation commands are registered and return real database and Ollama
   readiness in the native app.

## Commits

| Commit | Change |
| --- | --- |
| `71dd18a` | `feat(tauri): wire foundation commands to tutor-core` |
| `9ec739b` | `test(llm): split english multilingual utf8 fixture` |
| `beb6038` | `docs(repo): complete english-only documentation sweep` |
| `5d2bf24` | `feat(ui): add monochrome themes and bundled reading fonts` |
| `b14e4d1` | `fix(ui): remove content card framing` (M1-UI-01) |
| `ecf3f33` | `fix(ui): keep os theme when storage read fails` (M1-UI-02) |

Earlier slices that this handoff depends on: `af163be` (SQLite), `258819f` (Ollama
adapter), `1aaf672` (original navy shell), `75761fe` (text-only status), `6f22b71`
(English-only policy), `dc638a1` (English UI), `e4e7e6f` (Vite watcher fix), `e65ba8b`
(resume document). The final documentation commit that contains this file follows them.

## What changed in the application

### Tauri command boundary (`src-tauri/src/commands.rs`)

- `get_database_health` opens the resolved SQLite path once and reuses it, returning
  schema version, journal mode and FTS5 availability.
- `get_ollama_status` reports reachability and installed model digests from the local
  adapter.
- `run_llm_diagnostic` runs the fixed local prompt for an approved model and rejects a
  second overlapping diagnostic before any upstream call.
- Startup never fails because the database or Ollama is unavailable; failures remain typed
  `{ code, message }` values at the webview boundary.
- Five Rust unit tests cover error serialization, stable codes, database reuse, corruption
  preservation and diagnostic overlap.

### Theme and typography

- `src/theme.ts` resolves the saved choice, falls back to the OS preference, applies the
  `data-theme` attribute and persists explicit selections.
- `index.html` applies the saved/OS theme from a small inline script before React paints.
- The Settings view exposes a real **Theme: Dark / Light** control with `aria-pressed`.
- `src/styles.css` defines semantic tokens for both themes, self-hosted `@font-face`
  declarations with `font-display: swap`, and the monochrome black-white palette.
- `src/assets/fonts/` contains `InterVariable.woff2`, `SourceSerif4Variable-Roman.woff2`,
  both OFL license files and `PROVENANCE.md` with sizes, SHA-256 values and official
  sources.
- Status pills, M1 badges, eyebrows and sidebar labels are text-only; structural panel
  borders and real control affordances remain.

### Tests

- Frontend: 22 tests in 4 files, including OS default, saved preference precedence,
  explicit selection, persistence, theme pre-paint reload, the pre-paint storage fallback
  (executed from the real `index.html` script), the cardless CSS rule, view/panel toggles
  and the diagnostic loading/error/result states.
- Rust: 48 tests in the workspace (5 desktop boundary, 27 core library, 16 mock-HTTP
  integration), all deterministic and independent of live Ollama.

## Scoped review follow-up

Codex returned the slice to BUILD with two findings; both are fixed and covered by tests.

- **M1-UI-01 (major) — cards removed.** `b14e4d1` makes readiness groups, diagnostic
  content and settings sections plain typography. `.readiness-item`, `.panel` and
  `.diagnostic-output` no longer set a border, radius, background or shadow. Only layout
  separators (window chrome, stacked-section hairlines and list rows) remain.
  `src/styles.test.ts` parses `src/styles.css` and fails if a frame declaration returns.
- **M1-UI-02 (minor) — pre-paint fallback.** `ecf3f33` separates the storage read from the
  OS lookup in `index.html`. A throwing `localStorage.getItem` now falls through to
  `prefers-color-scheme: light`; `src/theme.test.ts` executes the real inline script with
  saved choice, blocked storage and missing `matchMedia` cases.

Both themes and all three viewport sizes were re-captured after the fixes. The verify JSON
now records zero border width, radius, background and shadow on `.readiness-item` and
`.panel` in every theme and size. Independent re-review is the next step.

## Verification evidence

### Quality gates

All seven commands exited 0 on 2026-12-08 after the review fixes. Full log:
`D:\DevTools\Logs\M1-review-fix-gates-20261208.txt`.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS, exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS, exit 0 |
| `cargo test --workspace` | PASS, 48 tests, 0 failed |
| `npm run lint` | PASS, exit 0 |
| `npm run typecheck` | PASS, exit 0 |
| `npm test` | PASS, 4 files, 22 tests |
| `npm run build` | PASS, Vite 7.3.8, 35 modules |

`npm test` is additional to the six prescribed gates.

### Native desktop captures

Captured from the running Tauri WebView (real `AI Math Tutor` window, `http://localhost:1420`)
through the WebView2 DevTools protocol at the stated content viewports. The command data in
the captures is real: schema v1, WAL, FTS5, Ollama reachable and `qwen3.5:4b` installed.
No live generation was run.

| Theme | 720x480 | 960x640 | 1440x900 |
| --- | --- | --- | --- |
| Dark | [png](evidence/ui-theme-dark-720x480.png) | [png](evidence/ui-theme-dark-960x640.png) | [png](evidence/ui-theme-dark-1440x900.png) |
| Light | [png](evidence/ui-theme-light-720x480.png) | [png](evidence/ui-theme-light-960x640.png) | [png](evidence/ui-theme-light-1440x900.png) |

Theme control panels: [dark](evidence/ui-theme-settings-dark-960x640.png),
[light](evidence/ui-theme-settings-light-960x640.png).

Measured in the running WebView and saved in `D:\DevTools\Logs\m1-theme-verify.json`:

- Both fonts loaded (`document.fonts.check` true for Inter and Source Serif 4).
- No horizontal overflow at any of the six theme/size combinations.
- Every checked label (`.badge`, `.status-pill`, `.eyebrow`, `.sidebar__label`) had
  `border-width: 0`, transparent background, zero padding, zero radius and no background
  image; measured contrast ratios were 7.89:1 or higher.
- Every checked content element (`.readiness-item`, `.panel`) had zero border width, zero
  radius, transparent background and no box shadow in both themes at all three sizes.
- Selecting Light updated the document theme, stored `light` locally, and marked the Light
  button pressed.
- After a full reload, the theme was already `light` at `DOMContentLoaded`, proving the
  pre-paint script applied the saved choice.
- Runtime fonts: body `Inter, "Segoe UI", system-ui, sans-serif`; `html lang="en"`;
  title `AI Math Tutor`.

Historical Vietnamese captures (`ui-720x480.png`, `ui-960x640.png`, `ui-1440x900.png`)
remain in the evidence folder labelled as historical shell review and are not current
renders.

## Explicit limitations

- M1 is not complete. Live model generation, tokens/second, first-content latency and
  sampled RAM are NOT RUN. The screenshots show readiness only.
- Windows UIA still exposes the WebView root but not its inner content. Keyboard traversal,
  focus order and screen-reader output were not manually verified.
- Theme switching was exercised programmatically through the app's own React handlers, not
  by physical mouse input.
- Capture viewports were emulated through DevTools in the native WebView; the OS window
  itself stayed at 960x640.
- Windows PR CI (T6) and the English module walkthrough (T7) are still pending.
- Independent review by Codex and final Owner acceptance are still required.

## Next work

1. Codex reviews commits `71dd18a`, `9ec739b`, `beb6038`, `5d2bf24` and this handoff.
2. Run the live `qwen3.5:4b` smoke test and record performance and sampled RAM (T5).
3. Add Windows PR CI (T6).
4. Write `docs/modules/M1/walkthrough.md` and finish README setup verification (T7).
5. Execute the remaining failure-path matrix and write `test-report.md`; Codex writes
   `review.md`; Owner retains final sign-off and merge.

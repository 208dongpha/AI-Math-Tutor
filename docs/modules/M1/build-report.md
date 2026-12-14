# M1 developer build report

Developer and QA executor: DeepSeek V4.1 Flash 1017.
Coordinator and independent reviewer: Codex.
Date: 2026-12-08.
Branch: `main` (Owner-authorized M1 exception).
Baseline checkpoint: `f24d4c2`.

This report records what was actually implemented and verified. It is not M1 sign-off and
does not claim live inference, performance or CI work that has not run. The latest scoped
handoff is [handoff-2026-12-08-theme.md](handoff-2026-12-08-theme.md).

## Current state

| Task | Scope | Status | Commit |
| --- | --- | --- | --- |
| T1 | Tauri 2 + React + TypeScript + Vite scaffold | Implemented; native shell launched | `6c87376` |
| T2 | Local SQLite storage, migrations, constraints, WAL, FTS5 | Implemented; deterministic tests pass | `af163be` |
| T3 | `LlmClient` and Ollama adapter | Implemented; mock HTTP and UTF-8 split tests pass | `258819f` |
| T4 | Tauri commands, diagnostics UI, themes, fonts and integrated chrome | Commands registered; mono themes, bundled fonts, cardless layout, frameless titlebar and review fixes implemented | `1aaf672`, `71dd18a`, `5d2bf24`, `b14e4d1`, `ecf3f33`, `e618962`, `51db1da` |
| T5 | Local inference performance measurement | Not started; NOT RUN | — |
| T6 | Windows PR CI | Not started | — |
| T7 | README, measurement record, English walkthrough | Pending | — |

English-only conversion: `6f22b71` (policy and specification), `dc638a1` (interface),
`beb6038` (remaining documentation and core comments). The UTF-8 regression fixture now
uses English text (`9ec739b`).

## Environment actually used

- Windows, repository at `D:\Dongphh\AI-Tutor`.
- Rust/Cargo `1.100.1`, rustfmt `1.11.0`, clippy `0.1.100`, executed with
  `CARGO_HOME=D:\DevTools\Rust\cargo` and `RUSTUP_HOME=D:\DevTools\Rust\rustup`.
- Node `24.16.0`, npm `11.15.0`; npm cache at `D:\DevTools\Caches\npm`.
- Ollama `0.40.21` responded on `http://127.0.0.1:11434`.
- `GET /api/tags` returned one installed model, `qwen3.5:4b`, digest
  `d8b0f5e9760cd1682034f292d7ef72ec46f432149be0df7574bf2d6e92e38c04`.
- Build temporary files were directed to `D:\DevTools\Temp`.

## T2: SQLite storage

Commit `af163be` (`feat(db): initialize local sqlite storage`).

Implemented behavior:

- Six spec tables with typed constraints, foreign keys, unique document hash and nullable
  chunk page/heading/embedding.
- Busy timeout, per-connection foreign keys, requested WAL with returned-mode check, and a
  real FTS5 virtual-table match probe.
- Database path resolution from `TUTOR_DB_PATH`, including empty-value rejection and
  relative-path handling.
- Typed errors for open failure, corruption, busy/locked files and newer schemas.
- The schema version is read and rejected before WAL is enabled, so an unsupported newer
  database is not modified.

## T3: local Ollama adapter

Commit `258819f` (`feat(llm): add testable local ollama client`).

- Fixed loopback endpoint and disabled cross-host redirects.
- Exact model-name matching; no silent substitution, download or auto-pull.
- Streaming NDJSON decoding across arbitrary chunk boundaries, including multibyte UTF-8
  split mid-character; first-text timing latches on the first non-empty content frame.
- Terminal `done: true` required; partial output discarded on timeout or failure.
- One retry ceiling for transient failures, zero retries for invalid input or missing model.
- Measured metrics only: tokens/second from `eval_count` and `eval_duration`.

Evidence: `cargo test --workspace` covers 16 deterministic mock-HTTP integration tests plus
27 core library tests. No live Ollama request is part of those tests.

## T4: commands and diagnostics shell

### Command boundary

Commit `71dd18a` (`feat(tauri): wire foundation commands to tutor-core`).

- `get_database_health`, `get_ollama_status` and `run_llm_diagnostic` are registered.
- Managed state tolerates a missing database or adapter; the shell still opens and explains
  the failure.
- Overlapping diagnostics are rejected before an upstream call.
- Errors serialize as stable `{ code, message }` values; raw upstream bodies, prompts and
  stack traces never cross the boundary.
- Five desktop unit tests cover serialization, error codes, database reuse, corruption
  preservation and diagnostic overlap.

### Shell, themes and fonts

Commits `1aaf672` (original navy shell) and `5d2bf24` (`feat(ui): add monochrome themes and
bundled reading fonts`).

- Responsive shell: 48px activity rail, workspace sidebar, central area, right inspector,
  compact header and status bar.
- Views Overview / Connection check / Settings with `aria-current`, real sidebar and
  inspector toggles with `aria-expanded`, and no horizontal overflow at the tested sizes.
- Dark and Light themes with a Settings control, local persistence, OS-preference default
  and a pre-paint inline script. The Owner superseded the navy palette with fully monochrome
  black-white tokens; there is no blue/teal hue left.
- Bundled Inter variable (100-900) for interface and controls, Source Serif 4 variable roman
  (200-900) for reading text, and Cascadia/system mono for formulas, code and metrics.
  Licenses and SHA-256 provenance live in `src/assets/fonts/`.
- Status pills, M1 badges, eyebrows and sidebar labels are plain text without a border,
  pill, frame or background. Real controls keep affordances and keyboard focus.
- Pending/error/result states, whitespace-preserving diagnostic output, measured metrics
  only, and unavailable fields labelled.
- Frontend tests: 31 passed in 4 files, covering view/panel toggles, OS theme default, saved
  preference, explicit selection, persistence, pre-paint reload, the pre-paint storage
  fallback, the cardless CSS rule, the boxless selected-navigation and hover rules, the
  non-color rail cue, the browser-without-bridge render, the native window controls and
  diagnostic states.
- Commit `e618962` removes the native title bar (`decorations: false`), makes the top header
  the draggable title region with real minimize, maximize/restore and close controls, and
  marks workspace selection with typography only. The scoped handoff is
  [handoff-2026-12-08-frameless.md](handoff-2026-12-08-frameless.md).

### Scoped review fixes

Codex review `review.md` requested two changes; both are implemented and tested.

- **M1-UI-01 (major, `b14e4d1`):** content cards removed. `.readiness-item` and `.panel`
  no longer carry a border, radius, background or shadow; readiness is three plain text
  groups and Settings sections use typography plus a layout separator only. The diagnostic
  output `pre` is also frame-free. `src/styles.test.ts` reads `src/styles.css` and fails if
  a frame declaration returns to those rules.
- **M1-UI-02 (minor, `ecf3f33`):** the pre-paint script now isolates the storage read from
  the OS lookup. If `localStorage.getItem` throws, it still checks
  `prefers-color-scheme: light`. `src/theme.test.ts` executes the real inline `index.html`
  script for saved-choice, blocked-storage and missing-`matchMedia` cases.

Fresh screenshots in both themes were captured after the fixes; the WebView verify log
`D:\DevTools\Logs\m1-theme-verify.json` records `border-width: 0`, transparent background,
zero radius and no box shadow on the readiness and panel elements at every tested size.

## Native visual evidence

Fresh English captures from the running Tauri WebView, 2026-12-08:

| Theme | 720x480 | 960x640 | 1440x900 |
| --- | --- | --- | --- |
| Dark | [png](evidence/ui-theme-dark-720x480.png) | [png](evidence/ui-theme-dark-960x640.png) | [png](evidence/ui-theme-dark-1440x900.png) |
| Light | [png](evidence/ui-theme-light-720x480.png) | [png](evidence/ui-theme-light-960x640.png) | [png](evidence/ui-theme-light-1440x900.png) |

Theme controls: [dark](evidence/ui-theme-settings-dark-960x640.png),
[light](evidence/ui-theme-settings-light-960x640.png). Native frameless capture:
[ui-frameless-native-960x640.png](evidence/ui-frameless-native-960x640.png). Browser
preview without the Tauri bridge:
[ui-browser-preview-960x640.png](evidence/ui-browser-preview-960x640.png).

The captures show real command data: schema v1, WAL, FTS5, Ollama reachable and
`qwen3.5:4b` installed, with readiness and sections rendered as plain text. The three
viewport sizes were emulated through the WebView2 DevTools protocol while the native window
itself stayed at 960x640. Checks in `D:\DevTools\Logs\m1-theme-verify.json` confirmed both
fonts loaded, no horizontal overflow, frameless label text with contrast at or above 7.89:1,
no card frame on readiness/panel elements, saved-theme persistence and pre-paint application
(`themeAtDomContentLoaded = light`).

The earlier `ui-720x480.png`, `ui-960x640.png` and `ui-1440x900.png` captures are historical
Vietnamese-language renders from the original navy shell review. They are retained as
history and are not current English evidence.

## English-only conversion

- `AGENTS.md`, README, specification copies, module documents, UI copy and error guidance are
  English. Historical Vietnamese prose is either translated with an explicit provenance note
  (`docs/HANDOFF.md`) or left in git history.
- No i18n framework was added; stable error codes and protocol identifiers are unchanged.
- The UTF-8 chunk-split test still exercises multibyte decoding using `café` and an em dash.

## Quality gates actually run

Command: `2026-12-14` after the M1-UI-03 to M1-UI-05 fixes. Full log:
`D:\DevTools\Logs\M1-ui0305-gates-20261214.txt`.

| Command | Result | Actual summary |
| --- | --- | --- |
| `cargo fmt --all -- --check` | PASS | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | exit 0 |
| `cargo test --workspace` | PASS | 48 tests, 0 failed |
| `npm run lint` | PASS | exit 0 |
| `npm run typecheck` | PASS | exit 0 |
| `npm test` | PASS | 4 files, 31 tests |
| `npm run build` | PASS | Vite 7.3.8, 35 modules |

`npm test` is additional to the six prescribed gates.

## Explicitly NOT RUN or incomplete

- Live model generation and a real desktop diagnostic: NOT RUN. The screenshots show
  readiness, not inference.
- Token/second, first-content latency and sampled RAM (T5): NOT RUN.
- Windows PR CI (T6): not created.
- `docs/modules/M1/walkthrough.md` and final README verification (T7): pending.
- Failure-path matrix FP-01..FP-08 for live Ollama paths is planned, not executed.
- Keyboard traversal, focus order and screen-reader output were not manually verified; UIA
  exposes the WebView but not its inner content.
- Independent Codex review and Owner final acceptance remain required. This report does not
  approve its own work.

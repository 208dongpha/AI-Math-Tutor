# M1 UI shell handoff and independent review

UI shell commit: `1aaf672` (`feat(ui): add dark foundation diagnostics shell`).
Contract: [ui-design.md](ui-design.md).
Reviewer: Codex, Architect and Reviewer.
Date: 2026-12-08.
Verdict: PASS for the UI shell only. This is not M1 sign-off.

## Scope reviewed

- Deep-navy, monospace multi-panel shell with activity rail, workspace sidebar, central
  readiness/diagnostic area, right inspector and status bar.
- Local view switches for Overview / Connection check / Settings.
- Approved `qwen3.5:4b` and `qwen3.5:9b` model selection.
- Real invoke wrappers for the planned Tauri commands.
- Honest neutral states while backend commands are absent.
- Responsive close/open behavior for the sidebar and inspector.

## Evidence

The three captures below are historical Vietnamese-language renders from the original
shell review. They are retained only as evidence of that review and must not be presented
as current English UI. Fresh English dark/light captures replace them in the theme work.

- `docs/modules/M1/evidence/ui-720x480.png` — historical Codex native capture, 2026-12-08.
- `docs/modules/M1/evidence/ui-960x640.png` — historical Developer native capture, 2026-12-08.
- `docs/modules/M1/evidence/ui-1440x900.png` — historical Codex native capture, 2026-12-08.
- Vite helper responded HTTP 200 at `http://localhost:1420/` before the native launch.
- The native Tauri window title was `AI Math Tutor`; the existing debug executable loaded
  the live Vite page. No compiler or repository edit was made by the reviewer.
- Independent visual inspection confirmed the closed-sidebar sliver fix and the neutral
  core-not-ready labeling on the final captures.

## Checks observed

Seven commands returned exit status 0 in the Developer's actual output:

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS, 24 tutor-core tests |
| `npm run lint` | PASS |
| `npm run typecheck` | PASS |
| `npm test` | PASS, 6 frontend tests |
| `npm run build` | PASS, Vite 7.3.8 |

## Explicit limitations

- No full M1 sign-off. Backend Tauri commands are not yet registered.
- The UI shell shows neutral `CORE_UNAVAILABLE` guidance; it does not prove a working
  Ollama diagnostic, database command, or measured inference.
- The Windows UIA tree exposed the WebView but not its inner content, so inner
  accessibility content was not manually verified. Automated tests cover view/panel
  switching and status/result/error states; they do not assert Tab order or focus
  movement. Focus CSS was reviewed, but full keyboard traversal and screen-reader
  content were NOT manually verified.
- Live model generation, tokens/second, first-content latency and RAM sampling remain
  NOT RUN at this point.

## Review verdict

Codex reviewed the shell only and accepted the requested navy/Cascadia visual direction
at small, default and wide sizes. Observed fixes to the closed-sidebar sliver and to the
neutral core-not-ready labeling are resolved. This acceptance does not extend to backend
commands, live inference, performance measurements or M1 completion.

## Theme and English follow-up (Developer, 2026-12-08)

This addendum is Developer evidence, not a review verdict. Since the shell review the
Owner changed the palette from navy to monochrome black-white and requested Dark/Light
themes plus Inter/Source Serif 4 typography. Commit `5d2bf24` implements that contract,
and commit `71dd18a` registers the real Tauri commands.

Fresh English captures from the running Tauri WebView:

| Theme | 720x480 | 960x640 | 1440x900 |
| --- | --- | --- | --- |
| Dark | [png](evidence/ui-theme-dark-720x480.png) | [png](evidence/ui-theme-dark-960x640.png) | [png](evidence/ui-theme-dark-1440x900.png) |
| Light | [png](evidence/ui-theme-light-720x480.png) | [png](evidence/ui-theme-light-960x640.png) | [png](evidence/ui-theme-light-1440x900.png) |

Theme controls: [dark](evidence/ui-theme-settings-dark-960x640.png),
[light](evidence/ui-theme-settings-light-960x640.png).

The theme choice persists locally and is applied before first paint; with no saved choice
the app follows the OS preference. The live verify log
`D:\DevTools\Logs\m1-theme-verify.json` records both fonts loaded, no horizontal overflow
at any size, frameless label text with contrast at or above 7.89:1, cardless readiness and
section content (no border, radius, background or shadow), and
`themeAtDomContentLoaded = light` after reload.

Review follow-up: `b14e4d1` removed the remaining readiness/panel card framing
(M1-UI-01) and `ecf3f33` fixed the pre-paint storage fallback (M1-UI-02). The captures
above were regenerated after both fixes and are the current evidence.

Frameless follow-up: `e618962` removes the native Windows title bar, makes the top header
the draggable title region with real minimize, maximize/restore and close controls, and
marks the selected workspace row with typography only. Native checks confirmed the
frameless window, control behavior and a 960x640 client area; see
[handoff-2026-12-08-frameless.md](handoff-2026-12-08-frameless.md). Independent review of
this change is still required; the earlier shell verdict does not cover it.

Known gap: Windows UIA exposes the WebView root but not its inner content, so the adaptive
controls were exercised through the app's React handlers, not the accessibility tree.

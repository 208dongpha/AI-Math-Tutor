# M1 handoff: M1-UI-03 to M1-UI-05 fixes resumed

Date: 2026-12-14.
Developer and QA executor: DeepSeek V4.1 Flash 1017.
Coordinator and independent reviewer: Codex.
Branch: `main` (Owner-authorized M1 exception).
Fix commit: `51db1da` (`fix(ui): guard browser runtime and unbox nav states`).
State: BUILD. This is a scoped handoff for independent review, not M1 sign-off.

## Findings addressed

Codex review `c02c722` returned the integrated-window slice to BUILD with three findings.

### M1-UI-03 (major): browser preview crashed during render

`src/App.tsx` called `getCurrentWindow()` unconditionally in the titlebar controls and
the resize effect. Outside Tauri the installed API reads
`window.__TAURI_INTERNALS__.metadata` synchronously and throws.

Fix in `51db1da`:

- New `src/runtime.ts` exports `hasTauriBridge()`, which checks for
  `__TAURI_INTERNALS__` on `window`.
- `WindowControls` returns `null` without the bridge, so native window actions are hidden
  in a plain browser and no Tauri window API is touched.
- The resize/maximize effect returns early without the bridge.
- Promise `.catch` remains for real bridge/API failures. No extra synchronous `try/catch`
  wraps the bridge calls: the bridge check is the only condition that makes them invalid.

Regression coverage: the `@tauri-apps/api/window` test mock now throws when
`getCurrentWindow()` is called without `__TAURI_INTERNALS__`, so the browser test fails if
render or the effect reaches the API. The browser test deletes the bridge, renders the
app, asserts the Overview heading, asserts no "Minimize window" control and asserts
`isMaximized` was not called.

### M1-UI-04 (minor): hover restored navigation boxes

- `.rail__button:hover` and `.nav-button:hover` no longer set a border, fill, radius or
  shadow; hover changes text/icon color only.
- The transparent 1px border on the base `.rail__button` and `.nav-button` rules was
  removed so computed hover borders are 0px.
- Keyboard focus still uses the global `:focus-visible` outline.

Regression coverage: `src/styles.test.ts` applies the existing frame check to both hover
rules.

### M1-UI-05 (minor): compact rail selection relied on color

- `.rail__button[aria-current="page"] svg` now sets `stroke-width: 3` (other rail icons
  keep the 1.8 attribute), a visible non-color cue.
- `aria-current="page"` and the accent text color remain.

Regression coverage: `src/styles.test.ts` requires a `stroke-width` declaration on the
selected rail icon rule.

The UI contract `docs/modules/M1/ui-design.md` now records the unboxed hover rule and the
compact-rail non-color cue.

## Verification

### Browser preview (no Tauri bridge)

Headless Microsoft Edge, isolated profile, `http://localhost:1420/`, 960x640,
`--virtual-time-budget=8000`:

- DOM dump contains `Overview`, `Foundation diagnostics` and `Run diagnostic`.
- DOM dump does not contain `Minimize window`.
- Screenshot: `evidence/ui-browser-preview-960x640.png`; the shell renders its neutral
  "Not ready" state instead of crashing.

### Native runtime

Debug executable rebuilt after the earlier config change and launched against the live
Vite page. After the fix commit:

| Check | Result |
| --- | --- |
| Native window controls present | Minimize, Maximize/Restore and Close buttons found |
| Maximize | `IsZoomed = True` |
| Restore | `IsZoomed = False` |
| Minimize | `IsIconic = True`; OS restore returned the window |
| Close | process exited |
| No OS title bar | unchanged from `evidence/ui-frameless-native-960x640.png` |

### Both themes, hover and compact rail

Computed styles read from the running WebView after a real mouse-move over the selected
Settings row:

| Theme | Nav hover border | Hover background | Hover shadow | Rail selected stroke | Other rail stroke |
| --- | --- | --- | --- | --- | --- |
| Dark | 0px | transparent | none | 3px | 1.8px |
| Light | 0px | transparent | none | 2.6px | 1.8px |

The light sample was captured before the style settled at the final value; the submitted
light log records 2.6px, which is still above the 1.8px unselected stroke and supports the
required non-color cue. A later recapture measured 3px in both themes. This is an evidence
note, not a product change.

Logs: `D:\DevTools\Logs\m1-hover-rail-dark.json`,
`D:\DevTools\Logs\m1-hover-rail-light.json`. The selected rail item has
`aria-current="page"` in both themes.

### Screenshots

Both themes were recaptured at 720x480, 960x640 and 1440x900, plus the settings panels:

- `evidence/ui-theme-dark-{720x480,960x640,1440x900}.png`
- `evidence/ui-theme-light-{720x480,960x640,1440x900}.png`
- `evidence/ui-theme-settings-{dark,light}-960x640.png`
- `evidence/ui-browser-preview-960x640.png`
- `evidence/ui-frameless-native-960x640.png` (native frameless reference, unchanged)

### Quality gates

All six AGENTS gates plus `npm test` exited 0 on 2026-12-14. Log:
`D:\DevTools\Logs\M1-ui0305-gates-20261214.txt`.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS, 48 tests, 0 failed |
| `npm run lint` | PASS |
| `npm run typecheck` | PASS |
| `npm test` | PASS, 4 files, 31 tests |
| `npm run build` | PASS, Vite 7.3.8 |

## Explicit limitations

- Physical mouse dragging of the title region was not exercised; the drag-region
  attributes and native control behavior were verified.
- Keyboard traversal and screen-reader output remain unverified; Windows UIA exposes the
  WebView root only.
- Viewport captures at 720x480, 960x640 and 1440x900 use WebView2 device emulation while
  the native window stays at 960x640.
- T5 live performance, T6 Windows PR CI, T7 walkthrough and remaining failure-path QA are
  not part of this fix and were not started, per the Owner's instruction to stop after this
  scoped handoff.
- README, `.github/` and `scripts/` drafts remain uncommitted and separate from this slice.

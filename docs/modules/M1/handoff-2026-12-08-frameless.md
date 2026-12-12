# M1 handoff: integrated frameless titlebar and typographic selection

Date: 2026-12-08.
Developer and QA executor: DeepSeek V4.1 Flash 1017.
Coordinator and independent reviewer: Codex.
Branch: `main` (Owner-authorized M1 exception).
Commit: `e618962` (`feat(ui): integrate frameless titlebar and typographic nav selection`).
State: BUILD. This is a scoped handoff for independent review, not M1 sign-off.

## Owner direction implemented

1. No separate default Windows title bar. The app surface reaches the window edge and the
   compact top header acts as the title region, with real minimize, maximize/restore and
   close controls. This supersedes the earlier native-chrome allowance.
2. The selected workspace navigation row has no box: no fill, border, radius or shadow.
   Selection is typographic, `aria-current="page"` is preserved and focus-visible remains.
3. No fake chat composer, history or tutoring surface was added. The existing M1
   diagnostic screen and AI Math Tutor identity are unchanged.
4. No claim of visual parity with the reference application beyond the integrated chrome.

## What changed

### Window configuration and permissions

- `src-tauri/tauri.conf.json`: `"decorations": false` on the main window. Native resizing,
  focus and the 720x480 minimum size remain.
- `src-tauri/capabilities/default.json`: explicit `core:default` plus
  `core:window:allow-minimize`, `allow-toggle-maximize`, `allow-close`,
  `allow-is-maximized`, `allow-start-dragging` and `allow-internal-toggle-maximize` for the
  `main` window.

### Interface

- `src/App.tsx`: `WindowControls` uses `getCurrentWindow()` from
  `@tauri-apps/api/window`. Minimize, maximize/restore and close call the native window
  API; the maximize/restore label follows `isMaximized()` and window resize events.
- The top header, brand mark/text, spacer and status text carry
  `data-tauri-drag-region`, so the header is a real drag region while buttons are not.
- `src/components/Icons.tsx`: small monochrome window-control icons.
- `src/styles.css`: window-control affordances; selected `.nav-button[aria-current]` and
  `.rail__button[aria-current]` use only text weight/color.
- `docs/modules/M1/ui-design.md` records the integrated chrome, the typographic selection
  rule and the superseded native-chrome allowance.

## Verification

### Automated tests

`npm test`: 4 files, 27 tests, 0 failed. New coverage:

- Minimize, maximize and close controls call the mocked native window API.
- The control becomes "Restore window" when `isMaximized()` is true.
- The topbar carries the drag-region attribute and the close button does not.
- Selected workspace and rail rules contain no border, background, radius or shadow.

### Native behavior

The debug executable was rebuilt after the config change and launched against the live
Vite page with WebView2 DevTools enabled for observation. Native window checks:

| Check | Result |
| --- | --- |
| No OS title bar | Native capture `evidence/ui-frameless-native-960x640.png` shows the integrated header at the window edge |
| Client vs outer size | client 960x640, outer 976x649 (invisible resize border only) |
| Maximize control | `IsZoomed = True`, label becomes "Restore window" |
| Restore control | `IsZoomed = False` |
| Minimize control | `IsIconic = True`; OS restore returned the window |
| Close control | process exited after the click |
| Drag region | attribute present on the header and absent from controls; physical mouse dragging was not exercised |

### Screenshots

Both themes were recaptured from the native WebView at 720x480, 960x640 and 1440x900, plus
the settings panels and the native frameless capture:

- `evidence/ui-theme-dark-{720x480,960x640,1440x900}.png`
- `evidence/ui-theme-light-{720x480,960x640,1440x900}.png`
- `evidence/ui-theme-settings-{dark,light}-960x640.png`
- `evidence/ui-frameless-native-960x640.png`

The verify log `D:\DevTools\Logs\m1-theme-verify.json` was regenerated after this change
and still records loaded fonts, no horizontal overflow, cardless content and frameless label
text in both themes.

### Quality gates

All seven commands exited 0 on 2026-12-08. Log:
`D:\DevTools\Logs\M1-chrome-gates-20261208.txt`.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS, 48 tests |
| `npm run lint` | PASS |
| `npm run typecheck` | PASS |
| `npm test` | PASS, 4 files, 27 tests |
| `npm run build` | PASS, Vite 7.3.8 |

## Explicit limitations

- Physical mouse dragging of the title region was not exercised; the drag-region attribute
  and the absence of the attribute on controls were verified in the DOM and by native
  window behavior. Keyboard traversal and screen-reader output remain unverified because
  Windows UIA exposes the WebView root only.
- Window controls were clicked through the app's real React handlers over the WebView2
  DevTools protocol, not with physical mouse input.
- The OS title bar removal is verified on Windows 10/11 with WebView2. Other platforms were
  not tested.
- M1 is still in BUILD: T5 live performance, T6 Windows PR CI, T7 walkthrough, the
  remaining failure-path QA and Owner sign-off are outstanding.

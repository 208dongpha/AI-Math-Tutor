# M1 handoff: responsive navigation and window controls

Date: 2026-12-16.
Implementation and local verification: Codex, at the Owner's direct request after the
assigned OpenCode/DeepSeek session repeatedly failed with
`websocket_connection_limit_reached`.
Branch: `main` (Owner-authorized M1 exception).
State: `BUILD` after independent QA on 2026-12-17 (no blocker; one major and one minor finding; CI passed). This is not M1 sign-off.

## Owner direction

- Wide layout: show the labeled workspace sidebar once; remove the duplicate icon rail.
- Compact layout: show the app logo at the left as the button that opens the view drawer.
- Make view selection in the drawer respond to clicks and close the drawer after selection.
- Make window controls easier to see and hit, and make panel movement smoother.

The approved design contract and module walkthrough record this layout decision.

## Implementation

- Removed the second set of Overview / Connection check / Settings icon links.
- Added a compact logo button with `aria-label`, `aria-expanded` and `aria-controls`.
- Put the compact drawer above its dismiss backdrop in both stacking order and DOM order.
- Increased native window control targets to 44 by 38 CSS pixels and their icons to 14px.
- Changed drawer and inspector transitions to 220ms eased motion; the reduced-motion rule
  remains in effect.
- Added regression tests for one set of view links, opening the drawer from the compact
  logo, selecting a view, and window-control size and native API calls.

## Verification

Local commands all exited 0:

```text
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace              53 tests passed
npm run lint
npm run typecheck
npm run build
npm test                                      60 tests passed in 6 files
powershell -ExecutionPolicy Bypass -File scripts\measure-m1-ram.ps1 -SelfTest
```

Vite reports that one output chunk exceeds its 500KB advisory threshold; the build
completes successfully.

Native Windows verification on 2026-12-15:

1. At 720x640, clicked the logo in the left rail; the navigation drawer opened.
2. Clicked **Settings**; the Settings view appeared and the drawer closed.
3. In the wide window, clicked **Connection check**; the view changed and the single
   labeled sidebar remained.
4. Clicked the maximize and restore controls; the window bounds changed to maximized and
   returned to their original size.

Captures are in `evidence/ui-nav-compact-drawer-720x640.png`,
`evidence/ui-nav-compact-settings-720x640.png`,
`evidence/ui-nav-wide-single-sidebar-1920x1032.png` and
`evidence/ui-window-controls-wide.png`.

## Remaining gates

- Independent QA of commit `d441593` ran on 2026-12-17; see the addendum below. It found
  `M1-NAV-01` (major) and `M1-NAV-02` (minor), so this correction returns to `BUILD`.
  Codex will fix the backdrop regression and add regression coverage before re-QA.
- GitHub Actions run [49802174613](https://github.com/208dongpha/AI-Math-Tutor/actions/runs/49802174613)
  passed for `d441593`.
- Owner acceptance/sign-off is pending. M1 is not `DONE`; M2 has not started.

## Independent QA addendum (2026-12-17)

QA executor: DeepSeek V4.1 Flash (OpenCode). Tested product code:
`d441593ba1c93a7a118b84b11985c2df4923d545`; no product code was changed. Verdict:
**FAIL**; no blocker, one major (`M1-NAV-01`) and one minor (`M1-NAV-02`) finding. The
revision returns to `BUILD`.

### Commands run (all exit 0)

Log: `D:\DevTools\Logs\M1-nav-qa-gates-20261217.txt`.

```text
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace                       53 tests passed
npm run lint
npm run typecheck
npm run build                                         completed with chunk-size advisory only
npm test                                              60 tests passed in 6 files
powershell -ExecutionPolicy Bypass -File scripts\measure-m1-ram.ps1 -SelfTest
```

GitHub Actions run `49802174613` was verified through the GitHub REST API: `head_sha`
`d441593ba1c93a7a118b84b11985c2df4923d545`, `conclusion: success`, and all listed job
steps completed with `success`.

### Browser-preview behavior probe

The built `dist` was served with `vite preview` and exercised in headless Microsoft Edge
through CDP with a stubbed `__TAURI_INTERNALS__` bridge and mocked Tauri commands. This is
a Chromium browser probe of the rendered DOM/CSS, not a native Windows manual check.
Evidence logs: `D:\DevTools\Logs\m1-nav-qa-live-20261217.json` and
`D:\DevTools\Logs\m1-nav-qa-gap.json`; screenshot:
`D:\DevTools\Logs\m1-nav-qa-inspector-gap-960x640.png`.

- **1440x900 PASS:** single labeled navigation `Foundation views` with exactly Overview /
  Connection check / Settings; `.rail` computed `display: none`; grid columns
  `220px 940px 280px`; no horizontal overflow. Window controls (stubbed bridge) measured
  44x38 CSS px with 14x14 SVGs; real pointer clicks invoked
  `plugin:window|minimize`, `plugin:window|toggle_maximize` and `plugin:window|close`.
- **960x640 PASS (except M1-NAV-01):** single navigation; grid columns `220px 740px`;
  sidebar visible at x=0 width 220; inspector collapsed initially, opens at x=680 width
  280 with `z-index: 30` above backdrop `z-index: 25`; clicking the backdrop closes it;
  closed-state transition is `0.22s` with `cubic-bezier(0.22, 1, 0.36, 1)`.
- **720x480 compact PASS:** real pointer click on the logo button (`Open navigation`)
  opens the drawer at x=48, y=48, 220x406. Drawer `z-index: 40` is above backdrop
  `z-index: 39`, and backdrop precedes the drawer in DOM order. Hit testing at the
  Settings link center reaches the nav button; clicking it changes the heading to
  Settings, marks `aria-current="page"`, sets `aria-expanded="false"`, removes the
  backdrop, and hides/offscreens the drawer (x=-220, visibility hidden). Real click on the
  backdrop closes the drawer without changing the view; Escape and a second logo click
  also close it. Tab traversal reaches the compact logo button with a 2px solid
  `:focus-visible` outline. No horizontal overflow.
- **Reduced motion:** with `prefers-reduced-motion: reduce` emulated, sidebar, inspector,
  logo button and nav button computed `transition-duration` all collapse to `1e-05s`;
  opening snaps to the final rect by the first post-click animation frame (~18ms). The
  residual visibility delay is recorded as `M1-NAV-02`.

### Findings

**M1-NAV-01 — major — inspector backdrop leaves a 48px sidebar strip uncovered at 721-960px**

- **Steps:** Serve built `dist` at 960x640 (stub bridge optional), open the inspector with
  `Information panel`, inspect `.backdrop--inspector`, and hit-test the left edge of the
  Overview row: `document.elementFromPoint(24, 103)` vs `elementFromPoint(50, 103)`
  (`D:\DevTools\Logs\m1-nav-qa-gap.json`).
- **Expected:** With the rail hidden above 720px, the inspector dismiss backdrop covers
  content below the 48px header from x=0, dimming and blocking the whole sidebar while
  the inspector is open.
- **Actual:** `src/styles.css:842` still has `.backdrop { inset: 48px 0 26px 48px; }`, a
  leftover rail offset. At 960x640 the backdrop rect is x=48, width=912, y=48,
  height=566, while the sidebar is x=0..220. Hit at (24, 103) returns the Overview nav
  row's `svg`; hit at (50, 103) returns `.backdrop--inspector` (`Close information
  panel`). The saved screenshot shows the undimmed 48px strip. CSS applies for the
  721-960px range; the live probe was at 960x640.
- **Recommendation:** Keep the 48px left offset only while the compact rail exists
  (`max-width: 720px`) and set the base backdrop left inset to 0. Add a regression test
  covering the 960px inspector-open backdrop rect or hit-testing.
- **Commit:** `d441593ba1c93a7a118b84b11985c2df4923d545`.

**M1-NAV-02 — minor — reduced-motion close retains 220ms visibility transition delay**

- **Steps:** At 720x480 with `prefers-reduced-motion: reduce` emulated, close the open
  drawer via the backdrop and sample `getComputedStyle` plus rAF timeline
  (`D:\DevTools\Logs\m1-nav-qa-live-20261217.json`).
- **Expected:** Under reduced motion, closing settles without a residual delayed
  visibility state.
- **Actual:** All transition durations collapse to `1e-05s`, but the closed sidebar keeps
  `transition-delay: 0s, 0.22s` (from `visibility 0s linear 220ms`). The close timeline
  reaches offscreen x=-220 by ~31ms while `visibility` remains `visible` until ~249ms.
  There is no visible slide; the offscreen drawer is only briefly still `visibility:
  visible` to the accessibility tree.
- **Recommendation:** Add `transition-delay: 0s !important` to the reduced-motion block
  (or otherwise zero the visibility delay) and assert reduced-motion delay behavior.
- **Commit:** `d441593ba1c93a7a118b84b11985c2df4923d545`.

### Not run / limits

- Native Windows WebView2 manual re-check of `d441593` (real logo click, maximize/restore,
  close) was **NOT RUN** by QA; the Codex-supplied native checks above were not
  re-executed. The browser probe stubbed the Tauri bridge.
- Full screen-reader traversal and OS-level reduced-motion setting were **NOT RUN**;
  reduced motion was tested via CDP media emulation in headless Edge.
- Owner acceptance/sign-off remains outstanding; this addendum is not M1 `DONE` or sign-off.

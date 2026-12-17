# M1 handoff: responsive navigation and window controls

Date: 2026-12-16.
Implementation and local verification: Codex, at the Owner's direct request after the
assigned OpenCode/DeepSeek session repeatedly failed with
`websocket_connection_limit_reached`.
Branch: `main` (Owner-authorized M1 exception).
State: `REVIEW` after Developer remediation and self-verification on 2026-12-17; awaiting Codex independent review. This is not M1 sign-off.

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

- Independent QA of commit `d441593` ran on 2026-12-17 and reported `M1-NAV-01` (major) and
  `M1-NAV-02` (minor); see the QA addendum below. Both are fixed by the Developer
  remediation in the latest addendum and now await Codex independent review.
- GitHub Actions run [49802174613](https://github.com/208dongpha/AI-Math-Tutor/actions/runs/49802174613)
  passed for `d441593`; CI for the remediation commit is pending.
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

## Developer remediation and verification (2026-12-17)

Developer: DeepSeek V4.1 Flash (OpenCode). This is Developer self-verification of the QA
remediation, not independent QA or self-approval. The prior QA evidence above is preserved
unchanged.

### Changes

- `src/styles.css`: changed the base `.backdrop` inset from `48px 0 26px 48px` to
  `48px 0 26px 0` and added `.backdrop { left: 48px; }` only inside
  `@media (max-width: 720px)`. The inspector backdrop therefore starts at x=0 at
  721-960px while the compact rail offset is preserved at 720px and below.
- `src/styles.css`: added `transition-delay: 0s !important` to the
  `prefers-reduced-motion: reduce` rule so hidden drawers/inspectors do not retain the
  220ms visibility delay.
- `src/styles.test.ts`: added focused regression tests
  `keeps the backdrop left offset only where the compact rail exists` and
  `removes transition delays under reduced motion`, plus helpers that parse media blocks
  and the effective left inset.

### Test-first regression evidence

- Red before the CSS fix: `npm test -- src/styles.test.ts` failed 2 of 10 tests with
  `expected '48px' to be '0'` and the missing `transition-delay: 0s !important`.
  Log: `D:\DevTools\Logs\M1-nav-fix-red-20261217.txt`.
- Targeted green after the CSS fix: 10 tests passed in `src/styles.test.ts`.
  Log: `D:\DevTools\Logs\M1-nav-fix-green-targeted-20261217.txt`.
- Full gates after correcting a test-helper TypeScript narrowing error: all exited 0.
  Log: `D:\DevTools\Logs\M1-nav-fix-gates-20261217.txt`.

```text
cargo fmt --all -- --check                                      exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings  exit 0
cargo test --locked --workspace                                 exit 0, 53 tests passed
npm run lint                                                    exit 0
npm run typecheck                                               exit 0
npm run build                                                   exit 0, chunk-size advisory only
npm test                                                        exit 0, 62 tests passed in 6 files
powershell ... scripts\measure-m1-ram.ps1 -SelfTest             exit 0
```

### Browser-preview verification of the built `dist`

Headless Microsoft Edge through CDP with a stubbed `__TAURI_INTERNALS__` bridge (not a
native Windows manual check). Log: `D:\DevTools\Logs\m1-nav-fix-live-20261217.json`;
screenshot: `D:\DevTools\Logs\m1-nav-fix-inspector-960x640.png`.

- **M1-NAV-01 resolved at 960x640:** with the inspector open, `.backdrop--inspector` rect
  is `x=0, y=48, width=960, height=566`, `left: 0px`, `z-index: 25`. Hit tests at
  `(24, 103)`, `(50, 103)` and `(100, 103)` all return `.backdrop--inspector`; a real
  click at `(24, 200)` in the previously uncovered strip closes the inspector
  (`data-inspector="closed"`, inspector `visibility: hidden`, backdrop absent).
- **Compact inset preserved at 720x480:** with the drawer open, the sidebar is
  `x=48, width=220` and `.backdrop--sidebar` is `x=48, y=48, width=672, height=406`,
  `left: 48px`, `z-index: 39`. Hit at the Settings link center returns the
  `nav-button`; hit outside the drawer returns `.backdrop--sidebar`; clicking the
  backdrop closes the drawer.
- **M1-NAV-02 resolved under reduced motion:** with `prefers-reduced-motion: reduce`
  emulated, both closed sidebar and closed inspector report `transition-duration:
  1e-05s` and `transition-delay: 0s`. The close timeline is `x=48, visibility: visible`
  at ~8ms, then `x=-220, visibility: hidden` at ~23ms, remaining hidden through 206ms.

### Remaining limits

- Native Windows WebView2 manual re-check of the remediation was **NOT RUN**; the browser
  probe stubbed the Tauri bridge.
- Independent Codex review and Owner sign-off are pending; M1 is not `DONE` and M2 has
  not started.

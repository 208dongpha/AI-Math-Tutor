# M1 handoff: responsive navigation and window controls

Date: 2026-12-16.
Implementation and local verification: Codex, at the Owner's direct request after the
assigned OpenCode/DeepSeek session repeatedly failed with
`websocket_connection_limit_reached`.
Branch: `main` (Owner-authorized M1 exception).
State: `TEST`; independent QA and CI are pending. This is not M1 sign-off.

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

- The implementation and local checks were performed by Codex after the DeepSeek provider
  outage. Independent QA of this change has not run; Codex will not self-review it.
- GitHub Actions for the pushed source revision is pending.
- Owner acceptance/sign-off is pending. M1 is not `DONE`; M2 has not started.

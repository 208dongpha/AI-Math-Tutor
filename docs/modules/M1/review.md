# M1 scoped independent review

Date: 2026-12-08
Reviewer: Codex, Architect and Reviewer
Scope: `71dd18a`, `9ec739b`, `beb6038`, `5d2bf24`
Fixed point: `e65ba8bbbdd0c7016848fcb70973c4ecbd35e7d5`
Current verdict: **Changes requested for the integrated title bar and navigation.** M1-UI-01 and M1-UI-02 remain closed.

## Integrated window and navigation review, 2026-12-12

Reviewed `e618962` and the evidence in `5116aab` against `63bbd80`. The native capture shows one integrated header. The submitted light and dark captures show unboxed navigation at rest. The Developer reports working minimize, maximize, restore and close. I inspected the gate log (48 Rust and 27 frontend tests passed) without rerunning the suite or physically dragging the window.

### M1-UI-03 — Major — browser preview crashes during render

Open the Vite URL outside Tauri. In `src/App.tsx:145` and `src/App.tsx:603`, the controls and resize effect call `getCurrentWindow()` unconditionally. The installed `@tauri-apps/api/window.js:110` reads `window.__TAURI_INTERNALS__.metadata` synchronously. A regular browser lacks that object, so render throws before the shell can show its unavailable state. The window mock always succeeds. Guard both paths with the runtime check, hide native actions outside Tauri and cover a browser render without the bridge. This finding follows from source inspection.

### M1-UI-04 — Minor — hover restores navigation boxes

Hover Settings or its rail icon after selecting it. In `src/styles.css:283` and `src/styles.css:329`, hover still paints a border and fill on the rail and a fill on the row. Use an unboxed hover cue in both themes and preserve keyboard focus. The existing selector test only checks the current-page rule.

### M1-UI-05 — Minor — compact rail selection relies on color

At 720px with the sidebar closed, compare the selected icon with the other rail icons. The weight in `src/styles.css:289` has no effect on the outline SVGs with fixed stroke width in `src/components/Icons.tsx`. Only color changes visually. Increase the selected icon stroke or use another visible cue without a frame, retaining aria-current. Verify the compact view against section 6 of the UI contract.

## Standards

No hard violation of the repository's documented coding standards was found in the reviewed slice. The recorded quality gates are evidence supplied by the Developer; this review did not rerun them. `git diff --check e65ba8b..HEAD` passed.

## Spec and owner direction

### M1-UI-01 — Major: content cards remain despite the Owner's cardless direction

- **Evidence:** `src/styles.css:398-405` still gives `.readiness-card` a border, radius and panel background; `src/styles.css:428-434` does the same for `.panel`. `src/App.tsx:805-821` still renders three readiness cards. The submitted screenshot `docs/modules/M1/evidence/ui-theme-dark-960x640.png` visibly shows these boxes, as do the theme/settings sections using `.panel`.
- **Requirement:** The Owner directed: “bỏ card đi để chữ thôi đơn giản” (remove cards and present simple text). That later direction supersedes the earlier UI contract allowance for structural panel borders.
- **Expected:** Present readiness and diagnostic/settings content as clear typography and spacing without card containers or enclosing panel boxes. Keep necessary controls and keyboard focus affordances.
- **Actual:** The UI retains bordered card surfaces around readiness and sections. Plain status labels alone do not satisfy the cardless request.
- **Action:** Remove the content-card/panel framing, refresh both-theme screenshots, and add a focused assertion or visual check that protects the cardless direction. Keep structural layout separators only where needed.

### M1-UI-02 — Minor: pre-paint theme fallback ignores the OS when storage access throws

- **Evidence:** `index.html:11-23` wraps local storage lookup and OS preference lookup in one `try`; the `catch` unconditionally selects Dark. If reading local storage throws while the OS prefers Light, the pre-paint script paints Dark. `src/theme.ts:19-28` later resolves Light, so the first render can flash the wrong theme.
- **Requirement:** `docs/modules/M1/ui-design.md`, section 2, says to use the OS preference when there is no saved choice and apply it before first paint.
- **Expected:** If storage cannot be read, still check `prefers-color-scheme` before choosing the default.
- **Actual:** The inline script falls back directly to Dark; React may subsequently switch it to Light.
- **Action:** Isolate the storage read failure from the OS preference lookup, and cover the pre-paint fallback case.

## Re-review of the requested fixes

Date: 2026-12-08. Re-reviewed `b14e4d1`, `ecf3f33` and `2bb6a51` against findings M1-UI-01 and M1-UI-02.

- **M1-UI-01 — PASS:** Readiness elements now use `.readiness-item` without card declarations; `.panel` and `.diagnostic-output` no longer add borders, radii, backgrounds or shadows. The new `src/styles.test.ts` guards those CSS rules. The refreshed 720x480, 960x640 and 1440x900 screenshots show cardless content in both themes. Necessary layout separators and functional controls remain.
- **M1-UI-02 — PASS:** `index.html` now checks the OS preference after an unavailable/invalid storage value. `src/theme.test.ts` runs the real inline script and covers stored preference, blocked storage, OS Light and missing `matchMedia` cases.
- **Standards:** No new documented-standard violation found in these fixes. The CSS regression test is deliberately scoped to the card-bearing selectors.
- **Verification boundary:** I inspected the source, new tests, refreshed screenshots and the Developer's gate log. I did not rerun the gates. The supplied log reports 48 Rust tests, 22 frontend tests and all seven commands exiting 0.

## Review boundary

This re-review accepts only the two UI fixes above. It does not approve M1 as a whole. Live model generation or performance measurements were not executed; T5 live performance, T6 CI, T7 walkthrough, remaining failure-path QA, and Owner sign-off remain outstanding as stated in `docs/STATUS.md`.

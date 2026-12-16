# M1 UI design contract

Author: Codex, Architect and Reviewer.
Approved by: Owner, 2026-12-08.
Saved by: DeepSeek, Developer and QA executor.
Scope: M1 T4 visual direction. Diagnostics only; no later-module tutoring functionality.

This revision records the Owner's decisions through 2026-12-08. The earlier six-point
charcoal/Cursor-like contract, the later all-Cascadia body font and the earlier Vietnamese
copy requirement are **superseded**. They remain in git history for provenance and must not
be reintroduced as active requirements. This English text is the current contract; quoted
Owner decisions are translated where the original was not English.

## 1. Identity and layout

- Original **AI Math Tutor** identity with a small mathematical line mark. Do not imitate
  Cursor branding, add a fake editor/file tree, gradients or a giant hero.
- Integrated frameless window: no separate Windows title bar. The compact top header is
  the draggable title region and the app surface reaches the window edge. Real minimize,
  maximize/restore and close controls sit at the right of that header and call the native
  window API. Keep native resize, focus and keyboard behavior. This supersedes the earlier
  native-chrome allowance; do not claim visual parity with any reference app beyond this
  integrated chrome.
- Responsive shell: one ~220px workspace sidebar, flexible central work area, ~280px right
  inspector, compact top header and bottom status bar. Do not show a second icon rail that
  repeats the same three views.
- At 960px the right inspector collapses behind a real toggle; at 720px the workspace
  sidebar collapses into a drawer and a compact left strip shows the app logo as its menu
  button. The drawer contains the one set of view links and remains clickable above its
  dismiss backdrop. No horizontal overflow. Test 720x480,
  960x640 and 1440x900.
- Views: **Overview / Connection check / Settings**. English labels, one set of view links,
  clearly named icon controls, approved qwen3.5 model selection.
- Central view focuses on model readiness and the diagnostic result. The inspector shows
  model/database connection details and measured metrics when present.
- No invented study sessions, conversation history, learner scores, exercises, fake chat
  responses or chat composer pretending later-module tutoring exists.

## 2. Themes and color tokens

Dark is the default black identity; Light is a clean white theme. The palette is fully
monochrome black-white — the earlier navy/blue palette is superseded. The user can choose
**Theme: Dark / Light**; an explicit choice persists locally. With no saved choice,
initialize from the OS preference. Apply the saved choice before first paint to avoid a
flash. Use semantic CSS variables, not a theme or i18n dependency.

| Token | Dark | Light |
| --- | --- | --- |
| app background | `#000000` | `#ffffff` |
| sidebar | `#0a0a0a` | `#f7f7f7` |
| panel | `#111111` | `#ffffff` |
| elevated | `#1a1a1a` | `#eeeeee` |
| border | `#2e2e2e` | `#767676` |
| primary text | `#f5f5f5` | `#111111` |
| secondary text | `#b3b3b3` | `#4d4d4d` |
| accent and focus | `#ffffff` | `#000000` |
| primary button | white background, black text | black background, white text |
| success | `#f5f5f5` | `#111111` |
| warning | `#d4d4d4` | `#333333` |
| danger | `#ffffff` | `#111111` |

- Primary, secondary and status text must reach at least 4.5:1 contrast on its actual
  background in both themes. Structural separators may be subtle; interactive control
  boundaries must reach 3:1 against adjacent colors, which is why light-theme borders use
  `#767676` rather than a pale gray.
- Keep the palette hue-free: no blue, teal or warm tint in surfaces, text, focus rings or
  buttons. Verify both themes rather than assuming symmetry.
- Status meaning is carried by its English label and position; color is monochrome, so never
  rely on color alone and never let a status label imply readiness it has not measured.

## 3. Typography

- **UI, navigation and controls:** bundled Inter variable (weights 100-900), base size 14px
  or larger, comfortable line height, clear hierarchy and tidy spacing.
- **AI diagnostic response and reading body:** bundled Source Serif 4 variable roman
  (weights 200-900), 16-18px with a readable line length. This is the Claude-chat-like
  reading feel, not an imitation of a proprietary font.
- **Formulas, code and technical metrics:** Cascadia Code / Cascadia Mono / Consolas.
- Self-host the WOFF2 files and licenses under the project. Use `font-display: swap` and
  local URLs only. No runtime Google Fonts, CDN or other network request. Do not synthesize
  excessive italic/weight variants; only the roman Source Serif 4 file is bundled.
- Do not use opacity to create low-contrast secondary labels.

## 4. Label and surface rules

- The Owner directed "remove the cards, just text" (original: `bỏ card đi để chữ thôi đơn
  giản`). Readiness groups, diagnostic content and settings sections are plain typography
  and spacing: no content card or enclosing panel box, meaning no border, radius,
  background or shadow around those groups.
- Status text, eyebrow captions, M1 badges and other text labels are plain typography with
  semantic color. No pill/chip outline, border, background or decorative dot around text.
- The selected workspace navigation item is marked typographically: no fill, border,
  radius or shadow around the row at rest or on hover. Use text weight/color and keep
  `aria-current="page"`; hover and focus-visible affordances remain.
- In compact mode, the left rail contains only the app-logo menu button. It has a visible
  keyboard focus state and an accessible name; the drawer's labeled links are the only
  view navigation.
- Real buttons and inputs keep a clear affordance and keyboard-visible focus. Layout
  separators between stacked sections, window chrome and row separators inside lists remain
  allowed; they are not content cards or label frames.
- Keep the compact layout and 4-8px corners on real controls only.

## 5. Behavior and honesty

- Connect through Tauri invoke only, using the approved M1 commands. Before the backend is
  ready, render neutral **Not checked / Not ready** states; never fake green readiness.
- Refresh, theme choice, model selection and diagnostic action have real behavior with
  pending/error/empty/success states. Guidance is safe English. Diagnostic output is plain
  text with whitespace preserved.
- Show measured metrics only. Label absent values as unavailable; never fabricate
  performance numbers.
- English is the only project language: UI copy, errors, tests, docs, specification and
  this contract. Stable error codes and protocol identifiers stay unchanged.

## 6. Accessibility and verification

- Keyboard-visible focus, semantic buttons/nav/labels, `aria-current` for the selected view,
  `aria-expanded` for collapsible panels, and live regions for status. No color-only meaning.
  Do not add an external font/UI dependency beyond the bundled font assets.
- Meaningful frontend tests cover view/panel toggles, theme toggle/persistence/OS default,
  the pre-paint fallback and the cardless rule, and diagnostic loading/error/result via
  mocked invoke. Lint, typecheck, build, frontend tests and the six required gates pass
  before push.
- Capture actual English renders in both themes at 720x480, 960x640 and 1440x900, plus a
  native desktop launch after Vite reports HTTP-ready. Verify the frameless window natively:
  no OS title bar, working drag region, minimize, maximize/restore and close. Old Vietnamese
  captures are historical evidence only and must not be labeled as current English renders.
- Codex independently reviews visuals and behavior. No self-approval. Report the visible
  slice through Herdr `w3:p17`.

## 7. Mathematical typography (Owner addition)

- Render mathematical content in the diagnostic response with the spec-chosen **KaTeX**
  (`0.19.1`, official `renderToString` API), not custom Unicode substitutions and not a
  hand-written algebra parser.
- Support explicit inline and display delimiters: `\(...\)` and `\[...\]` as the preferred
  form, plus the existing `$...$` and `$$...$$` output. Preserve surrounding English prose.
- Treat model output as untrusted. Use `trust: false`, no raw HTML, no external links and no
  automatic execution. Malformed, incomplete, unsupported or oversized formulas fall back
  to readable literal text.
- Bound the work: input length, formula length, formula count, `maxExpand` and `maxSize`.
  Long or hostile input must not hang the interface.
- Emit accessible MathML alongside visual rendering (`output: "htmlAndMathml"`).
- Keep the monochrome themes and narrow layouts: inline formulas stay in the text flow;
  display formulas may scroll horizontally but must not be clipped.
- The diagnostic prompt asks the model for the preferred delimiters. The transported prompt
  is covered by the adapter test. Historical T5 measurements used the earlier prompt and
  remain recorded as measured.
- Rendering does not verify mathematical correctness.

## 8. Historical notes

- The original contract used a charcoal palette and a Cursor-like multi-panel reference;
  the Owner then chose a navy identity, and on 2026-12-08 asked to change the blue back to
  black. The monochrome palette above is the current requirement and supersedes both.
- On 2026-12-08 the Owner also asked to remove content cards and keep simple text. That
  supersedes the earlier allowance for structural panel borders; only layout separators
  and real control affordances remain.
- Later the Owner asked for a seamless integrated top edge instead of a separate Windows
  title bar, and for the selected navigation row to lose its box. Both supersede the
  earlier native-chrome and selected-box allowances.
- On 2026-12-15 the Owner asked to remove the duplicated left icon navigation when the
  window is wide, keep the labeled workspace sidebar, and use the app logo on the left to
  open the drawer in compact mode. This supersedes the earlier two-navigation rail/sidebar
  layout.
- The Owner briefly requested Cascadia body text; the final direction is Inter UI plus
  Source Serif 4 reading text, with mono only for technical content.
- The project was originally Vietnamese-facing. The Owner's later English-only policy
  supersedes every Vietnamese copy requirement in this repository.
- Font bundle provenance and SHA-256 records belong with the font assets; the approved
  sources are the official Inter and Adobe Source Serif repositories, self-hosted locally.

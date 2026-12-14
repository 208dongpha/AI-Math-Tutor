# M1 handoff: bounded KaTeX mathematical typography

Date: 2026-12-14.
Developer and QA executor: DeepSeek V4.1 Flash 1017.
Coordinator and independent reviewer: Codex.
Branch: `main` (Owner-authorized M1 exception).
Feature commit: `992b5d6` (`feat(ui): render bounded katex math in diagnostics`).
Delimiter fix: `6b460f7` (`fix(math): scan delimiters with escape parity`).
State: BUILD. Scoped handoff for independent review; not M1 sign-off.

## Owner requirement implemented

Model output now renders mathematical typography with the specification-chosen KaTeX
instead of plain `$...$` text. The feature is presentation only; it does not implement a
math checker, a general Markdown framework or a custom algebra parser.

## Implementation

- Dependency: `katex` **0.19.1**, pinned exactly in `package.json` and
  `package-lock.json`. Reason: the specification selects KaTeX; it is the only new runtime
  dependency for this feature. Official API used: `katex.renderToString` with
  `output: "htmlAndMathml"`.
- Delimiters: preferred `\(...\)` inline and `\[...\]` display, plus the existing `$...$`
  and `$$...$$` forms. Surrounding English prose is preserved as text segments.
- Untrusted input: `trust: false`, `strict: "ignore"`, no raw HTML, no external links and
  no automatic execution. KaTeX's own escaped output is inserted; model text is never
  interpreted as HTML.
- Bounds: input 20,000 characters, formula 2,000 characters, 80 formulas per response,
  `maxExpand: 1000`, `maxSize: 20`. Input beyond a bound stays readable literal text.
- Failure behavior: invalid, incomplete, unsupported or oversized formulas fall back to
  the original literal text; no crash and no partial HTML injection.
- Accessibility: `htmlAndMathml` output includes MathML (`<math>`) next to the visual
  rendering.
- Styling: inline formulas stay in the reading flow; display formulas are block elements
  with horizontal scrolling when needed. KaTeX fonts are bundled locally by Vite and use
  `currentColor`, so both monochrome themes work. At 720x480 the display block measured
  629 px client and 629 px scroll width with no page overflow.
- Diagnostic prompt: now asks for `\(...\)` inline math and one `\[...\]` display equation.
  The adapter regression test captures the transported request and asserts the prompt
  includes both delimiters and the personal-data instruction. Historical T5 measurements
  used the earlier prompt and remain recorded unchanged.

## MATH-R01 correction

Codex reproduced a splitter bug: `Cost $\text{Price \$5}$ after.` closed at the escaped
`\$` and truncated the formula. `6b460f7` replaces the raw `indexOf` closing lookup with a
bounded escape-aware scan:

- A closing delimiter must not be escaped (odd backslash parity). The first character of
  `\)`, `\]`, `$` or `$$` carries the parity.
- Opening delimiters use the same parity check, so `\\(` and `\\[` in prose stay literal.
- A rejected matched span (empty or oversized) is skipped whole, so delimiters inside it
  are not reparsed; a later valid formula still renders.
- The scanner remains a delimiter scanner, not a TeX or algebra parser.

Regression tests cover escaped dollars inside inline and display dollar math, escaped
backslash delimiters in prose, an oversized rejected span followed by a valid formula, and
an empty rejected span followed by a valid formula. The actual splitter now returns one
math segment with value `\text{Price \$5}` for the reviewer's reproduction.

### Long inline formula at narrow width

A direct WebView probe at 720x480 inserted a long inline KaTeX formula
(`x_1 + ... + x_20 = \frac{...}{...}`). It wrapped onto two line boxes: bounding width
588 px, height 47 px, output width 614/614 px, page horizontal overflow false. No CSS
change was needed. Evidence:
[ui-math-long-inline-720x480.png](evidence/ui-math-long-inline-720x480.png), probe record
`D:\DevTools\Logs\m1-long-inline.json`.

## Behavioral tests

Frontend: 58 tests in 6 files (was 31 in 4).

- `src/math.test.ts` covers mixed prose, `\(...\)`, `$...$`, `\[...\]`, `$$...$$`,
  unmatched and empty delimiters, escaped dollars, oversized formulas, oversized input and
  the formula-count cap.
- `src/components/MathText.test.tsx` renders `x^2`, fractions, `\sqrt`, derivative
  notation, trigonometry, sums and integrals with `.katex` and `<math>`; verifies inline
  versus block wrappers; malformed LaTeX falls back to literal text; hostile
  `<img>/<script>` text creates no elements; `\href`/`\url` create no anchors; long input
  does not render.
- `src/App.test.tsx` runs a mocked diagnostic containing math and asserts KaTeX plus MathML
  inside the diagnostic output.

Rust: 49 tests, including the request-body test for `think:false`, fixed seed/temperature/
token bound and the new delimiter prompt.

## Actual UI evidence

A real diagnostic through Rust/Tauri/Ollama with `qwen3.5:4b` returned prose with inline
`x^2` and a display derivative formula. The result showed 3 KaTeX formulas, 3 MathML
elements and 1 display block. That run measured 94 output tokens, 18.03 tokens/second,
first text 41,806 ms and total 46,945 ms; the prompt differs from T5, so these numbers are
not a replacement for the historical T5 record.

Captures:

- [ui-math-dark-960x640.png](evidence/ui-math-dark-960x640.png)
- [ui-math-light-960x640.png](evidence/ui-math-light-960x640.png)
- [ui-math-narrow-720x480.png](evidence/ui-math-narrow-720x480.png)
- [ui-math-long-inline-720x480.png](evidence/ui-math-long-inline-720x480.png)

Raw capture record: `D:\DevTools\Logs\m1-math-capture.json`.

## Quality gates

All six AGENTS gates plus `npm test` exited 0 on 2026-12-14 after the delimiter correction.
Logs: `D:\DevTools\Logs\M1-math-fix-gates-20261214.txt` (final) and
`D:\DevTools\Logs\M1-math-gates-20261214.txt` (first feature pass).

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS, 49 tests, 0 failed |
| `npm run lint` | PASS |
| `npm run typecheck` | PASS |
| `npm test` | PASS, 6 files, 58 tests |
| `npm run build` | PASS, KaTeX fonts bundled locally |

## Limitations

- Rendering does not verify mathematical correctness; the model text remains untrusted.
- KaTeX supports the supplied LaTeX subset; unsupported commands fall back to literal text.
- Bounds trade completeness for responsiveness; very long responses show literal text.
- The historical T5 prompt, raw output and performance figures are unchanged; the new
  prompt produces different output.
- Screen-reader traversal was not manually tested; MathML is present in the DOM.
- T6 CI, T7 walkthrough and remaining failure-path QA remain outstanding.

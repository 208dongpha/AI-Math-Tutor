# M1 mathematical typography scoped review

Date: 2026-12-14.
Reviewer: Codex.
Scope: `992b5d6`, documentation `23a279c`, against `db802a3`.
Current verdict: **Accepted after correction at `6b460f7` / `d5fe961`; MATH-R01 closed.** Historical findings remain below. No module sign-off.

## Correction re-review, 2026-12-14

- The closing scan now rejects escaped candidates using backslash parity; openings use the same parity check. Rejected matched spans are skipped whole and the formula-count cap leaves the remainder literal. Source remains a bounded delimiter scanner.
- The reviewer reran the original `Cost $\text{Price \$5}$ after.` reproduction directly against `splitMathText`: it returns the intact `\text{Price \$5}` formula. The rendered-component regression now verifies KaTeX output for that input.
- The reviewer reran `npm test` at `d5fe961`: 58 passed in six files. Reviewed the added inline/display escape, prose delimiter and rejected-span cases. `git diff --check 23a279c..d5fe961` passed.
- Reviewed the long-inline screenshot and `D:\DevTools\Logs\m1-long-inline.json`: the supplied 720px probe shows two line boxes, 588px bounding width, output client/scroll width both 614px and no page overflow. This supports leaving CSS unchanged for the reported case; it is not a claim that every TeX expression has been tested.
- Full Rust/frontend gate results are supplied in the Developer handoff. The reviewer did not repeat the entire gate or a new native inference run during this re-review. Historical T5 evidence remains separate.

No blocker or major remains in this typography slice. KaTeX display is not mathematical correctness verification, and manual screen-reader traversal remains unverified. Next: T6 Windows CI, then T7 walkthrough and remaining module QA.

## Accepted aspects and verification

- KaTeX 0.19.1 is pinned with lockfile entries; the spec-selected dependency has a stated reason. Only KaTeX-produced HTML is inserted, while prose/fallbacks remain React text. Trust is false, HTML plus MathML output is explicit, and input/formula/count/expansion/size limits are present.
- The diagnostic prompt requests explicit delimiters and the transported request regression test checks them. Historical T5 data remains separate from the changed prompt.
- The reviewer reran `npm test`: 52 tests passed in six files. The reviewer inspected source/tests, dark and narrow screenshots, and the actual DOM capture JSON. The screenshots show legible inline and display formulas. The capture reports three KaTeX and MathML elements and no overflow for the particular display formula shown; it does not prove all long inline formulas fit.
- Official KaTeX options/security documentation was checked. `trust:false` prevents resource/link commands; errors are caught without injecting exception text. Screen-reader traversal and new live model generation were not independently repeated by the reviewer.

## MATH-R01 — Major — escaped closing dollars truncate valid formulas

Location: `src/math.ts`, closing-delimiter lookup using `input.indexOf(delimiter.close, contentStart)`.

Reproduction, executed against the actual splitter with Node:

```text
Cost $\text{Price \$5}$ after.
```

Expected: preserve prose and emit one inline math segment whose value is `\text{Price \$5}`. KaTeX 0.19.1 successfully renders that formula when passed intact (independently checked).

Actual: the splitter treats the escaped `\$` as the closing delimiter, producing math value `\text{Price \` and leaving `5}$ after.` as prose. Rendering fails and valid mathematical content stays literal. The existing escaped-dollar test covers only prose outside math, so it misses this failure.

Required: find unescaped closing delimiters using escape parity, preserving bounded scanning and delimiter precedence. Add observable regression cases for escaped dollars within inline/display dollar math, escaped delimiters in prose, and valid math after a malformed/oversized span. Preserve literal fallback without reparsing the inside of rejected spans as independent math. Keep this a delimiter scanner, not a TeX/algebra parser.

## Follow-up verification

Also exercise a genuinely long inline formula at narrow width; the current screenshots only establish fitting short inline formulas and one display equation. Ensure scroll/wrapping makes the entire expression reachable without page overflow. If the CSS already handles this, record a direct check; avoid speculative styling changes.

After correction, run the focused tests and full required gate, preserve unrelated work, and return a scoped handoff before T6. No new Owner permission is required to fix this reported behavior.

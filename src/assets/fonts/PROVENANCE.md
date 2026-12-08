# Bundled font provenance

These font files are self-hosted. The application makes no runtime request to a font
CDN. Both families are variable fonts with a normal (roman) style only; no italic files
are bundled.

| File | Family and weights | Size (bytes) | SHA-256 |
| --- | --- | --- | --- |
| `InterVariable.woff2` | Inter, 100-900 | 352240 | `693B77D4F32EE9B8BFC995589B5FAD5E99ADF2832738661F5402F9978429A8E3` |
| `SourceSerif4Variable-Roman.woff2` | Source Serif 4, 200-900 | 429100 | `940A76EDA1388DE39D38C8E7A79BF6EA058A387FAEE0A9F33C8D25C6BA05E1BE` |

Official sources:

- Inter: <https://github.com/rsms/inter>
- Source Serif: <https://github.com/adobe-fonts/source-serif>

Licenses are bundled next to the files:

- `Inter-LICENSE.txt` (SIL Open Font License 1.1) for `InterVariable.woff2`.
- `SourceSerif4-LICENSE.md` (SIL Open Font License 1.1) for
  `SourceSerif4Variable-Roman.woff2`.

Usage contract: Inter is the interface and control face; Source Serif 4 is the reading
and diagnostic-response face; Cascadia Code/Cascadia Mono/Consolas remain the monospace
fallback for formulas, code and measured metrics. The `@font-face` declarations live in
`src/styles.css` with `font-display: swap`.

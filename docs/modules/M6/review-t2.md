# M6 T2 independent review

Codex reviewed a2b913f and handoff 4b8eeb2. Return to BUILD before T3. The synthetic PDF fixtures cover the blank physical page gap, graphics-only input, encryption and malformed input. The following cases need regression tests before fixes.

## M6-T2-R01 (major) • Windowing allocates beyond the intended budget

In readers.rs:231, window_sections materializes every chunk of a section before checking MAX_CHUNKS. In windowing.rs:72 each draft deep-copies its location, including the entire heading. The existing 5,001-character test checks the final error only.

Codex ran a standalone probe against tutor-core with a Markdown ATX heading containing 10,000 ASCII h characters and a body of 100,000 ASCII x characters. With the default 800/120 settings, 147 chunks owned 147 distinct heading buffers totaling 1,470,000 bytes. At 999,000 heading characters and 1,000,000 body characters the same logic would copy about 1.47 GB of headings even though both scalar count and chunk count are within limits. That larger case is an estimate. A high overlap can also exhaust memory before TooManyChunks is returned.

Enforce the remaining document budget while emitting nonblank windows. Stop on the first excess window before cloning or collecting it. Share repeated heading storage or provide an equivalent bounded representation without losing citation text. Use small deterministic tests for shared storage and early termination, including a partially consumed budget and whitespace-only windows. Carry this constraint forward to storage.

## M6-T2-R02 (major) • Source indentation is lost

In readers.rs:346–347 flush_section trims the entire joined body. A standalone probe with the following Markdown input returned "let x = 1;\n    let y = 2;" as the section text.

    # Code
        let x = 1;
        let y = 2;

The four leading spaces on the first code line disappeared. This changes Markdown structure and can alter the meaning of code in a source excerpt. Preserve indentation and meaningful trailing spaces on nonblank lines when removing surrounding blank lines. Cover Markdown and TXT through extraction and windowing, including blank-only sections, a tab and a Markdown hard break. Keep existing heading and fence behavior.

## M6-T2-R03 (minor) • Debug output exposes section text

The module comment promises content-free debug output. FileSnapshot redacts bytes but SourceSection derives Debug at readers.rs:76. The same probe printed the full excerpt and heading. No production log leak was observed. Redact sensitive fields and cover the guarantee with a sentinel test.

## T2 re-review of 76d6946 (2027-01-02)

R01–R03 are resolved: windowing now checks the chunk budget before copying the next chunk and shares heading storage; section trimming preserves nonblank line whitespace; and debug output redacts headings and excerpts. The added regression tests cover these changes.

### M6-T2-R04 (major) • PDF text limit is checked after unbounded page extraction

In `crates/tutor-core/src/rag/readers.rs:318-326`, `output_doc_page` writes the complete extracted page into an ordinary `String`; only after extraction completes does the reader count scalars and enforce `MAX_EXTRACTED_SCALARS`. A small compressed PDF can expand to a very large text page, so the 2-million-scalar limit does not bound peak allocation and may be reached only after excessive memory has already been allocated. `catch_unwind` does not provide an allocation bound.

Use a bounded output sink or another extraction path that stops as soon as the cumulative scalar/byte budget is exceeded, map that condition to `TooManyScalars`, and add a deterministic regression for an over-limit page. Keep physical page numbering and ordinary extraction errors intact.

Review disposition: return T2 to `BUILD`; do not start T3 until R04 is fixed and independently reviewed. Static code review only; Codex did not rerun tests or quality gates in this review pass. The handoff's developer/QA results remain recorded separately and were not independently reproduced here.

## T2 R04 independent re-review on 2027-01-02

Codex reviewed product 10bb702 and handoff 0c4cf38. R04 is closed. No open blocker or major remains for T2.

The bounded sink implements `pdf_extract::ConvertToFmt` and `fmt::Write`. The page output path propagates writer errors, so extraction stops when the next formatted write would exceed the cumulative scalar budget. The overflow flag distinguishes that condition from malformed PDF output. The deterministic sink test covers multi-byte UTF-8, exact remaining capacity and rejection of later writes. PDF fixture tests cover cumulative limits, blank physical page 2, retained page 3 and ordinary encrypted, graphics-only and malformed failures. R01-R03 and their regressions remain present.

Codex independently ran all quality checks on Linux at 0c4cf38. All exited 0:

- `cargo fmt --all -- --check`
- `cargo clippy --locked --workspace --all-targets -- -D warnings`
- `cargo test --locked --workspace` (242 passed, 0 failed)
- `npm run lint`
- `npm run typecheck`
- `npm test` (117 passed in 10 files, 0 failed)
- `npm run build` (existing Vite chunk-size advisory)

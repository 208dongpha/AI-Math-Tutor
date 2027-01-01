# M6 T1 independent review

Codex reviewed product 2cbd5ac and handoff 583f6cc on main. T1 passes review with no open blocker or major. Proceed to T2.

The splitter validates the window before computing its stride. It slices at UTF-8 boundaries, preserves nonblank source text, stops on the first window reaching the end and copies exactly one location per section. The eight tests exercise Unicode overlap, exact and partial windows, maximum overlap, skipped blanks, invalid inputs, default settings and section isolation.

T2 readers must supply one-based physical PDF page numbers including gaps and usable headings. Apply the document and chunk limits during ingestion. T1 does not parse files or validate source metadata. Combining marks may span windows because the unit is a Unicode scalar.

On Linux at 583f6cc Codex ran cargo fmt --all -- --check, cargo clippy --locked --workspace --all-targets -- -D warnings, cargo test --locked --workspace (219 passed), npm run lint, npm run typecheck, npm test (117 passed in 10 files) and npm run build. All exited 0. Vite retained its chunk-size advisory. M6 acceptance remains pending.

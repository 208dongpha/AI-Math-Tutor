# M6 T1 handoff: pure section windowing

Date: 2027-01-01.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `main` (main-only policy; no topic branch created).
Product commit: `2cbd5ac` — `feat(rag): add section windowing for m6 ingestion`.
Design/approval: [design.md](design.md) at `03f10e0`, [design-approval.md](design-approval.md).
Status: T1 is delivered for Codex independent review. T2–T10 were not started. M6 remains in BUILD/REVIEW; QA does not approve its own implementation or mark M6 `DONE`.

## Implemented contract

- New pure Rust module `crates/tutor-core/src/rag/` (`mod.rs` + `windowing.rs`), exported as `tutor_core::rag` and re-exported at crate root:
  - `SourceLocation::{Page(u32), Heading(String)}`
  - `ChunkDraft { location: SourceLocation, text: String }`
  - `WindowError::InvalidWindow` (typed `thiserror` error)
  - `DEFAULT_CHUNK_WINDOW = 800`, `DEFAULT_CHUNK_OVERLAP = 120`
  - `split_section(&SourceLocation, &str, window, overlap) -> Result<Vec<ChunkDraft>, WindowError>`
- Behavior follows the approved design:
  - Rejects `window == 0` or `overlap >= window` with `InvalidWindow` before splitting.
  - Measures window length and overlap in Unicode scalar values using char-boundary byte offsets; never panics or slices inside a UTF-8 scalar.
  - Emits ordered chunks with step `window - overlap`, repeats the overlap at each next start, and stops at the first window reaching the section end (no trailing extra window).
  - Skips whitespace-only windows (`str::trim()`); nonblank windows preserve the exact original slice.
  - Copies the section location into every chunk and never mixes text/locations across pages, headings or separate `split_section` calls.
- No T2 file readers/source-location parsing, DB migration/FTS, embeddings, retrieval, Tauri commands, UI or dependency changes are included.

## Tests added (`crates/tutor-core/tests/rag_windowing.rs`, 8 tests)

- `empty_and_blank_sections_produce_no_chunks` — empty, ASCII whitespace and Unicode em-space blank text produce no chunks for Page and Heading locations.
- `exact_fit_and_shorter_text_return_one_exact_chunk` — exact window fit and text shorter than window return one exact slice with location preserved.
- `windows_count_unicode_scalar_values_and_repeat_overlap` — Vietnamese/emoji/multi-byte text splits by scalar count with exact repeated overlap.
- `sliding_windows_are_ordered_and_stop_at_the_first_end_reaching_window` — hand-checked overlap, zero-overlap and `overlap = window - 1` window sequences.
- `whitespace_only_windows_are_skipped_and_nonblank_slices_are_exact` — skipped blank windows and exact preserved leading/trailing whitespace in nonblank slices, including Unicode blank.
- `rejects_invalid_window_parameters_before_splitting` — `window == 0`, `overlap == window`, `overlap > window`; plus huge default-safe window and `window = 1`.
- `sections_never_mix_text_or_locations_across_pages_or_headings` — separate Page 1, Page 2 and Heading calls keep content substrings and locations isolated.
- `default_window_settings_match_approved_engineering_values` — constants equal 800/120 and are accepted by `split_section`.

## Quality gates (using `source ~/.local/share/ai-tutor-dev/env.sh`)

Environment: Linux; rustc/cargo 1.101.0; Node 24.24.0; npm 11.21.3. All commands exited 0:

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 219 Rust tests passed, 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm test                                                          exit 0, 117 frontend tests passed in 10 files
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
```

Rust test increase: 211 -> 219 (8 new `rag_windowing` tests); frontend unchanged at 117. No new dependencies; Cargo.lock and package-lock unchanged.

## Changed files (product commit `2cbd5ac`)

`crates/tutor-core/src/lib.rs`; `crates/tutor-core/src/rag/mod.rs`; `crates/tutor-core/src/rag/windowing.rs`; `crates/tutor-core/tests/rag_windowing.rs`.

## Documentation delivered with this handoff

- [test-plan.md](test-plan.md) — spec-based M6 QA plan covering M6-AC1–AC7, T1–T10 checks, mandatory M6-FP failure paths and evaluation protocol.
- [t1-handoff.md](t1-handoff.md) — this handoff.
- `docs/STATUS.md` — M6 set to `REVIEW`, next actor Codex, Architect and Reviewer.

## Notes and remaining work for review

- T1 is intentionally pure and independent of file formats/database; T2 (`File readers and source locations`) is next but not started.
- Unicode is split by scalar value as designed (800/120), not by extended grapheme cluster; combining sequences can therefore land in adjacent overlapping windows.
- `SourceLocation::Page` accepts any `u32`; one-based physical page validation belongs to T2 readers.
- Next action: Codex independent review of `2cbd5ac` and this handoff. After review, proceed to T2 under the approved design. No M7+ work was started.

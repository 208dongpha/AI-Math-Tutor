# M6 T2 handoff: file readers and source locations

Date: 2027-01-01.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `main` (main-only policy; no topic branch created).
Product commit: `a2b913f` — `feat(rag): add m6 file readers and source locations`.
Reviewed baseline: T1 passed in [review-t1.md](review-t1.md) (product `2cbd5ac`, handoff `583f6cc`).
Status: T2 was reviewed in [review-t2.md](review-t2.md); review fixes R01–R03 (`76d6946`) and R04 (`10bb702`) are delivered for Codex independent re-review. T3–T10 were not started. M6 remains in REVIEW/BUILD; QA does not approve its own implementation or mark M6 `DONE`.

## Implemented contract

New `crates/tutor-core/src/rag/readers.rs` exported through `tutor_core::rag` and the crate root:

- Constants: `MAX_DOCUMENT_BYTES = 20 * 1024 * 1024` (20 MiB), `MAX_EXTRACTED_SCALARS = 2_000_000`, `MAX_CHUNKS = 5_000`.
- `DocumentFormat::{Pdf, Markdown, Txt}` — case-insensitive extension detection: `.pdf`, `.md`/`.markdown`, `.txt`; unknown/missing extension returns `ReadError::UnsupportedFormat`.
- `FileSnapshot { display_name, format, bytes }` — original file name only (no directory path), detected format and exact original bytes for later SHA-256 duplicate checks. Manual `Debug` prints only name, format and byte length; it never prints bytes or path.
- `SourceSection { location: SourceLocation, text }` — one location per extracted section.
- Typed `ReadError` with stable `code()` values and no path/content in `Display`/`Debug`:
  `RAG_UNSUPPORTED_FORMAT`, `RAG_FILE_READ_FAILED`, `RAG_FILE_TOO_LARGE`, `RAG_TEXT_TOO_LARGE`, `RAG_CHUNK_LIMIT`, `RAG_INVALID_ENCODING`, `RAG_PDF_UNREADABLE`, `RAG_PDF_ENCRYPTED`, `RAG_NO_TEXT`, `RAG_INVALID_WINDOW` (wraps T1 `WindowError`).
- `read_file_snapshot(path) -> Result<FileSnapshot, ReadError>` — verifies regular-file metadata before and after opening, checks the 20 MiB metadata limit, reads with a bounded `take(MAX + 1)` to detect file growth, and never stores or logs the absolute path.
- `extract_sections(&FileSnapshot) -> Result<Vec<SourceSection>, ReadError>` and convenience `read_sections(path) -> Result<Vec<SourceSection>, ReadError>`.
- `window_sections(&[SourceSection], window, overlap) -> Result<Vec<ChunkDraft>, ReadError>` — uses T1 `split_section` per section, enforces global 2M scalar and 5,000 chunk limits, and preserves one location per section without cross-section overlap.

### PDF behavior

- Uses pinned `pdf-extract = "=0.12.1"` (approved design requirement; lockfile updated, new dependency justified in the product commit body).
- Explicitly loads the document, rejects encrypted PDFs via `Document::is_encrypted()` before any extraction, then iterates the document page map and extracts each physical page with `output_doc_page` + `PlainTextOutput`.
- Page numbers are the one-based physical page map keys. Blank pages are skipped as empty sections, but subsequent page numbers are never renumbered: the fixture's page 3 remains `SourceLocation::Page(3)` after blank page 2.
- `catch_unwind` maps any dependency panic on malformed input to `ReadError::UnreadablePdf` instead of crashing the core.
- Rejects unreadable/malformed PDFs as `UnreadablePdf`, encrypted as `EncryptedPdf`, and graphics-only/scanned-like PDFs with no extracted text as `NoText`.
- Page fidelity verification is recorded in [evidence/t2-pdf-fidelity.txt](evidence/t2-pdf-fidelity.txt) using synthetic fixtures in `crates/tutor-core/tests/fixtures/rag/` (fixture provenance documented in its README).

### Markdown and TXT behavior

- Both formats are decoded as strict UTF-8; a leading UTF-8 BOM is stripped; invalid UTF-8 returns `InvalidEncoding`.
- Markdown splits at ATX headings (`#` through `######`, up to 3 leading spaces, closing `#` sequence supported) outside backtick/tilde fenced code blocks. Fence lines remain in section body text; heading-like lines inside fences are never locations. Repeated heading text produces separate sections with the same `Heading` location so later chunk IDs distinguish them.
- Preamble before the first heading and unheaded Markdown/TXT use the file stem as `Heading(file stem)`. Section body text is trimmed only at outer whitespace; internal text and fences are preserved.
- TXT stays one file-stem section unless explicit ATX headings are present, in which case it splits using the same heading rule (interpretation of the design's "explicit headings" as ATX heading lines; documented for review).
- Empty, whitespace-only or heading-only documents with no body text return `NoText`.

## Tests added (`crates/tutor-core/tests/rag_readers.rs`, 14 tests)

- `pdf_reader_preserves_one_based_pages_across_blank_page` — fixture page 1 and 3 locations/text, no page 2, windowed chunk locations keep Page(3).
- `pdf_graphics_only_document_is_rejected_as_no_text`
- `pdf_encrypted_and_malformed_documents_fail_clearly`
- `markdown_splits_at_headings_and_ignores_fenced_code_headings` — backtick and tilde fences, repeated headings, preamble/stem handled in next test.
- `markdown_preamble_and_unheaded_text_use_file_stem_heading`
- `plain_txt_is_one_section_with_file_stem_and_explicit_headings_split`
- `markdown_and_txt_blank_or_empty_documents_have_no_text`
- `invalid_utf8_is_rejected_for_markdown_and_txt`
- `utf8_bom_is_accepted_before_heading_detection`
- `file_snapshot_rejects_unsupported_missing_directory_and_large_files` — unsupported extension, missing path, directory path, >20 MiB sparse file.
- `text_and_chunk_limits_are_enforced` — >2M Unicode scalars rejected; >5,000 chunks rejected and exact 5,000 chunks accepted.
- `window_sections_propagates_invalid_window_and_section_locations` — invalid window typed error and per-section locations preserved.
- `snapshot_keeps_display_name_only_and_debug_hides_path_and_content` — display name, exact bytes, no path/content in Debug/errors.
- `format_detection_is_case_insensitive_and_rejects_unknown_extensions`

## Fixtures

Synthetic, committed, no personal data (`crates/tutor-core/tests/fixtures/rag/`):

- `page_gap.pdf` — 3-page text PDF: page 1 text, page 2 blank, page 3 text.
- `graphics_only.pdf` — vector shape with no text, representing a scanned/image-only PDF.
- `encrypted.pdf` — Ghostscript-encrypted version of the 3-page text PDF.
- `README.md` documents provenance and generation.

## Quality gates (using `source ~/.local/share/ai-tutor-dev/env.sh`)

Environment: Linux; rustc/cargo 1.101.0; Node 24.24.0; npm 11.21.3. All commands exited 0:

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 233 Rust tests passed, 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm test                                                          exit 0, 117 frontend tests passed in 10 files
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
```

Rust tests increased 219 -> 233 (14 new `rag_readers` tests); frontend unchanged at 117. No dependency beyond pinned `pdf-extract = "=0.12.1"` (and its locked transitive crates) was added.

## Changed files (product commit `a2b913f`)

`Cargo.lock`; `crates/tutor-core/Cargo.toml`; `crates/tutor-core/src/lib.rs`; `crates/tutor-core/src/rag/mod.rs`; `crates/tutor-core/src/rag/readers.rs`; `crates/tutor-core/tests/rag_readers.rs`; `crates/tutor-core/tests/fixtures/rag/{README.md,page_gap.pdf,graphics_only.pdf,encrypted.pdf}`.

## Documentation delivered with this handoff

- [t2-handoff.md](t2-handoff.md) — this handoff.
- [evidence/t2-pdf-fidelity.txt](evidence/t2-pdf-fidelity.txt) — pdf-extract 0.12.1 fixture verification.
- `docs/STATUS.md` — M6 set to `REVIEW`, next actor Codex, Architect and Reviewer.

## Notes and remaining work for review

- T2 stops at readers/extraction/windowing preparation; T3 migration/FTS, T4 embeddings/codec, T5 atomic import/UI and later retrieval/Q&A tasks are not started.
- T5 ingestion should use `read_file_snapshot` bytes for SHA-256 duplicate checks before extraction, then `extract_sections` and `window_sections`; no absolute path is persisted or logged.
- The PDF fixture currently confirms blank-page gaps via explicit page-map iteration; the catch-unwind path for PDFs without MediaBox was not separately exercised by a fixture but malformed/encrypted errors are covered.
- Next action: Codex independent review of `a2b913f` and this handoff. After review, proceed to T3 under the approved design.

## T2 review-fix addendum (2027-01-01)

Independent review: [review-t2.md](review-t2.md) (recorded separately in docs commit `73f3bb8`, preserving the Codex BUILD handoff). Review-fix product commit: `76d6946` — `fix(rag): bound reader windowing and preserve source whitespace`. Status: T2 returns to independent re-review; T3 was not started.

### Resolved findings

- **M6-T2-R01 (major) — bounded windowing and shared heading storage:**
  - `SourceLocation::Heading` now stores shared `Arc<str>` heading storage (with `SourceLocation::heading` helper), so cloning a location into chunk drafts shares one heading buffer without losing citation text. `Page` stays `Page(u32)`.
  - New streaming `SectionWindows` iterator in `windowing.rs` yields nonblank windows; `split_section` collects with one shared location; `window_sections` streams each section and checks `chunks.len() >= max_chunks` **before** cloning the location, allocating the text copy or collecting the excess window. It returns `TooManyChunks` on the first excess nonblank window; whitespace-only windows are skipped by the iterator without spending budget.
  - A private `window_sections_with_limit`/`append_section_windows` seam allows small deterministic unit tests with a partially consumed budget; public `window_sections` still uses `MAX_CHUNKS = 5_000`.
  - Tests: `heading_locations_are_shared_across_chunks` (pointer equality across chunk drafts), `window_sections_shares_heading_storage_across_chunks`, `append_section_windows_stops_before_excess_window_and_skips_blank_windows` (seed budget 1 + max 2, whitespace skipped, stops at second nonblank with `chunks.len() == 2`), and `window_sections_with_limit_skips_whitespace_windows_without_spending_budget`.
  - **Storage constraint carried forward:** T3/T5 storage must not duplicate a separate heading string per chunk row (for example deduplicate heading text per document/section or store a heading reference/ID) while preserving citation heading text; the shared `Arc<str>` location is the input representation to reuse. T3/T5 must also retain the streaming budget check rather than materializing all chunks first.
- **M6-T2-R02 (major) — source indentation preserved:**
  - `flush_section` now uses `trim_blank_lines`, which removes only leading/trailing blank-only lines and joins the remaining lines unchanged. Nonblank line indentation, tabs and trailing spaces (including Markdown hard breaks) are preserved exactly; blank-only sections are still skipped and heading/fence behavior is unchanged.
  - Applies to Markdown/TXT section bodies and PDF page bodies. Tests cover Markdown and TXT through both `read_sections` and `window_sections`, blank-only sections, a tab-indented body, and a Markdown hard break (`line one  \nline two`), plus a small-window chunk preserving the hard-break spaces.
- **M6-T2-R03 (minor) — content-free Debug output:**
  - `SourceSection`, `SourceLocation` and `ChunkDraft` now have manual `Debug` implementations that show location kind/page, shared-heading redaction/length and text length only; heading text and excerpt content are not printed. `FileSnapshot` already redacts bytes/path.
  - Sentinel regression `debug_output_redacts_section_heading_chunk_text_and_heading` checks `SourceSection`, `SourceLocation` and `ChunkDraft` Debug output contain neither a heading sentinel nor a text sentinel.

### Fail-before-fix regression evidence

New regressions were run before changing product code on `a2b913f`:

- `cargo test --locked -p tutor-core --test rag_readers`: **14 passed; 3 failed**
  - `debug_output_redacts_section_heading_chunk_text_and_heading`
  - `blank_only_sections_are_skipped_without_trimming_indented_body`
  - `markdown_and_txt_preserve_indentation_tabs_and_hard_breaks`
- `cargo test --locked -p tutor-core --test rag_windowing`: **8 passed; 1 failed**
  - `heading_locations_are_shared_across_chunks` (`all chunks must share one heading buffer`)

After the fixes: `rag_readers` 18 passed, `rag_windowing` 9 passed, and 2 new private `rag::readers::tests` passed.

### Gates on final tree `76d6946`

Using `source ~/.local/share/ai-tutor-dev/env.sh` (Linux; rustc/cargo 1.101.0; Node 24.24.0; npm 11.21.3), all exit 0:

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 240 Rust tests passed, 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm test                                                          exit 0, 117 frontend tests passed in 10 files
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
```

Rust tests increased 233 -> 240 (+7: 1 `rag_windowing`, 4 `rag_readers`, 2 `rag::readers` unit tests). No dependency or lockfile changes.

### Changed files (product commit `76d6946`)

`crates/tutor-core/src/rag/readers.rs`; `crates/tutor-core/src/rag/windowing.rs`; `crates/tutor-core/tests/rag_readers.rs`; `crates/tutor-core/tests/rag_windowing.rs`.

### Re-review notes

- Public `SourceLocation::Heading` payload changed from `String` to `Arc<str>` (plus `SourceLocation::heading`) to share heading storage; all repository tests and readers were updated.
- T3 migration/FTS, T4 embeddings/codec, T5 atomic import/UI and later retrieval/Q&A remain not started.
- Next action: Codex independent re-review of `76d6946` and this addendum. Do not start T3 until T2 review passes.

## T2 R04 follow-up addendum (2027-01-02)

Reviewed finding: [review-t2.md](review-t2.md) `M6-T2-R04` (major) — PDF text limit checked only after unbounded page extraction. Product fix commit: `10bb702` — `fix(rag): bound pdf extraction with scalar budget`.

### Resolution

- `extract_pdf_sections` now routes through `extract_pdf_sections_with_limit(bytes, MAX_EXTRACTED_SCALARS)` and extracts each physical page into `BoundedTextSink` instead of an ordinary `String`.
- `BoundedTextSink` implements `fmt::Write` and `pdf_extract::ConvertToFmt`. For each write it counts Unicode scalar values against the remaining cumulative budget (`MAX_EXTRACTED_SCALARS - scalar_total` across pages):
  - writes that fit append to the page buffer and reduce the remaining budget;
  - the first write that would exceed the budget sets the shared overflow flag and returns `fmt::Error` before appending the excess text;
  - if the flag is set after `output_doc_page`, the reader returns `ReadError::TooManyScalars` (`RAG_TEXT_TOO_LARGE`).
- PDF output traversal stops at the overflow write rather than completing the page. `scalar_total` still accumulates across pages so the budget is document-cumulative, not per-page.
- Ordinary errors are preserved: encrypted PDFs still return `EncryptedPdf`, graphics-only/no-text PDFs return `NoText`, malformed/unreadable PDFs return `UnreadablePdf`, and successful pages keep their one-based physical page numbers (blank page 2 skipped while page 3 remains `Page(3)`).

### Regression coverage added (deterministic)

- `rag::readers::tests::bounded_text_sink_stops_before_exceeding_scalar_budget` — verifies scalar (not byte) counting with multi-byte text (`é`), exact-budget acceptance, refusal of the first excess write, overflow flag, and that no excess text is appended.
- `rag::readers::tests::pdf_extraction_enforces_cumulative_budget_and_keeps_ordinary_errors` — uses the committed `page_gap.pdf` fixture with injected small budgets: budget 100 returns `Page(1)`/`Page(3)` with exact text; budget 40 (fits page 1, exceeds while extracting page 3 across blank page 2) and budget 1 return `TooManyScalars`; encrypted/graphics-only/malformed fixtures still return `EncryptedPdf`/`NoText`/`UnreadablePdf`.
- Existing 18 `rag_readers`, 9 `rag_windowing` and 2 prior `rag::readers` unit tests remain green; no new dependencies or lockfile changes.

### Gates on final tree `10bb702`

Using `source ~/.local/share/ai-tutor-dev/env.sh` (Linux; rustc/cargo 1.101.0; Node 24.24.0; npm 11.21.3), all exit 0:

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 242 Rust tests passed, 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm test                                                          exit 0, 117 frontend tests passed in 10 files
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
```

Rust tests increased 240 -> 242 (+2 `rag::readers::tests`); frontend unchanged at 117. Evidence summary: [evidence/t2-r04-fix.txt](evidence/t2-r04-fix.txt).

### Changed files (product commit `10bb702`)

`crates/tutor-core/src/rag/readers.rs`.

### Re-review notes

- T2 remains under independent review for R04; T3 migration/FTS, T4 embeddings/codec, T5 atomic import/UI and later retrieval/Q&A were not started.
- Next action: Codex independent re-review of `10bb702` and this addendum. Do not start T3 until T2 review passes.

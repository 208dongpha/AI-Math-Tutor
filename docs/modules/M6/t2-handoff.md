# M6 T2 handoff: file readers and source locations

Date: 2027-01-01.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `main` (main-only policy; no topic branch created).
Product commit: `a2b913f` — `feat(rag): add m6 file readers and source locations`.
Reviewed baseline: T1 passed in [review-t1.md](review-t1.md) (product `2cbd5ac`, handoff `583f6cc`).
Status: T2 is delivered for Codex independent review. T3–T10 were not started. M6 remains in REVIEW/BUILD; QA does not approve its own implementation or mark M6 `DONE`.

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

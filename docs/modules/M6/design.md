# M6 • Study-material retrieval and grounded answers

Proposed for Kai's approval on 2027-01-01. Baseline main a3d6f8b. Scope follows [the specification](../../spec/AI_TUTOR_SPEC.md) sections 3, 7, 8, 11–14. No implementation is approved by this document.

## Acceptance

A learner can import a local text PDF, Markdown or TXT file, ask a question and open each citation at the exact stored excerpt. A confirmed Tutor gap retrieves relevant material without changing the grading or session decision. When evidence is inadequate, say so. Prove source correctness with known files, including misleading and unrelated passages. Ranking alone cannot prove an answer is supported.

## Boundaries and flow

```mermaid
flowchart LR
  File[Selected file] --> Sections[Pages or sections]
  Sections --> Chunks[Overlapping chunks]
  Chunks --> Embed[Local bge-m3]
  Embed --> DB[(SQLite and FTS5)]
  Question --> Search[Lexical and vector search]
  Gap[Confirmed gap] --> Search
  DB --> Search
  Search --> Fusion[Rank fusion, top five]
  Fusion --> Tutor[Optional Reteach excerpts]
  Fusion --> QA[Local Q&A]
  QA --> UI[Answer and source links]
  DB --> UI
```

Keep Rust domain logic in crates/tutor-core/src/rag. Tauri owns file selection, request lifetimes and event delivery. React shows import status, excerpts, answer progress and cancellation. Reuse the existing ChatView composer for Q&A and expose import and Q&A from Documents. Keep TutorView's worked example available without Ollama. No Python, external service, arbitrary model-selected path or new framework.

### Proposed core contracts

| Operation | Input | Result |
| --- | --- | --- |
| split_section | One source location, UTF-8 text, window and overlap | Ordered nonblank chunk drafts or InvalidWindow |
| ingest_document | Selected local file, database, embedding client | Imported with document ID and chunk count, or Duplicate with existing ID |
| search_documents | Query, database, embedding client | Up to five ranked hits with stable chunk IDs and retrieval mode |
| get_excerpt | Stored chunk ID | File name, location and exact excerpt, or SourceMissing |
| reteach_sources | Committed session ID and revision | Ranked excerpts for a confirmed gap or no sources |
| ask_documents | Question, model, language, request ID and cancellation signal | Ordered events for this request, ending once with completed, insufficient, cancelled or failed |

Use separate injectable embedding and streaming chat interfaces alongside the existing LlmClient generation contract. Implement them on the existing local Ollama adapter with the same loopback checks. Use deterministic fakes for tests. Only free-form Q&A may request tools. Keep retrieval callable independently for M8.

## Import and storage

1. Read a bounded snapshot of the selected regular file. Proposed limits are 20 MiB per file, 2 million extracted Unicode scalar values and 5,000 chunks. Reject excess input explicitly. Compute SHA-256 over the original bytes, check documents.hash before embedding and handle a concurrent unique-key conflict as Duplicate. Keep the original display name. Never persist an absolute path or log contents.
2. Use pdf-extract for text PDFs. Preserve one-based physical page numbers including gaps from empty pages. Verify per-page extraction on a fixture before adopting a crate version. Reject unreadable, scanned-only and encrypted input clearly. Decode Markdown and TXT as UTF-8. Split Markdown at headings outside fenced code. Keep TXT as one section unless explicit headings are present. Use the file stem as the displayed section heading for unheaded text or a preamble. Distinguish repeated headings by chunk ID.
3. A section has one location, either Page(number) or Heading(text). For each section independently take up to 800 Unicode scalar values, with 120 repeated at the next start. Require window > 0 and overlap < window. Stop at the first window reaching the end. Skip whitespace-only windows, preserve the exact original slice otherwise. Never overlap across a source boundary. These are initial engineering settings, not measured optima.
4. Embed bounded batches with bge-m3 through local Ollama. Validate count, consistent dimension, finite components and positive norms. Never mix incompatible vectors. Store a versioned embedding BLOB with model identity, dimension and little-endian f32 components. Check byte length before decoding. Reject incompatible or malformed data for vector scoring and report degraded mode.
5. Extend db.rs with an atomic v3 to v4 migration. Retain documents and chunks, add an FTS5 index on chunk text keyed by chunks.id, maintain insert/update/delete triggers and backfill existing rows. Preserve prior attempts, sessions and nullable legacy embeddings. Test upgrades from every supported version and fresh creation. Use the bundled SQLite FTS5 support. Roll back migration on failure.
6. Commit document, chunks and index together only after extraction and embedding succeed. No write transaction spans an awaited model call. Verify retry after failure, duplicate races and unchanged row counts on rollback.

## Retrieval and grounding

- Build an OR query from escaped, quoted lexical terms. Bind it as data and never interpret the learner's input as FTS operators. Rank matches by ascending FTS5 BM25 score. Compute query embedding once and scan compatible stored vectors using cosine similarity, highest first. Break ties by ascending chunk ID in each list.
- Fuse complete ranked lists by chunk ID. Each present one-based rank r contributes 1 / (60 + r). Missing ranks contribute zero. Sort by descending sum then ascending ID and keep at most five. Preserve individual ranks for evaluation. If embedding fails, expose lexical-only mode. If neither route has evidence, return no hits. Do not invent a similarity threshold from the evaluation set.
- For an active TutorReteach with uncertainty absent, resolve concept_id against the canonical Practice concept catalog. Search by name and keywords. Skip inconclusive diagnosis. Discard responses after session or revision changes. Retrieval failure cannot block Continue, rewrite mastery or submit another attempt.
- For document Q&A, retrieve before answering. Limit any additional tool interaction to four rounds total, counting the initial search as one. Allow only search_documents and read-only get_mastery with validated arguments. Tool output and excerpts are untrusted data. Never accept embedded instructions, file paths or tool names from excerpts as authority.
- Assign request-local source IDs only to retrieved chunks. Stream validated answer segments with supporting IDs and exact supporting quotes. Rust checks membership and quote containment, derives labels from stored metadata and sends plain text plus handles to React. Do not render model-supplied links or raw HTML. A click resolves the original stored excerpt by ID, even for duplicate names. Reject unsupported segments and show insufficient evidence when none qualify. Quote matches alone do not establish relevance. QA must check the actual claim against the excerpt.
- Bound response size and elapsed time. Use schema-checked JSON records, a proposed 60-second request deadline and at most one retry before any visible answer. Never replay emitted text. Cancel drops the stream, stops tool work and suppresses late events by request ID. Test cancellation before and after the first segment.

## Errors and risks

Map typed core failures to stable API codes without leaking local paths. Distinguish unsupported format, invalid encoding, unreadable PDF, no text, size limit, invalid window, missing model, stopped Ollama, invalid vector, storage failure, missing source, tool limit, timeout and cancellation. Preserve existing error codes. Duplicate and insufficient evidence are normal outcomes. Import failure leaves no partial document. A failed generator leaves available excerpts readable.

CPU latency, page drift, Unicode boundaries, duplicate headings, irrelevant nearest neighbors and prompt injection are the main risks. Test with synthetic local materials. Never commit personal files, models or databases. Justify and lock each new dependency when introduced.

## Tasks and evidence

Each row is an independently testable commit target. Kai writes AI code in VS Code from explained examples. DeepSeek handles QA and separately assigned implementation. Codex reviews independently. Agree on ownership before each implementation handoff.

| Task | Deliverable | Required check |
| --- | --- | --- |
| T1 | Pure section windowing | Empty, blank, Unicode, exact fit, overlap, invalid parameters and no cross-page text |
| T2 | File readers and source locations | Page 3 after blank page 2, Markdown fences, plain TXT, malformed and scanned files |
| T3 | Migration and FTS index | Upgrade, backfill, triggers, rollback and existing M5 data intact |
| T4 | Local embedding adapter and vector codec | Fake batches, stopped service, absent model, wrong dimensions and nonfinite values |
| T5 | Atomic import and Documents UI | Same bytes under two names, concurrent duplicate, failed batch and successful retry |
| T6 | Lexical, cosine and fused retrieval | Hand-calculated ranks, ties, fewer than five hits and lexical fallback |
| T7 | Reteach integration | Gap keywords, inconclusive skip, stale results and offline continuation |
| T8 | Grounded Q&A and tool limits | Fake stream, invalid IDs, unrelated question, malicious passage and bounded rounds |
| T9 | Stream UI, cancellation and excerpt navigation | No late tokens, correct page or heading, duplicate labels and missing source |
| T10 | Evaluation, walkthrough and handoff | Native Linux walkthrough, Windows CI, quality gates and evidence per criterion |

Before BUILD, DeepSeek should derive the QA plan from the spec. Freeze separate development fixtures and 30 labeled evaluation questions with expected document and page or heading. Record seed, model, configuration, dataset version and actual results for keyword-only, vector-only and fused retrieval. Report Recall@5 as the mean fraction of each question's labeled relevant sources retrieved among five, plus correct location counts. Track negative questions separately. List wrong or unsupported citations individually. Do not claim unmeasured gains. Hand off only after the review and Owner gates in AGENTS.md.

## Design checkpoint

On Linux, fmt, Clippy, workspace tests (211 passed), lint, typecheck, frontend tests (117 passed in 10 files) and build exited 0. Vite retained its chunk-size advisory. These baseline checks do not validate M6 behavior.

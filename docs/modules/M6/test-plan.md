# M6: Study-material retrieval and grounded answers — test plan

Date: 2027-01-01.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Derived from [AI_TUTOR_SPEC.md](../../spec/AI_TUTOR_SPEC.md) sections 3, 7, 8, 11–14 and the approved [M6 design](design.md) at `03f10e0`, not from implementation code.

## 1. Scope and strategy

Verify local ingestion of PDF/Markdown/TXT study material, deterministic section windowing, atomic SQLite/FTS5 storage with an additive v3→v4 migration, hybrid lexical/vector retrieval with Reciprocal Rank Fusion, grounded Reteach excerpts, grounded local Q&A with bounded tool use and cancellation, UI citation navigation, and the M6 evaluation record. Tests use temporary SQLite databases, synthetic local fixtures, deterministic fake embedding/chat clients and fake streams; no test depends on live Ollama. Existing M1–M5 behavior and stable error codes must remain intact.

## 2. Acceptance criteria

| ID | Spec / design source | Required checks | Evidence |
| --- | --- | --- | --- |
| M6-AC1 (T1, T2) | Spec §8 ingestion; design import/storage 1–3 | Local text PDF, Markdown and TXT import path; one-based physical pages including gaps; Markdown headings outside fenced code; TXT headings/preamble; pure section windowing; explicit rejection of unsupported, unreadable, scanned, encrypted, invalid UTF-8 and over-limit input; duplicate SHA-256 detection; no absolute path persisted or logged. | Core tests, file fixtures, import evidence, SQLite inspection. |
| M6-AC2 (T3, T4, T5) | Spec §8, §11; design import/storage 4–6 | Atomic v3→v4 migration with FTS5 keyed by chunks.id, triggers and backfill; prior attempts/sessions/legacy embeddings intact; rollback leaves no partial state; embedding batches validate count, dimension, finite values and positive norms; versioned little-endian f32 vector codec rejects malformed/incompatible data; document/chunks/index commit only after extraction and embedding succeed; failed batch leaves no document and a retry succeeds. | Migration matrix, rollback tests, vector round-trip/rejection tests, concurrent duplicate test, temp DB row counts. |
| M6-AC3 (T6) | Spec §8 retrieval; design retrieval and grounding | Escaped quoted FTS OR query with bound data (no operator injection); BM25 ascending; cosine full scan over compatible vectors; ascending chunk-ID ties; complete-list RRF `1/(60+r)` top five with per-list ranks; fewer than five hits; lexical-only fallback when embedding fails; no invented similarity threshold; no hits when neither route has evidence. | Hand-calculated rank tests, fake embedding client, malicious query tests, degraded-mode evidence. |
| M6-AC4 (T7) | Spec §7, §8 Reteach; design retrieval and grounding | Confirmed `TutorReteach` with no uncertainty queries name and keywords of the gap concept resolved against the practice catalog; inconclusive diagnosis skipped; results discarded after session/revision change; retrieval failure cannot block Continue, alter mastery or create an attempt; Tutor worked example still available offline. | Deterministic Tutor/RAG integration tests, fake retrieval failure, revision-change tests, offline run. |
| M6-AC5 (T8) | Spec §3, §7, §8 Q&A; design retrieval and grounding | Q&A retrieves before answering; at most four tool rounds counting initial search; only `search_documents` and read-only `get_mastery` with validated arguments; excerpts/tool output treated as untrusted data; request-local source IDs only for retrieved chunks; segment IDs and exact quote containment checked in Rust; labels derived from stored metadata; plain text plus handles only (no raw HTML/model links); unsupported segments rejected and insufficient evidence reported; response size and 60-second deadline bounded with at most one retry before visible output; no replay of emitted text; cancel before/after first segment drops stream, stops tool work and suppresses late events by request ID. | Fake streaming chat/embedding clients, handcrafted malicious/irrelevant excerpts, invalid-ID/quote-mismatch tests, timeout/cancel tests, event-order assertions. |
| M6-AC6 (T9) | Spec §8, §12 interface; design UI | Documents view exposes local import and Q&A; Chat composer streams answers and supports cancel; citation click opens the exact stored excerpt at correct page or heading; duplicate names stay distinguishable by chunk ID/labels; missing source reports safely; no late tokens after cancel; no raw HTML; Tutor keeps worked example without Ollama; keyboard/accessibility and narrow layout remain usable. | React Testing Library/Vitest tests, Tauri command boundary tests, native Linux walkthrough screenshots/notes. |
| M6-AC7 (T10) | Spec §14 evaluation; design delivery | Separate development fixtures and 30 labeled evaluation questions with expected document and page/heading; fixed seed, model, configuration and dataset version; report keyword-only, vector-only and fused Recall@5 (mean fraction of each question's relevant sources retrieved among five) plus correct location counts; track negative questions separately; list wrong/unsupported citations individually; record only measured results; native Linux walkthrough, Windows CI and all quality gates pass. | Evaluation evidence file/report, gates output, seven-section English walkthrough, handoff. |

## 3. Task verification matrix

| Task | Required verification |
| --- | --- |
| T1 | Pure `split_section`: empty, blank/whitespace-only, Unicode scalar boundaries, exact fit, overlap/step order, stop at first end-reaching window, invalid window/overlap, exact original slice preservation for nonblank windows, and no cross-page/cross-heading text or location mixing. |
| T2 | Page 3 after blank page 2, Markdown fenced-code headings ignored, plain TXT and unheaded section stem, malformed/scanned/encrypted/non-UTF-8 files rejected, bounded read and extraction/chunk caps. |
| T3 | Fresh schema v4, upgrades from every supported prior version, FTS backfill/insert/update/delete triggers, forced migration failure rollback, existing M5 rows unchanged. |
| T4 | Fake batch embedding, stopped service, absent model, wrong count/dimension, non-finite components and zero/negative norms rejected; vector codec version/model/dimension/byte-length checks. |
| T5 | Same bytes under two names duplicate; concurrent unique conflict; failed embedding leaves no partial rows; successful retry; original display name retained; no absolute path persisted. |
| T6 | Hand-calculated lexical, cosine and fused ranks; ties by chunk ID; fewer than five hits; lexical fallback; malicious FTS input bound safely; no evidence returns no hits. |
| T7 | Gap keywords, inconclusive skip, stale session/revision results discarded, retrieval failure does not block Continue or mutate attempts/mastery. |
| T8 | Fake stream accepted/rejected segments, invalid IDs, unrelated question, malicious passage, bounded tool rounds, timeout/retry, cancellation before and after first segment. |
| T9 | No late tokens, correct page or heading, duplicate labels, missing source, UI accessibility, offline Tutor integrity. |
| T10 | Native Linux walkthrough, Windows CI, full workspace gates, 30-question evaluation evidence, walkthrough and handoff. |

## 4. Mandatory failure-path matrix

| ID | Failure scenario | Trigger | Expected |
| --- | --- | --- | --- |
| M6-FP-01 | Invalid windowing parameters | `window == 0`, `overlap >= window`, huge window | Typed `InvalidWindow` before producing chunks |
| M6-FP-02 | Empty/blank/Unicode boundary input | Empty, whitespace-only, combining marks, multi-byte emoji/CJK/Vietnamese | No chunks for empty/blank; scalar-safe exact slices otherwise |
| M6-FP-03 | Bad or over-limit file | Unsupported format, malformed PDF, scanned-only, encrypted, invalid UTF-8, >20 MiB, >2M scalars, >5,000 chunks | Typed clear error; no insert; no partial document |
| M6-FP-04 | Duplicate or concurrent import | Same bytes/rehashed same bytes, racing unique insert | `Duplicate` with existing document ID; no duplicate rows |
| M6-FP-05 | Failed migration / corrupt migration | Forced failure during v3→v4, prior schema rows | Rollback to intact prior state; no partial schema; M5 data preserved |
| M6-FP-06 | Embedding service/model failure | Ollama stopped, model missing, wrong count/dimension, NaN/inf/zero norm | Typed error, no document committed, degraded lexical path where specified |
| M6-FP-07 | Malformed embedded blob | Wrong byte length/version/model/dimension/corrupt bytes | Rejected before scoring; vector route degrades, no panic/unsafe read |
| M6-FP-08 | Malicious or empty lexical query | FTS operators/quotes/punctuation/empty query/injection text | Bound data escaped as quoted OR terms; no unintended operator behavior |
| M6-FP-09 | Rank fusion edge cases | Ties, missing rank, fewer than five, lexical-only fallback, no evidence | Deterministic order, correct `1/(60+r)` weights, no fabricated hits/threshold |
| M6-FP-10 | Stale or unavailable Reteach retrieval | Session/revision changes during retrieval, inconclusive diagnosis, retrieval error | Stale result discarded; skip inconclusive; Continue/mastery/attempts unaffected |
| M6-FP-11 | Tool misuse and prompt injection | Excerpt/model asks for tool/path, >4 rounds, invalid tool args/name | Only allowed tools/args; bounded rounds; excerpt text never authoritative |
| M6-FP-12 | Unsupportable Q&A claim | Invalid source ID, quote not contained, unsupported segment, unrelated question, malicious passage | Segment rejected; insufficient evidence; no invented citation/link/HTML |
| M6-FP-13 | Timeout, retry, cancellation | Exceeded deadline, one retry, cancel before/after first segment, late stream chunk | One retry before visible output; no replay; late events suppressed by request ID |
| M6-FP-14 | Missing or duplicate source | Chunk deleted/missing, duplicate file names, click citation | Typed `SourceMissing`; distinct IDs/labels; exact stored excerpt opens |
| M6-FP-15 | Storage/generator failure | Write failure during import/query, generator failure after retrieval | Rollback/no partial document; existing readable excerpts remain available |

## 5. Evaluation protocol

Use synthetic local materials with separate development fixtures and a frozen 30-question evaluation set (expected document and page or heading recorded before retrieval tuning). Keep negative questions separately. Fix seed, embedding model, chat model, configuration and dataset version, then report actual Recall@5 as the mean fraction of each question's labeled relevant sources retrieved among the top five, correct-location counts, negative-question handling, and each wrong or unsupported citation. Report keyword-only, vector-only and fused retrieval results from the same frozen set; do not claim unmeasured gains.

## 6. Evidence required in the M6 test report and handoff

Record tested commit SHAs, branch, date, OS/tool versions and commands. Report per acceptance criterion and failure path: `PASS`, `FAIL` or `NOT RUN` with actual command/output. Include migration/rollback row counts, malicious-input and cancellation results, native Linux walkthrough evidence, Windows CI/gates status, evaluation dataset version/metrics, limitations, and a clear statement that Developer/QA evidence is not independent approval: Codex review and Kai/Owner sign-off remain required. Commands that cannot run must be marked `NOT RUN` with the reason.

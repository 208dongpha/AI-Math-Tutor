# AI Math Tutor: specification v2 (for implementation agents)

This is the **single implementation specification**. It replaces specification v1 and the upgrade proposal.

## 1. Goal

A desktop app running on the user's computer that teaches **mathematics**, starting with **single-variable derivatives**. Its core value is identifying where a learner went wrong, which prerequisite knowledge may be missing, and reteaching using the learner's own materials.

- Built by a student as a resume project. Progress is measured by modules, not weeks.
- Target computer: AMD Ryzen 5, 16 GB RAM, 512 GB storage, assuming CPU-only execution. Windows first.

**Out of scope:** login, cloud services, fine-tuning, multi-agent application behavior, reinforcement learning, Neo4j, a custom symbolic engine, Q-matrices, graph-guided RAG, handwriting, scanned PDFs, and a second mathematics chapter.

## 2. Technology

| Component | Choice |
| --- | --- |
| App | Tauri 2.x (not the 3.0 alpha), React, TypeScript, Vite |
| Core | Rust |
| LLM and image reading | Ollama, `qwen3.5:4b` (default), `qwen3.5:9b` (optional) |
| Embeddings | `bge-m3` through Ollama |
| Database | SQLite (`rusqlite`), FTS5, WAL |
| Mathematics | `exmex` 0.21 with the `partial` feature |
| PDF | `pdf-extract` |
| MCP | FastMCP (Python), invoking `tutor-cli` |
| Formula rendering | KaTeX |

Read the documentation for the correct version before using an API.

**Previously tested:** `exmex` 0.21.0 differentiates powers, `sqrt`, `sin`, `cos`, `tan`, `exp`, `ln`, products, quotients, and composite functions correctly when checked against finite differences at x = 0.7. It **does not understand implicit multiplication** (`2x` produces an error), so input normalization is required.

## 3. Architecture

```text
ai-tutor/
  crates/tutor-core/   # llm, math, graph, mastery, diagnose, session, rag, db
  crates/tutor-cli/    # commands + JSON through stdin, JSON through stdout
  mcp/server.py        # FastMCP (stdio)
  src-tauri/           # thin layer invoking tutor-core
  src/                 # React
  content/derivatives.json
  eval/
```

- `tutor-core` does not depend on Tauri. The LLM sits behind the `LlmClient` trait so tests can use a fake.
- The UI never calls Ollama directly.
- **Rust decides** correctness, mastery, and the next step. **The LLM only** phrases hints, explanations, retrieval answers, and reads images.
- The app does not require Python. Python is required only for MCP.
- The app and CLI share one configurable database path.

## 4. Mathematics checker

**Input:** normalize implicit multiplication, `**`, and decimal commas; allow only listed variables and functions; limit input length and nesting depth. Render the interpreted formula with KaTeX for learner confirmation.

**Checking:** compare the answer with `f'(x)` at 20 seeded random points within the interval declared by the exercise, using absolute and relative tolerances.

**Verdicts:**

- `Verified { evidence: Numeric }`: matches at every valid point, with at least 8 valid points.
- `Incorrect { counterexample }`: a point has a clear discrepancy.
- `Unverified { reason }`: parsing failed or there are insufficient valid points.

`Verified` means a numerical match, **not a proof**. The UI and documentation must not claim otherwise.

**Guided input** instead of grading arbitrary free-form intermediate steps:

- Products and quotients: enter `u`, `v`, `u'`, `v'`, and the result.
- Composite functions: enter the outer function `h(t)`, inner function `g(x)`, `h'(t)`, `g'(x)`, and the result.

Check decomposition by recomposing it and verifying equality with `f` (accept any valid decomposition, not string equality), then check each derivative according to the learner's decomposition.

## 5. Error classification

| ID | Error | Concept |
| --- | --- | --- |
| E1 | Missing the inner-function derivative | Chain rule |
| E2 | Incorrect product or quotient rule | Products, quotients |
| E3 | Incorrect sign in a trigonometric derivative | Trigonometric derivatives |
| E4 | Incorrect power rule | Power rule |

Each exercise template declares **typical incorrect answers** for these errors. A numerical match between the learner's answer and a template creates an error **hypothesis**. Retain all hypotheses if multiple templates match; return `Unknown` if none matches. One incorrect answer is insufficient for a conclusion.

## 6. Prerequisite graph, mastery, and diagnosis

`content/derivatives.json` contains approximately 12 concepts (`id`, `name`, `prerequisites`, `keywords`, exercise templates, and typical incorrect answers). Each diagnostic question measures **one** skill. Check for cycles when loading the graph.

**BKT** initial values in configuration (not calibrated): prior 0.3, learn 0.15, guess 0.2, slip 0.1, mastery threshold 0.95.

- `Unverified` does not update mastery.
- A correct answer after a hint applies only the learn step; it is not evidence of independent correctness.
- Record each update: attempt, hint level, and parameter version.

**Diagnosis:** prioritize concepts suggested by error hypotheses, then the direct prerequisite with the lowest mastery. A concept is considered a gap after two incorrect probe answers. Descend until finding a gap whose prerequisites are all mastered. Ask at most 6 questions; return `Inconclusive` if the question budget is exhausted without a clear result.

## 7. Learning session state machine

```text
Present -> Checking
Checking -> Unverified -> Present (rewrite the answer to the same exercise)
Checking -> Correct -> update mastery -> Present (new exercise)
Checking -> Incorrect on attempts 1 and 2 -> Hint -> Present (same exercise)
Checking -> Incorrect on attempt 3 -> Diagnose -> Reteach -> Present
```

Hints progress from a guiding question to a rule reminder. Only Reteach provides a similar example and a detailed explanation.

Exercise selection: choose an unmastered concept whose prerequisites are mastered, prioritizing lower mastery.

The LLM returns schema-conforming JSON, with a timeout and at most one retry. On LLM failure, use prepared hints from content. Only free-form Q&A uses tool calling (`search_documents`, `get_mastery`), with at most 4 tool-call rounds.

## 8. Study-material RAG

- **Ingestion:** text-based PDFs, Markdown, and TXT. Split into overlapping chunks by page; retain name, page, and heading. Skip duplicate hashes.
- **Retrieval:** FTS5 + cosine similarity (full scan), merged using Reciprocal Rank Fusion; retrieve 5 chunks.
- **During Reteach:** query using the name and `keywords` of the concept identified as a gap.
- **During Q&A:** provide answers with sources and allow clicking through to the original excerpt. Cite Markdown and TXT by heading instead of page number.
- Citations come from metadata, not LLM invention. State when evidence is insufficient. Text in documents is data, not instructions.

## 9. Image reading (printed text)

The model reads the image and returns an expression as JSON. The learner **edits and confirms** it before checking.

## 10. MCP

Tools: `get_next_exercise`, `check_answer`, `get_mastery`, `search_documents`.

`server.py` contains no business logic. Invoke `tutor-cli` with an argument list (without a shell), exchange JSON through stdin/stdout, and provide timeouts and structured errors. Pin the `fastmcp` version. Test using the FastMCP client.

## 11. Data

```text
attempts(id, concept_id, exercise, answer, verdict, evidence, hint_level, error_ids, created_at)
mastery(concept_id, probability, updated_at)
mastery_events(id, attempt_id, concept_id, prior, posterior, param_version)
sessions(id, state, concept_id, wrong_count, probe_count, updated_at)
documents(id, name, hash)
chunks(id, document_id, page, heading, text, embedding)
```

Update the attempt and mastery in the same transaction.

## 12. Interface

Practice; knowledge map (colored by mastery); documents (ingestion and Q&A); settings (model and Ollama status). Stream free-form answers and provide a cancel button. Clearly report a missing Ollama service or model.

## 13. Modules

Complete each module and meet its acceptance criteria before starting the next; progress is not calendar-based.

| Module | Work | Prerequisites | Complete when |
| --- | --- | --- | --- |
| M1 Foundation | Project scaffold, database, `LlmClient`, Ollama calls | None | App opens; tokens/second, time to first text, and peak RAM are recorded |
| M2 Checker | Input normalization, numerical checking, decomposition checking | M1 | Tests pass for correct, incorrect, equivalent, syntactically invalid, and out-of-domain inputs |
| M3 Practice | Exercise content, UI, guided input | M2 | Complete ask/check/save loop works |
| M4 Learner model | Graph, BKT, error classification, diagnosis | M3 | 20 scenarios run with evidence logs |
| M5 Tutor | State machine, hints | M4 | Works with the LLM disabled |
| M6 RAG | Ingestion, retrieval, citations, Reteach integration | M5 | Correct sources are cited |
| M7 Image reading | Printed text, editing, confirmation | M3 | Upload/edit/confirm/check flow works |
| M8 MCP | `tutor-cli`, FastMCP | M6 | MCP client invokes all 4 tools |
| M9 Completion | Measurements, packaging, demo | All preceding modules | Installer and actual measurement table exist |

If scope must be reduced, cut M7 first.

## 14. Evaluation

Write tests and collect data early; separate development and evaluation datasets; fix the seed, model, and configuration.

| Measurement | Data | Baseline |
| --- | --- | --- |
| Grading accuracy, false-acceptance rate, and `Unverified` rate | 100 labeled answers | LLM-only grading |
| Correct gap identification and number of probe questions | 20 manually prepared scenarios | Prerequisite traversal without error classification |
| RAG recall@5 and correct page | 30 questions | Keyword-only, vector-only, and combined retrieval |

Also record speed and RAM on the target computer. Simulated scenarios test algorithms; they **do not prove learner improvement**. Publish only measurements actually collected.

## 15. Rules for implementation agents

- Work through section 13 one module at a time; report and stop when a module is complete.
- Report completion only after `cargo fmt`, `cargo clippy`, `cargo test`, and the frontend build pass.
- Tests must not depend on a live Ollama service.
- Never fabricate results; state clearly when a check could not run.
- Do not send user data outside the machine.
- Make small commits. Briefly explain important decisions so the Owner can understand and discuss them in an interview.
- Ask about contradictions or infeasibility in the specification; do not change scope independently.

# AI Math Tutor

A local-first adaptive math tutor with verified grading. When a student gets stuck, it looks for the **missing prerequisite** and reteaches it using the student's own study material.

> **Status:** M1 foundation work is in progress. The Tauri/React shell, SQLite storage, local Ollama adapter and desktop commands are implemented; live inference and performance evidence, CI, the English walkthrough and independent review remain unfinished. See the [active handoff](docs/modules/M1/active-handoff.md). The features below describe the target design.

## Overview

The first chapter is **single-variable derivatives**. A student who keeps failing chain-rule exercises may actually be struggling with the power rule. The tutor tests that hypothesis by walking a prerequisite graph.

## Features

- **Verified grading:** math code, not the LLM, decides whether an answer is right
- **Guided input:** product, quotient and chain rule parts are checked one by one
- **Gap diagnosis:** common error patterns, probe questions and a prerequisite graph
- **Adaptive practice:** Bayesian Knowledge Tracing (BKT) estimates mastery per concept
- **Study material search:** hybrid RAG with citations to the source
- **Photo input:** reads printed expressions, confirmed by the student before grading
- **MCP server:** exposes tutor tools to MCP clients
- **Local models:** inference runs through Ollama on your machine

## Tech stack

| Layer | Technology |
|---|---|
| Desktop app | Tauri 2, React, TypeScript, Vite, KaTeX |
| Core logic | Rust |
| LLM and vision | Ollama with `qwen3.5:4b` |
| Embeddings | `bge-m3` |
| Storage | SQLite with FTS5 |
| Math | `exmex` |
| MCP server | FastMCP (Python) |

## Architecture

```mermaid
flowchart TB
    UI["React UI"] --> CMD["Tauri commands"]
    CLIENT["MCP client"] --> MCP["FastMCP server"] --> CLI["tutor-cli"]

    subgraph Core["tutor-core (Rust)"]
        SESSION["Tutor session"]
        MATH["Math checker"]
        MODEL["Student model and diagnosis"]
        RAG["Retrieval"]
    end

    CMD --> SESSION
    CMD --> RAG
    SESSION --> MATH
    SESSION --> MODEL
    SESSION --> RAG
    CLI --> MATH
    CLI --> MODEL
    CLI --> RAG
    SESSION --> OLLAMA["Ollama"]
    RAG --> OLLAMA
    MODEL --> DB[("SQLite")]
    RAG --> DB
```

## How it works

### Tutoring loop

```mermaid
flowchart TD
    A["Present exercise"] --> B["Check answer"]
    B -->|Unverified| C["Ask the student to rewrite"]
    C --> B
    B -->|Verified| D["Update mastery"]
    D --> A
    B -->|Incorrect| E{"Third miss?"}
    E -->|No| F["Give a hint"]
    F --> B
    E -->|Yes| G["Probe prerequisites"]
    G --> H["Reteach with study material"]
    H --> A
```

If the probes do not give enough evidence, the tutor says the diagnosis is inconclusive and reviews the current concept.

### Retrieval

```mermaid
flowchart LR
    DOC["PDF, Markdown, TXT"] --> CHUNK["Chunk and embed"] --> DB[("SQLite")]
    Q["Question or knowledge gap"] --> KW["Keyword search"]
    Q --> VEC["Vector search"]
    DB --> KW
    DB --> VEC
    KW --> RRF["Reciprocal Rank Fusion"]
    VEC --> RRF
    RRF --> ANS["Answer with citations"]
```

## Design decisions

- **The LLM never overrides a verdict.** It writes hints and explanations.
- **Verification is numerical.** Answers are compared with the derivative at many sample points. This catches wrong answers but is not a formal proof.
- **Uncertainty is explicit.** An answer that cannot be checked does not change mastery.
- **Citations come from document metadata**, not from generated text.
- **Document content is treated as data**, never as instructions.

## Limitations

- Covers single-variable derivatives only
- Handwriting and scanned PDFs are not supported
- BKT parameters are not calibrated on real learner data

## Project structure

```
ai-tutor/
├── crates/
│   ├── tutor-core/     # math, diagnosis, student model, retrieval, storage
│   └── tutor-cli/      # JSON command-line interface
├── mcp/server.py       # FastMCP server
├── src-tauri/          # Tauri commands
├── src/                # React frontend
├── content/            # concept graph and exercises
└── eval/               # evaluation data and scripts
```

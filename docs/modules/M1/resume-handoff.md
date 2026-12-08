# M1 resumed coordination

Date: 2026-12-07.
Authorization: the Owner explicitly requested reading the code, Markdown and handoff, continuing unfinished M1, and communicating through Herdr with the existing DeepSeek and Gemini panes.

This supersedes the stop instruction in `docs/HANDOFF.md` and permits direct Herdr coordination for this session. The old handoff remains a historical snapshot. Product scope, independent QA/review, final Owner sign-off and merge requirements remain in force.

## Owner branch and model authorization (later on 2026-12-07)

The Owner explicitly directed that M1 be developed directly on `main`: create the local `main` branch from `23fde57`, preserve every worktree file, and push the documentation baseline to establish `origin/main`. No force-push and no history rewrite. CI also runs on push to `main`. This supersedes the earlier per-module feature-branch rule for M1 only.

The Owner also explicitly approved downloading `qwen3.5:4b` into `D:\DevTools\OllamaModels`. Codex owns confirming/restarting Ollama on the D storage path and performing the pull; the Developer must not duplicate that operation.

Independent QA, independent review and Owner final acceptance remain mandatory. Working on `main` does not make M1 DONE.

## Latest checkpoint

The Owner subsequently requested a checkpoint during a provider quota interruption, then explicitly resumed M1 on 2026-12-08 with Codex and DeepSeek only. DeepSeek now owns development and QA execution; Codex remains independent Reviewer. Read [checkpoint-handoff.md](checkpoint-handoff.md) for the T1 baseline, shelved T2 patch, failed draft checks and remaining tasks. Current AGENTS.md and STATUS.md supersede historical assignments below.

## Roles and ownership

- Codex: coordinator, Architect and independent Reviewer; current Herdr pane `w3:p17`.
- DeepSeek: Developer; existing pane `w3:p18`.
- Gemini: QA; existing pane `w3:p1A`.
- Only the assigned writer changes repository files at a time. Codex owns this initial coordination update; Developer receives writing ownership after it. QA initially inspects read-only and writes its report only after Developer hands back ownership.
- Keep handoffs and actual evidence in repository documents even when coordinating through Herdr.

## Inspected starting state

- Branch at resume: `feat/m1-foundation`, HEAD `23fde57`; the Owner then authorized local `main` at the same commit (see the authorization section above).
- Preserve all existing untracked scaffold files listed in the historical handoff.
- `git ls-remote --heads origin` returned no branches at resume. `origin/main` now exists from the authorized baseline push.
- Approved design: `0031280`, approval saved in `design-approval.md`. Implement T1-T7 without starting M2.
- Core/Tauri implementation, lockfiles, CI, live benchmark, QA execution and independent product review are absent at resume.

## Developer task

Read AGENTS.md, canonical spec, STATUS, historical handoff, approved design, approval, environment and test plan. Preserve the scaffold; verify dependency versions and installed APIs. Complete T1-T7 as small verified changes with meaningful deterministic tests. Keep tools, caches, model storage and temporary build files on D. Check the existing MSVC installation rather than starting a competing installer. Do not silently pull models; a live measurement must use an installed model or obtain the Owner's explicit model-download decision.

Run all six prescribed checks before any push. Record actual output; use NOT RUN with a reason when unavailable. Produce the English module walkthrough at `docs/modules/M1/walkthrough.md` and accurate README instructions. Never self-approve or mark M1 DONE. Inform Codex through Herdr when a verified slice or final build handoff is ready. Do not change personal/global OpenCode or MCP configuration as part of M1.

## QA task

Read spec/design/test-plan independently and inspect machine readiness read-only while Developer works. Do not edit product code or run competing builds/installers. After BUILD handoff, execute acceptance and failure-path tests, record actual results against the exact tested commit, and return failures to Developer. Verify native desktop launch separately from Vite. Live latency/rate/RAM evidence must identify actual hardware and model; never substitute deterministic mock results for live measurements.

## Remaining Owner gates

- Establish the remote default/base branch before a PR can be opened.
- Explicit decision if the required Ollama model is not installed and a download is needed.
- Final manual acceptance, Tech Lead sign-off and merge remain with Owner after passing QA/review/CI.

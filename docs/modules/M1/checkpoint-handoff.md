# M1 checkpoint handoff: waiting for the quota reset

> **English translation of a historical handoff.** On 2026-12-08 the Owner resumed work with two AI agents: Codex for architecture/review and DeepSeek for implementation/test execution. The waiting instructions below are historical. Use current AGENTS.md and STATUS.md. T2 was subsequently restored, fixed, tested, and committed at `af163be`; do not reapply its historical patch over the implemented feature. The Owner's subsequent English-only policy supersedes earlier language requirements mentioned in this record.

Date of original checkpoint: 2026-12-07. Branch: `main`, explicitly authorized by the Owner.

**M1 was incomplete.** The Owner requested waiting for the OpenCode Go quota reset and committing completed work. Agents were not to change models or mark the module complete independently. Both OpenCode panes reported a five-hour usage limit; the UI showed a reset at **00:51 on 2026-12-08**, local machine time.

## Saved work

- `83e4e3b`: recorded permission to work on M1 directly on `main`; the remote default branch had been established as `main`.
- `6c87376`: Cargo workspace, `tutor-core`, Tauri 2, React/TypeScript/Vite, npm scripts, lockfiles, and icons. This was a scaffold without DB or Ollama functionality in the UI.
- `408ca63`: stopped tracking Tauri-generated schemas while retaining the generated local files.
- The checkpoint commit preserved status, environment information, and **the entire unfinished T2 draft** in [incomplete-t2.patch](incomplete-t2.patch).

DeepSeek authored T2; Codex checked it for checkpoint preparation without changing product logic. Because T2 did not pass its checks, the active source was returned to scaffold `408ca63` before committing. The unfinished work was preserved as a patch instead of putting failing product code on `main`.

The patch includes changes to `Cargo.lock`, `crates/tutor-core/Cargo.toml`, `src/lib.rs`, and three new files (`config.rs`, `db.rs`, `error.rs`) under `crates/tutor-core/src/`. `git apply --reverse --check` passed before shelving, and `git apply --check` passed after returning to the scaffold. An additional byte-for-byte backup verified with SHA-256 is stored at `D:\DevTools\Archives\M1-pending-T2-20261207`, with its manifest in the same directory. The external backup is not required to restore from the committed patch.

## Checks and remaining defects at the checkpoint

See [checkpoint-verification.md](checkpoint-verification.md) for the distinction between scaffold checks and T2 draft checks.

Before shelving T2:

- `cargo fmt --all -- --check`: **FAIL**, formatting differences in `config.rs` and `db.rs`.
- `cargo test -p tutor-core`: **FAIL**, four test compilation errors. Three `expect_err` calls required `Database: Debug` (draft `db.rs` lines 624, 646, 728). `Connection::path()` returned `Option<&str>`, making `map(Path::to_path_buf)` a type mismatch at line 737. Line numbers could change after formatting.
- No successful DB test execution or completed T2 review existed at that point. Saving the patch did not approve its implementation.
- Reviewer follow-up: the draft configured WAL before checking for a newer schema. A regression test was needed with a newer-schema file using another journal mode to establish that rejecting it did not modify the file.

**NOT RUN at the checkpoint:** native Tauri window verification, full acceptance QA, real model generation, tokens/second, first-content latency, and RAM measurement. CI, a completed `review.md`, the module walkthrough (then required in Vietnamese), and sign-off were absent. The test plan was a plan, not a PASS report. The current walkthrough must be in English under the Owner's later policy.

## Verified environment at the checkpoint

- Rust/Cargo `1.100.1` ran from D, with rustfmt/clippy installed. Rust homes, npm cache, and model storage pointed to D in the user environment.
- Build Tools at `D:\DevTools\VSBuildTools2022`: `vswhere` reported complete/launchable, with no reboot required. A Rust probe compiled, and the workspace scaffold built successfully.
- Ollama `0.40.21` ran through `D:\DevTools\Ollama\ollama.exe serve`. Startup log `D:\DevTools\Logs\ollama-m1.stderr.log` confirmed `OLLAMA_MODELS=D:\DevTools\OllamaModels`.
- The Owner authorized the model download. `/api/tags` confirmed `qwen3.5:4b`, digest `d8b0f5e9760cd1682034f292d7ef72ec46f432149be0df7574bf2d6e92e38c04`, size `3324173934` bytes. Inference had not run.

## Owner-authorized C-drive cleanup

- Archived 473 M1 setup/log files under `D:\DevTools\Archives\M1-C-cleanup-20261207`, verified SHA-256, then removed the C copies: `92010735` bytes. All archived copies were rechecked without discrepancies.
- Cleaned the C-drive npm content cache, pip cache (pip reported 3782.8 MB), NVIDIA shader cache, and crash dumps. Locked files were retained. No applications or personal documents were deleted.
- Removed 45 stopped Docker containers (Docker reported 151.8 MB), then removed build cache after additional authorization (Docker reported 3.328 GB). Verification showed zero containers and 0 B of build cache; 16 images and 79 volumes remained. Docker Desktop was returned to its original stopped state.
- Summary log: `D:\DevTools\Logs\cleanup-summary-20261207.json`. C-drive free space varied with Windows activity; a late check showed approximately 20.7 GB, compared with approximately 4.1 GB before cleanup. Docker's reported reclamation did not establish that the host VHD had shrunk.
- Mandatory shared Microsoft Build Tools/Windows SDK components on C were retained under the Owner-approved exception.

## Historical resumption procedure

The following describes how to resume the original checkpoint, not a command to reapply the old patch over current T2:

1. The Owner confirms that quota/access has recovered. Read AGENTS, the specification, approved design, STATUS, and this handoff.
2. Inspect the working tree and fast-forward `main`; never force-push or rewrite existing history.
3. Load the D-drive environment from [environment.md](environment.md). When restoring the original checkpoint baseline only:

   ```powershell
   git apply --check docs/modules/M1/incomplete-t2.patch
   git apply docs/modules/M1/incomplete-t2.patch
   ```

4. DeepSeek fixes T2, runs failing tests before/after the fix and all six quality checks, and updates the lockfile if needed. Codex reviews independently. Remove the patch only after its content has been replaced by a complete, verified implementation commit.
5. Continue T3-T7: `LlmClient`/Ollama, Tauri/UI diagnostics, real performance measurements, CI, README, and the module walkthrough. The walkthrough is now required in English.
6. The Owner reassigned pending test execution from the former QA agent to DeepSeek. Record actual evidence without self-approval. Codex retains independent review; final sign-off and acceptance belong to the Owner.

Do not start M2 before M1 passes its completion gates.

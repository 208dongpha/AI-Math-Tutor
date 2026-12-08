# AI Math Tutor handoff: M1 unfinished

> **English translation of the historical stop handoff.** The Owner later resumed work, moved development to `main`, requested a quota checkpoint, and resumed again with Codex and DeepSeek only. Read the [checkpoint handoff](modules/M1/checkpoint-handoff.md) and current [STATUS.md](STATUS.md) before continuing. Earlier assignments, branch restrictions, waiting instructions, and Vietnamese-language requirements below describe the historical snapshot; current AGENTS.md and explicit Owner instructions supersede them.

Original date: 2026-12-07.
Recipients: Owner/Tech Lead and staff taking over.
Reason: the Owner requested stopping implementation so staff could continue.

**At this snapshot M1 did not run and had not met completion criteria. Implementation agents had been instructed to stop; a subsequent check confirmed DeepSeek was `interrupted`. The original instruction was not to resume automatically after this handoff.**

## 1. Read first

1. [Canonical specification](spec/AI_TUTOR_SPEC.md): scope, technologies, modules, and acceptance criteria.
2. [AGENTS.md](../AGENTS.md): roles, process, commits, tests, and handoffs.
3. [M1 design](modules/M1/design.md): interfaces, data, errors, seven task groups, and verification.
4. [Design approval](modules/M1/design-approval.md): the Owner assumed the Tech Lead role and approved design commit `0031280`. BUILD did not require renewed approval from the unavailable Claude agent.
5. [Independent test plan](modules/M1/test-plan.md): originally prepared by Gemini from the specification and design, not executed at this snapshot. Current QA execution belongs to DeepSeek.
6. [Environment](modules/M1/environment.md) and [status](STATUS.md): tool paths and known limitations.

The root `AI_TUTOR_SPEC.md` was retained as the supplied original, and the `docs/spec/` copy was verified byte-for-byte at initialization. Use `docs/spec/` as canonical and avoid divergent versions. Both copies were later translated together under the Owner's English-only instruction; the original remains in Git history.

## 2. Git and unfinished source at the snapshot

- Working directory: `D:\Dongphh\AI-Tutor`.
- Branch at the snapshot: `feat/m1-foundation`.
- Remote `origin`: `https://github.com/208dongpha/AI-Math-Tutor.git`.
- `git ls-remote --heads origin` returned no branches. Local commits had not been pushed; no PR or merge existed.
- The initial local branch was `master`. At that time the Owner needed to choose the default/base branch before a PR could be opened, and agents were not authorized to push `main`. The Owner later explicitly authorized M1 development on `main`.

Commits preceding the original handoff:

| Commit | Content |
| --- | --- |
| `c619bbd` | Initial specification and README |
| `0031280` | M1 foundation design and canonical specification location |
| `a70004d` | Owner/Tech Lead approval and M1 assignments |
| `bd02795` | Independent QA plan and D-drive tool/cache/model requirement |

DeepSeek had created the following files, **untracked and not committed at that time**:

```text
.gitignore
Cargo.toml
eslint.config.js
index.html
package.json
tsconfig.json
vite.config.ts
src/App.tsx
src/main.tsx
src/styles.css
src/test/setup.ts
```

`src/App.tsx` only displayed a foundation-under-construction message, without actual DB or Ollama status. `Cargo.toml` declared `crates/tutor-core` and `src-tauri`, but neither workspace member had been implemented. The scaffold was not a working application.

**Transfer warning at the snapshot:** cloning the remote or checking out commits would not recover these untracked files. Staff needed the entire working directory or a separate backup before moving machines. Do not use `git clean`, `git reset --hard`, or overwrite unfinished work.

## 3. Owner decisions at the snapshot

- Work only on M1: desktop scaffold, SQLite, `LlmClient`, Ollama calls, performance measurements, CI, and documentation. Do not start M2.
- The Owner was acting as Tech Lead, had approved the design, and authorized BUILD. Final M1 approval and merging were not authorized.
- Make focused commits using English Conventional Commits. Include tests with their features.
- Push only after mandatory checks pass. Never claim a test passed without running it.
- The original module walkthrough requirement was Vietnamese; the Owner later replaced this with the current English-only policy.
- **Tools, dependency caches, and models belong on D.** The Owner permits mandatory shared Microsoft Build Tools/Windows SDK components on C. This does not authorize installing every component on C.
- The stop was an explicit Owner instruction, not evidence that M1 was complete or technical problems were resolved.

## 4. Environment work and remaining issues at the snapshot

| Component | Actual historical status |
| --- | --- |
| Node/npm | Pre-existing; frontend build not yet verified |
| Rust/Cargo | Verified on D: Rust `1.100.1`, Cargo `1.100.1`; rustfmt/clippy present |
| Rust copy | SHA-256 checked file-by-file: 14 Cargo files and 168 Rustup files. Marker: `D:\DevTools\Rust\migration-verified.txt` |
| Old Rust on C | Official uninstaller ran with C homes, exited 0, and reported removal. C `.cargo` was absent. C `.rustup` still existed but its last listing was empty; remaining cleanup required rechecking |
| Microsoft C++ Build Tools | Main target `D:\DevTools\VSBuildTools2022`; mandatory C components authorized. Last `vswhere` reported `isComplete = 0`; completion was not confirmed |
| Installer processes | Last check showed `setup.exe` PIDs `22188` and `30556`. Do not forcibly kill an installer modifying the system; inspect/resume/cancel through Visual Studio Installer |
| WebView2 | Pre-existing before M1 installation |
| Ollama | `0.40.21` installed at `D:\DevTools\Ollama`; local API returned its version. The background service survived agent cancellation |
| Model directory | User setting pointed to `D:\DevTools\OllamaModels`, but the running server still used `C:\Users\Admin\.ollama\models` |
| Model | Last `/api/tags` list was empty. `qwen3.5:4b` had not been downloaded; no generation, speed, or RAM measurement had run |

Earlier installation commands left downloads and logs on C. Windows/Visual Studio caches had not been fully inventoried or cleaned. Do not directly delete Windows Installer, SDK, or ProgramData content to reclaim space; use supported installer functions and clean only identified temporary files no longer in use.

### PowerShell setup for D-drive development

Existing editors/processes can retain old environment values. Use this setup in the project shell without changing HOME or USERPROFILE:

```powershell
Set-Location -LiteralPath 'D:\Dongphh\AI-Tutor'
$env:CARGO_HOME = 'D:\DevTools\Rust\cargo'
$env:RUSTUP_HOME = 'D:\DevTools\Rust\rustup'
$env:NPM_CONFIG_CACHE = 'D:\DevTools\Caches\npm'
$env:TEMP = 'D:\DevTools\Temp'
$env:TMP = 'D:\DevTools\Temp'
$env:OLLAMA_MODELS = 'D:\DevTools\OllamaModels'
$env:PATH = 'D:\DevTools\Rust\cargo\bin;D:\DevTools\Ollama;' + $env:PATH

cargo --version
rustc --version
rustup component list --installed
```

Setting `OLLAMA_MODELS` in a shell does not reconfigure an already-running server. The original next step was to exit Ollama safely, restart it with D-drive storage, and verify the actual server configuration before pulling a model. An Owner-reported app restart had previously left the server using C, so that restart was not accepted as proof. See the current environment handoff for subsequent resolution.

## 5. Verification performed at the snapshot

Executed with observed results:

- Read the specification, design, and process; recorded Owner approval.
- Verified the copied specification matched the original.
- Reviewed documentation commits and ran `git diff --cached --check` before creating them.
- Ran Rust/Cargo on D and listed rustfmt/clippy.
- Verified SHA-256 during Rust migration and checked the official C-drive uninstall result.
- Checked Ollama version/API and Visual Studio installer status.

**M1 product checks NOT RUN at that snapshot:**

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run lint
npm run typecheck
npm run build
```

Reason: implementation was incomplete and workspace members were missing. Native desktop launch, DB behavior, Ollama/model failure paths, first-content latency, throughput, and peak RAM were unverified. CI, executed QA, and product review had not happened. An existing test plan was not a passing test report.

## 6. Original continuation order for staff

This is the historical plan; use current STATUS and handoffs for completed work and current instructions.

1. Back up untracked work, read section 1 references, and inspect `git status`. Retain the module branch until the Owner authorizes a change.
2. Check Visual Studio Installer; complete or cancel the existing installation safely without launching a competing instance. Claim readiness only after `vswhere` reports completion and an actual compilation succeeds.
3. Load D-drive environment settings. Verify Rust works after removing its C installation and repair PATH/tool registration if needed. Confirm the running Ollama model directory is on D before the authorized model download.
4. Check scaffold dependencies against official documentation/registries; their installed/build compatibility had not yet been established. Generate and commit lockfiles when installing dependencies.
5. Execute design tasks T1-T7: workspace/Tauri shell, DB, `LlmClient`/Ollama, diagnostics UI, measurement tools, CI, README, and the module walkthrough (now required in English). Do not use fabricated data to satisfy acceptance.
6. Add behavioral tests, run all six checks, and record actual output. Deterministic tests must not depend on live Ollama; separate live smoke tests/benchmarks.
7. Execute `test-plan.md` and record `test-report.md`; the independent reviewer records `review.md`. Fix and retest blocker/major findings. Current test execution belongs to DeepSeek and independent review to Codex.
8. Complete the current English walkthrough under `docs/modules/M1/walkthrough.md` (the original plan used `docs/vi/M1-nen-tang.md`). The Owner performs acceptance/sign-off and decides branch/PR/merge actions. Do not mark DONE before completion gates pass.

## 7. Automatic action-review barriers encountered

- Commands to stop/restart Ollama and directly delete C-drive Rust directories were previously rejected by automatic approval review because approval was required but the session could not request it.
- The rejected direct deletion did not execute. After verifying the D-drive copy, the official Rust uninstaller succeeded as described above.
- Staff were not to assume inherited permissions or automatic approval. System operations could require user UAC confirmation.

This document records the original stopped state; it does not certify M1 completion.

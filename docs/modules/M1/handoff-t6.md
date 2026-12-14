# M1 handoff: T6 Windows continuous integration

Date: 2026-12-14.
Developer and QA executor: DeepSeek V4.1 Flash 1017.
Coordinator and independent reviewer: Codex.
Branch: `main` (Owner-authorized M1 exception).
Workflow commit: `9dd300b` (`ci(repo): validate windows build and tests`).
State: BUILD. Scoped T6 handoff for independent review; not M1 sign-off.

## Workflow

`.github/workflows/ci.yml` runs on `pull_request` and on pushes to `main` (the recorded
M1 exception). It uses `windows-latest`, requests only `contents: read`, and has no
Ollama, model, network service or private-data dependency.

| Step | Purpose |
| --- | --- |
| `actions/checkout@v7` | Check out the repository |
| `actions/setup-node@v7` with Node 24 and npm cache | Node toolchain |
| `npm ci` | Install from the committed `package-lock.json` |
| `npm run build` | Build `dist` before any Rust target; also type-checks |
| `dtolnay/rust-toolchain@stable` with rustfmt and clippy | Rust toolchain |
| `cargo fmt --all -- --check` | Formatting gate |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Lint gate with the committed lockfile |
| `cargo test --locked --workspace` | Rust tests with the committed lockfile |
| `npm run lint` | Frontend lint gate |
| `npm run typecheck` | Frontend type gate |
| `npm test` | Frontend behavior tests |
| `powershell ... scripts/measure-m1-ram.ps1 -SelfTest` | Synthetic RAM sampler checks |

Action majors were checked against the public GitHub API on 2026-12-14:
`actions/checkout` v7.0.1, `actions/setup-node` v7.2.0, `dtolnay/rust-toolchain` v1.
The workflow uses their current major tags. No unrelated dependency or upgrade was added.

## Local verification before push

All six AGENTS gates plus `npm test` and the RAM sampler self-test exited 0 locally.
Log: `D:\DevTools\Logs\M1-t6-local-gates-20261214.txt`.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --locked --workspace` | PASS, 49 tests |
| `npm run lint` | PASS |
| `npm run typecheck` | PASS |
| `npm test` | PASS, 58 tests in 6 files |
| `npm run build` | PASS |
| RAM sampler `-SelfTest` | PASS |

## Actual GitHub Actions run

This is a real run, not just a committed YAML file.

| Field | Value |
| --- | --- |
| Commit SHA | `9dd300b5ed39acf229cdcfb09e366b9aff3b06a2` |
| Run ID | `49224451392` |
| Run URL | https://github.com/208dongpha/AI-Math-Tutor/actions/runs/49224451392 |
| Workflow / job | `Windows quality` / `quality` |
| Started (UTC) | 2026-12-14T06:06:40Z |
| Completed (UTC) | 2026-12-14T06:11:41Z |
| Job conclusion | **success** |

Every step reported success: checkout, Node install, `npm ci`, frontend build, Rust
toolchain, formatting, clippy, Rust tests, frontend lint, typecheck, frontend tests and the
RAM sampler self-test. Evidence was read anonymously from
`https://api.github.com/repos/208dongpha/AI-Math-Tutor/actions/runs/49224451392/jobs`.

## What this establishes and what it does not

Establishes: a clean Windows runner can install locked dependencies, build the frontend
before Rust compilation, run all six mandatory gates, run the frontend tests and run the
sampler self-test on the pushed commit.

Does not establish: live Ollama/model inference, performance numbers, native visual
behavior, T7 documentation, the remaining failure-path matrix or Owner acceptance. Those
remain outstanding.

## Remaining M1 work

1. Codex reviews this T6 slice.
2. T7 English walkthrough and final README/setup verification.
3. Remaining failure-path QA and the final test report.
4. Owner final acceptance. M1 is not DONE.

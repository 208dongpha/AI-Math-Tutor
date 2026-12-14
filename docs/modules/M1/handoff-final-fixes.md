# M1 handoff: final review fixes

Date: 2026-12-14.
Developer and QA executor: DeepSeek V4.1 Flash 1017.
Coordinator and independent reviewer: Codex.
Branch: `main` (Owner-authorized M1 exception).
Product fix commit: `f0ca60c` (`fix(llm): validate loopback hosts by parsed ip`).
State: REVIEW. Scoped re-review handoff; not Owner sign-off.

## M1-FINAL-01 — fixed

The public configurable adapter boundary accepted `http://127.attacker.example:11434` and
rejected `http://[::1]:11434`. `validate_base_url` now:

- Parses the URL host as `std::net::IpAddr` and accepts only `IpAddr::is_loopback()`, or an
  exact case-insensitive `localhost` host. Bracketed IPv6 syntax is handled.
- Rejects prefixed external names (`127.attacker.example`, `127.0.0.1.evil`), ordinary
  external hosts/IPs, `0.0.0.0`, non-loopback IPv6, credentials and non-HTTP schemes.
- Keeps local mock-server ports working.

Constructor regression tests cover acceptance of IPv4/IPv6 loopback and exact localhost,
and rejection of prefixed/external hosts, credentials and `https`/`ftp`. They do not call
DNS or the network.

### Proxy routing

Reqwest 0.13.5's official builder API documents that `no_proxy()` clears all proxies and
disables automatic system-proxy use. The client now calls `.no_proxy()` explicitly, so the
loopback-only guarantee does not depend on inherited HTTP proxy settings. This was verified
against the installed reqwest source/API, not by a live proxy request.

## QA gap — invalid JSON frame

The final review correctly noted that FP-03 previously covered truncated valid JSON and a
valid JSON upstream error object, but not a syntactically invalid frame. The new
`invalid_json_frame_is_protocol_error_without_retry` sends a partial content frame followed
by `{"broken":` and asserts:

- `LLM_PROTOCOL_ERROR`;
- exactly one upstream request (no retry);
- no successful partial `GenerationResult`.

The mock-HTTP suite is now 21 tests.

## Documentation clarification

README and walkthrough now state that a clean checkout must run `npm ci` and
`npm run build` **before** the Rust gates because the Tauri build embeds `dist`. The
command blocks follow that order. The Windows workflow already builds the frontend first.

## Verification

Local final gates, all exit 0; log
`D:\DevTools\Logs\M1-final-fix-gates-20261214.txt`:

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --locked --workspace` | PASS, 53 tests |
| `npm run lint` | PASS |
| `npm run typecheck` | PASS |
| `npm test` | PASS, 58 tests in 6 files |
| `npm run build` | PASS |
| RAM sampler `-SelfTest` | PASS |

Actual GitHub Actions run for the fix commit:

| Field | Value |
| --- | --- |
| SHA | `f0ca60ce3f9183b36ccb68910caf8b6729b7ddff` |
| Run | https://github.com/208dongpha/AI-Math-Tutor/actions/runs/49229348479 |
| Result | success, every step green |

The documentation commit that carries this handoff has its own CI run; its URL/status is
reported in the final handoff message rather than assumed here.

## Evidence updated

- [test-report.md](test-report.md): tested SHA `f0ca60c`, M1-FINAL-01 tests, invalid-JSON
  FP-03 evidence, final gate counts and CI run.
- [README.md](../../../README.md) and [walkthrough.md](walkthrough.md): clean-checkout
  frontend-before-Rust order.
- Codex's [review-final.md](review-final.md) is preserved unchanged in the review-record
  commit.

## Remaining NOT RUN / boundary

- CPU-only performance: NOT RUN; the measured run is mixed 50%/50% CPU/GPU.
- Full screen-reader and OS-dialog keyboard traversal: NOT RUN; basic webview Tab focus
  was previously checked.
- T5 live numbers were not re-executed; historical prompt/records remain separate.
- Owner acceptance/sign-off has not been recorded. M1 is not DONE and no M2 work started.

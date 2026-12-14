# M1 test report

Date: 2026-12-14.
QA executor: DeepSeek V4.1 Flash 1017.
Tested product code SHA: `9dd300b5ed39acf229cdcfb09e366b9aff3b06a2` (T6 workflow commit).
Documentation for this report is added by the T7 docs commit; no product code changed.
Branch: `main` (Owner-authorized M1 exception).
Environment: Windows 11 Pro 22631, Ryzen 5 4600H, 15.4 GiB RAM, GTX 1650 Ti + AMD iGPU,
Rust 1.100.1, Node 24.16.0, npm 11.15.0, Ollama 0.40.22.

Status labels: **PASS** means the listed command or observation was executed and produced
the expected result. **NOT RUN** means it was not executed. Developer-supplied evidence
from earlier reviewed slices is marked explicitly; it was not re-executed for this report.

## 1. Acceptance criteria

| ID | Status | Command / steps | Actual result |
| --- | --- | --- | --- |
| M1-AC1 | PASS | Native app launched with Ollama running, with Ollama stopped, and with `TUTOR_DB_PATH` pointing at a directory; UI text inspected | Window opened in all cases; running state showed `Ready`; stopped state showed `Needs attention` / `Ollama Not connected`; invalid path showed `DB_OPEN_FAILED` with English guidance. Screenshots: `evidence/qa-ollama-down-startup-960x640.png`, `evidence/qa-db-open-failed-connection-960x640.png`. All observed copy was English. |
| M1-AC2 | PASS | `cargo test --locked -p tutor-core --lib db::tests` | 17 passed, 0 failed. Covers schema/columns, constraints, foreign keys, WAL/FTS5, reopen, corrupt preservation, newer schema and busy timeout. Log: `D:\DevTools\Logs\M1-t7-deterministic-tests.txt`. |
| M1-AC3 | PASS | `cargo test --locked -p tutor-core --test llm_mock` | 17 passed, 0 failed, including fake-client status/generation, fixed prompt and typed errors. Same log. |
| M1-AC4 | PASS | Frontend boundary audit; mock-HTTP tests; T5 live Rust/Tauri diagnostic (developer-supplied) | Frontend direct-network scan found only endpoint display/error text and a Vite test host, no Ollama call. Adapter is loopback-only with redirects disabled. T5 recorded a real `qwen3.5:4b` response through `run_llm_diagnostic`; that live run is developer-supplied historical evidence, not re-executed here. |
| M1-AC5 | PASS (mixed CPU/GPU) | Read [performance.md](performance.md); T5 review accepted the records | Cold first text 35,233 ms, total 42,180 ms, 74 tokens, 10.70 tok/s; warm 434 ms / 7,153 ms / 11.01 tok/s. App 393.3-451.4 MiB; Ollama 49.1-2452.6 MiB. **CPU-only validation: NOT RUN.** These figures were not re-measured during T7. |
| M1-AC6 | PASS | GitHub Actions run for code SHA `9dd300b`; local gates | Run [49224451392](https://github.com/208dongpha/AI-Math-Tutor/actions/runs/49224451392): job `quality` success, 2026-12-14T06:06:40Z-06:11:41Z, every step green. Local log: `D:\DevTools\Logs\M1-t7-pre-qa-gates-20261214.txt`. The T7 documentation push is a separate docs-only CI run recorded in the handoff. |
| M1-AC7 | PASS | Read [walkthrough.md](walkthrough.md) and this README after final edits | Walkthrough has all seven required sections, English prose, Mermaid flow, real file paths, commands and 5 Q&As. README distinguishes M1 from later modules and its links exist. |

## 2. Failure-path matrix

| ID | Status | Evidence |
| --- | --- | --- |
| FP-01 Ollama unreachable | PASS | Manual: stopped Ollama, launched/refreshed the app. Overview showed `Needs attention` and `Ollama Not connected`; Connection check showed `OLLAMA_UNAVAILABLE` guidance `Ollama is not reachable at 127.0.0.1:11434. Start Ollama, then select Check again.` Screenshot: `evidence/qa-ollama-unavailable-960x640.png`, fresh-start capture `evidence/qa-ollama-down-startup-960x640.png`. Automated adapter coverage: `unavailable_service_maps_to_ollama_unavailable`. |
| FP-02 Missing selected model | PASS | Manual: selected `qwen3.5:9b` while only `qwen3.5:4b` is installed. UI showed `qwen3.5:9b is not in the installed model list...`, `Not installed`, and disabled **Run diagnostic**. Screenshot: `evidence/qa-missing-model-960x640.png`; log `D:\DevTools\Logs\m1-t7-ui-qa.json`. Automated: `missing_model_is_not_retried`, `missing_or_unapproved_models_fail_before_generation`. |
| FP-03 Malformed/truncated stream | PASS | `eof_without_done_is_a_protocol_error_without_retry`, `upstream_error_object_on_http_200_is_a_protocol_error`; both passed in the 17-test mock run. Partial text is not returned as a result. |
| FP-04 Timeout/retry ceiling | PASS | `timeout_discards_partial_output_and_retries_once`, `transient_500_is_retried_once_and_uses_only_the_successful_attempt`, `retry_ceiling_stops_after_two_server_errors`; passed. |
| FP-05 Invalid/overlapping input | PASS | `invalid_input_is_not_retried`, `bad_request_is_not_retried`, `missing_or_unapproved_models_fail_before_generation` passed; desktop test `overlapping_diagnostics_are_rejected_and_released` passed (5 desktop tests, 0 failed). |
| FP-06 Corrupt SQLite file | PASS | Automated: `corrupt_file_reports_corrupt_and_is_not_modified` passed. Manual: launched with a 29-byte non-SQLite file; UI showed `DB_CORRUPT` guidance; the file remained 29 bytes with the original text. Screenshot: `evidence/qa-db-corrupt-connection-960x640.png`. |
| FP-07 Newer SQLite schema | PASS | `newer_schema_reports_unsupported_and_preserves_data`, `newer_schema_with_different_journal_mode_is_not_modified` passed. |
| FP-08 Busy DB / empty override | PASS | `busy_database_returns_bounded_busy_error` passed; `empty_override_is_an_error` and `whitespace_override_is_an_error` passed in the 6 config tests. |

## 3. Additional UI and safety checks

| Check | Status | Evidence |
| --- | --- | --- |
| Browser preview without Tauri bridge | PASS | `npm test` test "renders without the Tauri bridge and hides native window actions"; headless Edge render and screenshot `evidence/ui-browser-preview-960x640.png`. No crash. |
| KaTeX malformed/unsafe input | PASS | Frontend tests cover malformed `\frac{1}{`, hostile `<img>/<script>` text, `\href`/`\url` with no anchor, oversized input and escaped-dollar parity. |
| Long inline formula at 720 px | PASS | Direct WebView probe: 588x47 px bounding box, 2 line boxes, output 614/614 px, page overflow false; screenshot `evidence/ui-math-long-inline-720x480.png`; log `D:\DevTools\Logs\m1-long-inline.json`. |
| Keyboard focus | PASS (basic) | Ten Tab presses in the running webview reached interactive controls; every focused element reported `:focus-visible` and a solid outline. Log `D:\DevTools\Logs\m1-t7-ui-qa.json`; screenshot `evidence/qa-keyboard-focus-960x640.png`. Full OS-dialog traversal and screen-reader output: **NOT RUN**. |
| Native window controls | PASS | Maximize/restore, minimize/restore and close were exercised against the running app; no OS title bar. Evidence from the earlier native check and `evidence/ui-frameless-native-960x640.png`. |

## 4. Commands actually run for this report

```text
cargo fmt --all -- --check                                      exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings  exit 0
cargo test --locked --workspace                                 exit 0, 49 tests
npm run lint                                                    exit 0
npm run typecheck                                               exit 0
npm test                                                        exit 0, 58 tests in 6 files
npm run build                                                   exit 0
powershell ... scripts\measure-m1-ram.ps1 -SelfTest             exit 0
cargo test --locked -p tutor-core --lib db::tests               17 passed
cargo test --locked -p tutor-core --lib config::tests           6 passed
cargo test --locked -p tutor-core --test llm_mock               17 passed
cargo test --locked -p ai-math-tutor-desktop                    5 passed
```

Full logs: `D:\DevTools\Logs\M1-t7-pre-qa-gates-20261214.txt`,
`D:\DevTools\Logs\M1-t7-deterministic-tests.txt`,
`D:\DevTools\Logs\M1-t7-boundary-audit.txt`.

## 5. Explicit NOT RUN or supplied evidence

- CPU-only performance validation: **NOT RUN**; only mixed 50%/50% CPU/GPU was measured.
- Screen-reader traversal and full OS keyboard traversal: **NOT RUN**; basic webview Tab
  focus was checked.
- T5 live inference and RAM numbers: developer-supplied from the reviewed T5 slice, not
  re-executed for T7. The current prompt differs from the T5 prompt.
- T6 CI run: verified for code SHA `9dd300b`; the T7 documentation commit's own CI run is
  recorded separately in `handoff-t7.md` and is not claimed as passing while pending.
- Owner acceptance and module sign-off: **not given**; this report does not mark M1 DONE.

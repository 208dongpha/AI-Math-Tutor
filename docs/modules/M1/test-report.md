# M1 test report

Date: 2026-12-14.
QA executor: DeepSeek V4.1 Flash 1017.
Tested product code SHA: `f0ca60ce3f9183b36ccb68910caf8b6729b7ddff` (final loopback/QA fix).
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
| M1-AC3 | PASS | `cargo test --locked -p tutor-core --test llm_mock` | 21 passed, 0 failed, including fake-client status/generation, fixed prompt, typed errors, loopback constructor rejection/acceptance and the invalid-JSON frame. Same log. |
| M1-AC4 | PASS | Frontend boundary audit; mock-HTTP tests; loopback constructor tests; T5 live Rust/Tauri diagnostic (developer-supplied) | Frontend direct-network scan found only endpoint display/error text and a Vite test host, no Ollama call. Adapter is loopback-only with redirects disabled, explicit `.no_proxy()` and parsed-IP loopback validation; constructor tests accept IPv4/IPv6/exact localhost and reject prefixed/external hosts, credentials and non-HTTP schemes. T5 recorded a real `qwen3.5:4b` response through `run_llm_diagnostic`; that live run is developer-supplied historical evidence, not re-executed here. |
| M1-AC5 | PASS (mixed CPU/GPU) | Read [performance.md](performance.md); T5 review accepted the records | Cold first text 35,233 ms, total 42,180 ms, 74 tokens, 10.70 tok/s; warm 434 ms / 7,153 ms / 11.01 tok/s. App 393.3-451.4 MiB; Ollama 49.1-2452.6 MiB. **CPU-only validation: NOT RUN.** These figures were not re-measured during T7. |
| M1-AC6 | PASS | GitHub Actions runs for code SHAs `9dd300b` and `f0ca60c`; local gates | [49224451392](https://github.com/208dongpha/AI-Math-Tutor/actions/runs/49224451392) for 9dd300b and [49229348479](https://github.com/208dongpha/AI-Math-Tutor/actions/runs/49229348479) for the final fix f0ca60c both completed success with every step green. Local final log: `D:\DevTools\Logs\M1-final-fix-gates-20261214.txt`. The docs commit that carries this report has its own CI run recorded in the handoff. |
| M1-AC7 | PASS | Read [walkthrough.md](walkthrough.md) and this README after final edits | Walkthrough has all seven required sections, English prose, Mermaid flow, real file paths, commands and 5 Q&As. README distinguishes M1 from later modules and its links exist. |

### M1-FINAL-01 loopback boundary

PASS after `f0ca60c`. Constructor tests accept `http://127.0.0.1:11434`,
`http://[::1]:11434` and exact `http://localhost:11434`; they reject
`http://127.attacker.example:11434`, `http://127.0.0.1.evil:11434`,
`http://example.com:11434`, `http://10.0.0.1:11434`, `http://0.0.0.0:11434`,
`http://[2001:db8::1]:11434`, credentials and `https`/`ftp`. No DNS or external request is
made by these tests. The client also calls reqwest `.no_proxy()` explicitly, verified
against the installed reqwest 0.13.5 API, so inherited system proxy settings cannot route
the local-only client.

## 2. Failure-path matrix

| ID | Status | Evidence |
| --- | --- | --- |
| FP-01 Ollama unreachable | PASS | Manual: stopped Ollama, launched/refreshed the app. Overview showed `Needs attention` and `Ollama Not connected`; Connection check showed `OLLAMA_UNAVAILABLE` guidance `Ollama is not reachable at 127.0.0.1:11434. Start Ollama, then select Check again.` Screenshot: `evidence/qa-ollama-unavailable-960x640.png`, fresh-start capture `evidence/qa-ollama-down-startup-960x640.png`. Automated adapter coverage: `unavailable_service_maps_to_ollama_unavailable`. |
| FP-02 Missing selected model | PASS | Manual: selected `qwen3.5:9b` while only `qwen3.5:4b` is installed. UI showed `qwen3.5:9b is not in the installed model list...`, `Not installed`, and disabled **Run diagnostic**. Screenshot: `evidence/qa-missing-model-960x640.png`; log `D:\DevTools\Logs\m1-t7-ui-qa.json`. Automated: `missing_model_is_not_retried`, `missing_or_unapproved_models_fail_before_generation`. |
| FP-03 Malformed/truncated stream | PASS | `eof_without_done_is_a_protocol_error_without_retry`, `upstream_error_object_on_http_200_is_a_protocol_error` and the new `invalid_json_frame_is_protocol_error_without_retry` passed in the 21-test mock run. The invalid-JSON case sends a partial content frame then `{"broken":`, asserts `LLM_PROTOCOL_ERROR`, exactly one request (no retry) and no successful partial result. |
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
cargo test --locked --workspace                                 exit 0, 53 tests
npm run lint                                                    exit 0
npm run typecheck                                               exit 0
npm test                                                        exit 0, 58 tests in 6 files
npm run build                                                   exit 0
powershell ... scripts\measure-m1-ram.ps1 -SelfTest             exit 0
cargo test --locked -p tutor-core --lib db::tests               17 passed
cargo test --locked -p tutor-core --lib config::tests           6 passed
cargo test --locked -p tutor-core --test llm_mock               21 passed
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

## 6. Owner-requested navigation and window-control revision

Date: 2026-12-15. Implemented by Codex after the assigned OpenCode/DeepSeek session
repeatedly failed with `websocket_connection_limit_reached`; this execution is not
independent QA.

- Wide layout now has one labeled workspace navigation; the repeated icon navigation is
  removed. Compact layout uses the app logo as the left-side drawer trigger.
- The drawer backdrop is placed below the drawer in the DOM and stacking order. Selecting a
  view changes the content, marks `aria-current`, and closes the drawer.
- Window-control hit targets are 44 by 38 CSS pixels with 14px icons. Drawer/inspector
  transitions use a 220ms easing curve; the existing reduced-motion rule remains active.
- `npm test -- --run`: **PASS**, 60 tests in 6 files. This includes the compact logo-to-drawer
  navigation interaction and the native window-control calls.
- `npm run lint`, `npm run typecheck`, and `npm run build`: **PASS**. Vite reports a
  bundle-size advisory because one chunk exceeds the 500KB threshold.
- Final local gates: `cargo fmt --all -- --check` **PASS**;
  `cargo clippy --locked --workspace --all-targets -- -D warnings` **PASS**;
  `cargo test --locked --workspace` **PASS**, 53 tests;
  `npm run lint` **PASS**; `npm run typecheck` **PASS**; `npm run build` **PASS**;
  `npm test` **PASS**, 60 tests in 6 files; RAM sampler `-SelfTest` **PASS**.
- Native Windows click verification: **PASS** for the updated compact navigation and
  maximize/restore controls. At 720x640, a real click on the left logo opened the drawer;
  clicking **Settings** changed the view and closed it. In the wide window, clicking
  **Connection check** changed the view. The maximize and restore buttons changed the
  native window bounds and returned them to the original size. Captures:
  [compact drawer](evidence/ui-nav-compact-drawer-720x640.png),
  [compact selected view](evidence/ui-nav-compact-settings-720x640.png),
  [wide single sidebar](evidence/ui-nav-wide-single-sidebar-1920x1032.png), and
  [window controls](evidence/ui-window-controls-wide.png).

GitHub CI run `49802174613` passed for `d441593`. Independent QA on 2026-12-17 found
`M1-NAV-01` (major) and `M1-NAV-02` (minor); see the addendum in
[handoff-ui-navigation.md](handoff-ui-navigation.md). The revision returns to `BUILD`
and is not accepted yet. This addendum is not M1 sign-off.

## 7. Developer remediation of M1-NAV-01 and M1-NAV-02

Date: 2026-12-17. Developer: DeepSeek V4.1 Flash (OpenCode). This is Developer
self-verification, not independent approval; prior QA evidence above is preserved.

- **M1-NAV-01 fixed:** base `.backdrop` is now `inset: 48px 0 26px 0`; the 48px rail
  offset lives only inside `@media (max-width: 720px)`. Regression test:
  `keeps the backdrop left offset only where the compact rail exists`.
- **M1-NAV-02 fixed:** the reduced-motion rule adds `transition-delay: 0s !important`.
  Regression test: `removes transition delays under reduced motion`.
- **Test-first evidence:** `npm test -- src/styles.test.ts` failed 2 of 10 tests before the
  CSS fix (`expected '48px' to be '0'`, missing delay override), then passed 10 of 10.
  Logs: `D:\DevTools\Logs\M1-nav-fix-red-20261217.txt`,
  `D:\DevTools\Logs\M1-nav-fix-green-targeted-20261217.txt`.
- **Full gates:** all exited 0 — `cargo fmt --all -- --check`;
  `cargo clippy --locked --workspace --all-targets -- -D warnings`;
  `cargo test --locked --workspace` (53 tests); `npm run lint`; `npm run typecheck`;
  `npm run build` (chunk-size advisory only); `npm test` (62 tests in 6 files); RAM
  sampler `-SelfTest`. Log: `D:\DevTools\Logs\M1-nav-fix-gates-20261217.txt`.
- **Browser-preview probe:** built `dist` in headless Edge/CDP with stubbed Tauri bridge
  (`D:\DevTools\Logs\m1-nav-fix-live-20261217.json`; screenshot
  `D:\DevTools\Logs\m1-nav-fix-inspector-960x640.png`) confirmed the 960x640 inspector
  backdrop rect is x=0 width=960 and left-strip clicks dismiss the inspector, the 720x480
  compact backdrop retains x=48, and reduced-motion close switches to hidden by ~23ms
  with computed delay `0s`.
- **Remaining:** native Windows WebView2 manual re-check was **NOT RUN**; CI for the
  remediation commit, independent Codex review and Owner sign-off are pending. M1 is not
  `DONE`; M2 has not started.

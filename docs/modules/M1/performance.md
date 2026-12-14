# M1 local inference performance record

Date: 2026-12-14 (UTC timestamps below).
Executor: DeepSeek V4.1 Flash 1017, Developer and QA.
Status: measured on the host actually used. This is not M1 sign-off.

These figures were measured with the pre-math diagnostic prompt recorded below. The later
KaTeX feature changes the prompt to request LaTeX delimiters; these historical raw results
and figures are preserved unchanged and must not be presented as output from the new
prompt.

## Host and runtime

| Field | Value |
| --- | --- |
| OS | Windows 11 Pro, version 10.0.22631, build 22631 |
| CPU | AMD Ryzen 5 4600H, 6 cores / 12 logical processors |
| Installed RAM | 15.4 GiB (16,558,350,336 bytes) |
| GPU | NVIDIA GeForce GTX 1650 Ti, driver 32.0.16.1062; AMD Radeon integrated GPU |
| Ollama | 0.40.22, model storage `D:\DevTools\OllamaModels` |
| Rust | rustc 1.100.1, cargo 1.100.1 |
| Node / npm | 24.16.0 / 11.15.0 |
| Runner reported by `ollama ps` | `llamacpp`, 50%/50% CPU/GPU, context 4096, model size 3.7 GB |

Model: `qwen3.5:4b`, digest
`d8b0f5e9760cd1682034f292d7ef72ec46f432149be0df7574bf2d6e92e38c04`,
3,324,173,934 bytes, Q4_K_M, 4.2B parameters. No model was downloaded for this
measurement.

## Request under measurement

The measurement uses the real Tauri command path: React invokes
`run_llm_diagnostic`, `src-tauri` calls `tutor_core::run_diagnostic`, and
`OllamaClient` calls `http://127.0.0.1:11434`.

| Field | Value |
| --- | --- |
| Prompt | `Explain in two short sentences why the derivative of x^2 is 2x. Do not include personal data.` |
| seed | 42 |
| temperature | 0 |
| num_predict | 256 |
| stream | true |
| think | false |
| Retry policy | one initial attempt plus at most one retry |

### Thinking-output fix

`ollama show qwen3.5:4b` reports the `thinking` capability with levels `false, true`
and default `true`. With the previous request body, the bounded 256-token budget was
consumed by thinking output: a direct diagnostic probe returned `done: true`,
`eval_count: 256` and zero visible content, so the app could not show a response.

The adapter now sends `think: false` for the approved models. A regression test
(`chat_request_disables_thinking_and_keeps_fixed_options`) captures the real request body
and asserts `think: false`, `stream: true`, seed 42, temperature 0 and `num_predict: 256`.
This is a protocol fix, not a math-correctness claim.

## App diagnostic results

The JSON records one start timestamp per two-action capture session, not a separate
timestamp for each action. The table therefore labels the session start and the action
index; no per-action timestamps are claimed.

| Run | Capture-session start (UTC) | Action index | First text | Total | Output tokens | Generation duration | Tokens/second | Attempts |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Cold, verified rerun (model unloaded with `ollama stop`) | 2026-12-14T05:24:44.178Z | 1 | 35,233 ms | 42,180 ms | 74 | 6,918.27 ms | 10.70 | 1 |
| Warm, same verified session | 2026-12-14T05:24:44.178Z | 2 | 434 ms | 7,153 ms | 74 | 6,718.61 ms | 11.01 | 1 |
| Warm, earlier session | 2026-12-14T05:13:48.143Z | 2 | 328 ms | 7,076 ms | 74 | 6,748.15 ms | 10.97 | 1 |
| Warm, validation rerun | 2026-12-14T05:17:09.858Z | 1 | 344 ms | 6,381 ms | 74 | 6,036.99 ms | 12.26 | 1 |
| Warm, validation rerun | 2026-12-14T05:17:09.858Z | 2 | 286 ms | 6,683 ms | 74 | 6,398.27 ms | 11.57 | 1 |

The cold first-text value includes loading the model. The response text was identical
across the measured runs. Raw UI records:
`D:\DevTools\Logs\m1-t5-cold-rerun-live.json` (verified cold and warm session),
`D:\DevTools\Logs\m1-t5-live-run.json` (earlier session) and
`D:\DevTools\Logs\m1-t5-live-run-warm.json` (validation reruns). Screenshot of the result:
[evidence/ui-live-result-960x640.png](evidence/ui-live-result-960x640.png).

`first_text_ms` is the Rust receipt of the first non-empty content frame, not browser
paint time.

## Sampled RAM

Method: `scripts/measure-m1-ram.ps1` sums `WorkingSetSize` over the app process tree
(app, WebView2 and conhost) and over the Ollama tree (server plus `llama-server.exe`;
the tray process is excluded). The process-tree walk deduplicates process IDs, so nested
roots are not counted twice. Shared pages are counted in every process; the two peaks
must not be added as exact physical RAM.

| Run | Window | Requested interval | Samples | Actual average interval | App baseline / peak | Ollama baseline / peak |
| --- | --- | --- | --- | --- | --- | --- |
| Cold, verified rerun | 120 s | 200 ms | 279 | 430.1 ms | 393.3 / 451.4 MiB | 49.1 / 2452.6 MiB |
| Warm validation | 60 s | 200 ms | 149 | 404.3 ms | 420.3 / 428.0 MiB | 2456.7 / 2456.7 MiB |

Cold verified run: the sampler window was 2026-12-14T05:24:37.451Z to
2026-12-14T05:26:37.46Z (120.01 s elapsed). The measured diagnostic session ran from
05:24:44.178Z to 05:25:36.938Z, fully inside the sampler window, so the cold action
overlapped the capture. `ollama.processNames` contains both `ollama.exe` and
`llama-server.exe`. The 49.1 MiB baseline was sampled before the model loaded; the
2452.6 MiB peak includes the `llama-server` runner during load and generation. The app
tree stayed within 393.3-451.4 MiB.

Warm validation: the runner was already resident at 2456.7 MiB; the app tree was
420.3-428.0 MiB.

Units: the script divides by PowerShell `1MB` (1,048,576 bytes), so these values are MiB.
The JSON keeps legacy `baselineMb`/`peakMb` field names but records the unit explicitly.

The requested 200 ms interval was not achieved: each sample takes a CIM snapshot and a
tree walk, so the actual average was about 405-430 ms. The JSON records both values.
Records: `D:\DevTools\Logs\m1-ram-t5-cold-rerun.json`,
`D:\DevTools\Logs\m1-ram-t5-warm.json`.

### Evidence provenance

`D:\DevTools\Logs\m1-ram-t5.json` is the original cold capture from the earlier session.
It was produced by the pre-`b273bbd` sampler revision, which recorded process names only
at the baseline sample; it therefore lists only `ollama.exe` even though the peak includes
the runner. It is preserved unchanged as historical evidence and is not used to claim
runner coverage. The verified cold evidence above comes from the committed sampler at
`b5559c8` and lists the runner explicitly.

Tested source: adapter `e4f1bac`, sampler `b5559c8`. The sampler self-test
(`scripts\measure-m1-ram.ps1 -SelfTest`) covers nested-root deduplication, runner
inclusion and post-baseline name accumulation.

## Troubleshooting probe (not acceptance evidence)

A direct Node request to `/api/chat` with the same model, prompt and options was used only
to diagnose the empty-content failure and to confirm the fix. It bypasses the Rust/Tauri
command path and is not the M1-AC5 measurement.

| Probe | Result |
| --- | --- |
| Default thinking, 256 tokens | 39,519 ms total, `eval_count` 256, zero visible characters |
| `think: false` | 8,414 ms total, first text 578 ms, 83 tokens, 254 visible characters |

Logs: `D:\DevTools\Logs\m1-direct-ollama.json`,
`D:\DevTools\Logs\m1-direct-ollama-nothink.json`. The probes were bounded and not run
concurrently with the app measurement.

## Limitations

- One laptop, one model, one prompt and one seed. This is not a benchmark across hardware.
- Ollama reported 50%/50% CPU/GPU. CPU-only target validation is NOT RUN; no CPU-only
  claim is made.
- No GPU utilization percentage or per-process RSS breakdown was captured.
- Working-set sums double-count shared pages and are not exact physical RAM.
- Sampling is slower than requested because of CIM overhead; the actual average is
  reported instead of claiming 200 ms.
- The app and Ollama shared the machine with normal desktop processes.
- Live math correctness is not evaluated; the model text is untrusted content.
- The next authorized UI feature will render LaTeX delimiters with KaTeX; the raw
  measured response above must stay recorded as measured.

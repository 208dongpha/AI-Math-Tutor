# M1 local inference performance record

Date: 2026-12-14 (UTC timestamps below).
Executor: DeepSeek V4.1 Flash 1017, Developer and QA.
Status: measured on the host actually used. This is not M1 sign-off.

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

| Run | Start (UTC) | First text | Total | Output tokens | Generation duration | Tokens/second | Attempts |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Cold (model unloaded with `ollama stop`) | 2026-12-14T05:13:48Z | 20,901 ms | 27,386 ms | 74 | 6,485.08 ms | 11.41 | 1 |
| Warm, immediate repeat | 2026-12-14T05:13:48Z action 2 | 328 ms | 7,076 ms | 74 | 6,748.15 ms | 10.97 | 1 |
| Warm, validation rerun A | 2026-12-14T05:17:09Z | 344 ms | 6,381 ms | 74 | 6,036.99 ms | 12.26 | 1 |
| Warm, validation rerun B | 2026-12-14T05:17:09Z action 2 | 286 ms | 6,683 ms | 74 | 6,398.27 ms | 11.57 | 1 |

The cold first-text value includes loading the model. The response text was identical
across the measured runs. Raw UI record:
`D:\DevTools\Logs\m1-t5-live-run.json` (cold and warm) and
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
| Cold load + generation | 150 s | 200 ms | 366 | 409.9 ms | 373.9 / 415.8 MB | 48.4 / 2476.9 MB |
| Warm validation | 60 s | 200 ms | 149 | 404.3 ms | 420.3 / 428.0 MB | 2456.7 / 2456.7 MB |

Cold run: the Ollama baseline was sampled before the model was loaded, so its 48.4 MB
baseline is the server without a runner; the 2476.9 MB peak includes the `llama-server`
runner during load and generation. Warm run: the runner was already resident at
2456.7 MB. The app tree stayed within 373.9-428.0 MB across both windows.

The requested 200 ms interval was not achieved: each sample takes a CIM snapshot and a
tree walk, so the actual average was about 405-410 ms. The JSON records both values.
Records: `D:\DevTools\Logs\m1-ram-t5.json`, `D:\DevTools\Logs\m1-ram-t5-warm.json`.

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
- No GPU utilization percentage or per-process RSS breakdown was captured.
- Working-set sums double-count shared pages and are not exact physical RAM.
- Sampling is slower than requested because of CIM overhead; the actual average is
  reported instead of claiming 200 ms.
- The app and Ollama shared the machine with normal desktop processes.
- Live math correctness is not evaluated; the model text is untrusted content.
- The next authorized UI feature will render LaTeX delimiters with KaTeX; the raw
  measured response above must stay recorded as measured.

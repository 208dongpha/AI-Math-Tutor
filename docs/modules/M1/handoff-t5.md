# M1 handoff: T5 local inference performance

Date: 2026-12-14.
Developer and QA executor: DeepSeek V4.1 Flash 1017.
Coordinator and independent reviewer: Codex.
Branch: `main` (Owner-authorized M1 exception).
Commits: `e4f1bac` (thinking fix), `b273bbd` (RAM sampler), `b5559c8` (sampler
self-test and MiB unit), plus this documentation commit.
State: BUILD. Scoped T5 handoff for independent review; not M1 sign-off.

## T5 result

A real diagnostic ran through the existing Rust/Tauri path:
React -> `run_llm_diagnostic` -> `tutor_core::run_diagnostic` -> `OllamaClient` ->
`http://127.0.0.1:11434`, with the installed `qwen3.5:4b`.

Full record with host, versions, prompt, settings, model digest, timings, RAM and
limitations: [performance.md](performance.md).

Summary:

| Run | First text | Total | Output tokens | Tokens/second | Attempts |
| --- | --- | --- | --- | --- | --- |
| Cold, verified rerun | 35,233 ms | 42,180 ms | 74 | 10.70 | 1 |
| Warm, same session | 434 ms | 7,153 ms | 74 | 11.01 | 1 |
| Warm, earlier session | 328 ms | 7,076 ms | 74 | 10.97 | 1 |
| Warm validation A | 344 ms | 6,381 ms | 74 | 12.26 | 1 |
| Warm validation B | 286 ms | 6,683 ms | 74 | 11.57 | 1 |

Sampled working set, verified cold window: app tree 393.3 -> 451.4 MiB; Ollama tree
49.1 -> 2452.6 MiB (baseline before model load; peak includes `llama-server`, whose name
is present in the cold JSON). Warm window: app 420.3 -> 428.0 MiB; Ollama 2456.7 MiB
steady. Requested 200 ms sampling averaged about 405-430 ms because each sample takes a
CIM snapshot and tree walk.

Evidence:

- `docs/modules/M1/evidence/ui-live-result-960x640.png` (real result in the app).
- `D:\DevTools\Logs\m1-t5-cold-rerun-live.json` (verified cold and warm session).
- `D:\DevTools\Logs\m1-t5-live-run.json`, `m1-t5-live-run-warm.json` (earlier sessions).
- `D:\DevTools\Logs\m1-ram-t5-cold-rerun.json` (verified cold, runner named).
- `D:\DevTools\Logs\m1-ram-t5-warm.json`.
- `D:\DevTools\Logs\m1-ram-t5.json` (historical cold capture; pre-`b273bbd` sampler,
  preserved and not used for runner coverage).
- `D:\DevTools\Logs\m1-t5-cold-rerun-ps.log` (`50%/50% CPU/GPU`, context 4096, runner
  `llamacpp`).
- `D:\DevTools\Logs\M1-t5-gates-20261214.txt` and the correction gate log.

## Failure found and fixed

`ollama show qwen3.5:4b` reports the `thinking` capability with levels `false, true` and
default `true`. The original request spent the 256-token budget on thinking and returned
`done: true` with no visible content, which the adapter correctly rejects as a protocol
error. A direct Node probe (troubleshooting only, not acceptance evidence) reproduced it:
39,519 ms, 256 tokens, zero visible characters.

`e4f1bac` sends `think: false` after confirming the model advertises that level. The
mock server now captures request bodies, and
`chat_request_disables_thinking_and_keeps_fixed_options` asserts `think: false`,
`stream: true`, seed 42, temperature 0, `num_predict: 256` and the fixed prompt. The same
direct probe with `think: false` returned visible text in 8,414 ms. The raw measured app
output was not rewritten.

## T5-R01 correction

Codex review `review-t5.md` requested fresh cold-memory evidence. The original
`m1-ram-t5.json` was captured by the pre-`b273bbd` sampler, which recorded process names
only at the baseline sample; it lists only `ollama.exe` even though its peak includes the
runner. It is preserved unchanged as historical evidence and is no longer used to claim
runner coverage.

The verified cold rerun used the committed sampler at `b5559c8` and the adapter at
`e4f1bac`:

| Field | Verified value |
| --- | --- |
| Sampler window | 2026-12-14T05:24:37.451Z to 05:26:37.46Z (120.01 s) |
| Diagnostic session | 2026-12-14T05:24:44.178Z to 05:25:36.938Z, inside the window |
| Cold first text / total | 35,233 ms / 42,180 ms |
| Output tokens / rate | 74 / 10.70 tokens per second |
| App working set | 393.3 -> 451.4 MiB |
| Ollama working set | 49.1 -> 2452.6 MiB |
| Ollama process names | `llama-server.exe`, `ollama.exe` |
| Samples / actual cadence | 279 / 430.1 ms average (requested 200 ms) |

The warm action in the same session measured 434 ms first text, 7,153 ms total and
11.01 tokens per second. The sampler self-test
(`scripts\measure-m1-ram.ps1 -SelfTest`) now covers nested-root deduplication,
`llama-server` inclusion and names accumulated when the runner starts after baseline.

Reporting clarifications applied: the timing table labels capture-session start plus
action index instead of claiming per-action timestamps; memory figures are MiB because
PowerShell `1MB` is 1,048,576 bytes; the measurement remains mixed 50%/50% CPU/GPU and
CPU-only validation is NOT RUN.

## RAM sampler validation

`b273bbd` completes the existing script:

- Deduplicates process IDs during the tree walk, so nested roots cannot be counted twice.
- Requires `IntervalMs` and `DurationSeconds` to be positive (`ValidateRange`); a zero
  interval was rejected with exit 1 during validation.
- Includes the `llama-server.exe` runner (child of `ollama serve`) and excludes the tray
  process; observed names are accumulated across samples.
- Records requested interval, elapsed time, sample count and actual average interval, so
  the report does not claim 200 ms sampling.
- Uses working-set sums and states that shared pages are counted twice.

## Quality gates

All six AGENTS gates plus `npm test` exited 0 on 2026-12-14 after the T5-R01 correction.
Logs: `D:\DevTools\Logs\M1-t5-correction-gates-20261214.txt` (final) and
`D:\DevTools\Logs\M1-t5-gates-20261214.txt` (first T5 pass).

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo test --workspace` | PASS, 49 tests, 0 failed |
| `npm run lint` | PASS |
| `npm run typecheck` | PASS |
| `npm test` | PASS, 4 files, 31 tests |
| `npm run build` | PASS, Vite 7.3.8 |

## Documentation correction

The M1-UI-05 evidence table now records the submitted light-theme rail stroke as 2.6px
(dark 3px), matching the logs reviewed by Codex. Both exceed the 1.8px unselected stroke.
No product code changed for this correction.

## Next authorized UI feature (after T5 review)

The Owner added a math-typography requirement for the app; it is not part of T5 and must
be a separate feature commit before T6/T7:

- Use the spec-chosen KaTeX (verify the installed version/API from official docs), not
  custom Unicode substitutions and not a hand-written algebra parser.
- Render explicit LaTeX inline and block delimiters from model output while preserving the
  surrounding English prose. Prefer `\(...\)` and `\[...\]`; update the diagnostic prompt
  to ask for those delimiters and test the transported prompt.
- Treat model output as untrusted: no raw HTML, no `trust` commands, no external URLs and
  no automatic execution. Malformed or incomplete expressions fall back to readable text
  without crashing.
- Bound formula length and work so hostile or very long input cannot hang the UI.
- Emit accessible MathML alongside the visual rendering.
- Style for both black/white themes and small widths without clipping fractions or block
  formulas.
- Behavior tests: `x^2`, fractions, `\sqrt`, derivative notation, trig, mixed prose,
  malformed LaTeX and hostile input.
- Do not claim the renderer verifies mathematical correctness. Keep the raw measured T5
  output recorded as measured.

## Remaining M1 work

1. Codex reviews this T5 slice.
2. Math typography feature (separate commit and review).
3. T6 Windows PR CI; T7 English walkthrough; remaining failure-path QA.
4. Owner final acceptance. M1 is not DONE.

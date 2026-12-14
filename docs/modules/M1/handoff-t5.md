# M1 handoff: T5 local inference performance

Date: 2026-12-14.
Developer and QA executor: DeepSeek V4.1 Flash 1017.
Coordinator and independent reviewer: Codex.
Branch: `main` (Owner-authorized M1 exception).
Commits: `e4f1bac` (thinking fix), `b273bbd` (RAM sampler), plus this documentation commit.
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
| Cold (model unloaded) | 20,901 ms | 27,386 ms | 74 | 11.41 | 1 |
| Warm repeat | 328 ms | 7,076 ms | 74 | 10.97 | 1 |
| Warm validation A | 344 ms | 6,381 ms | 74 | 12.26 | 1 |
| Warm validation B | 286 ms | 6,683 ms | 74 | 11.57 | 1 |

Sampled working set, cold window: app tree 373.9 -> 415.8 MB; Ollama tree
48.4 -> 2476.9 MB (baseline before model load; peak includes `llama-server`). Warm window:
app 420.3 -> 428.0 MB; Ollama 2456.7 MB steady. Requested 200 ms sampling averaged about
405-410 ms because each sample takes a CIM snapshot and tree walk.

Evidence:

- `docs/modules/M1/evidence/ui-live-result-960x640.png` (real result in the app).
- `D:\DevTools\Logs\m1-t5-live-run.json`, `m1-t5-live-run-warm.json`.
- `D:\DevTools\Logs\m1-ram-t5.json`, `m1-ram-t5-warm.json`.
- `D:\DevTools\Logs\m1-t5-ollama-ps.log` (`50%/50% CPU/GPU`, context 4096, runner
  `llamacpp`).
- `D:\DevTools\Logs\M1-t5-gates-20261214.txt`.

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

All six AGENTS gates plus `npm test` exited 0 on 2026-12-14. Log:
`D:\DevTools\Logs\M1-t5-gates-20261214.txt`.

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

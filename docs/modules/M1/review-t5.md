# M1 T5 scoped review

Date: 2026-12-14.
Reviewer: Codex.
Scope: `e4f1bac`, `b273bbd`, `410f4ad`, against `b5e51cf`.
Verdict: changes requested for cold-memory evidence; protocol fix and warm evidence accepted within the limits below. Not module sign-off.

## Accepted

- The adapter explicitly sends `think: false` with the unchanged token bound, seed and temperature. The new mock captures the request body and verifies these settings. The reviewer ran `cargo test -p tutor-core --test llm_mock`: 17 passed, including the new regression test.
- The final sampler walks Ollama roots to include `llama-server`, deduplicates process IDs and validates positive sampling parameters. It reports actual elapsed time and average cadence rather than claiming the requested 200ms cadence was achieved.
- The raw UI JSON contains successful cold/warm responses and timings consistent with performance.md. The throughput calculations agree with the recorded counts and durations. The raw text remains unmodified.
- Warm RAM JSON lists both `llama-server.exe` and `ollama.exe`, and its 149 samples and 60.24s elapsed agree with the reported 404.3ms average. CPU/GPU execution is explicitly disclosed; these are not CPU-only target measurements.
- `git diff --check b5e51cf..410f4ad` passed. The reviewer read the supplied gate log; the full six gates were not rerun during this scoped review.

## T5-R01 — Major — cold RAM record does not establish the claimed runner coverage

Evidence: `D:\DevTools\Logs\m1-ram-t5.json` reports only `ollama.exe` in `ollama.processNames`, although performance.md and handoff-t5.md say its cold peak includes `llama-server.exe`. The committed sampler accumulates names over every sampled process, so a sample containing that runner must add its name. The warm JSON does add it. A large working-set value alone does not resolve the provenance discrepancy.

Required: preserve the historical JSON as originally captured. Rerun the cold application diagnostic and simultaneous RAM sampling with the committed sampler, record the tested source commit and new capture paths, verify runner membership and timing-window overlap, and update the report to the newly verified values. If the old result used a different sampler revision, identify it explicitly instead of attributing it to the final script. Do not silently edit the old JSON to make it agree.

Regression verification: use a small synthetic process snapshot to exercise nested roots, runner inclusion and names accumulated when a runner appears after baseline. Do not rely solely on a manually invoked invalid-parameter check.

## Minor reporting clarifications

- The table's second-action timestamps are group start timestamps, not individually captured action start times. Label them as capture-session start / action index, or capture real per-action start times. Do not invent missing timestamps.
- PowerShell `1MB` is 1,048,576 bytes. Label these memory figures MiB in the report, or explicitly define the script's legacy MB field unit.
- CPU-only target validation remains NOT RUN; retaining the honest mixed CPU/GPU measurement is appropriate.

## Next step

DeepSeek resolves T5-R01 with new evidence and hands back for review. The Owner-authorized KaTeX feature follows T5 review, before T6/T7. The separate README/CI drafts and Owner files remain untouched by this review.

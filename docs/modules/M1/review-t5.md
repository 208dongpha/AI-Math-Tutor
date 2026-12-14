# M1 T5 scoped review

Date: 2026-12-14.
Reviewer: Codex.
Scope: `e4f1bac`, `b273bbd`, `410f4ad`, against `b5e51cf`.
Current verdict: **Accepted after correction at `b5559c8` / `fb4f902`. T5-R01 is closed.** Historical findings and their evidence remain below. Not module sign-off.

## Re-review of T5-R01, 2026-12-14

The reviewer inspected the correction diff and the new raw `m1-ram-t5-cold-rerun.json` and `m1-t5-cold-rerun-live.json` records. The RAM record names both the server and `llama-server.exe`; its 120.01-second window starting at 05:24:37.451Z contains the complete 05:24:44.178Z–05:25:36.938Z diagnostic capture session. Recorded byte values agree with the reported MiB values. The cold response reports 74 tokens, 35,233ms first content, 42,180ms total and 10.70 tokens/second. These are supplied live-run evidence, not a live run independently repeated by the reviewer.

The reviewer ran `scripts/measure-m1-ram.ps1 -SelfTest`: passed nested-root deduplication, runner inclusion and post-baseline name accumulation. The reviewer inspected these cases in the script and ran `git diff --check 410f4ad..fb4f902`: passed. The correction gate log reports the full gate; the reviewer did not repeat all six commands during this re-review.

The original cold record is retained as historical evidence and no longer used to establish runner coverage. Tables correctly identify capture-session start/action index and MiB; mixed CPU/GPU execution remains explicit, with CPU-only validation NOT RUN. No blocker or major remains in this T5 slice. Preserve these measurement records unchanged when the next feature changes the diagnostic prompt.

Next authorized task: KaTeX mathematical typography, followed by T6/T7 and remaining module QA. This scoped acceptance does not mark M1 DONE or provide Owner sign-off.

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

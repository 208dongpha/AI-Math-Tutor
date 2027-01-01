# M5 independent review

On 2027-01-01 Codex cleared M5 for Owner verification on main at product 1cfc1f8 with QA evidence 4711c3c. No open blocker or major remains. The earlier reviews and the [T6 re-review](review-t6.md) document the findings and fixes. The [QA report](test-report.md) records the offline walkthrough and the dates and scope of native testing. Independent Linux checks passed with 211 Rust and 117 frontend tests.

## Owner acceptance pending

On 2027-01-01 Kai chose Linux/WebKitGTK for M5 manual acceptance and retained Windows CI. This decision supersedes the Windows-only manual recheck in earlier M5 handoffs. Windows/WebView2 manual recheck remains NOT RUN. The change applies to M5 acceptance only.

Codex built the Linux desktop app with `cargo build --locked -p ai-math-tutor-desktop` at 3cc6c7e and confirmed that the AI Math Tutor window opened with a temporary TUTOR_DB_PATH. Owner verification is pending. Before signing off on main, verify the following on Linux and record the tested commit and results.

1. With Ollama stopped, confirm the Tutor loop still provides prepared hints. In Practice check all four exercises in both languages, including formatted math. Switch languages with a confirmed draft and verify the selection, answer and preview survive.
2. In Tutor switch both ways before submission. Check that the current answer survives and a new item starts empty.
3. With hint phrasing enabled and a delayed model response, switch languages during a first incorrect submission. Confirm the selected language, editable retry answer, feedback, one recorded attempt and cleared confirmation. Check that switching during restart and continue also leaves the latest language active.

Verify CI and complete the Owner walkthrough and sign-off before marking M5 DONE. M6 remains pending.

# M1 final module review

Date: 2026-12-14.
Reviewer: Codex.
Reviewed head: `857892e`; product/workflow baseline `9dd300b`; T7 docs `4ec9347`.
Verdict: **Changes requested. M1 is not DONE.**

## Evidence reviewed

Reviewed the final walkthrough, README, per-criterion/failure-path QA report, T7 handoff and accumulated scoped reviews. Walkthrough has all seven required sections and distinguishes M1 from future grading/practice/RAG modules. Reports preserve historical mixed CPU/GPU measurements, their earlier prompt and explicit NOT RUN items.

The reviewer directly queried GitHub REST: documentation runs `49226802499` at `4ec934765c841fc961f7ee3ca825e9fa6d665c22` and `49227659633` at `857892eff40ca4ab3877ace0afc43d87608fefa` both report completed/success. The workflow code run `49224451392` was independently verified in the T6 review. These CI results do not establish live CPU-only performance or Owner acceptance.

The reviewer inspected core configuration, database initialization/constraints and adapter endpoint validation. Earlier scoped reviews independently ran relevant Rust/frontend tests and sampler self-tests as recorded there; the complete gate and new native QA actions were not re-executed during this final review.

## M1-FINAL-01 — Major — loopback validator accepts external hostnames

Location: `crates/tutor-core/src/llm.rs`, `validate_base_url`.

`host.starts_with("127.")` is not an IP-address check. `OllamaClient::with_config` accepts `http://127.attacker.example:11434`, contradicting the public constructor's loopback-only contract. A caller using that accepted configuration can send prompts outside the machine. Conversely, the IPv6 loopback URL `http://[::1]:11434` is rejected by the string comparison.

The reviewer compiled a standalone constructor probe against the current built tutor-core library, without changing product files or making network requests. Actual output:

```text
http://127.attacker.example:11434 accepted=true
http://[::1]:11434 accepted=false
http://127.0.0.1:11434 accepted=true
```

Probe source: `D:\DevTools\Temp\m1-endpoint-review.rs`. Production desktop startup uses a fixed numeric loopback address, so this finding concerns the exposed configurable adapter boundary; it is not evidence of an actual data transmission.

Required: validate the parsed host as a numeric IP with `is_loopback()`, with an explicit exact localhost policy if retained. Correctly handle IPv6 URL syntax. Keep local mock-server ports working. Add constructor regression tests for prefixed external names, ordinary external hosts/IPs, valid IPv4/IPv6 loopbacks, credentials and disallowed schemes. No DNS or external requests are needed to test rejection. Review the client's proxy behavior so the local-only guarantee does not accidentally depend on inherited HTTP proxy settings.

## QA/report clarification

FP-03 is marked PASS for malformed/truncated streams, but the named tests cover truncated valid JSON and a valid JSON upstream error object; neither supplies a syntactically invalid JSON frame. Add the missing malformed-JSON regression from the approved plan and record the real result. Keep partial output from becoming a successful response and verify the no-retry policy for protocol errors.

## Documentation clarification

The CI correctly builds frontend dist before Rust. README/walkthrough list Rust gates first without explaining that clean checkouts need the frontend build first. Add that prerequisite/order so the verification instructions also work outside an already-built dev tree. No script that merely returns success is acceptable.

## Acceptance boundary

T5, mathematical typography and T6 scoped reviews remain accepted. T7 documentation structure is acceptable subject to the verification-order clarification. Resolve M1-FINAL-01 and the concrete QA gap, run gates and CI, update test-report/head evidence, then return for re-review. CPU-only measurements and complete screen-reader/OS keyboard traversal remain NOT RUN; do not relabel them based on this source review. Owner acceptance/sign-off has not been recorded.

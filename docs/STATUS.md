Module: M1
State: BUILD
Next actor: Architect and Reviewer (Codex), scoped review of the M1-UI-03 to M1-UI-05 fixes in 51db1da
Branch: main (Owner-authorized M1 exception; see AGENTS.md section 5)
Notes: Owner resumed on 2026-12-14. Commit 51db1da guards the browser runtime, removes nav hover frames and adds a non-color rail selection cue; handoff-ui0305-resumed.md records the tests and evidence. Stop for independent review before T5/T6/T7.

Handoff:
- Canonical spec: docs/spec/AI_TUTOR_SPEC.md, copied unchanged from the supplied root file.
- The design contains interfaces, data, errors, feature tasks, acceptance checks and risks.
- Tech Lead approval is saved in docs/modules/M1/design-approval.md. Developer owns product implementation; Codex coordinates file handoffs and independent review.
- Owner authorized establishing origin/main from commit 23fde57 on 2026-12-07. The documentation baseline was pushed; no force-push or history rewrite.

Limitations:
- Claude Opus 5.5 access failure no longer blocks BUILD: the Owner supplied Tech Lead approval directly.
- Rust/Cargo execute from D; Ollama is installed on D. vswhere reports Build Tools complete, QA confirmed cl.exe/SDK/no reboot, and a probe rustc compile succeeded.
- The Tauri/React scaffold is committed at 6c87376; generated Tauri schemas were untracked at 408ca63. Checkpoint validation is recorded in checkpoint-verification.md. These checks do not establish complete M1 acceptance.
- The previous provider quota interruption led to a saved checkpoint. On 2026-12-08 the Owner revoked the wait instruction and assigned DeepSeek both development and QA execution. Codex remains independent Reviewer; no additional AI agent is assigned.
- Ollama now runs with model storage confirmed on D; qwen3.5:4b is installed. No live inference or performance measurement has run.
- The Owner superseded the navy identity with a fully monochrome black-white palette. The current contract is docs/modules/M1/ui-design.md; the scoped handoff is handoff-2026-12-08-theme.md.
- Dark/Light themes, local persistence, OS default, pre-paint application, bundled Inter/Source Serif 4 fonts, cardless content, frameless status/label text and real command data were verified in the native WebView at 720x480, 960x640 and 1440x900. Evidence is in docs/modules/M1/evidence/ and the verify log D:\DevTools\Logs\m1-theme-verify.json.
- `cargo test --workspace` passed 48 tests and `npm test` passed 31 tests in 4 files; all six gates plus the frontend test command exited 0 on 2026-12-14. Log: D:\DevTools\Logs\M1-ui0305-gates-20261214.txt.
- Browser preview without the Tauri bridge renders the neutral shell and hides native window actions; evidence is docs/modules/M1/evidence/ui-browser-preview-960x640.png. Both themes show unboxed nav hover and a 3px selected rail stroke (1.8px otherwise).
- The screenshots show readiness only. No live model generation, tokens/second, first-content latency or sampled RAM has run.
- Windows UIA exposed the WebView but not inner content; keyboard traversal, focus order and screen-reader content were not manually verified.
- Live inference and performance evidence (T5), Windows PR CI (T6) and the English module walkthrough (T7) remain unfinished or NOT RUN.
- Tools/caches/models belong on D; the Owner permits mandatory Windows shared Build Tools/SDK components on C.
- Independent QA, independent review and Owner final acceptance are still required. main does not make M1 DONE.

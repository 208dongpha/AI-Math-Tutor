Module: M1
State: BUILD
Next actor: Developer and QA (DeepSeek), coordinated by Codex
Branch: main (Owner-authorized M1 exception; see AGENTS.md section 5)
Notes: T2 storage (af163be) and the navy T4 UI shell (1aaf672) are committed and verified. T3 LLM adapter and T4 Tauri command wiring remain; continue M1 with tests and independent Codex review.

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
- UI task: Owner approved a deep-navy multi-panel shell within M1 T4. Contract is in docs/modules/M1/ui-design.md; scoped shell review and evidence are in ui-handoff.md and build-report.md.
- T2 is committed at af163be with 24 passing Rust tests. The T4 shell is committed at 1aaf672 with 6 passing frontend tests. Native 720x480, 960x640 and 1440x900 captures are in docs/modules/M1/evidence/.
- Backend Tauri commands are not registered yet. The shell shows neutral CORE_UNAVAILABLE guidance, not a working Ollama diagnostic. No live inference or performance measurement has run.
- Windows UIA exposed the WebView but not inner content; inner accessibility was not manually verified.
- T2 failed formatting and test compilation before shelving. Its source, tests and lockfile changes are preserved in the committed patch and a verified local archive. Apply the patch only when resuming development; see checkpoint-handoff.md.
- Native desktop verification, LlmClient/Ollama adapter, diagnostic UI, benchmark, CI and Vietnamese module walkthrough remain unfinished or NOT RUN.
- Tools/caches/models belong on D; the Owner permits mandatory Windows shared Build Tools/SDK components on C.
- Independent QA, independent review and Owner final acceptance are still required. main does not make M1 DONE.

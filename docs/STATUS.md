Module: M1
State: BUILD
Next actor: Codex, fix M1-NAV-01 inspector backdrop regression and add regression coverage for re-QA
Branch: main (Owner-authorized M1 exception; see AGENTS.md section 5)
Notes: Independent QA of d441593 (2026-12-17) passed all quality gates and verified CI run 49802174613, the single wide navigation, compact logo drawer click/selection/dismiss/layering, 44x38 window controls and reduced-motion duration collapse. No blocker was found, but QA reported one major finding (M1-NAV-01: at 960px the inspector backdrop starts at x=48, leaving a 48px sidebar strip undimmed and clickable) and one minor finding (M1-NAV-02: residual 220ms visibility delay under reduced motion); see handoff-ui-navigation.md. Owner sign-off remains outstanding; M1 is not DONE and no M2 has started.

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
- Ollama runs with model storage on D; qwen3.5:4b is installed. Live inference was measured on 2026-12-14 through the real Tauri command path; see performance.md and handoff-t5.md.
- The Owner superseded the navy identity with a fully monochrome black-white palette. The current contract is docs/modules/M1/ui-design.md; the scoped handoff is handoff-2026-12-08-theme.md.
- Dark/Light themes, local persistence, OS default, pre-paint application, bundled Inter/Source Serif 4 fonts, cardless content, frameless status/label text and real command data were verified in the native WebView at 720x480, 960x640 and 1440x900. Evidence is in docs/modules/M1/evidence/ and the verify log D:\DevTools\Logs\m1-theme-verify.json.
- `cargo test --workspace` passed 53 tests and `npm test` passed 58 tests in 6 files; all six gates plus the frontend test command and sampler self-test exited 0 on 2026-12-14. Final log: D:\DevTools\Logs\M1-final-fix-gates-20261214.txt.
- KaTeX 0.19.1 renders `\(...\)`/`\[...\]` and `$...$`/`$$...$$` with `trust:false`, escape-aware delimiters, bounded input, literal fallback and MathML. Evidence: docs/modules/M1/evidence/ui-math-dark-960x640.png, ui-math-light-960x640.png, ui-math-narrow-720x480.png and ui-math-long-inline-720x480.png.
- Verified cold T5 rerun: sampler window 05:24:37.451Z-05:26:37.46Z, diagnostic 05:24:44.178Z-05:25:36.938Z; cold first text 35,233 ms, total 42,180 ms, 74 tokens, 10.70 tok/s, 1 attempt; app 393.3->451.4 MiB, Ollama 49.1->2452.6 MiB including llama-server.exe.
- Browser preview without the Tauri bridge renders the neutral shell and hides native window actions; evidence is docs/modules/M1/evidence/ui-browser-preview-960x640.png. Both themes show unboxed nav hover; the selected rail stroke measured 3px dark and 2.6px light against 1.8px unselected (later recapture: 3px in both).
- The live result capture shows a real qwen3.5:4b response and measured metrics; raw output is recorded in D:\DevTools\Logs\m1-t5-live-run.json.
- Windows UIA exposed the WebView but not inner content; keyboard traversal, focus order and screen-reader content were not manually verified.
- KaTeX typography is accepted. Windows CI passed for code 9dd300b (run 49224451392), T7 docs 4ec9347 (run 49226802499) and final fix f0ca60c (run 49229348479). The English walkthrough, README, test report and failure-path QA are complete; CPU-only validation, full screen-reader traversal and Owner sign-off remain NOT RUN/outstanding. Historical T5 measurements used the earlier prompt and remain unchanged.
- Tools/caches/models belong on D; the Owner permits mandatory Windows shared Build Tools/SDK components on C.
- Independent QA, independent review and Owner final acceptance are still required. main does not make M1 DONE.

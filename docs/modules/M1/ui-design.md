# M1 UI design contract

Author: Codex, Architect and Reviewer.
Approved by: Owner, 2026-12-08.
Saved by: DeepSeek, Developer and QA executor.
Scope: M1 T4 visual direction. Diagnostics only; no later-module tutoring functionality.

The Owner chose the Cursor-like dark desktop direction with multiple tool panels. This
contract is recorded faithfully from the approved handoff before implementation.

## Contract

1. Responsive dark app shell: 48px activity rail, ~220px workspace sidebar, flexible central work area, ~280px right inspector, compact top header and bottom status bar; keep native OS window chrome. At 960px default hide/collapse right inspector into a real toggle; at 720px collapse sidebar while main remains usable, no horizontal overflow; test 720x480, 960x640, 1440x900.

2. Restrained charcoal tokens (#14161a/#1b1e24/#232731), readable off-white text, muted secondary text with sufficient contrast, restrained teal/blue accent, 1px borders, 4-8px corners, Segoe UI/system font. No gradients, giant rounded cards, fake file tree or developer/source-code explorer.

3. Vietnamese user-facing copy, product identity AI Math Tutor. Left navigation has real local view switches Tổng quan / Kiểm tra kết nối / Cài đặt (proper Vietnamese accents), clearly named icon controls, model selection for approved qwen3.5 models. Central view focused on model readiness and diagnostic result, right inspector shows model/database connection details and measured metrics when present. No invented study sessions, conversation history, learner scores, exercises, or fake chat responses; no chat composer that pretends later-module tutoring works.

4. Connect via Tauri invoke only using approved M1 commands once they exist; before backend completion render neutral Chưa kiểm tra/Chưa sẵn sàng, never fake green readiness. Refresh, model selection, diagnostic action have real behavior; pending/error/empty/success states, safe Vietnamese guidance, diagnostic output plain text and whitespace preserved. Show measured metrics only; absent values labeled unavailable.

5. Keyboard-visible focus, semantic buttons/nav/labels, selected state aria-current, collapsible panel aria-expanded, status live regions; no color-only meaning, no external fonts or new UI dependencies. Use small components only where it simplifies actual repeated structure.

6. Meaningful frontend tests for view/panel toggles and diagnostic loading/error/result behavior via mocked invoke; lint/typecheck/build and six gates before push. Capture actual rendered screenshots AND native desktop launch with Vite confirmed HTTP-ready before launch. Full T4 requires real backend boundary; shell can be an earlier focused UI commit with clearly honest not-yet-ready controls. Codex will independently review visuals/behavior; no self-approval. Report when first visible UI slice is ready via Herdr w3:p17.

## Owner refinement, 2026-12-08 (supersedes the charcoal palette in point 2)

- Must have its own visual identity; use deep navy blue, not a Cursor clone.
- Font like Claude Code, interpreted as a terminal-style monospace stack. Use installed Cascadia Code / Cascadia Mono / Consolas with a readable Vietnamese fallback; no font download or dependency.
- Suggested tokens: app `#080f1d`, sidebar `#0c1729`, panel `#102139`, elevated `#142b46`, border `#23415f`, primary text `#e7f0fa`, secondary `#a9bdd3`, restrained bright blue/cyan accent `#65baff`.
- Ensure contrast and focus states. Keep the compact tool-panel structure but create an original Tutor identity with a small mathematical line icon/mark and clean typographic hierarchy. No imitation Cursor branding, fake editor/file tree, gradients or giant hero.
- Owner wording also said "xanh dam and chat rieng"; recorded as deep navy plus a distinct Tutor identity. M1 still has no chat surface and must not add one.

All previous M1 behavior, honesty and accessibility requirements still apply.

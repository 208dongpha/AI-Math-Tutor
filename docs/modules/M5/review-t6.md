# M5 T6 independent review

Codex reviewed product 988f4f0 and evidence cff50ad on main. Return to BUILD before sign-off.

## M5-T6-R01 (major) — Practice still shows English

Select Vietnamese, open Practice and inspect direct-square (Owner screenshot 1). Expect a Vietnamese skill, title and prompt with formatted math. PracticeView.tsx lines 441 and 479–481 display the English catalog directly. listPracticeExercises sends no locale. Cover all four exercises, both languages and switching with a draft. Keep grading and stored snapshots canonical.

## M5-T6-R02 (major) — switching languages discards Tutor input

Type an answer in Tutor and switch languages before submitting. Expect the same draft on the same session, revision and item. TutorView.tsx lines 205–235 reload on language changes and unconditionally clear answers. The switch test checks translated text without entering a draft. Cover both directions and ensure a new item cannot inherit old answers.

## Evidence scope

Static review and QA evidence inspection only. The offline database record shows 23 attempts and 22 events including one unscored Unverified attempt. The full offline run predates localization. The later Tutor localization checks do not cover Practice or draft retention. Live Ollama demonstrated fallback only. Recheck both screens natively after regression tests and gates.

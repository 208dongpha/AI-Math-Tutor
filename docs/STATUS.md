Module: M4
State: BUILD
Next actor: DeepSeek, Developer, fix M4-T1-R01 and return for re-review
Branch: feat/m4-learner-model
Notes: T1 review found one major boundary leak: error templates serialize through the exercise-list Tauri command to React. Fix and re-review before T2. M4 is not DONE.

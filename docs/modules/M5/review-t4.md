# M5 T4 independent review

Codex reviewed 39361e4 and de93eff at fbac88d. All six local gates passed. Two major static findings require regression evidence before T5.

## M5-T4-R01 — major

In hints.rs, validate_phrased_hint accepts free prose when formula_tokens and expression_candidates find nothing. Supply a fake client with {"text":"The answer is four."} for limit-removable-hole or {"text":"Try 2×x."} for direct-square. The word and Unicode token evade the ASCII checks and disclose the answer. Expected prepared fallback. Also, substring membership cannot preserve a complete authored formula or its operator order.

Add failing delivery tests first. Constrain accepted phrasing to reviewed variants or equivalent bounded language with immutable authored math. Reject unrecognized responses conservatively. Cover changed formulas and a valid paraphrase. Preserve zero-call and retry guarantees.

## M5-T4-R02 — major

With Ollama disabled, submit two wrong answers on trig-sine-derivative. The prepared reminder gives cos(x), the exact requested result. The first question also names cosine. Similar direct answers appear on trig-cosine-derivative, exp-natural-derivative and log-natural-derivative in content/tutor.json. Fallback and resume expose the same content.

Review both hint levels across all items. Keep a guiding question then a useful rule cue without supplying the final answer. Add regressions for disabled, fallback and resumed delivery. Keep detailed worked examples in Reteach.

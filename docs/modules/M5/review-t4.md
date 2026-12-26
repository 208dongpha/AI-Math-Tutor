# M5 T4 independent review

Codex reviewed 39361e4 and de93eff at fbac88d. All six local gates passed. Two major static findings require regression evidence before T5.

## M5-T4-R01 — major

In hints.rs, validate_phrased_hint accepts free prose when formula_tokens and expression_candidates find nothing. Supply a fake client with {"text":"The answer is four."} for limit-removable-hole or {"text":"Try 2×x."} for direct-square. The word and Unicode token evade the ASCII checks and disclose the answer. Expected prepared fallback. Also, substring membership cannot preserve a complete authored formula or its operator order.

Add failing delivery tests first. Constrain accepted phrasing to reviewed variants or equivalent bounded language with immutable authored math. Reject unrecognized responses conservatively. Cover changed formulas and a valid paraphrase. Preserve zero-call and retry guarantees.

## M5-T4-R02 — major

With Ollama disabled, submit two wrong answers on trig-sine-derivative. The prepared reminder gives cos(x), the exact requested result. The first question also names cosine. Similar direct answers appear on trig-cosine-derivative, exp-natural-derivative and log-natural-derivative in content/tutor.json. Fallback and resume expose the same content.

Review both hint levels across all items. Keep a guiding question then a useful rule cue without supplying the final answer. Add regressions for disabled, fallback and resumed delivery. Keep detailed worked examples in Reteach.

## Re-review at 8ae4372

R02 closed after reviewing both levels across 24 items. R01 addresses the original word and Unicode disclosures but remains open for formula fidelity. Static findings against c732125 follow. Use fake delivery and require prepared fallback for each.

### R01 — derivative marks lost

For product-x-sin-x level two return {"text":"Product rule: (u*v) = u'*v + u*v."}. This removes both the left derivative and the final v prime. In hints.rs trim_prose_punctuation strips terminal apostrophes and is_expression_token excludes internal primes. Authored and altered spans therefore compare equal. Preserve complete authored math including primes and reject modifications. Cover loss of either mark separately.

### M5-T4-R03 — major, reversed instructions

For limit-infinity-rational level two prefix the authored reminder with "Do not " and lowercase "Divide". Both extra words are permitted and content coverage is unchanged. The resulting instruction contradicts the intended method. Require bounded reviewed sentence patterns or approved variants that preserve meaning and math. Keep a positive delivery case. Add failing regressions first and report evidence before T5.

## Re-review at 4637703

R01 prime cases and R03 negation cases closed at 3bb2728. All 18 focused hint tests passed independently.

### M5-T4-R04 — major, closed

Static finding in hints.rs. On limit-removable-hole level two return the exact prepared rule reminder followed by a space and [4]. The expected response is the original prepared hint. The brackets exclude this token from both formula spans and expression_candidates. prose_word_sequence discards every character in it. The unchanged anchors therefore permit an appended answer. Also check [19] on composition-evaluate-at-point.

Require complete input coverage. Reject added numeric material outside matched authored math even when attached to punctuation or prose. Use failing fake delivery regressions first, retain positive paraphrases and recheck all authored hints. Return evidence before T5.

## T4 approved at 96596cd

Codex reviewed a64b2f7 and the pre-fix failure at 8875eb5. The validator now rejects unaccounted numeric tokens. The delivery regression verifies exact prepared fallback for both affected items. All 19 hint tests and six local quality checks passed independently. Positive paraphrases remain covered. Live Ollama behavior and acceptance rates remain unmeasured. Proceed to T5.

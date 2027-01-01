# M6 T2 independent review

Codex reviewed a2b913f and handoff 4b8eeb2. Return to BUILD before T3. The synthetic PDF fixtures cover the blank physical page gap, graphics-only input, encryption and malformed input. The following cases need regression tests before fixes.

## M6-T2-R01 (major) • Windowing allocates beyond the intended budget

In readers.rs:231, window_sections materializes every chunk of a section before checking MAX_CHUNKS. In windowing.rs:72 each draft deep-copies its location, including the entire heading. The existing 5,001-character test checks the final error only.

Codex ran a standalone probe against tutor-core with a Markdown ATX heading containing 10,000 ASCII h characters and a body of 100,000 ASCII x characters. With the default 800/120 settings, 147 chunks owned 147 distinct heading buffers totaling 1,470,000 bytes. At 999,000 heading characters and 1,000,000 body characters the same logic would copy about 1.47 GB of headings even though both scalar count and chunk count are within limits. That larger case is an estimate. A high overlap can also exhaust memory before TooManyChunks is returned.

Enforce the remaining document budget while emitting nonblank windows. Stop on the first excess window before cloning or collecting it. Share repeated heading storage or provide an equivalent bounded representation without losing citation text. Use small deterministic tests for shared storage and early termination, including a partially consumed budget and whitespace-only windows. Carry this constraint forward to storage.

## M6-T2-R02 (major) • Source indentation is lost

In readers.rs:346–347 flush_section trims the entire joined body. A standalone probe with the following Markdown input returned "let x = 1;\n    let y = 2;" as the section text.

    # Code
        let x = 1;
        let y = 2;

The four leading spaces on the first code line disappeared. This changes Markdown structure and can alter the meaning of code in a source excerpt. Preserve indentation and meaningful trailing spaces on nonblank lines when removing surrounding blank lines. Cover Markdown and TXT through extraction and windowing, including blank-only sections, a tab and a Markdown hard break. Keep existing heading and fence behavior.

## M6-T2-R03 (minor) • Debug output exposes section text

The module comment promises content-free debug output. FileSnapshot redacts bytes but SourceSection derives Debug at readers.rs:76. The same probe printed the full excerpt and heading. No production log leak was observed. Redact sensitive fields and cover the guarantee with a sentinel test.

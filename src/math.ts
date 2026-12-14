/** Bounded splitting of prose and explicit LaTeX delimiters. No math parsing. */

export type MathSegment =
  | { kind: "text"; value: string }
  | { kind: "math"; display: boolean; value: string; raw: string };

export const MAX_MATH_INPUT_LENGTH = 20_000;
export const MAX_FORMULA_LENGTH = 2_000;
export const MAX_FORMULAS = 80;

type Delimiter = {
  open: string;
  close: string;
  display: boolean;
};

const DELIMITERS: ReadonlyArray<Delimiter> = [
  { open: "\\[", close: "\\]", display: true },
  { open: "\\(", close: "\\)", display: false },
  { open: "$$", close: "$$", display: true },
  { open: "$", close: "$", display: false },
];

/**
 * Splits text into prose and math segments.
 *
 * Oversized input, unmatched delimiters, empty formulas, too many formulas and
 * escaped dollar signs stay readable literal text. The result never contains raw
 * HTML; rendering is a separate, trusted KaTeX call with `trust: false`.
 */
export function splitMathText(input: string): MathSegment[] {
  if (input.length > MAX_MATH_INPUT_LENGTH) {
    return [{ kind: "text", value: input }];
  }

  const segments: MathSegment[] = [];
  let textStart = 0;
  let index = 0;
  let formulaCount = 0;

  const pushText = (end: number) => {
    if (end > textStart) {
      segments.push({ kind: "text", value: input.slice(textStart, end) });
    }
  };

  while (index < input.length) {
    if (input[index] === "\\" && input[index + 1] === "$") {
      index += 2;
      continue;
    }

    const delimiter = DELIMITERS.find((candidate) =>
      input.startsWith(candidate.open, index),
    );
    if (delimiter === undefined) {
      index += 1;
      continue;
    }

    const contentStart = index + delimiter.open.length;
    const closeIndex = input.indexOf(delimiter.close, contentStart);
    if (closeIndex === -1) {
      index = contentStart;
      continue;
    }

    const value = input.slice(contentStart, closeIndex);
    const raw = input.slice(index, closeIndex + delimiter.close.length);
    const tooLong = value.length > MAX_FORMULA_LENGTH;
    const tooMany = formulaCount >= MAX_FORMULAS;

    if (value.trim() === "" || tooLong || tooMany) {
      index = contentStart;
      continue;
    }

    pushText(index);
    segments.push({ kind: "math", display: delimiter.display, value, raw });
    formulaCount += 1;
    index = closeIndex + delimiter.close.length;
    textStart = index;
  }

  pushText(input.length);
  return segments;
}

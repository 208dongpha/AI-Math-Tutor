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

function isEscaped(input: string, index: number): boolean {
  let backslashes = 0;
  for (let cursor = index - 1; cursor >= 0 && input[cursor] === "\\"; cursor -= 1) {
    backslashes += 1;
  }
  return backslashes % 2 === 1;
}

function findClosingDelimiter(
  input: string,
  contentStart: number,
  close: string,
): number {
  let searchFrom = contentStart;
  while (searchFrom <= input.length - close.length) {
    const found = input.indexOf(close, searchFrom);
    if (found === -1) {
      return -1;
    }

    // The first character carries the escape parity for both `\)`/`\]`
    // and `$`/`$$`; the remaining characters are part of the same token.
    if (!isEscaped(input, found)) {
      return found;
    }
    searchFrom = found + 1;
  }
  return -1;
}

/**
 * Splits text into prose and math segments.
 *
 * Oversized input, unmatched delimiters, empty formulas, too many formulas and
 * escaped delimiters stay readable literal text. A rejected matched span is kept
 * whole, so its interior is not reparsed as independent math. The result never
 * contains raw HTML; rendering is a separate, trusted KaTeX call with `trust: false`.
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
    const delimiter = DELIMITERS.find(
      (candidate) =>
        input.startsWith(candidate.open, index) && !isEscaped(input, index),
    );
    if (delimiter === undefined) {
      index += 1;
      continue;
    }

    const contentStart = index + delimiter.open.length;
    const closeIndex = findClosingDelimiter(input, contentStart, delimiter.close);
    if (closeIndex === -1) {
      index = contentStart;
      continue;
    }

    const value = input.slice(contentStart, closeIndex);
    const raw = input.slice(index, closeIndex + delimiter.close.length);

    if (formulaCount >= MAX_FORMULAS) {
      break;
    }

    if (value.trim() === "" || value.length > MAX_FORMULA_LENGTH) {
      // Keep the rejected span whole; do not parse delimiters inside it.
      index = closeIndex + delimiter.close.length;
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

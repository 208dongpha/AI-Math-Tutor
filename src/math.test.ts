import { describe, expect, it } from "vitest";

import {
  MAX_FORMULA_LENGTH,
  MAX_FORMULAS,
  MAX_MATH_INPUT_LENGTH,
  splitMathText,
} from "./math";

describe("splitMathText", () => {
  it("keeps mixed prose with backslash-paren inline math", () => {
    const segments = splitMathText(
      "The derivative \\(x^2\\) is \\(2x\\) in this example.",
    );
    expect(segments.map((segment) => segment.kind)).toEqual([
      "text",
      "math",
      "text",
      "math",
      "text",
    ]);
    expect(segments[1]).toMatchObject({
      kind: "math",
      display: false,
      value: "x^2",
    });
    expect(segments[3]).toMatchObject({
      kind: "math",
      display: false,
      value: "2x",
    });
  });

  it("supports dollar inline and block delimiters", () => {
    const segments = splitMathText("Inline $x^2$ and block $$\\int_0^1 x\\,dx$$.");
    expect(segments[1]).toMatchObject({
      kind: "math",
      display: false,
      value: "x^2",
    });
    expect(segments[3]).toMatchObject({
      kind: "math",
      display: true,
      value: "\\int_0^1 x\\,dx",
    });
  });

  it("supports backslash-bracket display delimiters", () => {
    const segments = splitMathText("Before \\[\\frac{1}{2}\\] after.");
    expect(segments[1]).toMatchObject({
      kind: "math",
      display: true,
      value: "\\frac{1}{2}",
    });
  });

  it("keeps unmatched and empty delimiters as literal text", () => {
    expect(splitMathText("Unclosed \\(x^2 stays text")).toEqual([
      { kind: "text", value: "Unclosed \\(x^2 stays text" },
    ]);
    expect(splitMathText("Empty $$ stays text")).toEqual([
      { kind: "text", value: "Empty $$ stays text" },
    ]);
  });

  it("does not treat escaped dollars as math", () => {
    expect(splitMathText("Price \\$5 and \\$10")).toEqual([
      { kind: "text", value: "Price \\$5 and \\$10" },
    ]);
  });

  it("keeps escaped dollars inside inline dollar math", () => {
    const segments = splitMathText("Cost $\\text{Price \\$5}$ after.");
    expect(segments).toHaveLength(3);
    expect(segments[0]).toEqual({ kind: "text", value: "Cost " });
    expect(segments[1]).toMatchObject({
      kind: "math",
      display: false,
      value: "\\text{Price \\$5}",
    });
    expect(segments[2]).toEqual({ kind: "text", value: " after." });
  });

  it("keeps escaped dollars inside display dollar math", () => {
    const segments = splitMathText("Before $$\\text{Cost \\$5}$$ after.");
    expect(segments).toHaveLength(3);
    expect(segments[1]).toMatchObject({
      kind: "math",
      display: true,
      value: "\\text{Cost \\$5}",
    });
  });

  it("treats escaped backslash delimiters in prose as text", () => {
    expect(splitMathText("Cost \\\\(x^2\\\\) and \\\\[x\\\\] stay text")).toEqual([
      { kind: "text", value: "Cost \\\\(x^2\\\\) and \\\\[x\\\\] stay text" },
    ]);
  });

  it("keeps a rejected span whole and still parses a following formula", () => {
    const oversized = "x".repeat(MAX_FORMULA_LENGTH + 1);
    const segments = splitMathText(
      `Bad \\(${oversized}\\) then \\(x^2\\) after`,
    );
    const formulas = segments.filter((segment) => segment.kind === "math");
    expect(formulas).toHaveLength(1);
    expect(formulas[0]).toMatchObject({ value: "x^2" });
    expect(segments[0]).toMatchObject({
      kind: "text",
      value: `Bad \\(${oversized}\\) then `,
    });
  });

  it("does not reparse the interior of an empty rejected span", () => {
    const segments = splitMathText("Empty $$ then \\(x^2\\) after");
    const formulas = segments.filter((segment) => segment.kind === "math");
    expect(formulas).toHaveLength(1);
    expect(formulas[0]).toMatchObject({ value: "x^2" });
    expect(segments[0]).toMatchObject({
      kind: "text",
      value: "Empty $$ then ",
    });
  });

  it("keeps oversized formulas literal", () => {
    const formula = "x".repeat(MAX_FORMULA_LENGTH + 1);
    const segments = splitMathText(`Before \\(${formula}\\) after`);
    expect(segments.every((segment) => segment.kind === "text")).toBe(true);
  });

  it("keeps input above the bound literal", () => {
    const input = `\\(x^2\\) ${"a".repeat(MAX_MATH_INPUT_LENGTH)}`;
    expect(splitMathText(input)).toEqual([{ kind: "text", value: input }]);
  });

  it("caps the number of rendered formulas", () => {
    const input = Array.from(
      { length: MAX_FORMULAS + 2 },
      (_value, index) => `\\(x_${index}\\)`,
    ).join(" ");
    const segments = splitMathText(input);
    const formulas = segments.filter((segment) => segment.kind === "math");
    expect(formulas).toHaveLength(MAX_FORMULAS);
  });
});

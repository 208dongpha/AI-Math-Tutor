import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { MathText } from "./MathText";

describe("MathText", () => {
  it.each([
    ["power", "\\(x^2\\)"],
    ["fraction", "\\(\\frac{1}{2}\\)"],
    ["root", "\\(\\sqrt{x}\\)"],
    ["derivative", "\\(\\frac{dy}{dx}\\)"],
    ["trigonometry", "\\(\\sin x + \\cos x\\)"],
    ["sum", "\\[\\sum_{i=1}^{n} i\\]"],
    ["integral", "\\[\\int_0^1 x\\,dx\\]"],
  ])("renders %s with visual markup and MathML", (_name, formula) => {
    const { container } = render(
      <MathText text={`Before ${formula} after.`} />,
    );

    expect(container.querySelector(".katex")).not.toBeNull();
    expect(container.querySelector("math")).not.toBeNull();
    expect(container.textContent).toContain("Before");
    expect(container.textContent).toContain("after.");
  });

  it("uses a block wrapper for display math and an inline wrapper otherwise", () => {
    const { container } = render(
      <MathText text={"Inline \\(x^2\\) and display \\[x^2\\]."} />,
    );

    expect(container.querySelectorAll(".math-inline")).toHaveLength(1);
    expect(container.querySelectorAll(".math-block")).toHaveLength(1);
  });

  it("renders a dollar formula containing an escaped dollar", () => {
    const { container } = render(
      <MathText text={"Cost $\\text{Price \\$5}$ after."} />,
    );

    expect(container.querySelector(".katex")).not.toBeNull();
    expect(container.textContent).toContain("Cost");
    expect(container.textContent).toContain("after.");
  });

  it("falls back to readable literal text for malformed formulas", () => {
    const { container } = render(
      <MathText text={"Broken \\(\\frac{1}{\\) expression"} />,
    );

    expect(container.querySelector(".katex")).toBeNull();
    expect(container.textContent).toContain("\\frac{1}{");
    expect(container.textContent).toContain("expression");
  });

  it("does not inject hostile HTML from model text", () => {
    const { container } = render(
      <MathText
        text={
          "Plain <img src=x onerror=alert(1)> and \\(\\text{<script>alert(1)</script>}\\)"
        }
      />,
    );

    expect(container.querySelector("img")).toBeNull();
    expect(container.querySelector("script")).toBeNull();
    expect(container.textContent).toContain("<img src=x onerror=alert(1)>");
  });

  it("does not create external links from trust-sensitive commands", () => {
    const { container } = render(
      <MathText
        text={
          "Link \\(\\href{javascript:alert(1)}{click}\\) and \\(\\url{https://example.com}\\)"
        }
      />,
    );

    expect(container.querySelector("a")).toBeNull();
  });

  it("keeps a long input as readable text without rendering", () => {
    const { container } = render(
      <MathText text={`\\(x^2\\) ${"a".repeat(25_000)}`} />,
    );

    expect(container.querySelector(".katex")).toBeNull();
    expect(container.textContent).toContain("\\(x^2\\)");
  });
});

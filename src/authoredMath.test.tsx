import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

import { cleanup, render } from "@testing-library/react";
import katex from "katex";
import { afterEach, describe, expect, it } from "vitest";

import { formatAuthoredMath } from "./authoredMath";
import { MathText } from "./components/MathText";
import { splitMathText } from "./math";

type LocalizedItemContent = {
  title: string;
  prompt: string;
  hints: {
    guidingQuestion: string;
    ruleReminder: string;
  };
  workedExample: {
    title: string;
    prompt: string;
    steps: string[];
    answer: string;
  };
};

type TutorItemContent = LocalizedItemContent & {
  id: string;
  vi: LocalizedItemContent;
};

const tutorJsonPath = join(process.cwd(), "content", "tutor.json");
const tutorContent = JSON.parse(readFileSync(tutorJsonPath, "utf8")) as {
  items: TutorItemContent[];
};

function localizedTexts(content: LocalizedItemContent): string[] {
  return [
    content.title,
    content.prompt,
    content.hints.guidingQuestion,
    content.hints.ruleReminder,
    content.workedExample.title,
    content.workedExample.prompt,
    ...content.workedExample.steps,
    content.workedExample.answer,
  ];
}

function authoredTexts(item: TutorItemContent): string[] {
  return [...localizedTexts(item), ...localizedTexts(item.vi)];
}

function itemById(id: string): TutorItemContent {
  const item = tutorContent.items.find((candidate) => candidate.id === id);
  if (item === undefined) {
    throw new Error(`missing catalog item ${id}`);
  }
  return item;
}

afterEach(() => {
  cleanup();
});

describe("authored math formatting", () => {
  it("renders every authored catalog field into KaTeX-valid math", () => {
    expect(tutorContent.items).toHaveLength(24);
    let formattedFields = 0;
    let mathSegments = 0;
    for (const item of tutorContent.items) {
      for (const raw of authoredTexts(item)) {
        const formatted = formatAuthoredMath(raw);
        formattedFields += 1;
        for (const segment of splitMathText(formatted)) {
          if (segment.kind !== "math") {
            continue;
          }
          mathSegments += 1;
          expect(
            () =>
              katex.renderToString(segment.value, {
                output: "htmlAndMathml",
                throwOnError: true,
                strict: "ignore",
                trust: false,
                displayMode: segment.display,
              }),
            `${item.id}: ${raw}`,
          ).not.toThrow();
        }
        expect(formatted).not.toMatch(/\\\($/);
      }
    }
    expect(formattedFields).toBeGreaterThan(200);
    expect(mathSegments).toBeGreaterThan(180);
  });

  it("renders real algebra prompt, hints, worked steps and answer with KaTeX and MathML", () => {
    const item = itemById("algebra-expand-square");
    const renderedValues = [
      item.prompt,
      item.hints.guidingQuestion,
      item.hints.ruleReminder,
      item.workedExample.title,
      item.workedExample.prompt,
      ...item.workedExample.steps,
      item.workedExample.answer,
    ];
    for (const raw of renderedValues) {
      const text = formatAuthoredMath(raw);
      expect(text).toContain("\\(");
      const { container, unmount } = render(
        <div>
          <MathText text={text} />
        </div>,
      );
      expect(container.querySelector(".katex")).not.toBeNull();
      expect(container.querySelector("math")).not.toBeNull();
      expect(container.textContent).not.toContain("\\(");
      unmount();
    }
    expect(formatAuthoredMath(item.prompt)).toContain("x + 2");
    expect(formatAuthoredMath(item.workedExample.answer)).toContain(
      "10 \\cdot x",
    );
  });

  it("renders fractions and primes from real catalog content", () => {
    const factor = itemById("algebra-factor-difference");
    const product = itemById("product-x-sin-x");
    const fractionText = formatAuthoredMath(factor.prompt);
    expect(fractionText).toContain("\\frac{");
    const { container: fractionContainer, unmount: unmountFraction } = render(
      <MathText text={fractionText} />,
    );
    expect(fractionContainer.querySelector(".katex")).not.toBeNull();
    expect(fractionContainer.querySelector("math")).not.toBeNull();
    expect(fractionContainer.querySelector("mfrac")).not.toBeNull();
    unmountFraction();

    const primeRaw = product.hints.ruleReminder;
    const primeText = formatAuthoredMath(primeRaw);
    expect(primeText).toContain("u'");
    expect(primeText).toContain("v'");
    const { container: primeContainer, unmount: unmountPrime } = render(
      <MathText text={primeText} />,
    );
    expect(primeContainer.querySelector(".katex")).not.toBeNull();
    expect(primeContainer.querySelector("math")).not.toBeNull();
    expect(primeContainer.textContent).not.toContain("\\(");
    unmountPrime();
  });

  it("preserves Vietnamese prose boundaries while formatting authored math", () => {
    const algebra = itemById("algebra-expand-square");
    // Words such as "mot" begin with an ASCII letter followed by a diacritic;
    // they must not be split into accidental single-letter KaTeX variables.
    expect(formatAuthoredMath(algebra.vi.title)).toBe(algebra.vi.title);
    expect(formatAuthoredMath(algebra.vi.title)).not.toContain("\\(");
    const prompt = formatAuthoredMath(algebra.vi.prompt);
    expect(prompt).toContain("\\(");
    expect(prompt).toContain(algebra.vi.prompt.split(" ")[0]);
    expect(prompt).not.toContain("\\(" + algebra.vi.prompt[0] + "\\)");
    const hint = formatAuthoredMath(algebra.vi.hints.guidingQuestion);
    expect(hint).toContain("\\(");
    expect(hint).toContain(algebra.vi.hints.guidingQuestion.split(" ")[0]);
    const trig = itemById("trig-sine-derivative");
    const trigTitle = formatAuthoredMath(trig.vi.title);
    expect(trigTitle).not.toContain("\\(h\\)");
    expect(trigTitle).not.toContain("\\(c\\)");

    for (const item of tutorContent.items) {
      for (const raw of localizedTexts(item.vi)) {
        const formatted = formatAuthoredMath(raw);
        for (const segment of splitMathText(formatted)) {
          if (segment.kind !== "math") {
            continue;
          }
          expect(
            () =>
              katex.renderToString(segment.value, {
                output: "htmlAndMathml",
                throwOnError: true,
                strict: "ignore",
                trust: false,
                displayMode: segment.display,
              }),
            `${item.id} vi: ${raw}`,
          ).not.toThrow();
        }
        expect(formatted).not.toMatch(/\\\($/);
      }
    }
  });

  it("keeps private catalog data out of production frontend sources", () => {
    const productionFiles: string[] = [];
    const collect = (directory: string) => {
      for (const entry of readdirSync(directory)) {
        const fullPath = join(directory, entry);
        if (statSync(fullPath).isDirectory()) {
          if (fullPath.endsWith(`${join("src", "test")}`)) {
            continue;
          }
          collect(fullPath);
        } else if (
          /\.(ts|tsx)$/.test(entry) &&
          !/\.test\.(ts|tsx)$/.test(entry)
        ) {
          productionFiles.push(fullPath);
        }
      }
    };
    collect(join(process.cwd(), "src"));
    expect(productionFiles.length).toBeGreaterThan(10);
    for (const file of productionFiles) {
      const source = readFileSync(file, "utf8");
      expect(source, file).not.toMatch(/content[\\/]tutor\.json/);
      expect(source, file).not.toMatch(/content[\\/]derivatives\.json/);
    }
  });
});

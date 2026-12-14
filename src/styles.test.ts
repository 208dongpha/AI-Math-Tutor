import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

const css = readFileSync(join(process.cwd(), "src", "styles.css"), "utf8");

function declarationsFor(selector: string): string {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = css.match(new RegExp(`${escaped}\\s*\\{([^}]*)\\}`));
  if (match?.[1] === undefined) {
    throw new Error(`missing CSS rule for ${selector}`);
  }
  return match[1];
}

const frameProperties = [
  "border",
  "border-top",
  "border-right",
  "border-bottom",
  "border-left",
  "border-radius",
  "background",
  "box-shadow",
];

function expectNoFrame(selector: string) {
  const declarations = declarationsFor(selector);
  for (const property of frameProperties) {
    expect(declarations).not.toMatch(new RegExp(`(^|;)\\s*${property}\\s*:`));
  }
}

describe("cardless content layout", () => {
  it.each([".readiness-item", ".panel", ".diagnostic-output"])(
    "%s has no card frame",
    expectNoFrame,
  );

  it.each([
    '.nav-button[aria-current="page"]',
    '.rail__button[aria-current="page"]',
  ])("%s marks selection without a box", expectNoFrame);

  it.each([".nav-button:hover", ".rail__button:hover"])(
    "%s keeps hover unboxed",
    expectNoFrame,
  );

  it("gives the compact rail selection a non-color cue", () => {
    const declarations = declarationsFor(
      '.rail__button[aria-current="page"] svg',
    );
    expect(declarations).toMatch(/stroke-width\s*:/);
  });
});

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

describe("cardless content layout", () => {
  it.each([".readiness-item", ".panel", ".diagnostic-output"])(
    "%s has no card frame",
    (selector) => {
      const declarations = declarationsFor(selector);
      for (const property of [
        "border",
        "border-top",
        "border-right",
        "border-bottom",
        "border-left",
        "border-radius",
        "background",
        "box-shadow",
      ]) {
        expect(declarations).not.toMatch(
          new RegExp(`(^|;)\\s*${property}\\s*:`),
        );
      }
    },
  );
});

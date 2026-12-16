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
  ])("%s marks selection without a box", expectNoFrame);

  it("keeps sidebar navigation hover unboxed", () => {
    expectNoFrame(".nav-button:hover");
  });

  it("keeps one view navigation and uses the brand mark as the compact menu", () => {
    expect(css).toMatch(/grid-template-columns:\s*220px minmax\(0, 1fr\) 280px/);
    expect(css).toMatch(/\.rail\s*\{[^}]*display:\s*none/s);
    expect(css).toMatch(/\.rail__menu-toggle\s*\{[^}]*width:\s*36px/s);
    expect(css).toMatch(/grid-template-columns:\s*48px minmax\(0, 1fr\)/);
  });

  it("places the compact sidebar above its click-to-dismiss backdrop", () => {
    const mobile = css.slice(css.indexOf("@media (max-width: 720px)"));
    const sidebar = mobile.match(/\.sidebar\s*\{([^}]*)\}/)?.[1] ?? "";
    const backdrop = mobile.match(/\.backdrop--sidebar\s*\{([^}]*)\}/)?.[1] ?? "";
    expect(Number(sidebar.match(/z-index:\s*(\d+)/)?.[1])).toBeGreaterThan(
      Number(backdrop.match(/z-index:\s*(\d+)/)?.[1]),
    );
  });

  it("uses larger window-control targets and eased motion", () => {
    expect(declarationsFor(".window-control")).toMatch(/width:\s*44px/);
    expect(declarationsFor(".window-control")).toMatch(/height:\s*38px/);
    expect(css).toMatch(/transform 220ms cubic-bezier\(0\.22, 1, 0\.36, 1\)/);
    expect(css).toMatch(/@media \(prefers-reduced-motion: reduce\)/);
  });
});

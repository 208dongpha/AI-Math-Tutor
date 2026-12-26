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

function mediaBlock(query: string): string {
  const start = css.indexOf(`@media ${query}`);
  if (start === -1) {
    throw new Error(`missing media query ${query}`);
  }
  const open = css.indexOf("{", start);
  let depth = 0;
  for (let index = open; index < css.length; index += 1) {
    if (css[index] === "{") {
      depth += 1;
    } else if (css[index] === "}") {
      depth -= 1;
      if (depth === 0) {
        return css.slice(open + 1, index);
      }
    }
  }
  throw new Error(`unterminated media query ${query}`);
}

function leftInsetFor(selector: string): string | null {
  const declarations = declarationsFor(selector);
  const left = declarations.match(/(?:^|;)\s*left:\s*([^;]+);/)?.[1]?.trim();
  if (left !== undefined) {
    return left;
  }
  const inset = declarations.match(/(?:^|;)\s*inset:\s*([^;]+);/)?.[1]?.trim();
  if (inset === undefined) {
    return null;
  }
  const values = inset.split(/\s+/);
  if (values.length === 1) {
    return values[0] ?? null;
  }
  if (values.length === 2 || values.length === 3) {
    return values[1] ?? null;
  }
  return values.length === 4 ? (values[3] ?? null) : null;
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

  it("keeps the backdrop left offset only where the compact rail exists", () => {
    expect(leftInsetFor(".backdrop")).toBe("0");
    expect(mediaBlock("(max-width: 720px)")).toMatch(
      /\.backdrop\s*\{[^}]*\bleft:\s*48px/s,
    );
  });

  it("removes transition delays under reduced motion", () => {
    const reduced = mediaBlock("(prefers-reduced-motion: reduce)");
    expect(reduced).toMatch(/transition-duration:\s*0\.01ms\s*!important/);
    expect(reduced).toMatch(/transition-delay:\s*0s\s*!important/);
  });

  it("styles the Riptide chat-first conversation and future-RAG composer", () => {
    expect(declarationsFor(".chat-view")).toMatch(
      /grid-template-rows:\s*auto minmax\(0, 1fr\) auto/,
    );
    expect(declarationsFor(".chat-conversation")).toMatch(/overflow:\s*auto/);
    expect(declarationsFor(".chat-composer")).toMatch(
      /border:\s*1px solid var\(--border\)/,
    );
    expect(declarationsFor(".chat-message--user")).toMatch(
      /justify-self:\s*end/,
    );
    expect(declarationsFor(".chat-message--user")).toMatch(
      /background-image:\s*var\(--gradient-riptide-sidebar\)/,
    );
    expect(css).toMatch(/@keyframes chat-enter/);
    expect(css).not.toMatch(
      /\.chat-(conversation|composer)\s*\{[^}]*background-image/s,
    );
    const narrow = mediaBlock("(max-width: 720px)");
    expect(narrow).toMatch(/\.chat-message\s*\{[^}]*max-width:\s*92%/s);
    expect(narrow).toMatch(
      /\.chat-composer__footer\s*\{[^}]*flex-direction:\s*column/s,
    );
  });

  it("collapses the desktop sidebar into an icon rail while preserving the mobile drawer", () => {
    const desktop = mediaBlock("(min-width: 721px)");
    expect(desktop).toMatch(
      /\.app\[data-sidebar-collapsed="true"\] \.app__body\s*\{[^}]*grid-template-columns:\s*72px minmax\(0, 1fr\) 280px/s,
    );
    expect(desktop).toMatch(
      /\.app\[data-sidebar-collapsed="true"\] \.nav-button span\s*\{[^}]*display:\s*none/s,
    );
    expect(desktop).toMatch(
      /\.app\[data-sidebar-collapsed="true"\] \.sidebar__label[\s\S]*?position:\s*absolute/s,
    );
    expect(desktop).toMatch(
      /\.app\[data-sidebar-collapsed="true"\] \.nav-button\s*\{[^}]*justify-content:\s*center/s,
    );
    expect(mediaBlock("(max-width: 960px)")).toMatch(
      /\.app\[data-sidebar-collapsed="true"\] \.app__body\s*\{[^}]*grid-template-columns:\s*72px minmax\(0, 1fr\)/s,
    );
    const narrow = mediaBlock("(max-width: 720px)");
    expect(narrow).toMatch(
      /\.app\[data-sidebar-collapsed="true"\] \.app__body\s*\{[^}]*grid-template-columns:\s*48px minmax\(0, 1fr\)/s,
    );
    expect(narrow).toMatch(/\.sidebar__toggle\s*\{[^}]*display:\s*none/s);
    expect(narrow).toMatch(
      /\.sidebar\s*\{[^}]*transform:\s*translateX\(calc\(-100% - 48px\)\)/s,
    );
  });

  it("keeps collapse and chat motion restrained and honors reduced motion", () => {
    expect(declarationsFor(".sidebar__toggle")).toMatch(/transition:/);
    expect(css).toMatch(
      /grid-template-columns 200ms cubic-bezier\(0\.22, 1, 0\.36, 1\)/,
    );
    expect(css).toMatch(/animation:\s*chat-enter 180ms/);
    const reduced = mediaBlock("(prefers-reduced-motion: reduce)");
    expect(reduced).toMatch(/animation-duration:\s*0\.01ms\s*!important/);
    expect(reduced).toMatch(/transition-duration:\s*0\.01ms\s*!important/);
  });

  it("keeps Tutor reading surfaces free of gradients and stacks fields narrowly", () => {
    expect(css).toMatch(/\.tutor-view\s*\{[^}]*max-width:\s*900px/s);
    expect(css).not.toMatch(
      /\.tutor-(form|preview|result|exercise|hint|feedback|reteach|complete)[^{]*\{[^}]*background-image/s,
    );
    expect(css).toMatch(
      /\.tutor-feedback,[\s\S]*?scroll-margin-top:\s*16px/s,
    );
    expect(css).toMatch(
      /\.tutor-feedback[\s\S]*?border-left:\s*4px solid/s,
    );
    const narrow = mediaBlock("(max-width: 720px)");
    expect(narrow).toMatch(
      /\.tutor-fields\s*\{[^}]*grid-template-columns:\s*1fr/s,
    );
    expect(narrow).toMatch(
      /\.tutor-hint[^{]*\{[^}]*padding:\s*14px/s,
    );
    expect(narrow).toMatch(
      /\.tutor-reteach__steps\s*\{[^}]*padding-left:\s*1\.2rem/s,
    );
  });
});

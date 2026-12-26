import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

const css = readFileSync(join(process.cwd(), "src", "styles.css"), "utf8");

function tokenValue(block: string, name: string): string {
  const match = block.match(new RegExp(`${name}:\\s*([^;]+);`));
  if (match?.[1] === undefined) {
    throw new Error(`missing token ${name}`);
  }
  return match[1].trim();
}

function rootBlock(selector: string): string {
  const start = css.indexOf(`${selector} {`);
  if (start === -1) {
    throw new Error(`missing selector ${selector}`);
  }
  const open = css.indexOf("{", start);
  const close = css.indexOf("}", open);
  return css.slice(open + 1, close);
}

function luminance(hex: string): number {
  const normalized = hex.replace("#", "");
  const channels = [0, 2, 4].map(
    (offset) => parseInt(normalized.slice(offset, offset + 2), 16) / 255,
  );
  const linear = channels.map((channel) =>
    channel <= 0.04045
      ? channel / 12.92
      : ((channel + 0.055) / 1.055) ** 2.4,
  );
  const [red = 0, green = 0, blue = 0] = linear;
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

function contrast(first: string, second: string): number {
  const high = Math.max(luminance(first), luminance(second));
  const low = Math.min(luminance(first), luminance(second));
  return (high + 0.05) / (low + 0.05);
}

function resolve(block: string, name: string): string {
  let value = tokenValue(block, name);
  const reference = value.match(/^var\((--[a-z-]+)\)$/);
  if (reference?.[1] !== undefined) {
    value = tokenValue(block, reference[1]);
  }
  return value.toLowerCase();
}

describe("Riptide palette acceptance", () => {
  const dark = rootBlock(":root");
  const light = rootBlock(':root[data-theme="light"]');

  it("defines the approved Riptide dark tokens", () => {
    expect(tokenValue(dark, "--riptide-abyss").toLowerCase()).toBe("#050b16");
    expect(tokenValue(dark, "--riptide-surface").toLowerCase()).toBe("#0b1a2b");
    expect(tokenValue(dark, "--riptide-ocean").toLowerCase()).toBe("#38bdf8");
    expect(tokenValue(dark, "--riptide-cyan").toLowerCase()).toBe("#22d3ee");
    expect(tokenValue(dark, "--riptide-teal").toLowerCase()).toBe("#2dd4bf");
    expect(tokenValue(dark, "--riptide-text").toLowerCase()).toBe("#eef8ff");
    expect(resolve(dark, "--bg")).toBe("#050b16");
    expect(resolve(dark, "--surface")).toBe("#0b1a2b");
    expect(resolve(dark, "--text")).toBe("#eef8ff");
    expect(css).not.toMatch(/--dusk-/);
  });

  it("defines performance-friendly Riptide ocean blue, cyan and teal gradients", () => {
    for (const [name, block] of [
      ["dark", dark],
      ["light", light],
    ] as const) {
      const gradient = tokenValue(block, "--gradient-riptide").toLowerCase();
      expect(gradient, `${name} riptide gradient`).toContain("linear-gradient");
      expect(gradient, `${name} ocean blue`).toMatch(
        /#(0b4f7a|0e7490|0369a1|7dd3fc)/,
      );
      expect(gradient, `${name} cyan`).toMatch(/#(0891b2|22d3ee|67e8f9)/);
      expect(gradient, `${name} teal`).toMatch(
        /#(14b8a6|2dd4bf|5eead4|99f6e4)/,
      );
      expect(tokenValue(block, "--gradient-riptide-soft")).toContain(
        "radial-gradient",
      );
      expect(tokenValue(block, "--gradient-riptide-sidebar")).toContain(
        "linear-gradient",
      );
      expect(tokenValue(block, "--gradient-riptide-fade")).toContain(
        "linear-gradient",
      );
    }
    expect(css).not.toMatch(/backdrop-filter|filter:\s*blur/);
    expect(css).not.toMatch(/background-position[^;]*infinite/);
  });

  it("keeps both themes readable and interactive borders visible", () => {
    for (const [name, block] of [
      ["dark", dark],
      ["light", light],
    ] as const) {
      const background = resolve(block, "--bg");
      const surface = resolve(block, "--surface");
      const text = resolve(block, "--text");
      const muted = resolve(block, "--muted");
      const accent = resolve(block, "--accent");
      const accentHighlight = resolve(block, "--accent-highlight");
      const border = resolve(block, "--border");
      const onPrimary = resolve(block, "--on-primary");
      for (const foreground of [text, muted, accent, accentHighlight]) {
        expect(
          contrast(foreground, background),
          `${name} ${foreground} on ${background}`,
        ).toBeGreaterThanOrEqual(4.5);
        expect(
          contrast(foreground, surface),
          `${name} ${foreground} on ${surface}`,
        ).toBeGreaterThanOrEqual(4.5);
      }
      expect(
        contrast(border, surface),
        `${name} border on surface`,
      ).toBeGreaterThanOrEqual(3);
      expect(
        contrast(border, background),
        `${name} border on background`,
      ).toBeGreaterThanOrEqual(3);
      expect(
        contrast(onPrimary, resolve(block, "--primary-bg")),
        `${name} primary button`,
      ).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("uses shared Riptide tokens across Practice and Tutor surfaces in both themes", () => {
    expect(css).toMatch(
      /\.practice-exercise,\s*\.practice-form,\s*\.practice-preview,\s*\.practice-result\s*\{[^}]*background:\s*var\(--surface\)/s,
    );
    expect(css).toMatch(
      /\.tutor-hint,\s*\.tutor-feedback,\s*\.tutor-reteach,\s*\.tutor-complete\s*\{[^}]*background:\s*var\(--surface\)/s,
    );
    expect(css).toMatch(
      /\.practice-result--verified\s*\{[^}]*var\(--accent\)/s,
    );
    expect(css).toMatch(
      /\.tutor-feedback--incorrect\s*\{[^}]*var\(--accent-highlight\)/s,
    );
    expect(css).toMatch(
      /\.practice-result--incorrect\s*\{[^}]*var\(--accent-highlight\)/s,
    );
    for (const token of [
      "--gradient-riptide",
      "--gradient-riptide-soft",
      "--gradient-riptide-sidebar",
      "--gradient-riptide-fade",
    ]) {
      expect(tokenValue(light, token), `light ${token}`).toBeTruthy();
    }
  });

  it("applies Riptide gradients to shell, sidebar, chat and practice/tutor heroes without reading-surface starfields", () => {
    expect(css).toMatch(
      /\.app\s*\{[^}]*background-image:\s*var\(--gradient-riptide-soft\)/s,
    );
    expect(css).toMatch(
      /\.sidebar\s*\{[^}]*background-image:\s*var\(--gradient-riptide-sidebar\)/s,
    );
    expect(css).toMatch(
      /\.practice-hero::before\s*\{[^}]*background-image:\s*var\(--gradient-riptide\)/s,
    );
    expect(css).toMatch(
      /\.chat-welcome__mark,\s*\.chat-message__mark\s*\{[^}]*background-image:\s*var\(--gradient-riptide\)/s,
    );
    expect(css).not.toMatch(
      /\.practice-(form|preview|result|exercise)[^{]*\{[^}]*background-image/s,
    );
    expect(css).not.toMatch(/input[^{]*\{[^}]*background-image/s);
    expect(css).not.toMatch(/\.math-(text|block)[^{]*\{[^}]*background-image/s);
    expect(css).not.toMatch(/animation[^;]*(star|twinkle|gradient)/);
  });
});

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

describe("Dusk palette acceptance", () => {
  const dark = rootBlock(":root");
  const light = rootBlock(':root[data-theme="light"]');

  it("defines the approved Dusk dark tokens", () => {
    expect(tokenValue(dark, "--dusk-bg").toLowerCase()).toBe("#16112a");
    expect(tokenValue(dark, "--dusk-surface").toLowerCase()).toBe("#231b3f");
    expect(tokenValue(dark, "--dusk-primary").toLowerCase()).toBe("#9277ff");
    expect(tokenValue(dark, "--dusk-pink").toLowerCase()).toBe("#ff7eb8");
    expect(tokenValue(dark, "--dusk-text").toLowerCase()).toBe("#f4efff");
    expect(resolve(dark, "--bg")).toBe("#16112a");
    expect(resolve(dark, "--surface")).toBe("#231b3f");
    expect(resolve(dark, "--text")).toBe("#f4efff");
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
      const pink = resolve(block, "--accent-pink");
      const border = resolve(block, "--border");
      const onPrimary = resolve(block, "--on-primary");
      for (const foreground of [text, muted, accent, pink]) {
        expect(
          contrast(foreground, background),
          `${name} ${foreground} on ${background}`,
        ).toBeGreaterThanOrEqual(4.5);
        expect(
          contrast(foreground, surface),
          `${name} ${foreground} on ${surface}`,
        ).toBeGreaterThanOrEqual(4.5);
      }
      expect(contrast(border, surface), `${name} border on surface`).toBeGreaterThanOrEqual(3);
      expect(contrast(border, background), `${name} border on background`).toBeGreaterThanOrEqual(3);
      expect(
        contrast(onPrimary, resolve(block, "--primary-bg")),
        `${name} primary button`,
      ).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("keeps decorative starfield rules out of form and math reading surfaces", () => {
    expect(css).not.toMatch(/\.practice-(form|preview|result|exercise)[^{]*\{[^}]*background-image/s);
    expect(css).not.toMatch(/input[^{]*\{[^}]*background-image/s);
    expect(css).not.toMatch(/\.math-(text|block)[^{]*\{[^}]*background-image/s);
    expect(css).toMatch(/\.practice-hero::before\s*\{[^}]*background-image/s);
    expect(css).not.toMatch(/animation[^;]*(star|twinkle)/);
  });
});

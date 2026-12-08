import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";

import { THEME_STORAGE_KEY, resolveInitialTheme } from "./theme";

const indexHtml = readFileSync(join(process.cwd(), "index.html"), "utf8");
const prePaintScript =
  indexHtml.match(/<script>([\s\S]*?)<\/script>/)?.[1] ?? "";

function runPrePaintScript() {
  new Function(prePaintScript)();
}

function setOsPreference(prefersLight: boolean) {
  Object.defineProperty(window, "matchMedia", {
    configurable: true,
    writable: true,
    value: (query: string) =>
      ({
        matches: prefersLight && query.includes("prefers-color-scheme: light"),
        media: query,
        onchange: null,
        addListener: () => undefined,
        removeListener: () => undefined,
        addEventListener: () => undefined,
        removeEventListener: () => undefined,
        dispatchEvent: () => false,
      }) as unknown as MediaQueryList,
  });
}

function denyStorageReads() {
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
    throw new Error("storage is blocked");
  });
}

afterEach(() => {
  vi.restoreAllMocks();
  window.localStorage.clear();
  delete document.documentElement.dataset.theme;
  Reflect.deleteProperty(window, "matchMedia");
});

describe("pre-paint theme script", () => {
  it("is present in index.html", () => {
    expect(prePaintScript).toContain("prefers-color-scheme");
    expect(prePaintScript).toContain(THEME_STORAGE_KEY);
  });

  it("keeps the saved choice even when the OS prefers the other theme", () => {
    setOsPreference(true);
    window.localStorage.setItem(THEME_STORAGE_KEY, "dark");
    runPrePaintScript();
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("uses the OS light preference when storage reads throw", () => {
    setOsPreference(true);
    denyStorageReads();
    runPrePaintScript();
    expect(document.documentElement.dataset.theme).toBe("light");
  });

  it("uses dark when storage reads throw and the OS has no light preference", () => {
    setOsPreference(false);
    denyStorageReads();
    runPrePaintScript();
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("falls back to dark when storage and matchMedia are unavailable", () => {
    Reflect.deleteProperty(window, "matchMedia");
    denyStorageReads();
    runPrePaintScript();
    expect(document.documentElement.dataset.theme).toBe("dark");
  });
});

describe("resolveInitialTheme", () => {
  it("still follows OS light when storage reads throw", () => {
    setOsPreference(true);
    denyStorageReads();
    expect(resolveInitialTheme()).toBe("light");
  });

  it("prefers a saved value over the OS preference", () => {
    setOsPreference(false);
    window.localStorage.setItem(THEME_STORAGE_KEY, "light");
    expect(resolveInitialTheme()).toBe("light");
  });
});

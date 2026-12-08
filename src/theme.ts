export type Theme = "dark" | "light";

export const THEME_STORAGE_KEY = "ai-math-tutor.theme";

export const THEMES: ReadonlyArray<{ id: Theme; label: string }> = [
  { id: "dark", label: "Dark" },
  { id: "light", label: "Light" },
];

function isTheme(value: unknown): value is Theme {
  return value === "dark" || value === "light";
}

function prefersLight(): boolean {
  return (
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-color-scheme: light)").matches
  );
}

/** Reads the saved choice, then falls back to the operating system preference. */
export function resolveInitialTheme(): Theme {
  try {
    const stored = window.localStorage.getItem(THEME_STORAGE_KEY);
    if (isTheme(stored)) {
      return stored;
    }
  } catch {
    // Storage can be disabled; the operating system preference still applies.
  }
  return prefersLight() ? "light" : "dark";
}

/** Applies the theme to the document root; CSS owns the actual tokens. */
export function applyTheme(theme: Theme): void {
  document.documentElement.dataset.theme = theme;
}

/** Persists an explicit choice; a failed write only loses persistence. */
export function persistTheme(theme: Theme): void {
  try {
    window.localStorage.setItem(THEME_STORAGE_KEY, theme);
  } catch {
    // Storage can be disabled; the session choice still applies.
  }
}

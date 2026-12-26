import { invoke } from "@tauri-apps/api/core";
import {
  cleanup,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App, { isSelectedModelInstalled } from "./App";
import type {
  DatabaseHealth,
  GenerationResult,
  OllamaStatus,
  PracticeExercise,
  TutorSessionSnapshot,
} from "./types";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const windowMock = vi.hoisted(() => ({
  minimize: vi.fn(() => Promise.resolve()),
  toggleMaximize: vi.fn(() => Promise.resolve()),
  close: vi.fn(() => Promise.resolve()),
  isMaximized: vi.fn(() => Promise.resolve(false)),
  onResized: vi.fn(() => Promise.resolve(() => undefined)),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => {
    if (!("__TAURI_INTERNALS__" in window)) {
      throw new Error(
        "Tauri window API is unavailable outside the desktop bridge",
      );
    }
    return windowMock;
  },
}));

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  Object.defineProperty(window, "__TAURI_INTERNALS__", {
    configurable: true,
    value: {},
  });
  windowMock.minimize.mockClear();
  windowMock.toggleMaximize.mockClear();
  windowMock.close.mockClear();
  windowMock.onResized.mockClear();
  windowMock.isMaximized.mockReset();
  windowMock.isMaximized.mockResolvedValue(false);
});

const healthyDatabase: DatabaseHealth = {
  schemaVersion: 1,
  journalMode: "wal",
  fts5: true,
};

const readyOllama: OllamaStatus = {
  reachable: true,
  supportedModels: ["qwen3.5:4b", "qwen3.5:9b"],
  installedModels: [
    {
      name: "qwen3.5:4b",
      digest: "d8b0f5e9760cd1682034f292d7ef72ec46f432149be0df7574bf2d6e92e38c04",
    },
  ],
  selectedModel: "qwen3.5:4b",
  selectedModelAvailable: true,
};

const successfulResult: GenerationResult = {
  text: "The derivative of x squared is 2x.",
  metrics: {
    outputTokens: 100,
    generationDurationNs: 2_000_000_000,
    tokensPerSecond: 50,
    firstTextMs: 0,
    totalMs: 1200,
    attempts: 1,
  },
};

const practiceExercise: PracticeExercise = {
  id: "direct-square",
  conceptId: "power-rule",
  conceptName: "Power rule",
  title: "Derivative of x squared",
  prompt: "Find the derivative of f(x) = x^2.",
  inputForm: "direct",
  function: "x^2",
  functionDisplay: "x ^ 2",
  variable: "x",
  outerVariable: null,
  interval: { lower: -1.0, upper: 1.0 },
  seed: 42,
  allowedFunctions: ["sqrt", "sin", "cos", "tan", "exp", "ln"],
};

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

function mockFoundation(
  database: DatabaseHealth | Error = healthyDatabase,
  ollama: OllamaStatus | Error = readyOllama,
) {
  invokeMock.mockImplementation((command: string) => {
    if (command === "get_database_health") {
      return database instanceof Error
        ? Promise.reject(database)
        : Promise.resolve(database);
    }
    if (command === "get_ollama_status") {
      return ollama instanceof Error
        ? Promise.reject(ollama)
        : Promise.resolve(ollama);
    }
    return Promise.reject(new Error(`unexpected command: ${command}`));
  });
}

describe("App shell", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    mockFoundation();
  });

  afterEach(() => {
    cleanup();
  });

  it("switches between the three local views and marks the selected one", async () => {
    const user = userEvent.setup();
    render(<App />);

    expect(await screen.findByText("Ready")).toBeInTheDocument();

    const sidebar = screen.getByRole("complementary", {
      name: "Workspace",
    });
    const connectionButton = within(sidebar).getByRole("button", {
      name: "Connection check",
    });

    await user.click(connectionButton);

    expect(
      screen.getByRole("heading", { name: "Connection check" }),
    ).toBeInTheDocument();
    expect(connectionButton).toHaveAttribute("aria-current", "page");

    await user.click(
      within(sidebar).getByRole("button", { name: "Settings" }),
    );

    expect(
      screen.getByRole("heading", { name: "Settings" }),
    ).toBeInTheDocument();
  });

  it("renders the overall status as text without a decorative dot", async () => {
    render(<App />);

    const status = await screen.findByRole("status");
    expect(status).toHaveTextContent("Ready");
    expect(status.querySelector(".status-pill__dot")).toBeNull();
  });

  it("toggles the inspector and sidebar with aria-expanded", async () => {
    const user = userEvent.setup();
    render(<App />);

    const inspectorToggle = screen.getByRole("button", {
      name: "Information panel",
    });
    expect(inspectorToggle).toHaveAttribute("aria-expanded", "false");

    await user.click(inspectorToggle);
    expect(inspectorToggle).toHaveAttribute("aria-expanded", "true");

    const menuToggle = screen.getByRole("button", { name: "Open navigation" });
    expect(menuToggle).toHaveAttribute("aria-expanded", "false");

    await user.click(menuToggle);
    expect(menuToggle).toHaveAttribute("aria-expanded", "true");
  });

  it("opens compact navigation from the logo and selects a view", async () => {
    const user = userEvent.setup();
    render(<App />);

    const menuToggle = screen.getByRole("button", { name: "Open navigation" });
    await user.click(menuToggle);
    expect(menuToggle).toHaveAttribute("aria-expanded", "true");

    const sidebar = screen.getByRole("complementary", { name: "Workspace" });
    const connectionButton = within(sidebar).getByRole("button", {
      name: "Connection check",
    });
    await user.click(connectionButton);

    expect(
      screen.getByRole("heading", { name: "Connection check" }),
    ).toBeInTheDocument();
    expect(connectionButton).toHaveAttribute("aria-current", "page");
    expect(menuToggle).toHaveAttribute("aria-expanded", "false");
  });

  it("renders one labeled view navigation instead of duplicate icon links", () => {
    render(<App />);

    expect(
      screen.getByRole("navigation", { name: "Workspace views" }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("navigation", { name: "Quick navigation" }),
    ).toBeNull();
    expect(
      screen.getByRole("button", { name: "Open navigation" }),
    ).toBeInTheDocument();
    expect(
      within(
        screen.getByRole("navigation", { name: "Workspace views" }),
      ).getByRole("button", { name: "Practice" }),
    ).toBeInTheDocument();
  });

  it("opens the Practice view from the workspace navigation", async () => {
    const user = userEvent.setup();
    invokeMock.mockImplementation((command: string) => {
      if (command === "get_database_health") {
        return Promise.resolve(healthyDatabase) as never;
      }
      if (command === "get_ollama_status") {
        return Promise.resolve(readyOllama) as never;
      }
      if (command === "list_practice_exercises") {
        return Promise.resolve([practiceExercise]) as never;
      }
      return Promise.reject(new Error(`unexpected command: ${command}`)) as never;
    });

    render(<App />);
    expect(await screen.findByText("Ready")).toBeInTheDocument();

    const sidebar = screen.getByRole("complementary", {
      name: "Workspace",
    });
    await user.click(
      within(sidebar).getByRole("button", { name: "Practice" }),
    );

    expect(
      await screen.findByRole("heading", { name: "Practice" }),
    ).toBeInTheDocument();
    expect(await screen.findByText("Derivative of x squared")).toBeInTheDocument();
    expect(
      within(sidebar).getByRole("button", { name: "Practice" }),
    ).toHaveAttribute("aria-current", "page");
  });

  it("opens Tutor alongside Practice from the workspace navigation", async () => {
    const user = userEvent.setup();
    const tutorSnapshot: TutorSessionSnapshot = {
      sessionId: 1,
      revision: 1,
      contentVersion: 1,
      phase: "present",
      conceptId: "algebraic-manipulation",
      item: {
        id: "algebra-expand-square",
        conceptId: "algebraic-manipulation",
        conceptName: "Algebraic manipulation",
        title: "Expand a binomial square",
        prompt: "Simplify (x + 2)^2.",
        answerFields: ["answer"],
      },
      hintLevel: 0,
      wrongCount: 0,
      probeCount: 0,
      activeProbe: null,
      hint: null,
      reteach: null,
    };
    invokeMock.mockImplementation((command: string) => {
      if (command === "get_database_health") {
        return Promise.resolve(healthyDatabase) as never;
      }
      if (command === "get_ollama_status") {
        return Promise.resolve(readyOllama) as never;
      }
      if (command === "list_practice_exercises") {
        return Promise.resolve([practiceExercise]) as never;
      }
      if (command === "start_or_resume_tutor") {
        return Promise.resolve(tutorSnapshot) as never;
      }
      return Promise.reject(new Error(`unexpected command: ${command}`)) as never;
    });

    render(<App />);
    expect(await screen.findByText("Ready")).toBeInTheDocument();
    const sidebar = screen.getByRole("complementary", {
      name: "Workspace",
    });
    expect(
      within(sidebar).getByRole("button", { name: "Practice" }),
    ).toBeInTheDocument();
    await user.selectOptions(within(sidebar).getByLabelText("Model"), "qwen3.5:9b");
    await user.click(
      within(sidebar).getByRole("button", { name: "Tutor" }),
    );

    expect(
      await screen.findByRole("heading", { name: "Tutor" }),
    ).toBeInTheDocument();
    expect(
      await screen.findByRole("heading", { name: "Expand a binomial square" }),
    ).toBeInTheDocument();
    expect(
      within(sidebar).getByRole("button", { name: "Tutor" }),
    ).toHaveAttribute("aria-current", "page");
    const phraseToggle = screen.getByRole("checkbox", {
      name: "Use local Ollama to phrase hints",
    });
    expect(phraseToggle).not.toBeChecked();
    expect(screen.getByText(/selected model \(qwen3\.5:9b\)/)).toBeInTheDocument();
    await user.click(phraseToggle);
    expect(phraseToggle).toBeChecked();

    await user.click(
      within(sidebar).getByRole("button", { name: "Practice" }),
    );
    expect(
      await screen.findByRole("heading", { name: "Practice" }),
    ).toBeInTheDocument();
    expect(await screen.findByText("Derivative of x squared")).toBeInTheDocument();
  });

  it("shows a loading state, then the measured diagnostic result", async () => {
    const user = userEvent.setup();
    let resolveDiagnostic: (value: GenerationResult) => void = () => undefined;
    invokeMock.mockImplementation((command: string) => {
      if (command === "get_database_health") {
        return Promise.resolve(healthyDatabase);
      }
      if (command === "get_ollama_status") {
        return Promise.resolve(readyOllama);
      }
      if (command === "run_llm_diagnostic") {
        return new Promise<GenerationResult>((resolve) => {
          resolveDiagnostic = resolve;
        });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    render(<App />);
    expect(await screen.findByText("Ready")).toBeInTheDocument();

    const runButton = screen.getByRole("button", {
      name: "Run diagnostic",
    });
    await user.click(runButton);

    expect(
      screen.getByRole("button", { name: "Running diagnostic" }),
    ).toBeDisabled();
    expect(screen.getByText("Waiting for Ollama to respond…")).toBeInTheDocument();

    resolveDiagnostic(successfulResult);

    const output = await screen.findByText(
      "The derivative of x squared is 2x.",
    );
    const result = output.closest(".diagnostic-result");
    if (!(result instanceof HTMLElement)) {
      throw new Error("diagnostic result container is missing");
    }

    expect(within(result).getByText("50 tokens/second")).toBeInTheDocument();
    expect(within(result).getByText("0 ms")).toBeInTheDocument();
    expect(within(result).getByText("1,200 ms")).toBeInTheDocument();
  });

  it("renders diagnostic math through KaTeX with MathML", async () => {
    const user = userEvent.setup();
    invokeMock.mockImplementation((command: string) => {
      if (command === "get_database_health") {
        return Promise.resolve(healthyDatabase);
      }
      if (command === "get_ollama_status") {
        return Promise.resolve(readyOllama);
      }
      if (command === "run_llm_diagnostic") {
        return Promise.resolve({
          ...successfulResult,
          text: "The derivative \\(x^2\\) is \\(2x\\).",
        });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    render(<App />);
    expect(await screen.findByText("Ready")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Run diagnostic" }));

    await waitFor(() => {
      const output = document.querySelector(".diagnostic-output");
      expect(output?.querySelector(".katex")).not.toBeNull();
      expect(output?.querySelector("math")).not.toBeNull();
      expect(output?.textContent).toContain("The derivative");
    });
  });

  it("maps a diagnostic error to safe English guidance", async () => {
    const user = userEvent.setup();
    invokeMock.mockImplementation((command: string) => {
      if (command === "get_database_health") {
        return Promise.resolve(healthyDatabase);
      }
      if (command === "get_ollama_status") {
        return Promise.resolve(readyOllama);
      }
      if (command === "run_llm_diagnostic") {
        return Promise.reject({
          code: "OLLAMA_UNAVAILABLE",
          message: "raw upstream body that must not be displayed",
        });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    render(<App />);
    expect(await screen.findByText("Ready")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Run diagnostic" }));

    expect(
      await screen.findByText(/Ollama is not reachable/),
    ).toBeInTheDocument();
    expect(screen.getByText("Code: OLLAMA_UNAVAILABLE")).toBeInTheDocument();
    expect(
      screen.queryByText("raw upstream body that must not be displayed"),
    ).not.toBeInTheDocument();
  });

  it("shows a neutral core-not-ready state when Tauri commands are missing", async () => {
    const user = userEvent.setup();
    invokeMock.mockImplementation((command: string) =>
      Promise.reject(`Command ${command} not found`),
    );

    render(<App />);

    expect(
      (await screen.findAllByText("Not ready")).length,
    ).toBeGreaterThanOrEqual(3);
    expect(screen.queryByText("Error")).not.toBeInTheDocument();
    expect(screen.queryByText("Not connected")).not.toBeInTheDocument();

    const sidebar = screen.getByRole("complementary", {
      name: "Workspace",
    });
    await user.click(
      within(sidebar).getByRole("button", { name: "Connection check" }),
    );

    expect(await screen.findAllByText("Core is not ready")).toHaveLength(2);
    expect(
      screen.getAllByText(/This is not a database or Ollama failure/),
    ).toHaveLength(2);
  });

  it("only accepts an exact installed model name", async () => {
    expect(
      isSelectedModelInstalled([{ name: "qwen3.5:4b" }], "qwen3.5:4b"),
    ).toBe(true);
    expect(
      isSelectedModelInstalled([{ name: "qwen3.5:4b:latest" }], "qwen3.5:4b"),
    ).toBe(false);

    invokeMock.mockImplementation((command: string) => {
      if (command === "get_database_health") {
        return Promise.resolve(healthyDatabase);
      }
      if (command === "get_ollama_status") {
        return Promise.resolve({
          ...readyOllama,
          installedModels: [{ name: "qwen3.5:4b:latest", digest: "other" }],
          selectedModelAvailable: true,
        });
      }
      return Promise.reject(new Error(`unexpected command: ${command}`));
    });

    render(<App />);
    expect(
      await screen.findByRole("button", { name: "Run diagnostic" }),
    ).toBeDisabled();
    expect(
      screen.getByText(/not in the installed model list/),
    ).toBeInTheDocument();
  });

  it("wires the integrated titlebar controls to the native window", async () => {
    const user = userEvent.setup();
    render(<App />);

    const minimize = screen.getByRole("button", { name: "Minimize window" });
    const maximize = screen.getByRole("button", { name: "Maximize window" });
    const close = screen.getByRole("button", { name: "Close window" });

    expect(minimize.querySelector("svg")).toHaveAttribute("width", "14");
    expect(maximize.querySelector("svg")).toHaveAttribute("width", "14");
    expect(close.querySelector("svg")).toHaveAttribute("width", "14");

    await user.click(minimize);
    expect(windowMock.minimize).toHaveBeenCalledTimes(1);

    await user.click(maximize);
    expect(windowMock.toggleMaximize).toHaveBeenCalledTimes(1);

    await user.click(close);
    expect(windowMock.close).toHaveBeenCalledTimes(1);
  });

  it("shows a restore control while the window is maximized", async () => {
    const user = userEvent.setup();
    windowMock.isMaximized.mockResolvedValue(true);

    render(<App />);

    const restore = await screen.findByRole("button", {
      name: "Restore window",
    });
    await user.click(restore);

    expect(windowMock.toggleMaximize).toHaveBeenCalledTimes(1);
  });

  it("makes the topbar a drag region", async () => {
    render(<App />);
    const topbar = document.querySelector(".topbar");
    expect(topbar?.getAttribute("data-tauri-drag-region")).toBe("");
    expect(
      screen
        .getByRole("button", { name: "Close window" })
        .hasAttribute("data-tauri-drag-region"),
    ).toBe(false);
  });

  it("renders without the Tauri bridge and hides native window actions", async () => {
    Reflect.deleteProperty(window, "__TAURI_INTERNALS__");
    render(<App />);

    expect(
      await screen.findByRole("heading", { name: "Overview" }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Minimize window" }),
    ).toBeNull();
    expect(windowMock.isMaximized).not.toHaveBeenCalled();
  });
});

describe("Theme", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    mockFoundation();
    window.localStorage.clear();
    delete document.documentElement.dataset.theme;
  });

  afterEach(() => {
    cleanup();
    Reflect.deleteProperty(window, "matchMedia");
  });

  it("follows the operating system light preference when nothing is stored", async () => {
    setOsPreference(true);
    render(<App />);

    expect(await screen.findByText("Ready")).toBeInTheDocument();
    expect(document.documentElement.dataset.theme).toBe("light");

    const sidebar = screen.getByRole("complementary", { name: "Workspace" });
    await userEvent
      .setup()
      .click(within(sidebar).getByRole("button", { name: "Settings" }));

    const themeGroup = screen.getByRole("group", { name: "Theme" });
    expect(
      within(themeGroup).getByRole("button", { name: "Light" }),
    ).toHaveAttribute("aria-pressed", "true");
  });

  it("uses the dark theme when the system preference is unavailable", async () => {
    Reflect.deleteProperty(window, "matchMedia");
    render(<App />);

    expect(await screen.findByText("Ready")).toBeInTheDocument();
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("prefers a saved choice over the operating system preference", async () => {
    window.localStorage.setItem("ai-math-tutor.theme", "dark");
    setOsPreference(true);
    render(<App />);

    expect(await screen.findByText("Ready")).toBeInTheDocument();
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("applies and persists an explicit theme selection", async () => {
    const user = userEvent.setup();
    setOsPreference(false);
    render(<App />);
    expect(await screen.findByText("Ready")).toBeInTheDocument();
    expect(document.documentElement.dataset.theme).toBe("dark");

    const sidebar = screen.getByRole("complementary", { name: "Workspace" });
    await user.click(within(sidebar).getByRole("button", { name: "Settings" }));

    const themeGroup = screen.getByRole("group", { name: "Theme" });
    await user.click(within(themeGroup).getByRole("button", { name: "Light" }));

    expect(document.documentElement.dataset.theme).toBe("light");
    expect(window.localStorage.getItem("ai-math-tutor.theme")).toBe("light");
    expect(
      within(themeGroup).getByRole("button", { name: "Light" }),
    ).toHaveAttribute("aria-pressed", "true");
  });
});

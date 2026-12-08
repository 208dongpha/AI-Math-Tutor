import { invoke } from "@tauri-apps/api/core";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App, { isSelectedModelInstalled } from "./App";
import type {
  DatabaseHealth,
  GenerationResult,
  OllamaStatus,
} from "./types";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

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
  text: "Đạo hàm của x bình phương là 2x.",
  metrics: {
    outputTokens: 100,
    generationDurationNs: 2_000_000_000,
    tokensPerSecond: 50,
    firstTextMs: 0,
    totalMs: 1200,
    attempts: 1,
  },
};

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

    expect(await screen.findByText("Sẵn sàng")).toBeInTheDocument();

    const sidebar = screen.getByRole("complementary", {
      name: "Khu vực làm việc",
    });
    const connectionButton = within(sidebar).getByRole("button", {
      name: "Kiểm tra kết nối",
    });

    await user.click(connectionButton);

    expect(
      screen.getByRole("heading", { name: "Kiểm tra kết nối" }),
    ).toBeInTheDocument();
    expect(connectionButton).toHaveAttribute("aria-current", "page");

    await user.click(
      within(sidebar).getByRole("button", { name: "Cài đặt" }),
    );

    expect(
      screen.getByRole("heading", { name: "Cài đặt" }),
    ).toBeInTheDocument();
  });

  it("renders the overall status as text without a decorative dot", async () => {
    render(<App />);

    const status = await screen.findByRole("status");
    expect(status).toHaveTextContent("Sẵn sàng");
    expect(status.querySelector(".status-pill__dot")).toBeNull();
  });

  it("toggles the inspector and sidebar with aria-expanded", async () => {
    const user = userEvent.setup();
    render(<App />);

    const inspectorToggle = screen.getByRole("button", {
      name: "Bảng thông tin",
    });
    expect(inspectorToggle).toHaveAttribute("aria-expanded", "false");

    await user.click(inspectorToggle);
    expect(inspectorToggle).toHaveAttribute("aria-expanded", "true");

    const menuToggle = screen.getByRole("button", { name: "Mở danh mục" });
    expect(menuToggle).toHaveAttribute("aria-expanded", "false");

    await user.click(menuToggle);
    expect(menuToggle).toHaveAttribute("aria-expanded", "true");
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
    expect(await screen.findByText("Sẵn sàng")).toBeInTheDocument();

    const runButton = screen.getByRole("button", {
      name: "Chạy chẩn đoán",
    });
    await user.click(runButton);

    expect(
      screen.getByRole("button", { name: "Đang chạy chẩn đoán" }),
    ).toBeDisabled();
    expect(screen.getByText("Đang chờ Ollama trả lời…")).toBeInTheDocument();

    resolveDiagnostic(successfulResult);

    const output = await screen.findByText(
      "Đạo hàm của x bình phương là 2x.",
    );
    const result = output.closest(".diagnostic-result");
    if (!(result instanceof HTMLElement)) {
      throw new Error("diagnostic result container is missing");
    }

    expect(within(result).getByText("50 token/giây")).toBeInTheDocument();
    expect(within(result).getByText("0 ms")).toBeInTheDocument();
    expect(within(result).getByText("1.200 ms")).toBeInTheDocument();
  });

  it("maps a diagnostic error to safe Vietnamese guidance", async () => {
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
    expect(await screen.findByText("Sẵn sàng")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Chạy chẩn đoán" }));

    expect(
      await screen.findByText(/Chưa kết nối được Ollama/),
    ).toBeInTheDocument();
    expect(screen.getByText("Mã: OLLAMA_UNAVAILABLE")).toBeInTheDocument();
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
      (await screen.findAllByText("Chưa sẵn sàng")).length,
    ).toBeGreaterThanOrEqual(3);
    expect(screen.queryByText("Có lỗi")).not.toBeInTheDocument();
    expect(screen.queryByText("Chưa kết nối")).not.toBeInTheDocument();

    const sidebar = screen.getByRole("complementary", {
      name: "Khu vực làm việc",
    });
    await user.click(
      within(sidebar).getByRole("button", { name: "Kiểm tra kết nối" }),
    );

    expect(
      await screen.findAllByText("Lớp lõi chưa sẵn sàng"),
    ).toHaveLength(2);
    expect(
      screen.getAllByText(/Đây không phải lỗi cơ sở dữ liệu hay Ollama/),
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
      await screen.findByRole("button", { name: "Chạy chẩn đoán" }),
    ).toBeDisabled();
    expect(screen.getByText(/chưa có trong danh sách đã cài/)).toBeInTheDocument();
  });
});

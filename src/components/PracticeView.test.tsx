import { invoke } from "@tauri-apps/api/core";
import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider } from "../i18n";
import type { PracticeExercise, PracticePreview, PracticeSubmission } from "../types";
import { PracticeView } from "./PracticeView";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

const directExercise: PracticeExercise = {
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

const productExercise: PracticeExercise = {
  id: "product-x-sin-x",
  conceptId: "product-rule",
  conceptName: "Product rule",
  title: "Derivative of x sin(x)",
  prompt: "Find the derivative of f(x) = x sin(x) using the product rule.",
  inputForm: "product",
  function: "x*sin(x)",
  functionDisplay: "x \\cdot \\sin(x)",
  variable: "x",
  outerVariable: null,
  interval: { lower: -1.0, upper: 1.0 },
  seed: 42,
  allowedFunctions: ["sin", "cos"],
};

const exercises = [directExercise, productExercise];

const verifiedSubmission: PracticeSubmission = {
  attemptId: 1,
  verdict: { status: "verified", evidence: { validPoints: 20 } },
};

const incorrectSubmission: PracticeSubmission = {
  attemptId: 2,
  verdict: {
    status: "incorrect",
    stage: null,
    evidence: {
      x: 0.48312975754364684,
      expected: 0.9662595150872937,
      actual: { kind: "finite", value: 0.48312975754364684 },
    },
  },
};

function directPreview(answer: string): PracticePreview {
  return {
    exerciseId: directExercise.id,
    fields: [
      {
        field: "answer",
        normalized: answer === "2x" ? "2 * x" : "x",
        display: answer === "2x" ? "2 \\cdot x" : "x",
      },
    ],
  };
}

function productPreview(): PracticePreview {
  return {
    exerciseId: productExercise.id,
    fields: [
      { field: "u", normalized: "x", display: "x" },
      { field: "v", normalized: "sin(x)", display: "\\sin(x)" },
      { field: "uPrime", normalized: "1", display: "1" },
      { field: "vPrime", normalized: "cos(x)", display: "\\cos(x)" },
      {
        field: "result",
        normalized: "sin(x) + x * cos(x)",
        display: "\\sin(x) + x \\cdot \\cos(x)",
      },
    ],
  };
}

function mockCommands(
  handlers: (command: string, args: unknown) => unknown = () => undefined,
) {
  invokeMock.mockImplementation((command: string, args?: unknown) => {
    const handled = handlers(command, args);
    if (handled !== undefined) {
      return handled as never;
    }
    if (command === "list_practice_exercises") {
      return Promise.resolve(exercises) as never;
    }
    return Promise.reject(new Error(`unexpected command: ${command}`)) as never;
  });
}

beforeEach(() => {
  invokeMock.mockReset();
});

afterEach(() => {
  cleanup();
});

describe("PracticeView", () => {
  it("previews, confirms, saves attempts, invalidates edits and advances explicitly", async () => {
    const user = userEvent.setup();
    const submittedAnswers: string[] = [];
    mockCommands((command, args) => {
      if (command === "preview_practice_answer") {
        const answers = (args as { answers: Record<string, string> }).answers;
        return Promise.resolve(directPreview(answers.answer ?? ""));
      }
      if (command === "submit_practice_answer") {
        const answers = (args as { answers: Record<string, string> }).answers;
        submittedAnswers.push(answers.answer ?? "");
        return Promise.resolve(
          answers.answer === "2x" ? verifiedSubmission : incorrectSubmission,
        );
      }
      return undefined;
    });

    render(<PracticeView />);
    expect(
      await screen.findByRole("heading", { name: "Practice" }),
    ).toBeInTheDocument();
    expect(await screen.findByText("Derivative of x squared")).toBeInTheDocument();
    expect(
      screen.getByText("Exercise 1 of 2"),
    ).toBeInTheDocument();
    expect(document.querySelector(".practice-function .katex")).not.toBeNull();

    const answerInput = screen.getByLabelText("Answer");
    await user.type(answerInput, "2x");
    expect(screen.getByRole("button", { name: "Check answer" })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Preview" }));

    expect(await screen.findByText("Interpreted formulas")).toBeInTheDocument();
    expect(screen.getByText("2 * x")).toBeInTheDocument();
    expect(document.querySelector(".practice-preview .katex")).not.toBeNull();
    expect(invokeMock).toHaveBeenCalledWith("preview_practice_answer", {
      exerciseId: "direct-square",
      answers: { answer: "2x" },
    });

    const confirmButton = screen.getByRole("button", { name: "Confirm formulas" });
    expect(confirmButton).toBeEnabled();
    expect(screen.getByRole("button", { name: "Check answer" })).toBeDisabled();
    await user.click(confirmButton);
    expect(
      screen.getByText("Formulas confirmed. Ready to check."),
    ).toBeInTheDocument();

    // Editing any field invalidates the preview and confirmation.
    await user.type(answerInput, "+0");
    expect(screen.queryByText("Interpreted formulas")).toBeNull();
    expect(screen.getByRole("button", { name: "Check answer" })).toBeDisabled();
    await user.clear(answerInput);
    await user.type(answerInput, "2x");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));

    expect(await screen.findByText(/Saved attempt #1/)).toBeInTheDocument();
    expect(
      screen.getByText("Numerical match on 20 valid points."),
    ).toBeInTheDocument();
    expect(submittedAnswers).toEqual(["2x"]);

    // Editing clears the old result, then the second attempt saves x.
    await user.clear(answerInput);
    await user.type(answerInput, "x");
    expect(screen.queryByText(/Saved attempt #1/)).toBeNull();
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));

    expect(await screen.findByText(/Saved attempt #2/)).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Incorrect" })).toBeInTheDocument();
    expect(screen.getByText("Expected")).toBeInTheDocument();
    expect(screen.getAllByText("0.48312975754364684").length).toBeGreaterThan(0);
    expect(submittedAnswers).toEqual(["2x", "x"]);

    await user.click(screen.getByRole("button", { name: "Next exercise" }));
    expect(await screen.findByText("Derivative of x sin(x)")).toBeInTheDocument();
    expect(screen.getByText("Exercise 2 of 2")).toBeInTheDocument();
    expect(screen.getByLabelText("u")).toHaveValue("");
    expect(screen.getByRole("button", { name: "Check answer" })).toBeDisabled();
  });

  it("identifies a malformed preview field", async () => {
    const user = userEvent.setup();
    mockCommands((command) => {
      if (command === "preview_practice_answer") {
        return Promise.reject({
          code: "INVALID_PRACTICE_EXPRESSION",
          message: "invalid expression in vPrime: malformed syntax: x",
          field: "vPrime",
        });
      }
      return undefined;
    });

    render(<PracticeView />);
    await screen.findByText("Derivative of x squared");
    await user.click(screen.getByRole("button", { name: "Next exercise" }));
    expect(await screen.findByText("Derivative of x sin(x)")).toBeInTheDocument();

    const vPrime = screen.getByLabelText("v'");
    await user.type(vPrime, "cos(");
    await user.click(screen.getByRole("button", { name: "Preview" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(
      "v': One expression could not be read. Check the highlighted field and preview again.",
    );
    expect(vPrime).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByRole("button", { name: "Confirm formulas" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Check answer" })).toBeDisabled();
  });

  it("highlights the incorrect guided component field", async () => {
    const user = userEvent.setup();
    mockCommands((command) => {
      if (command === "list_practice_exercises") {
        return Promise.resolve([productExercise]);
      }
      if (command === "preview_practice_answer") {
        return Promise.resolve(productPreview());
      }
      if (command === "submit_practice_answer") {
        return Promise.resolve({
          attemptId: 3,
          verdict: {
            status: "incorrect",
            stage: "uDerivative",
            evidence: {
              x: 0.4,
              expected: 1,
              actual: { kind: "finite", value: 2 },
            },
          },
        } satisfies PracticeSubmission);
      }
      return undefined;
    });

    render(<PracticeView />);
    await screen.findByText("Derivative of x sin(x)");
    for (const [label, value] of [
      ["u", "x"],
      ["v", "sin(x)"],
      ["u'", "2"],
      ["v'", "cos(x)"],
      ["Result", "sin(x) + x*cos(x)"],
    ] as const) {
      await user.type(screen.getByLabelText(label), value);
    }
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));

    expect(await screen.findByText(/Saved attempt #3/)).toBeInTheDocument();
    expect(screen.getByText(/Check u': mismatch at stage u'\./)).toBeInTheDocument();
    expect(screen.getByLabelText("u'")).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByLabelText("u'")).toHaveValue("2");
  });

  it("prevents duplicate in-flight submissions, preserves the draft on save failure and retries", async () => {
    const user = userEvent.setup();
    let submitCalls = 0;
    let rejectFirst: ((reason?: unknown) => void) | undefined;
    mockCommands((command) => {
      if (command === "preview_practice_answer") {
        return Promise.resolve(directPreview("2x"));
      }
      if (command === "submit_practice_answer") {
        submitCalls += 1;
        if (submitCalls === 1) {
          return new Promise((_, reject) => {
            rejectFirst = reject;
          });
        }
        return Promise.resolve({ ...verifiedSubmission, attemptId: 7 });
      }
      return undefined;
    });

    render(<PracticeView />);
    await screen.findByText("Derivative of x squared");
    await user.type(screen.getByLabelText("Answer"), "2x");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));

    const checkButton = screen.getByRole("button", { name: "Check answer" });
    fireEvent.click(checkButton);
    fireEvent.click(checkButton);
    expect(submitCalls).toBe(1);
    expect(screen.getByText("Checking and saving attempt…")).toBeInTheDocument();
    expect(screen.getByLabelText("Answer")).toBeDisabled();

    await act(async () => {
      rejectFirst?.({ code: "DB_BUSY", message: "the local database is busy" });
    });
    await waitFor(() => {
      expect(screen.getByText("Attempt was not saved")).toBeInTheDocument();
    });
    expect(screen.getByLabelText("Answer")).toHaveValue("2x");
    expect(screen.getByLabelText("Answer")).toBeEnabled();
    expect(screen.queryByText(/Saved attempt/)).toBeNull();

    await user.click(
      screen.getByRole("button", { name: "Retry saving attempt" }),
    );
    expect(await screen.findByText(/Saved attempt #7/)).toBeInTheDocument();
    expect(submitCalls).toBe(2);
    expect(screen.queryByText("Attempt was not saved")).toBeNull();
  });

  it("shows a catalog load error with a retry action", async () => {
    const user = userEvent.setup();
    let attempts = 0;
    mockCommands((command) => {
      if (command === "list_practice_exercises") {
        attempts += 1;
        if (attempts === 1) {
          return Promise.reject({
            code: "CONTENT_CATALOG_INVALID",
            message: "catalog invalid",
          });
        }
        return Promise.resolve(exercises);
      }
      return undefined;
    });

    render(<PracticeView />);
    expect(await screen.findByText("Could not load Practice")).toBeInTheDocument();
    expect(screen.getByText("Code: CONTENT_CATALOG_INVALID")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByText("Derivative of x squared")).toBeInTheDocument();
    expect(attempts).toBe(2);
  });

  it("renders the practice surface in Vietnamese", async () => {
    mockCommands();

    render(
      <I18nProvider initialLanguage="vi">
        <PracticeView />
      </I18nProvider>,
    );

    expect(
      await screen.findByRole("heading", { name: "Luyện tập" }),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Luyện tập đạo hàm có hướng dẫn"),
    ).toBeInTheDocument();
    expect(screen.getByText("Khái niệm")).toBeInTheDocument();
    expect(screen.getByText("Bài 1 / 2")).toBeInTheDocument();
    expect(screen.getByLabelText("Đáp án")).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Xem trước" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Xác nhận công thức" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Kiểm tra đáp án" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Bài tiếp theo" }),
    ).toBeInTheDocument();
  });
});

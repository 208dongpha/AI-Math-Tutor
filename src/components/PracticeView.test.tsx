import { readFileSync } from "node:fs";
import { join } from "node:path";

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

import { I18nProvider, translate, useI18n } from "../i18n";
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

type RawPracticeCatalog = {
  version: number;
  concepts: Array<{
    id: string;
    name: string;
    vi: { name: string };
  }>;
  exercises: Array<{
    id: string;
    conceptId: string;
    title: string;
    prompt: string;
    inputForm: PracticeExercise["inputForm"];
    function: string;
    variable: string;
    outerVariable?: string | null;
    interval: PracticeExercise["interval"];
    seed: number;
    allowedFunctions: string[];
    vi: { title: string; prompt: string };
  }>;
};

function rawPracticeCatalog(): RawPracticeCatalog {
  return JSON.parse(
    readFileSync(join(process.cwd(), "content", "derivatives.json"), "utf8"),
  ) as RawPracticeCatalog;
}

function localizedExercises(
  catalog: RawPracticeCatalog,
  language: "en" | "vi",
): PracticeExercise[] {
  return catalog.exercises.map((raw) => {
    const concept = catalog.concepts.find(
      (candidate) => candidate.id === raw.conceptId,
    );
    if (concept === undefined) {
      throw new Error(`missing concept ${raw.conceptId}`);
    }
    return {
      id: raw.id,
      conceptId: raw.conceptId,
      conceptName: language === "vi" ? concept.vi.name : concept.name,
      title: language === "vi" ? raw.vi.title : raw.title,
      prompt: language === "vi" ? raw.vi.prompt : raw.prompt,
      inputForm: raw.inputForm,
      function: raw.function,
      functionDisplay: raw.function.replaceAll("*", " \\cdot "),
      variable: raw.variable,
      outerVariable: raw.outerVariable ?? null,
      interval: raw.interval,
      seed: raw.seed,
      allowedFunctions: raw.allowedFunctions,
    };
  });
}

function PracticeLanguageHarness() {
  const { setLanguage } = useI18n();
  return (
    <div>
      <button type="button" onClick={() => setLanguage("en")}>
        Switch to EN
      </button>
      <button type="button" onClick={() => setLanguage("vi")}>
        Switch to VI
      </button>
      <PracticeView />
    </div>
  );
}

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

async function expectPracticeTitle(...fragments: string[]) {
  await waitFor(() => {
    const title =
      document.querySelector("#practice-exercise-title")?.textContent ?? "";
    for (const fragment of fragments) {
      expect(title).toContain(fragment);
    }
  });
}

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
    await expectPracticeTitle("Derivative of", "squared");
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
    await expectPracticeTitle("Derivative of", "sin");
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
    await expectPracticeTitle("Derivative of", "squared");
    await user.click(screen.getByRole("button", { name: "Next exercise" }));
    await expectPracticeTitle("Derivative of", "sin");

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
    await expectPracticeTitle("Derivative of", "sin");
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
    await expectPracticeTitle("Derivative of", "squared");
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
    await expectPracticeTitle("Derivative of", "squared");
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

  it("loads all four exercises in Vietnamese and English with localized titles, prompts and math", async () => {
    const user = userEvent.setup();
    const catalog = rawPracticeCatalog();
    const requests: unknown[] = [];
    mockCommands((command, args) => {
      if (command === "list_practice_exercises") {
        requests.push(args);
        const language =
          (args as { language?: string } | undefined)?.language === "vi"
            ? "vi"
            : "en";
        return Promise.resolve(localizedExercises(catalog, language));
      }
      return undefined;
    });

    render(
      <I18nProvider initialLanguage="vi">
        <PracticeLanguageHarness />
      </I18nProvider>,
    );
    await screen.findByRole("heading", { name: "Luyện tập" });
    await waitFor(() => {
      expect(requests).toEqual([{ language: "vi" }]);
    });

    const verifyCurrent = async (
      raw: RawPracticeCatalog["exercises"][number] | undefined,
      language: "en" | "vi",
    ) => {
      if (!raw) throw new Error("missing practice exercise");
      const concept = catalog.concepts.find(
        (candidate) => candidate.id === raw.conceptId,
      );
      if (concept === undefined) {
        throw new Error(`missing concept ${raw.conceptId}`);
      }
      const expectedConcept = language === "vi" ? concept.vi.name : concept.name;
      await waitFor(() => {
        expect(
          document.querySelector(".practice-facts dd")?.textContent,
        ).toBe(expectedConcept);
      });
      const title = document.querySelector("#practice-exercise-title");
      const prompt = document.querySelector(".practice-exercise .lede");
      expect(title?.textContent ?? "").toContain(
        language === "vi" ? "Đạo hàm của" : "Derivative of",
      );
      expect(prompt?.textContent ?? "").toContain(
        language === "vi" ? "Tìm đạo hàm của" : "Find the derivative of",
      );
      expect(prompt?.querySelector(".katex")).not.toBeNull();
      expect(prompt?.querySelector("math")).not.toBeNull();
      if (language === "en" || raw.vi.title.includes("(")) {
        expect(title?.querySelector(".katex")).not.toBeNull();
        expect(title?.querySelector("math")).not.toBeNull();
      }
      expect(
        document.querySelector(".practice-exercise")?.textContent ?? "",
      ).not.toContain(language === "vi" ? "Derivative of" : "Đạo hàm của");
    };

    for (let index = 0; index < catalog.exercises.length; index += 1) {
      await verifyCurrent(catalog.exercises[index], "vi");
      if (index < catalog.exercises.length - 1) {
        await user.click(
          screen.getByRole("button", {
            name: translate("vi", "practiceNextExercise"),
          }),
        );
      }
    }

    await user.click(screen.getByRole("button", { name: "Switch to EN" }));
    await waitFor(() => {
      expect(requests[requests.length - 1]).toEqual({ language: "en" });
    });
    await verifyCurrent(catalog.exercises[catalog.exercises.length - 1], "en");
    for (let count = 0; count < catalog.exercises.length - 1; count += 1) {
      await user.click(
        screen.getByRole("button", {
          name: translate("en", "practiceNextExercise"),
        }),
      );
      await verifyCurrent(catalog.exercises[count], "en");
    }
  });

  it("preserves the selected exercise, draft, preview and confirmation when switching languages", async () => {
    const user = userEvent.setup();
    const catalog = rawPracticeCatalog();
    const raw = catalog.exercises[0];
    if (!raw) throw new Error("missing direct-square exercise");
    const concept = catalog.concepts.find(
      (candidate) => candidate.id === raw.conceptId,
    );
    if (concept === undefined) {
      throw new Error("missing direct-square concept");
    }
    const requests: unknown[] = [];
    mockCommands((command, args) => {
      if (command === "list_practice_exercises") {
        requests.push(args);
        const language =
          (args as { language?: string } | undefined)?.language === "vi"
            ? "vi"
            : "en";
        return Promise.resolve(localizedExercises(catalog, language));
      }
      if (command === "preview_practice_answer") {
        return Promise.resolve({
          exerciseId: raw.id,
          fields: [
            { field: "answer", normalized: "2 * x", display: "2 \\cdot x" },
          ],
        } satisfies PracticePreview);
      }
      return undefined;
    });

    render(
      <I18nProvider initialLanguage="vi">
        <PracticeLanguageHarness />
      </I18nProvider>,
    );
    await screen.findByRole("heading", { name: "Luyện tập" });
    await waitFor(() => {
      expect(document.querySelector(".practice-facts dd")?.textContent).toBe(
        concept.vi.name,
      );
    });
    const input = screen.getByLabelText(translate("vi", "practiceFieldAnswer"));
    await user.type(input, "2x");
    await user.click(
      screen.getByRole("button", { name: translate("vi", "practicePreview") }),
    );
    expect(
      await screen.findByText(translate("vi", "practicePreviewHeading")),
    ).toBeInTheDocument();
    await user.click(
      screen.getByRole("button", { name: translate("vi", "practiceConfirm") }),
    );
    expect(
      screen.getByText(translate("vi", "practiceConfirmed")),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Switch to EN" }));
    await waitFor(() => {
      expect(document.querySelector(".practice-facts dd")?.textContent).toBe(
        concept.name,
      );
      expect(requests[requests.length - 1]).toEqual({ language: "en" });
    });
    expect(screen.getByLabelText("Answer")).toHaveValue("2x");
    expect(screen.getByText("Interpreted formulas")).toBeInTheDocument();
    expect(
      screen.getByText("Formulas confirmed. Ready to check."),
    ).toBeInTheDocument();
    expect(
      document.querySelector("#practice-exercise-title")?.textContent ?? "",
    ).toContain("Derivative of");

    await user.click(screen.getByRole("button", { name: "Switch to VI" }));
    await waitFor(() => {
      expect(document.querySelector(".practice-facts dd")?.textContent).toBe(
        concept.vi.name,
      );
      expect(requests[requests.length - 1]).toEqual({ language: "vi" });
    });
    expect(
      screen.getByLabelText(translate("vi", "practiceFieldAnswer")),
    ).toHaveValue("2x");
    expect(
      screen.getByText(translate("vi", "practicePreviewHeading")),
    ).toBeInTheDocument();
    expect(
      screen.getByText(translate("vi", "practiceConfirmed")),
    ).toBeInTheDocument();
  });
});

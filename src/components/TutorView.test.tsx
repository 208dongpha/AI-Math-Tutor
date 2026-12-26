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

import type {
  TutorHint,
  TutorItemSummary,
  TutorPreview,
  TutorSessionSnapshot,
  TutorSubmission,
} from "../types";
import { TutorView } from "./TutorView";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);
const scrollIntoViewMock = vi.fn();

const algebraItem: TutorItemSummary = {
  id: "algebra-expand-square",
  conceptId: "algebraic-manipulation",
  conceptName: "Algebraic manipulation",
  title: "Expand a binomial square",
  prompt: "Simplify (x + 2)^2.",
  answerFields: ["answer"],
};

const productItem: TutorItemSummary = {
  id: "product-x-sin-x",
  conceptId: "product-rule",
  conceptName: "Product rule",
  title: "Derivative of x sin(x)",
  prompt: "Find the derivative of f(x) = x sin(x) using the product rule.",
  answerFields: ["u", "v", "uPrime", "vPrime", "result"],
};

const probeItem: TutorItemSummary = {
  id: "product-x-exp",
  conceptId: "product-rule",
  conceptName: "Product rule",
  title: "Derivative of x e^x",
  prompt: "Find the derivative of f(x) = x*exp(x).",
  answerFields: ["answer"],
};

const guidingHint: TutorHint = {
  level: 1,
  kind: "guidingQuestion",
  text: "How do you expand (a + b)^2 without dropping the middle term?",
  source: "prepared",
};

const ruleHint: TutorHint = {
  level: 2,
  kind: "ruleReminder",
  text: "Use (a + b)^2 = a^2 + 2ab + b^2, then combine like terms.",
  source: "prepared",
};

const presentSnapshot: TutorSessionSnapshot = {
  sessionId: 1,
  revision: 1,
  contentVersion: 1,
  phase: "present",
  conceptId: "algebraic-manipulation",
  item: algebraItem,
  hintLevel: 0,
  wrongCount: 0,
  probeCount: 0,
  activeProbe: null,
  hint: null,
  reteach: null,
};

const algebraPreview: TutorPreview = {
  itemId: "algebra-expand-square",
  fields: [
    {
      field: "answer",
      normalized: "x ^ 2 + 2 * x + 4",
      display: "x ^ 2 + 2 \\cdot x + 4",
    },
  ],
};

function mockCommands(
  handlers: (command: string, args: unknown) => unknown = () => undefined,
) {
  invokeMock.mockImplementation((command: string, args?: unknown) => {
    const handled = handlers(command, args);
    if (handled !== undefined) {
      return handled as never;
    }
    if (command === "start_or_resume_tutor") {
      return Promise.resolve(presentSnapshot) as never;
    }
    return Promise.reject(
      new Error(`unexpected command: ${command}`),
    ) as never;
  });
}

beforeEach(() => {
  invokeMock.mockReset();
  scrollIntoViewMock.mockReset();
  Object.defineProperty(HTMLElement.prototype, "scrollIntoView", {
    configurable: true,
    value: scrollIntoViewMock,
  });
});

afterEach(() => {
  cleanup();
  Reflect.deleteProperty(HTMLElement.prototype, "scrollIntoView");
});

describe("TutorView", () => {
  it("previews and confirms with KaTeX, invalidates edits, submits, shows offline hints and focuses feedback", async () => {
    const user = userEvent.setup();
    const submitted: unknown[] = [];
    const wrongSnapshot: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 2,
      hintLevel: 1,
      wrongCount: 1,
      hint: guidingHint,
    };
    mockCommands((command, args) => {
      if (command === "preview_tutor_answer") {
        expect(args).toEqual({
          itemId: "algebra-expand-square",
          answers: { answer: "x^2 + 2*x + 4" },
        });
        return Promise.resolve(algebraPreview);
      }
      if (command === "submit_tutor_answer") {
        submitted.push(args);
        return Promise.resolve({
          attemptId: 1,
          verdict: { status: "incorrect", stage: null },
          session: wrongSnapshot,
        } satisfies TutorSubmission);
      }
      return undefined;
    });

    render(<TutorView />);
    expect(
      await screen.findByRole("heading", { name: "Tutor" }),
    ).toBeInTheDocument();
    expect(
      await screen.findByRole("heading", { name: "Expand a binomial square" }),
    ).toBeInTheDocument();
    expect(screen.getByText("Simplify (x + 2)^2.")).toBeInTheDocument();

    const input = screen.getByLabelText("Answer");
    await user.type(input, "x^2 + 2*x + 4");
    expect(screen.getByRole("button", { name: "Check answer" })).toBeDisabled();

    await user.click(screen.getByRole("button", { name: "Preview" }));
    expect(await screen.findByText("Interpreted formulas")).toBeInTheDocument();
    expect(screen.getByText("x ^ 2 + 2 * x + 4")).toBeInTheDocument();
    expect(document.querySelector(".tutor-preview .katex")).not.toBeNull();
    expect(document.querySelector(".tutor-preview math")).not.toBeNull();
    expect(invokeMock).toHaveBeenCalledWith("preview_tutor_answer", {
      itemId: "algebra-expand-square",
      answers: { answer: "x^2 + 2*x + 4" },
    });

    const confirm = screen.getByRole("button", { name: "Confirm formulas" });
    await user.click(confirm);
    expect(
      screen.getByText("Formulas confirmed. Ready to check."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Check answer" })).toBeEnabled();

    await user.type(input, "+0");
    expect(screen.queryByText("Interpreted formulas")).toBeNull();
    expect(
      screen.queryByText("Formulas confirmed. Ready to check."),
    ).toBeNull();
    expect(screen.getByRole("button", { name: "Check answer" })).toBeDisabled();

    await user.clear(input);
    await user.type(input, "x^2 + 2*x + 4");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));

    expect(await screen.findByText(/Saved attempt #1/)).toBeInTheDocument();
    const feedbackHeading = screen.getByRole("heading", {
      name: "Incorrect",
    });
    expect(feedbackHeading).toBeInTheDocument();
    expect(submitted).toEqual([
      {
        sessionId: 1,
        revision: 1,
        answers: { answer: "x^2 + 2*x + 4" },
      },
    ]);
    expect(screen.getByText("Guiding question")).toBeInTheDocument();
    expect(screen.getByText(guidingHint.text)).toBeInTheDocument();
    expect(screen.getByText("Prepared offline hint")).toBeInTheDocument();
    expect(screen.queryByText(ruleHint.text)).toBeNull();
    expect(input).toHaveValue("x^2 + 2*x + 4");
    expect(screen.getByRole("button", { name: "Check answer" })).toBeDisabled();

    await waitFor(() => {
      expect(feedbackHeading).toHaveFocus();
    });
    expect(scrollIntoViewMock).toHaveBeenCalled();

    await user.type(input, "1");
    expect(screen.queryByText(/Saved attempt #1/)).toBeNull();
    expect(screen.getByText("Guiding question")).toBeInTheDocument();
  });

  it("shows level-two rule reminders as prepared offline hints without other hints", async () => {
    mockCommands((command) => {
      if (command === "start_or_resume_tutor") {
        return Promise.resolve({
          ...presentSnapshot,
          revision: 3,
          hintLevel: 2,
          wrongCount: 2,
          hint: ruleHint,
        } satisfies TutorSessionSnapshot);
      }
      return undefined;
    });

    render(<TutorView />);
    expect(
      await screen.findByRole("heading", { name: "Rule reminder" }),
    ).toBeInTheDocument();
    expect(screen.getByText(ruleHint.text)).toBeInTheDocument();
    expect(screen.getByText("Prepared offline hint")).toBeInTheDocument();
    expect(screen.getByText("Hint 2 of 2")).toBeInTheDocument();
    expect(screen.queryByText(guidingHint.text)).toBeNull();
  });

  it("identifies and focuses a malformed preview field", async () => {
    const user = userEvent.setup();
    mockCommands((command) => {
      if (command === "start_or_resume_tutor") {
        return Promise.resolve({
          ...presentSnapshot,
          conceptId: "product-rule",
          item: productItem,
        } satisfies TutorSessionSnapshot);
      }
      if (command === "preview_tutor_answer") {
        return Promise.reject({
          code: "INVALID_TUTOR_EXPRESSION",
          message: "invalid expression in vPrime: malformed syntax: cos(",
          field: "vPrime",
        });
      }
      return undefined;
    });

    render(<TutorView />);
    await screen.findByRole("heading", { name: "Derivative of x sin(x)" });
    await user.click(screen.getByRole("button", { name: "Preview" }));

    const field = screen.getByLabelText("v'");
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "v': One expression could not be read. Check the highlighted field and preview again.",
    );
    expect(field).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByRole("button", { name: "Confirm formulas" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Check answer" })).toBeDisabled();
    await waitFor(() => {
      expect(field).toHaveFocus();
    });
  });

  it("ignores stale preview responses after an edit", async () => {
    const user = userEvent.setup();
    let resolvePreview: ((value: TutorPreview) => void) | undefined;
    mockCommands((command) => {
      if (command === "preview_tutor_answer") {
        return new Promise<TutorPreview>((resolve) => {
          resolvePreview = resolve;
        });
      }
      return undefined;
    });

    render(<TutorView />);
    await screen.findByRole("heading", { name: "Expand a binomial square" });
    const input = screen.getByLabelText("Answer");
    await user.type(input, "x");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    expect(screen.getByRole("button", { name: "Previewing…" })).toBeDisabled();
    await user.type(input, "+1");

    await act(async () => {
      resolvePreview?.(algebraPreview);
    });
    expect(screen.queryByText("Interpreted formulas")).toBeNull();
    expect(screen.getByRole("button", { name: "Check answer" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Preview" })).toBeEnabled();
  });

  it("prevents duplicate submits, preserves the draft on save failure and retries", async () => {
    const user = userEvent.setup();
    let submitCalls = 0;
    let rejectFirst: ((reason?: unknown) => void) | undefined;
    const nextSnapshot: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 2,
      item: {
        ...algebraItem,
        id: "algebra-factor-difference",
        title: "Factor a difference of squares",
        prompt: "Simplify (x^2 - 9)/(x - 3) for x not equal to 3.",
      },
    };
    mockCommands((command) => {
      if (command === "preview_tutor_answer") {
        return Promise.resolve(algebraPreview);
      }
      if (command === "submit_tutor_answer") {
        submitCalls += 1;
        if (submitCalls === 1) {
          return new Promise((_, reject) => {
            rejectFirst = reject;
          });
        }
        return Promise.resolve({
          attemptId: 7,
          verdict: { status: "verified", evidence: { validPoints: 20 } },
          session: nextSnapshot,
        } satisfies TutorSubmission);
      }
      return undefined;
    });

    render(<TutorView />);
    await screen.findByRole("heading", { name: "Expand a binomial square" });
    const input = screen.getByLabelText("Answer");
    await user.type(input, "x^2 + 4*x + 4");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));

    const check = screen.getByRole("button", { name: "Check answer" });
    fireEvent.click(check);
    fireEvent.click(check);
    expect(submitCalls).toBe(1);
    expect(screen.getByText("Checking and saving attempt…")).toBeInTheDocument();
    expect(input).toBeDisabled();

    await act(async () => {
      rejectFirst?.({ code: "DB_BUSY", message: "the local database is busy" });
    });
    expect(await screen.findByText("Attempt was not saved")).toBeInTheDocument();
    expect(input).toHaveValue("x^2 + 4*x + 4");
    expect(input).toBeEnabled();
    expect(screen.getByText("Interpreted formulas")).toBeInTheDocument();
    expect(screen.queryByText(/Saved attempt/)).toBeNull();

    await user.click(
      screen.getByRole("button", { name: "Retry saving attempt" }),
    );
    expect(await screen.findByText(/Saved attempt #7/)).toBeInTheDocument();
    expect(screen.getByText("Numerical match on 20 valid points.")).toBeInTheDocument();
    expect(submitCalls).toBe(2);
    expect(await screen.findByText("Factor a difference of squares")).toBeInTheDocument();
    expect(input).toHaveValue("");
  });

  it("offers reload on a stale submission while preserving the draft", async () => {
    const user = userEvent.setup();
    let starts = 0;
    mockCommands((command) => {
      if (command === "start_or_resume_tutor") {
        starts += 1;
        return Promise.resolve(
          starts === 1
            ? presentSnapshot
            : {
                ...presentSnapshot,
                revision: 9,
                item: {
                  ...algebraItem,
                  id: "algebra-factor-difference",
                  title: "Factor a difference of squares",
                },
              },
        );
      }
      if (command === "preview_tutor_answer") {
        return Promise.resolve(algebraPreview);
      }
      if (command === "submit_tutor_answer") {
        return Promise.reject({
          code: "TUTOR_STALE_REVISION",
          message: "stale tutor submission",
        });
      }
      return undefined;
    });

    render(<TutorView />);
    await screen.findByRole("heading", { name: "Expand a binomial square" });
    const input = screen.getByLabelText("Answer");
    await user.type(input, "x^2 + 4*x + 4");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));

    expect(await screen.findByText("Session changed")).toBeInTheDocument();
    expect(
      screen.getByText(/This tutor session changed elsewhere/),
    ).toBeInTheDocument();
    expect(input).toHaveValue("x^2 + 4*x + 4");

    await user.click(
      screen.getByRole("button", { name: "Reload latest session" }),
    );
    expect(
      await screen.findByRole("heading", {
        name: "Factor a difference of squares",
      }),
    ).toBeInTheDocument();
    expect(screen.queryByText("Session changed")).toBeNull();
    expect(screen.getByLabelText("Answer")).toHaveValue("");
  });

  it("shows a diagnosis probe, reteach worked example and continues to the next item", async () => {
    const user = userEvent.setup();
    const diagnosisSnapshot: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 4,
      phase: "diagnosis",
      conceptId: "product-rule",
      item: probeItem,
      activeProbe: { conceptId: "product-rule", itemId: "product-x-exp" },
      probeCount: 0,
    };
    const reteachSnapshot: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 5,
      phase: "reteach",
      conceptId: "product-rule",
      item: null,
      activeProbe: null,
      probeCount: 2,
      reteach: {
        conceptId: "product-rule",
        conceptName: "Product rule",
        uncertainty: null,
        workedExample: {
          title: "Worked example: derivative of x*cos(x)",
          prompt: "Find the derivative of f(x) = x*cos(x).",
          steps: [
            "Take u = x and v = cos(x).",
            "Apply u'*v + u*v' to get cos(x) - x*sin(x).",
          ],
          answer: "cos(x) - x*sin(x)",
        },
      },
    };
    const continuedSnapshot: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 6,
      conceptId: "product-rule",
      item: productItem,
    };
    mockCommands((command, args) => {
      if (command === "start_or_resume_tutor") {
        return Promise.resolve(diagnosisSnapshot);
      }
      if (command === "preview_tutor_answer") {
        expect(args).toEqual({
          itemId: "product-x-exp",
          answers: { answer: "0" },
        });
        return Promise.resolve({
          itemId: "product-x-exp",
          fields: [{ field: "answer", normalized: "0", display: "0" }],
        });
      }
      if (command === "submit_tutor_answer") {
        return Promise.resolve({
          attemptId: 4,
          verdict: { status: "incorrect", stage: null },
          session: reteachSnapshot,
        } satisfies TutorSubmission);
      }
      if (command === "continue_tutor") {
        expect(args).toEqual({ sessionId: 1, revision: 5 });
        return Promise.resolve(continuedSnapshot);
      }
      return undefined;
    });

    render(<TutorView />);
    expect(
      await screen.findByText("Diagnosis probe · Product rule"),
    ).toBeInTheDocument();
    expect(screen.getByText("0 completed")).toBeInTheDocument();
    const input = screen.getByLabelText("Answer");
    await user.type(input, "0");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));

    expect(await screen.findByText(/Saved attempt #4/)).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: "Reteach: Product rule" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("heading", {
        name: "Worked example: derivative of x*cos(x)",
      }),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Apply u'*v + u*v' to get cos(x) - x*sin(x)."),
    ).toBeInTheDocument();
    expect(screen.getByText("cos(x) - x*sin(x)")).toBeInTheDocument();
    expect(screen.queryByLabelText("Answer")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(
      await screen.findByRole("heading", { name: "Derivative of x sin(x)" }),
    ).toBeInTheDocument();
    expect(screen.queryByText(/Reteach:/)).toBeNull();
    expect(screen.getByLabelText("u")).toHaveValue("");
    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: "Derivative of x sin(x)" }),
      ).toHaveFocus();
    });
  });

  it("states inconclusive uncertainty in reteach and offers Practice when complete", async () => {
    const user = userEvent.setup();
    const onOpenPractice = vi.fn();
    const reteachSnapshot: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 4,
      phase: "reteach",
      item: null,
      reteach: {
        conceptId: "algebraic-manipulation",
        conceptName: "Algebraic manipulation",
        uncertainty: "noHypotheses",
        workedExample: {
          title: "Worked example: expand (x + 5)^2",
          prompt: "Simplify (x + 5)^2.",
          steps: ["Write (x + 5)(x + 5).", "Combine terms to x^2 + 10x + 25."],
          answer: "x^2 + 10*x + 25",
        },
      },
    };
    const completeSnapshot: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 5,
      phase: "complete",
      conceptId: null,
      item: null,
      reteach: null,
    };
    mockCommands((command) => {
      if (command === "start_or_resume_tutor") {
        return Promise.resolve(reteachSnapshot);
      }
      if (command === "continue_tutor") {
        return Promise.resolve(completeSnapshot);
      }
      return undefined;
    });

    render(<TutorView onOpenPractice={onOpenPractice} />);
    expect(
      await screen.findByRole("heading", {
        name: "Reteach: Algebraic manipulation",
      }),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/No specific error pattern was identified/),
    ).toBeInTheDocument();
    expect(screen.getByText(/provisional/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(
      await screen.findByRole("heading", { name: "Tutor complete" }),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Every skill meets the mastery threshold/),
    ).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Go to Practice" }));
    expect(onOpenPractice).toHaveBeenCalledTimes(1);
  });

  it.each([
    [
      "TUTOR_SESSION_CORRUPT",
      "The saved tutor session cannot be resumed safely. Restart the session to continue; prior attempts and mastery are kept.",
    ],
    [
      "TUTOR_CONTENT_VERSION_MISMATCH",
      "The saved tutor session was created with different content. Restart the session to continue; prior attempts and mastery are kept.",
    ],
  ])(
    "offers explicit restart recovery for %s",
    async (code, guidance) => {
      const user = userEvent.setup();
      let restarts = 0;
      mockCommands((command) => {
        if (command === "start_or_resume_tutor") {
          return Promise.reject({
            code,
            message: "legacy or incompatible tutor session",
          });
        }
        if (command === "restart_tutor_session") {
          restarts += 1;
          return Promise.resolve({
            ...presentSnapshot,
            sessionId: 2,
          } satisfies TutorSessionSnapshot);
        }
        return undefined;
      });

      render(<TutorView />);
      expect(await screen.findByText("Could not load Tutor")).toBeInTheDocument();
      expect(screen.getByText(guidance)).toBeInTheDocument();
      expect(screen.getByText(`Code: ${code}`)).toBeInTheDocument();

      await user.click(screen.getByRole("button", { name: "Restart session" }));
      expect(
        await screen.findByRole("heading", {
          name: "Expand a binomial square",
        }),
      ).toBeInTheDocument();
      expect(restarts).toBe(1);
    },
  );
});

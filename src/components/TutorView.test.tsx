import { readFileSync } from "node:fs";
import { join } from "node:path";

import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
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

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((resolvePromise, rejectPromise) => {
    resolve = resolvePromise;
    reject = rejectPromise;
  });
  return { promise, resolve, reject };
}

function PhrasingHarness({
  model,
  initialPhrase = false,
}: {
  model: string;
  initialPhrase?: boolean;
}) {
  const [phraseHints, setPhraseHints] = useState(initialPhrase);
  return (
    <TutorView
      selectedModel={model}
      phraseHints={phraseHints}
      onPhraseHintsChange={setPhraseHints}
    />
  );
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
    expect(document.querySelector(".tutor-exercise .katex")).not.toBeNull();
    expect(document.querySelector(".tutor-exercise math")).not.toBeNull();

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
        phraseHints: false,
        model: "qwen3.5:4b",
        language: "en",
      },
    ]);
    expect(screen.getByText("Guiding question")).toBeInTheDocument();
    const hintSection = document.querySelector(".tutor-hint");
    expect(hintSection?.querySelector(".katex")).not.toBeNull();
    expect(hintSection?.querySelector("math")).not.toBeNull();
    expect(hintSection?.textContent).toContain("middle term");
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
    const hintSection = document.querySelector(".tutor-hint");
    expect(hintSection?.querySelector(".katex")).not.toBeNull();
    expect(hintSection?.querySelector("math")).not.toBeNull();
    expect(hintSection?.textContent).toContain("combine like terms");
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
    await screen.findByRole("heading", { name: /Derivative of/ });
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
    expect(await screen.findByText(/Attempt #7/)).toBeInTheDocument();
    expect(screen.getByText("Previous attempt outcome · Attempt #7")).toBeInTheDocument();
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
        expect(args).toEqual({ sessionId: 1, revision: 5, language: "en" });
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

    expect(await screen.findByText(/Attempt #4/)).toBeInTheDocument();
    expect(screen.getByText("Previous probe outcome · Attempt #4")).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: "Reteach: Product rule" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("heading", {
        name: /Worked example: derivative of/,
      }),
    ).toBeInTheDocument();
    expect(document.querySelector(".tutor-reteach .katex")).not.toBeNull();
    expect(document.querySelector(".tutor-reteach math")).not.toBeNull();
    expect(document.querySelector(".tutor-reteach__steps")?.textContent).toContain(
      "sin",
    );
    expect(document.querySelector(".tutor-reteach__answer .katex")).not.toBeNull();
    expect(screen.queryByLabelText("Answer")).toBeNull();

    await user.click(screen.getByRole("button", { name: "Continue" }));
    const continuedHeading = await screen.findByRole("heading", {
      name: /Derivative of/,
    });
    expect(continuedHeading).toBeInTheDocument();
    expect(screen.queryByText(/Reteach:/)).toBeNull();
    expect(screen.getByLabelText("u")).toHaveValue("");
    await waitFor(() => {
      expect(continuedHeading).toHaveFocus();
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

  it("announces a rotated probe's previous Unverified outcome separately and focuses the new step", async () => {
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
    const rotatedItem: TutorItemSummary = {
      id: "power-cube",
      conceptId: "power-rule",
      conceptName: "Power rule",
      title: "Derivative of x cubed",
      prompt: "Find the derivative of f(x) = x^3.",
      answerFields: ["answer"],
    };
    const rotatedSnapshot: TutorSessionSnapshot = {
      ...diagnosisSnapshot,
      revision: 5,
      item: rotatedItem,
      activeProbe: { conceptId: "power-rule", itemId: "power-cube" },
      probeCount: 1,
    };
    mockCommands((command, args) => {
      if (command === "start_or_resume_tutor") {
        return Promise.resolve(diagnosisSnapshot);
      }
      if (command === "preview_tutor_answer") {
        const itemId = (args as { itemId: string }).itemId;
        return Promise.resolve({
          itemId,
          fields: [{ field: "answer", normalized: "x +", display: "x" }],
        });
      }
      if (command === "submit_tutor_answer") {
        return Promise.resolve({
          attemptId: 4,
          verdict: {
            status: "unverified",
            stage: null,
            reason: { kind: "input" },
            field: "answer",
            message: "The expression could not be checked.",
          },
          session: rotatedSnapshot,
        } satisfies TutorSubmission);
      }
      return undefined;
    });

    render(<TutorView />);
    await screen.findByRole("heading", { name: /Derivative of/ });
    const input = screen.getByLabelText("Answer");
    await user.type(input, "x+");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));

    expect(
      await screen.findByText("Previous probe outcome · Attempt #4"),
    ).toBeInTheDocument();
    expect(screen.getByText("Previous outcome recorded. The new step is ready below.")).toBeInTheDocument();
    expect(
      screen.getByText(
        "The previous answer was Unverified: The expression could not be checked.",
      ),
    ).toBeInTheDocument();
    expect(screen.queryByText(/Your draft is still here/)).toBeNull();
    expect(screen.queryByText(/Edit the highlighted field/)).toBeNull();
    expect(screen.queryByText(/Check Answer:/)).toBeNull();

    const newHeading = screen.getByRole("heading", {
      name: /Derivative of x cubed/,
    });
    const newInput = screen.getByLabelText("Answer");
    expect(newInput).toHaveValue("");
    expect(newInput).not.toHaveAttribute("aria-invalid");
    expect(
      screen.queryByText("Answer: The expression could not be checked."),
    ).toBeNull();
    await waitFor(() => {
      expect(newHeading).toHaveFocus();
    });
  });

  it("does not carry probe edit instructions into a terminal Reteach", async () => {
    const user = userEvent.setup();
    const diagnosisSnapshot: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 4,
      phase: "diagnosis",
      conceptId: "product-rule",
      item: probeItem,
      activeProbe: { conceptId: "product-rule", itemId: "product-x-exp" },
      probeCount: 5,
    };
    const reteachSnapshot: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 5,
      phase: "reteach",
      conceptId: "product-rule",
      item: null,
      activeProbe: null,
      probeCount: 6,
      reteach: {
        conceptId: "product-rule",
        conceptName: "Product rule",
        uncertainty: "budgetExhausted",
        workedExample: {
          title: "Worked example: derivative of x*cos(x)",
          prompt: "Find the derivative of f(x) = x*cos(x).",
          steps: ["Take u = x and v = cos(x).", "Apply the product rule."],
          answer: "cos(x) - x*sin(x)",
        },
      },
    };
    mockCommands((command, args) => {
      if (command === "start_or_resume_tutor") {
        return Promise.resolve(diagnosisSnapshot);
      }
      if (command === "preview_tutor_answer") {
        const itemId = (args as { itemId: string }).itemId;
        return Promise.resolve({
          itemId,
          fields: [{ field: "answer", normalized: "x +", display: "x" }],
        });
      }
      if (command === "submit_tutor_answer") {
        return Promise.resolve({
          attemptId: 4,
          verdict: {
            status: "unverified",
            stage: null,
            reason: { kind: "input" },
            field: "answer",
            message: "The expression could not be checked.",
          },
          session: reteachSnapshot,
        } satisfies TutorSubmission);
      }
      return undefined;
    });

    render(<TutorView />);
    await screen.findByRole("heading", { name: /Derivative of/ });
    await user.type(screen.getByLabelText("Answer"), "x+");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));

    expect(
      await screen.findByText("Previous probe outcome · Attempt #4"),
    ).toBeInTheDocument();
    expect(
      screen.getByText(
        "The previous answer was Unverified: The expression could not be checked.",
      ),
    ).toBeInTheDocument();
    expect(screen.queryByText(/Your draft is still here/)).toBeNull();
    expect(screen.queryByText(/Edit the highlighted field/)).toBeNull();
    expect(screen.queryByText(/Retry saving attempt/)).toBeNull();
    expect(screen.queryByLabelText("Answer")).toBeNull();
    const reteachHeading = screen.getByRole("heading", {
      name: "Reteach: Product rule",
    });
    expect(screen.getByText(/conclusion remains inconclusive/)).toBeInTheDocument();
    await waitFor(() => {
      expect(reteachHeading).toHaveFocus();
    });
  });

  it("keeps Unverified field errors and draft for a same-item rewrite", async () => {
    const user = userEvent.setup();
    const unverifiedSnapshot: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 2,
    };
    const correctedItem: TutorItemSummary = {
      ...algebraItem,
      id: "algebra-factor-difference",
      title: "Factor a difference of squares",
      prompt: "Simplify (x^2 - 9)/(x - 3) for x not equal to 3.",
    };
    let submitCalls = 0;
    mockCommands((command, args) => {
      if (command === "preview_tutor_answer") {
        const itemId = (args as { itemId: string }).itemId;
        return Promise.resolve({
          itemId,
          fields: [
            {
              field: "answer",
              normalized: "x ^ 2 + 4 * x + 4",
              display: "x ^ 2 + 4 \\cdot x + 4",
            },
          ],
        });
      }
      if (command === "submit_tutor_answer") {
        submitCalls += 1;
        if (submitCalls === 1) {
          return Promise.resolve({
            attemptId: 1,
            verdict: {
              status: "unverified",
              stage: null,
              reason: { kind: "input" },
              field: "answer",
              message: "The expression could not be checked.",
            },
            session: unverifiedSnapshot,
          } satisfies TutorSubmission);
        }
        return Promise.resolve({
          attemptId: 2,
          verdict: { status: "verified", evidence: { validPoints: 20 } },
          session: {
            ...presentSnapshot,
            revision: 3,
            item: correctedItem,
          },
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
    await user.click(screen.getByRole("button", { name: "Check answer" }));

    expect(await screen.findByText("Saved attempt #1")).toBeInTheDocument();
    expect(screen.getByText("Your draft is still here. Edit the highlighted field and preview again.")).toBeInTheDocument();
    expect(screen.getByLabelText("Answer")).toHaveValue("x^2 + 4*x + 4");
    expect(screen.getByLabelText("Answer")).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByText("Answer: The expression could not be checked.")).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.getByLabelText("Answer")).toHaveFocus();
    });

    await user.type(input, "+0");
    expect(screen.queryByText(/Saved attempt #1/)).toBeNull();
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));
    expect(await screen.findByText("Previous attempt outcome · Attempt #2")).toBeInTheDocument();
    expect(screen.getByText("Numerical match on 20 valid points.")).toBeInTheDocument();
    expect(submitCalls).toBe(2);
  });

  it("does not copy previous Incorrect stage targeting onto a rotated probe field", async () => {
    const user = userEvent.setup();
    const oldProbe: TutorItemSummary = {
      id: "probe-a",
      conceptId: "product-rule",
      conceptName: "Product rule",
      title: "Probe A",
      prompt: "Find the result.",
      answerFields: ["result"],
    };
    const newProbe: TutorItemSummary = {
      ...oldProbe,
      id: "probe-b",
      title: "Probe B",
      prompt: "Find the result again.",
    };
    const diagnosisSnapshot: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 4,
      phase: "diagnosis",
      conceptId: "product-rule",
      item: oldProbe,
      activeProbe: { conceptId: "product-rule", itemId: "probe-a" },
      probeCount: 0,
    };
    mockCommands((command, args) => {
      if (command === "start_or_resume_tutor") {
        return Promise.resolve(diagnosisSnapshot);
      }
      if (command === "preview_tutor_answer") {
        const itemId = (args as { itemId: string }).itemId;
        return Promise.resolve({
          itemId,
          fields: [{ field: "result", normalized: "x", display: "x" }],
        });
      }
      if (command === "submit_tutor_answer") {
        return Promise.resolve({
          attemptId: 4,
          verdict: { status: "incorrect", stage: "result" },
          session: {
            ...diagnosisSnapshot,
            revision: 5,
            item: newProbe,
            activeProbe: { conceptId: "product-rule", itemId: "probe-b" },
            probeCount: 1,
          },
        } satisfies TutorSubmission);
      }
      return undefined;
    });

    render(<TutorView />);
    await screen.findByRole("heading", { name: "Probe A" });
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));

    expect(
      await screen.findByText("Previous probe outcome · Attempt #4"),
    ).toBeInTheDocument();
    expect(
      screen.getByText("The previous answer was Incorrect at stage Result."),
    ).toBeInTheDocument();
    expect(screen.queryByText(/Check Result:/)).toBeNull();
    const newInput = screen.getByLabelText("Result");
    expect(newInput).not.toHaveAttribute("aria-invalid");
    expect(newInput).toHaveValue("");
    const newHeading = screen.getByRole("heading", { name: "Probe B" });
    await waitFor(() => {
      expect(newHeading).toHaveFocus();
    });
  });

  it("renders real catalog prompt, hint and worked example math with KaTeX and MathML in valid containers", async () => {
    const catalog = JSON.parse(
      readFileSync(join(process.cwd(), "content", "tutor.json"), "utf8"),
    ) as {
      items: Array<{
        id: string;
        conceptId: string;
        title: string;
        prompt: string;
        hints: { guidingQuestion: string; ruleReminder: string };
        workedExample: {
          title: string;
          prompt: string;
          steps: string[];
          answer: string;
        };
      }>;
    };
    const raw = catalog.items.find(
      (item) => item.id === "algebra-expand-square",
    );
    if (raw === undefined) {
      throw new Error("missing algebra-expand-square");
    }
    const realItem: TutorItemSummary = {
      id: raw.id,
      conceptId: raw.conceptId,
      conceptName: "Algebraic manipulation",
      title: raw.title,
      prompt: raw.prompt,
      answerFields: ["answer"],
    };
    const realPresent: TutorSessionSnapshot = {
      ...presentSnapshot,
      item: realItem,
      hintLevel: 1,
      hint: {
        level: 1,
        kind: "guidingQuestion",
        text: raw.hints.guidingQuestion,
        source: "prepared",
      },
    };
    mockCommands((command) => {
      if (command === "start_or_resume_tutor") {
        return Promise.resolve(realPresent);
      }
      return undefined;
    });
    const first = render(<TutorView />);
    await screen.findByRole("heading", { name: "Expand a binomial square" });
    expect(document.querySelector(".tutor-exercise .katex")).not.toBeNull();
    expect(document.querySelector(".tutor-exercise math")).not.toBeNull();
    expect(document.querySelector(".tutor-hint .katex")).not.toBeNull();
    expect(document.querySelector(".tutor-hint math")).not.toBeNull();
    expect(
      first.container.querySelector("p .math-text, h3 .math-text, h4 .math-text, p div, h3 div, h4 div"),
    ).toBeNull();
    first.unmount();

    const realReteach: TutorSessionSnapshot = {
      ...presentSnapshot,
      phase: "reteach",
      item: null,
      reteach: {
        conceptId: raw.conceptId,
        conceptName: "Algebraic manipulation",
        uncertainty: null,
        workedExample: raw.workedExample,
      },
    };
    mockCommands((command) => {
      if (command === "start_or_resume_tutor") {
        return Promise.resolve(realReteach);
      }
      return undefined;
    });
    const second = render(<TutorView />);
    await screen.findByRole("heading", {
      name: "Reteach: Algebraic manipulation",
    });
    expect(document.querySelector(".tutor-reteach .katex")).not.toBeNull();
    expect(document.querySelector(".tutor-reteach math")).not.toBeNull();
    expect(
      document.querySelector(".tutor-reteach__steps .katex"),
    ).not.toBeNull();
    expect(
      document.querySelector(".tutor-reteach__answer .katex"),
    ).not.toBeNull();
    expect(
      second.container.querySelector("p .math-text, h3 .math-text, h4 .math-text, p div, h3 div, h4 div"),
    ).toBeNull();
  });

  it("defaults optional phrasing off and forwards the selected supported model when opted in", async () => {
    const user = userEvent.setup();
    const submitted: unknown[] = [];
    const phrasedHint: TutorHint = {
      level: 1,
      kind: "guidingQuestion",
      text: "How do you expand (a + b)^2 without omitting the middle term?",
      source: "ollama",
    };
    mockCommands((command, args) => {
      if (command === "preview_tutor_answer") {
        const itemId = (args as { itemId: string }).itemId;
        return Promise.resolve({
          itemId,
          fields: [{ field: "answer", normalized: "x ^ 2 + 2 * x + 4", display: "x" }],
        });
      }
      if (command === "submit_tutor_answer") {
        submitted.push(args);
        const phraseEnabled = (args as { phraseHints?: boolean })
          .phraseHints === true;
        return Promise.resolve({
          attemptId: submitted.length,
          verdict: { status: "incorrect", stage: null },
          session: {
            ...presentSnapshot,
            revision: 1 + submitted.length,
            hintLevel: 1,
            wrongCount: 1,
            hint: phraseEnabled ? phrasedHint : guidingHint,
          },
        } satisfies TutorSubmission);
      }
      return undefined;
    });

    const { unmount } = render(<PhrasingHarness model="qwen3.5:9b" />);
    await screen.findByRole("heading", { name: "Expand a binomial square" });
    const checkbox = screen.getByRole("checkbox", {
      name: "Use local Ollama to phrase hints",
    });
    expect(checkbox).not.toBeChecked();
    expect(screen.getByText(/selected model \(qwen3\.5:9b\)/)).toBeInTheDocument();

    const input = screen.getByLabelText("Answer");
    await user.type(input, "x^2 + 2*x + 4");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));
    expect(await screen.findByText("Saved attempt #1")).toBeInTheDocument();
    expect(submitted[0]).toEqual({
      sessionId: 1,
      revision: 1,
      answers: { answer: "x^2 + 2*x + 4" },
      phraseHints: false,
      model: "qwen3.5:9b",
      language: "en",
    });
    expect(screen.getByText("Prepared offline hint")).toBeInTheDocument();
    unmount();

    submitted.length = 0;
    render(<PhrasingHarness model="qwen3.5:9b" />);
    await screen.findByRole("heading", { name: "Expand a binomial square" });
    const optIn = screen.getByRole("checkbox", {
      name: "Use local Ollama to phrase hints",
    });
    await user.click(optIn);
    expect(optIn).toBeChecked();
    await user.type(screen.getByLabelText("Answer"), "x^2 + 2*x + 4");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));
    expect(await screen.findByText("Saved attempt #1")).toBeInTheDocument();
    expect(submitted[0]).toEqual({
      sessionId: 1,
      revision: 1,
      answers: { answer: "x^2 + 2*x + 4" },
      phraseHints: true,
      model: "qwen3.5:9b",
      language: "en",
    });
    expect(screen.getByText("Ollama phrasing")).toBeInTheDocument();
    expect(screen.queryByText("Prepared offline hint")).toBeNull();
  });

  function localizedCatalog() {
    return JSON.parse(
      readFileSync(join(process.cwd(), "content", "tutor.json"), "utf8"),
    ) as {
      conceptNames: { vi: Record<string, string> };
      items: Array<{
        id: string;
        conceptId: string;
        title: string;
        prompt: string;
        hints: { guidingQuestion: string; ruleReminder: string };
        vi: {
          title: string;
          prompt: string;
          hints: { guidingQuestion: string; ruleReminder: string };
          workedExample: {
            title: string;
            prompt: string;
            steps: string[];
            answer: string;
          };
        };
      }>;
    };
  }

  function localizedPresent(
    catalog: ReturnType<typeof localizedCatalog>,
    raw: ReturnType<typeof localizedCatalog>["items"][number],
    withHint: boolean,
  ): TutorSessionSnapshot {
    return {
      ...presentSnapshot,
      item: {
        id: raw.id,
        conceptId: raw.conceptId,
        conceptName: catalog.conceptNames.vi[raw.conceptId] ?? raw.conceptId,
        title: raw.vi.title,
        prompt: raw.vi.prompt,
        answerFields: ["answer"],
      },
      hintLevel: withHint ? 1 : 0,
      hint: withHint
        ? {
            level: 1,
            kind: "guidingQuestion",
            text: raw.vi.hints.guidingQuestion,
            source: "prepared",
          }
        : null,
    };
  }

  function LanguageSwitchHarness() {
    const { setLanguage } = useI18n();
    return (
      <div>
        <button type="button" onClick={() => setLanguage("vi")}>
          Switch to VI
        </button>
        <TutorView />
      </div>
    );
  }

  function BilingualLanguageHarness({
    phraseHints = false,
  }: { phraseHints?: boolean } = {}) {
    const { setLanguage } = useI18n();
    return (
      <div>
        <button type="button" onClick={() => setLanguage("en")}>
          Switch to EN
        </button>
        <button type="button" onClick={() => setLanguage("vi")}>
          Switch to VI
        </button>
        <TutorView phraseHints={phraseHints} />
      </div>
    );
  }

  function localizedWrongSnapshot(
    catalog: ReturnType<typeof localizedCatalog>,
    raw: ReturnType<typeof localizedCatalog>["items"][number],
    language: "en" | "vi",
  ): TutorSessionSnapshot {
    if (language === "vi") {
      return {
        ...localizedPresent(catalog, raw, true),
        revision: 2,
        hintLevel: 1,
        wrongCount: 1,
        hint: {
          level: 1,
          kind: "guidingQuestion",
          text: raw.vi.hints.guidingQuestion,
          source: "prepared",
        },
      };
    }
    return {
      ...presentSnapshot,
      revision: 2,
      hintLevel: 1,
      wrongCount: 1,
      hint: guidingHint,
    };
  }

  it("renders localized Vietnamese tutor authored content and controls with phrasing default off", async () => {
    const catalog = localizedCatalog();
    const raw = catalog.items.find(
      (item) => item.id === "algebra-expand-square",
    );
    if (raw === undefined) {
      throw new Error("missing algebra-expand-square");
    }
    const startCalls: unknown[] = [];
    mockCommands((command, args) => {
      if (command === "start_or_resume_tutor") {
        startCalls.push(args);
        return Promise.resolve(localizedPresent(catalog, raw, true));
      }
      return undefined;
    });

    render(
      <I18nProvider initialLanguage="vi">
        <TutorView selectedModel="qwen3.5:9b" />
      </I18nProvider>,
    );

    expect(
      await screen.findByRole("heading", {
        name: translate("vi", "tutorHeading"),
      }),
    ).toBeInTheDocument();
    expect(
      await screen.findByRole("heading", { name: raw.vi.title }),
    ).toBeInTheDocument();
    expect(startCalls).toEqual([{ language: "vi" }]);
    expect(
      screen.getAllByText(
        catalog.conceptNames.vi[raw.conceptId] ?? raw.conceptId,
      ).length,
    ).toBeGreaterThan(0);
    expect(
      screen.getByText(translate("vi", "tutorFactSkill")),
    ).toBeInTheDocument();
    expect(
      screen.getByText(translate("vi", "tutorGuidedItem")),
    ).toBeInTheDocument();
    expect(
      screen.queryByText("Expand a binomial square"),
    ).toBeNull();
    const exerciseText = document.querySelector(".tutor-exercise .lede")?.textContent ?? "";
    expect(exerciseText).toContain(raw.vi.prompt.split(" ")[0]);
    expect(document.querySelector(".tutor-exercise .katex")).not.toBeNull();
    expect(document.querySelector(".tutor-exercise math")).not.toBeNull();
    const hintText = document.querySelector(".tutor-hint")?.textContent ?? "";
    expect(hintText).toContain(raw.vi.hints.guidingQuestion.split(" ")[0]);
    expect(hintText).not.toContain(raw.vi.hints.ruleReminder);
    expect(document.querySelector(".tutor-hint .katex")).not.toBeNull();
    const phraseToggle = screen.getByRole("checkbox", {
      name: translate("vi", "tutorPhrasingLabel"),
    });
    expect(phraseToggle).not.toBeChecked();
    expect(
      screen.getByText(
        translate("vi", "tutorPhrasingHint", { model: "qwen3.5:9b" }),
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByLabelText(translate("vi", "tutorFieldAnswer")),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: translate("vi", "tutorPreview") }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: translate("vi", "tutorConfirm") }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: translate("vi", "tutorCheck") }),
    ).toBeInTheDocument();
  });

  it("renders localized Vietnamese worked-example text with KaTeX and translated labels", async () => {
    const catalog = localizedCatalog();
    const raw = catalog.items.find(
      (item) => item.id === "algebra-expand-square",
    );
    if (raw === undefined) {
      throw new Error("missing algebra-expand-square");
    }
    const conceptName =
      catalog.conceptNames.vi[raw.conceptId] ?? raw.conceptId;
    const reteachSnapshot: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 4,
      phase: "reteach",
      item: null,
      reteach: {
        conceptId: raw.conceptId,
        conceptName,
        uncertainty: "noHypotheses",
        workedExample: raw.vi.workedExample,
      },
    };
    mockCommands((command) => {
      if (command === "start_or_resume_tutor") {
        return Promise.resolve(reteachSnapshot);
      }
      return undefined;
    });

    render(
      <I18nProvider initialLanguage="vi">
        <TutorView />
      </I18nProvider>,
    );

    expect(
      await screen.findByRole("heading", {
        name: translate("vi", "tutorReteachHeading", { concept: conceptName }),
      }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: raw.vi.workedExample.title }),
    ).toBeInTheDocument();
    expect(
      screen.getByText(translate("vi", "tutorUncertaintyNoHypotheses")),
    ).toBeInTheDocument();
    expect(
      document.querySelectorAll(".tutor-reteach__steps li"),
    ).toHaveLength(raw.vi.workedExample.steps.length);
    expect(document.querySelector(".tutor-reteach .katex")).not.toBeNull();
    expect(document.querySelector(".tutor-reteach math")).not.toBeNull();
    expect(
      document.querySelector(".tutor-reteach__answer .katex"),
    ).not.toBeNull();
    expect(
      screen.getByRole("button", { name: translate("vi", "tutorContinue") }),
    ).toBeInTheDocument();
    expect(
      screen.queryByText("Worked example: expand (x + 5)^2"),
    ).toBeNull();
  });

  it("reloads localized authored content when the existing language state switches", async () => {
    const user = userEvent.setup();
    const catalog = localizedCatalog();
    const raw = catalog.items.find(
      (item) => item.id === "algebra-expand-square",
    );
    if (raw === undefined) {
      throw new Error("missing algebra-expand-square");
    }
    const languageCalls: unknown[] = [];
    mockCommands((command, args) => {
      if (command === "start_or_resume_tutor") {
        languageCalls.push(args);
        const language = (args as { language?: string } | undefined)?.language;
        return Promise.resolve(
          language === "vi"
            ? localizedPresent(catalog, raw, false)
            : presentSnapshot,
        );
      }
      return undefined;
    });

    render(
      <I18nProvider initialLanguage="en">
        <LanguageSwitchHarness />
      </I18nProvider>,
    );

    expect(
      await screen.findByRole("heading", { name: "Expand a binomial square" }),
    ).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Switch to VI" }));
    expect(
      await screen.findByRole("heading", { name: raw.vi.title }),
    ).toBeInTheDocument();
    expect(languageCalls).toEqual([{ language: "en" }, { language: "vi" }]);
    expect(
      screen.queryByRole("heading", { name: "Expand a binomial square" }),
    ).toBeNull();
  });

  it("preserves the Tutor draft, preview and confirmation across language switches in both directions", async () => {
    const user = userEvent.setup();
    const catalog = localizedCatalog();
    const raw = catalog.items.find(
      (item) => item.id === "algebra-expand-square",
    );
    if (raw === undefined) {
      throw new Error("missing algebra-expand-square");
    }
    const languageCalls: unknown[] = [];
    mockCommands((command, args) => {
      if (command === "start_or_resume_tutor") {
        languageCalls.push(args);
        const language = (args as { language?: string } | undefined)?.language;
        return Promise.resolve(
          language === "vi"
            ? localizedPresent(catalog, raw, false)
            : presentSnapshot,
        );
      }
      if (command === "preview_tutor_answer") {
        return Promise.resolve(algebraPreview);
      }
      return undefined;
    });

    render(
      <I18nProvider initialLanguage="en">
        <BilingualLanguageHarness />
      </I18nProvider>,
    );
    await screen.findByRole("heading", { name: "Expand a binomial square" });
    const input = screen.getByLabelText("Answer");
    await user.type(input, "x^2 + 4*x + 4");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    expect(await screen.findByText("Interpreted formulas")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    expect(
      screen.getByText("Formulas confirmed. Ready to check."),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Switch to VI" }));
    await waitFor(() => {
      expect(document.querySelector("#tutor-item-title")?.textContent).toBe(
        raw.vi.title,
      );
    });
    expect(
      screen.getByLabelText(translate("vi", "tutorFieldAnswer")),
    ).toHaveValue("x^2 + 4*x + 4");
    expect(
      screen.getByText(translate("vi", "tutorPreviewHeading")),
    ).toBeInTheDocument();
    expect(
      screen.getByText(translate("vi", "tutorConfirmed")),
    ).toBeInTheDocument();
    expect(languageCalls).toEqual([{ language: "en" }, { language: "vi" }]);

    await user.click(screen.getByRole("button", { name: "Switch to EN" }));
    await waitFor(() => {
      expect(document.querySelector("#tutor-item-title")?.textContent).toBe(
        raw.title,
      );
    });
    expect(screen.getByLabelText("Answer")).toHaveValue("x^2 + 4*x + 4");
    expect(screen.getByText("Interpreted formulas")).toBeInTheDocument();
    expect(
      screen.getByText("Formulas confirmed. Ready to check."),
    ).toBeInTheDocument();
    expect(languageCalls).toEqual([
      { language: "en" },
      { language: "vi" },
      { language: "en" },
    ]);
  });

  it("does not carry a Tutor draft onto a new item returned after a language switch", async () => {
    const user = userEvent.setup();
    const catalog = localizedCatalog();
    const raw = catalog.items.find(
      (item) => item.id === "algebra-expand-square",
    );
    const nextRaw = catalog.items.find(
      (item) => item.id === "algebra-factor-difference",
    );
    if (raw === undefined || nextRaw === undefined) {
      throw new Error("missing algebra items");
    }
    const nextViSnapshot: TutorSessionSnapshot = {
      ...localizedPresent(catalog, raw, false),
      revision: 2,
      item: {
        id: nextRaw.id,
        conceptId: nextRaw.conceptId,
        conceptName:
          catalog.conceptNames.vi[nextRaw.conceptId] ?? nextRaw.conceptId,
        title: nextRaw.vi.title,
        prompt: nextRaw.vi.prompt,
        answerFields: ["answer"],
      },
    };
    mockCommands((command, args) => {
      if (command === "start_or_resume_tutor") {
        const language = (args as { language?: string } | undefined)?.language;
        return Promise.resolve(
          language === "vi" ? nextViSnapshot : presentSnapshot,
        );
      }
      return undefined;
    });

    render(
      <I18nProvider initialLanguage="en">
        <BilingualLanguageHarness />
      </I18nProvider>,
    );
    await screen.findByRole("heading", { name: "Expand a binomial square" });
    await user.type(screen.getByLabelText("Answer"), "x^2 + 4*x + 4");
    await user.click(screen.getByRole("button", { name: "Switch to VI" }));
    await waitFor(() => {
      expect(document.querySelector("#tutor-item-title")?.textContent).toBe(
        nextRaw.vi.title,
      );
    });
    expect(
      screen.getByLabelText(translate("vi", "tutorFieldAnswer")),
    ).toHaveValue("");
  });

  it("keeps the latest language, draft and feedback when a pending submit resolves after the language refresh", async () => {
    const user = userEvent.setup();
    const catalog = localizedCatalog();
    const raw = catalog.items.find(
      (item) => item.id === "algebra-expand-square",
    );
    if (raw === undefined) {
      throw new Error("missing algebra-expand-square");
    }
    const languageRefresh = deferred<TutorSessionSnapshot>();
    const pendingSubmit = deferred<TutorSubmission>();
    const submitCalls: unknown[] = [];
    mockCommands((command, args) => {
      if (command === "start_or_resume_tutor") {
        const language = (args as { language?: string } | undefined)?.language;
        return language === "vi"
          ? languageRefresh.promise
          : Promise.resolve(presentSnapshot);
      }
      if (command === "preview_tutor_answer") {
        return Promise.resolve(algebraPreview);
      }
      if (command === "submit_tutor_answer") {
        submitCalls.push(args);
        return pendingSubmit.promise;
      }
      return undefined;
    });

    render(
      <I18nProvider initialLanguage="en">
        <BilingualLanguageHarness phraseHints />
      </I18nProvider>,
    );
    await screen.findByRole("heading", { name: "Expand a binomial square" });
    await user.type(screen.getByLabelText("Answer"), "x^2 + 2*x + 4");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));
    await waitFor(() => {
      expect(submitCalls).toHaveLength(1);
    });
    expect(submitCalls[0]).toEqual({
      sessionId: 1,
      revision: 1,
      answers: { answer: "x^2 + 2*x + 4" },
      phraseHints: true,
      model: "qwen3.5:4b",
      language: "en",
    });

    await user.click(screen.getByRole("button", { name: "Switch to VI" }));
    await act(async () => {
      languageRefresh.resolve(
        localizedWrongSnapshot(catalog, raw, "vi"),
      );
    });
    await waitFor(() => {
      expect(document.querySelector("#tutor-item-title")?.textContent).toBe(
        raw.vi.title,
      );
    });

    await act(async () => {
      pendingSubmit.resolve({
        attemptId: 1,
        verdict: { status: "incorrect", stage: null },
        session: localizedWrongSnapshot(catalog, raw, "en"),
      });
    });

    await waitFor(() => {
      expect(document.querySelector("#tutor-item-title")?.textContent).toBe(
        raw.vi.title,
      );
    });
    const viInput = screen.getByLabelText(
      translate("vi", "tutorFieldAnswer"),
    );
    expect(viInput).toHaveValue("x^2 + 2*x + 4");
    expect(viInput).toBeEnabled();
    expect(
      screen.getByText(translate("vi", "practiceSavedAttempt", { id: 1 })),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("heading", {
        name: translate("vi", "practiceIncorrect"),
      }),
    ).toBeInTheDocument();
    expect(
      screen.queryByText(translate("vi", "tutorConfirmed")),
    ).toBeNull();
    expect(
      screen.getByRole("button", { name: translate("vi", "tutorCheck") }),
    ).toBeDisabled();
    const hintText = document.querySelector(".tutor-hint")?.textContent ?? "";
    expect(hintText).toContain(raw.vi.hints.guidingQuestion.split(" ")[0]);
    expect(
      screen.queryByRole("heading", { name: raw.title }),
    ).toBeNull();
  });

  it("keeps the latest language, draft and feedback when a pending submit resolves before the language refresh", async () => {
    const user = userEvent.setup();
    const catalog = localizedCatalog();
    const raw = catalog.items.find(
      (item) => item.id === "algebra-expand-square",
    );
    if (raw === undefined) {
      throw new Error("missing algebra-expand-square");
    }
    const languageRefresh = deferred<TutorSessionSnapshot>();
    const pendingSubmit = deferred<TutorSubmission>();
    mockCommands((command, args) => {
      if (command === "start_or_resume_tutor") {
        const language = (args as { language?: string } | undefined)?.language;
        return language === "vi"
          ? languageRefresh.promise
          : Promise.resolve(presentSnapshot);
      }
      if (command === "preview_tutor_answer") {
        return Promise.resolve(algebraPreview);
      }
      if (command === "submit_tutor_answer") {
        return pendingSubmit.promise;
      }
      return undefined;
    });

    render(
      <I18nProvider initialLanguage="en">
        <BilingualLanguageHarness phraseHints />
      </I18nProvider>,
    );
    await screen.findByRole("heading", { name: "Expand a binomial square" });
    await user.type(screen.getByLabelText("Answer"), "x^2 + 2*x + 4");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));
    await user.click(screen.getByRole("button", { name: "Switch to VI" }));

    await act(async () => {
      pendingSubmit.resolve({
        attemptId: 1,
        verdict: { status: "incorrect", stage: null },
        session: localizedWrongSnapshot(catalog, raw, "en"),
      });
    });
    await act(async () => {
      languageRefresh.resolve(
        localizedWrongSnapshot(catalog, raw, "vi"),
      );
    });

    await waitFor(() => {
      expect(document.querySelector("#tutor-item-title")?.textContent).toBe(
        raw.vi.title,
      );
    });
    const viInput = screen.getByLabelText(
      translate("vi", "tutorFieldAnswer"),
    );
    expect(viInput).toHaveValue("x^2 + 2*x + 4");
    expect(viInput).toBeEnabled();
    expect(
      screen.getByText(translate("vi", "practiceSavedAttempt", { id: 1 })),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("heading", {
        name: translate("vi", "practiceIncorrect"),
      }),
    ).toBeInTheDocument();
    expect(
      screen.queryByText(translate("vi", "tutorConfirmed")),
    ).toBeNull();
    expect(
      screen.queryByRole("heading", { name: raw.title }),
    ).toBeNull();
  });

  it("ignores an older language refresh that resolves after a newer committed submission", async () => {
    const user = userEvent.setup();
    const catalog = localizedCatalog();
    const raw = catalog.items.find(
      (item) => item.id === "algebra-expand-square",
    );
    if (raw === undefined) {
      throw new Error("missing algebra-expand-square");
    }
    const staleRefresh = deferred<TutorSessionSnapshot>();
    const pendingSubmit = deferred<TutorSubmission>();
    let viRefreshCalls = 0;
    mockCommands((command, args) => {
      if (command === "start_or_resume_tutor") {
        const language = (args as { language?: string } | undefined)?.language;
        if (language === "vi") {
          viRefreshCalls += 1;
          return viRefreshCalls === 1
            ? staleRefresh.promise
            : Promise.resolve(
                localizedWrongSnapshot(catalog, raw, "vi"),
              );
        }
        return Promise.resolve(presentSnapshot);
      }
      if (command === "preview_tutor_answer") {
        return Promise.resolve(algebraPreview);
      }
      if (command === "submit_tutor_answer") {
        return pendingSubmit.promise;
      }
      return undefined;
    });

    render(
      <I18nProvider initialLanguage="en">
        <BilingualLanguageHarness phraseHints />
      </I18nProvider>,
    );
    await screen.findByRole("heading", { name: "Expand a binomial square" });
    await user.type(screen.getByLabelText("Answer"), "x^2 + 2*x + 4");
    await user.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText("Interpreted formulas");
    await user.click(screen.getByRole("button", { name: "Confirm formulas" }));
    await user.click(screen.getByRole("button", { name: "Check answer" }));
    await user.click(screen.getByRole("button", { name: "Switch to VI" }));

    await act(async () => {
      pendingSubmit.resolve({
        attemptId: 1,
        verdict: { status: "incorrect", stage: null },
        session: localizedWrongSnapshot(catalog, raw, "en"),
      });
    });
    await act(async () => {
      staleRefresh.resolve(localizedPresent(catalog, raw, false));
    });

    await waitFor(() => {
      expect(viRefreshCalls).toBe(2);
      expect(document.querySelector("#tutor-item-title")?.textContent).toBe(
        raw.vi.title,
      );
    });
    const viInput = screen.getByLabelText(
      translate("vi", "tutorFieldAnswer"),
    );
    expect(viInput).toHaveValue("x^2 + 2*x + 4");
    expect(
      screen.getByText(translate("vi", "practiceSavedAttempt", { id: 1 })),
    ).toBeInTheDocument();
    expect(document.querySelector(".tutor-hint")).not.toBeNull();
    expect(
      screen.queryByText(translate("vi", "tutorConfirmed")),
    ).toBeNull();
    expect(
      screen.queryByRole("heading", { name: raw.title }),
    ).toBeNull();
  });

  it("keeps the latest language when a stale restart response resolves after the language refresh", async () => {
    const user = userEvent.setup();
    const catalog = localizedCatalog();
    const raw = catalog.items.find(
      (item) => item.id === "algebra-expand-square",
    );
    if (raw === undefined) {
      throw new Error("missing algebra-expand-square");
    }
    const restartedVi: TutorSessionSnapshot = {
      ...localizedPresent(catalog, raw, false),
      sessionId: 2,
    };
    const restartedEn: TutorSessionSnapshot = {
      ...presentSnapshot,
      sessionId: 2,
    };
    const pendingRestart = deferred<TutorSessionSnapshot>();
    let restartedCommitted = false;
    mockCommands((command, args) => {
      if (command === "start_or_resume_tutor") {
        const language = (args as { language?: string } | undefined)?.language;
        if (language === "vi" && restartedCommitted) {
          return Promise.resolve(restartedVi);
        }
        return Promise.reject({
          code: "TUTOR_SESSION_CORRUPT",
          message: "corrupt legacy session",
        });
      }
      if (command === "restart_tutor_session") {
        expect(args).toEqual({ language: "en" });
        restartedCommitted = true;
        return pendingRestart.promise;
      }
      return undefined;
    });

    render(
      <I18nProvider initialLanguage="en">
        <BilingualLanguageHarness />
      </I18nProvider>,
    );
    expect(await screen.findByText("Could not load Tutor")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Restart session" }));
    await user.click(screen.getByRole("button", { name: "Switch to VI" }));
    await waitFor(() => {
      expect(document.querySelector("#tutor-item-title")?.textContent).toBe(
        raw.vi.title,
      );
    });

    await act(async () => {
      pendingRestart.resolve(restartedEn);
    });

    await waitFor(() => {
      expect(document.querySelector("#tutor-item-title")?.textContent).toBe(
        raw.vi.title,
      );
    });
    expect(
      screen.queryByRole("heading", { name: raw.title }),
    ).toBeNull();
    expect(
      screen.getByLabelText(translate("vi", "tutorFieldAnswer")),
    ).toHaveValue("");
  });

  it("keeps the latest language when a stale continue response resolves after the language refresh", async () => {
    const user = userEvent.setup();
    const catalog = localizedCatalog();
    const raw = catalog.items.find(
      (item) => item.id === "algebra-expand-square",
    );
    const nextRaw = catalog.items.find(
      (item) => item.id === "algebra-factor-difference",
    );
    if (raw === undefined || nextRaw === undefined) {
      throw new Error("missing algebra items");
    }
    const reteachSnapshot: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 5,
      phase: "reteach",
      item: null,
      reteach: {
        conceptId: raw.conceptId,
        conceptName: "Algebraic manipulation",
        uncertainty: null,
        workedExample: {
          title: "Worked example: expand (x + 5)^2",
          prompt: "Simplify (x + 5)^2.",
          steps: [
            "Write (x + 5)(x + 5).",
            "Combine terms to x^2 + 10x + 25.",
          ],
          answer: "x^2 + 10*x + 25",
        },
      },
    };
    const nextItemVi: TutorItemSummary = {
      id: nextRaw.id,
      conceptId: nextRaw.conceptId,
      conceptName:
        catalog.conceptNames.vi[nextRaw.conceptId] ?? nextRaw.conceptId,
      title: nextRaw.vi.title,
      prompt: nextRaw.vi.prompt,
      answerFields: ["answer"],
    };
    const nextItemEn: TutorItemSummary = {
      id: nextRaw.id,
      conceptId: nextRaw.conceptId,
      conceptName: "Algebraic manipulation",
      title: nextRaw.title,
      prompt: nextRaw.prompt,
      answerFields: ["answer"],
    };
    const continuedVi: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 6,
      conceptId: nextRaw.conceptId,
      item: nextItemVi,
    };
    const continuedEn: TutorSessionSnapshot = {
      ...presentSnapshot,
      revision: 6,
      conceptId: nextRaw.conceptId,
      item: nextItemEn,
    };
    const pendingContinue = deferred<TutorSessionSnapshot>();
    let continuedCommitted = false;
    mockCommands((command, args) => {
      if (command === "start_or_resume_tutor") {
        const language = (args as { language?: string } | undefined)?.language;
        if (language === "vi" && continuedCommitted) {
          return Promise.resolve(continuedVi);
        }
        return Promise.resolve(reteachSnapshot);
      }
      if (command === "continue_tutor") {
        expect(args).toEqual({ sessionId: 1, revision: 5, language: "en" });
        continuedCommitted = true;
        return pendingContinue.promise;
      }
      return undefined;
    });

    render(
      <I18nProvider initialLanguage="en">
        <BilingualLanguageHarness />
      </I18nProvider>,
    );
    expect(
      await screen.findByRole("heading", {
        name: "Reteach: Algebraic manipulation",
      }),
    ).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Continue" }));
    await user.click(screen.getByRole("button", { name: "Switch to VI" }));
    await waitFor(() => {
      expect(document.querySelector("#tutor-item-title")?.textContent).toBe(
        nextRaw.vi.title,
      );
    });

    await act(async () => {
      pendingContinue.resolve(continuedEn);
    });

    await waitFor(() => {
      expect(document.querySelector("#tutor-item-title")?.textContent).toBe(
        nextRaw.vi.title,
      );
    });
    expect(
      screen.queryByRole("heading", { name: nextRaw.title }),
    ).toBeNull();
    expect(
      screen.getByLabelText(translate("vi", "tutorFieldAnswer")),
    ).toHaveValue("");
  });
});

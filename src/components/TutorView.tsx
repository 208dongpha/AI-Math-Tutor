import { useEffect, useRef, useState } from "react";

import {
  DEFAULT_MODEL,
  continueTutor,
  previewTutorAnswer,
  restartTutorSession,
  startOrResumeTutor,
  submitTutorAnswer,
  toApiError,
} from "../api";
import { formatAuthoredMath } from "../authoredMath";
import { describeError } from "../messages";
import type {
  ApiError,
  DecompositionStage,
  TutorAnswers,
  TutorPhase,
  TutorPreview,
  TutorSessionSnapshot,
  TutorVerdict,
} from "../types";
import { MathText } from "./MathText";

type LoadState =
  | { status: "loading" }
  | { status: "ready"; snapshot: TutorSessionSnapshot }
  | { status: "error"; error: ApiError };

type Feedback = {
  attemptId: number;
  verdict: TutorVerdict;
  exerciseUnchanged: boolean;
  previousPhase: TutorPhase;
  targetField: string | null;
};

const EMPTY_FIELDS: string[] = [];

const RESTARTABLE_CODES = new Set([
  "TUTOR_CONTENT_VERSION_MISMATCH",
  "TUTOR_SESSION_CORRUPT",
]);

const STAGE_LABELS: Record<DecompositionStage, string> = {
  exercise: "Exercise",
  recomposition: "Recomposition",
  uDerivative: "u'",
  vDerivative: "v'",
  outerDerivative: "Outer derivative",
  innerDerivative: "Inner derivative",
  result: "Result",
};

const STAGE_FIELDS: Partial<Record<DecompositionStage, string>> = {
  uDerivative: "uPrime",
  vDerivative: "vPrime",
  outerDerivative: "outerPrime",
  innerDerivative: "innerPrime",
  result: "result",
};

const FIELD_LABELS: Record<string, string> = {
  answer: "Answer",
  u: "u",
  v: "v",
  uPrime: "u'",
  vPrime: "v'",
  outer: "Outer function",
  inner: "Inner function",
  outerPrime: "Outer derivative",
  innerPrime: "Inner derivative",
  result: "Result",
};

const FIELD_HINTS: Record<string, string> = {
  answer: "Enter the simplified expression or value.",
  u: "First factor.",
  v: "Second factor.",
  uPrime: "Derivative of u.",
  vPrime: "Derivative of v.",
  outer: "Outer function h(t).",
  inner: "Inner function g(x).",
  outerPrime: "Derivative of the outer function h'(t).",
  innerPrime: "Derivative of the inner function g'(x).",
  result: "Apply the rule and simplify the result.",
};

function fieldLabel(field: string): string {
  return FIELD_LABELS[field] ?? field;
}

function completeAnswers(fields: string[], answers: TutorAnswers): TutorAnswers {
  const complete: TutorAnswers = {};
  for (const field of fields) {
    complete[field] = answers[field] ?? "";
  }
  return complete;
}

function focusAndReveal(element: HTMLElement | null): void {
  if (element === null) {
    return;
  }
  element.focus({ preventScroll: true });
  if (typeof element.scrollIntoView === "function") {
    element.scrollIntoView({ block: "nearest" });
  }
}

function uncertaintyMessage(
  uncertainty: "noHypotheses" | "budgetExhausted",
): string {
  if (uncertainty === "noHypotheses") {
    return "No specific error pattern was identified, so this review revisits the original skill and is provisional.";
  }
  return "The diagnosis used all six probes without confirming a gap, so this review revisits the original skill and the conclusion remains inconclusive.";
}

function feedbackText(feedback: Feedback): string {
  const { verdict } = feedback;
  if (verdict.status === "verified") {
    return `Numerical match on ${verdict.evidence.validPoints} valid points.`;
  }
  if (verdict.status === "incorrect") {
    if (verdict.stage === null) {
      return feedback.exerciseUnchanged
        ? "The submitted answer is incorrect. Use the feedback and try again."
        : "The previous answer was Incorrect.";
    }
    const stageField = STAGE_FIELDS[verdict.stage];
    if (!feedback.exerciseUnchanged) {
      return `The previous answer was Incorrect at stage ${STAGE_LABELS[verdict.stage]}.`;
    }
    if (stageField === undefined) {
      return `Incorrect at stage ${STAGE_LABELS[verdict.stage]}.`;
    }
    return `Check ${fieldLabel(stageField)}: mismatch at stage ${STAGE_LABELS[verdict.stage]}.`;
  }
  if (!feedback.exerciseUnchanged) {
    return `The previous answer was Unverified: ${verdict.message}`;
  }
  return verdict.field === null
    ? verdict.message
    : `Check ${fieldLabel(verdict.field)}: ${verdict.message}`;
}

export function TutorView({
  selectedModel = DEFAULT_MODEL,
  phraseHints = false,
  onPhraseHintsChange,
  onOpenPractice,
}: {
  selectedModel?: string;
  phraseHints?: boolean;
  onPhraseHintsChange?: (enabled: boolean) => void;
  onOpenPractice?: () => void;
} = {}) {
  const [loadState, setLoadState] = useState<LoadState>({ status: "loading" });
  const [loadNonce, setLoadNonce] = useState(0);
  const [answers, setAnswers] = useState<TutorAnswers>({});
  const [preview, setPreview] = useState<TutorPreview | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [previewing, setPreviewing] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [continuing, setContinuing] = useState(false);
  const [restarting, setRestarting] = useState(false);
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});
  const [previewError, setPreviewError] = useState<ApiError | null>(null);
  const [submitError, setSubmitError] = useState<ApiError | null>(null);
  const [restartError, setRestartError] = useState<ApiError | null>(null);
  const [feedback, setFeedback] = useState<Feedback | null>(null);

  const submittingRef = useRef(false);
  const continuingRef = useRef(false);
  const restartingRef = useRef(false);
  const previewRequestRef = useRef(0);
  const feedbackHeadingRef = useRef<HTMLHeadingElement | null>(null);
  const stepHeadingRef = useRef<HTMLHeadingElement | null>(null);
  const fieldRefs = useRef<Record<string, HTMLInputElement | null>>({});
  const focusStepRef = useRef(false);

  useEffect(() => {
    let cancelled = false;
    setLoadState({ status: "loading" });
    void startOrResumeTutor()
      .then((snapshot) => {
        if (cancelled) {
          return;
        }
        previewRequestRef.current += 1;
        setAnswers({});
        setPreview(null);
        setConfirmed(false);
        setPreviewing(false);
        setFieldErrors({});
        setPreviewError(null);
        setSubmitError(null);
        setRestartError(null);
        setFeedback(null);
        focusStepRef.current = true;
        setLoadState({ status: "ready", snapshot });
      })
      .catch((error: unknown) => {
        if (cancelled) {
          return;
        }
        setLoadState({ status: "error", error: toApiError(error) });
      });
    return () => {
      cancelled = true;
    };
  }, [loadNonce]);

  useEffect(() => {
    if (feedback !== null) {
      focusAndReveal(feedbackHeadingRef.current);
    }
  }, [feedback]);

  useEffect(() => {
    if (focusStepRef.current) {
      focusStepRef.current = false;
      focusAndReveal(stepHeadingRef.current);
    }
  }, [loadState]);

  useEffect(() => {
    const firstError = Object.keys(fieldErrors)[0];
    if (firstError !== undefined) {
      focusAndReveal(fieldRefs.current[firstError] ?? null);
    }
  }, [fieldErrors]);

  const snapshot =
    loadState.status === "ready" ? loadState.snapshot : null;
  const item = snapshot?.item ?? null;
  const fields = item?.answerFields ?? EMPTY_FIELDS;
  const busy = previewing || submitting || continuing || restarting;

  const reloadLatestSession = () => {
    setSubmitError(null);
    setPreviewError(null);
    setLoadNonce((nonce) => nonce + 1);
  };

  const restartSession = async () => {
    if (restartingRef.current) {
      return;
    }
    restartingRef.current = true;
    setRestarting(true);
    setRestartError(null);
    try {
      const next = await restartTutorSession();
      previewRequestRef.current += 1;
      setAnswers({});
      setPreview(null);
      setConfirmed(false);
      setPreviewing(false);
      setFieldErrors({});
      setPreviewError(null);
      setSubmitError(null);
      setFeedback(null);
      focusStepRef.current = true;
      setLoadState({ status: "ready", snapshot: next });
    } catch (error: unknown) {
      setRestartError(toApiError(error));
    } finally {
      restartingRef.current = false;
      setRestarting(false);
    }
  };

  const updateAnswer = (field: string, value: string) => {
    setAnswers((current) => ({ ...current, [field]: value }));
    previewRequestRef.current += 1;
    setPreview(null);
    setConfirmed(false);
    setPreviewing(false);
    setFieldErrors({});
    setPreviewError(null);
    setSubmitError(null);
    setFeedback(null);
  };

  const runPreview = async () => {
    if (item === null || busy || previewing) {
      return;
    }
    const itemId = item.id;
    const requestId = previewRequestRef.current + 1;
    previewRequestRef.current = requestId;
    setPreviewing(true);
    setPreview(null);
    setConfirmed(false);
    setFieldErrors({});
    setPreviewError(null);
    setSubmitError(null);
    setFeedback(null);
    try {
      const response = await previewTutorAnswer(
        itemId,
        completeAnswers(fields, answers),
      );
      if (requestId !== previewRequestRef.current) {
        return;
      }
      setPreview(response);
    } catch (error: unknown) {
      if (requestId !== previewRequestRef.current) {
        return;
      }
      const apiError = toApiError(error);
      if (
        apiError.field !== undefined &&
        fields.includes(apiError.field)
      ) {
        setFieldErrors({ [apiError.field]: describeError(apiError) });
      } else {
        setPreviewError(apiError);
      }
    } finally {
      if (requestId === previewRequestRef.current) {
        setPreviewing(false);
      }
    }
  };

  const confirmPreview = () => {
    if (preview !== null && !busy) {
      setConfirmed(true);
    }
  };

  const submitCurrent = async () => {
    if (
      snapshot === null ||
      item === null ||
      preview === null ||
      !confirmed ||
      submittingRef.current ||
      busy
    ) {
      return;
    }
    const previousItemId = item.id;
    const previousPhase = snapshot.phase;
    const submittedFields = fields;
    const submittedAnswers = completeAnswers(submittedFields, answers);
    submittingRef.current = true;
    setSubmitting(true);
    setSubmitError(null);
    setFieldErrors({});
    try {
      const submission = await submitTutorAnswer(
        snapshot.sessionId,
        snapshot.revision,
        submittedAnswers,
        { phraseHints, model: selectedModel },
      );
      const unchangedExercise =
        (submission.session.phase === "present" ||
          submission.session.phase === "diagnosis") &&
        submission.session.phase === previousPhase &&
        submission.session.item?.id === previousItemId;
      const keepDraft =
        submission.verdict.status !== "verified" && unchangedExercise;
      if (!keepDraft) {
        setAnswers({});
      }
      previewRequestRef.current += 1;
      setPreview(null);
      setConfirmed(false);
      setPreviewError(null);
      let nextFieldErrors: Record<string, string> = {};
      let targetField: string | null = null;
      if (unchangedExercise) {
        if (
          submission.verdict.status === "unverified" &&
          submission.verdict.field !== null &&
          submittedFields.includes(submission.verdict.field)
        ) {
          nextFieldErrors = {
            [submission.verdict.field]: submission.verdict.message,
          };
          targetField = submission.verdict.field;
        } else if (
          submission.verdict.status === "incorrect" &&
          submission.verdict.stage !== null
        ) {
          targetField = STAGE_FIELDS[submission.verdict.stage] ?? null;
        }
      }
      setFieldErrors(nextFieldErrors);
      focusStepRef.current = !unchangedExercise;
      setFeedback({
        attemptId: submission.attemptId,
        verdict: submission.verdict,
        exerciseUnchanged: unchangedExercise,
        previousPhase,
        targetField,
      });
      setLoadState({ status: "ready", snapshot: submission.session });
    } catch (error: unknown) {
      const apiError = toApiError(error);
      if (
        apiError.field !== undefined &&
        submittedFields.includes(apiError.field)
      ) {
        setFieldErrors({ [apiError.field]: describeError(apiError) });
      }
      setSubmitError(apiError);
    } finally {
      submittingRef.current = false;
      setSubmitting(false);
    }
  };

  const continueSession = async () => {
    if (snapshot === null || continuingRef.current || busy) {
      return;
    }
    continuingRef.current = true;
    setContinuing(true);
    setSubmitError(null);
    try {
      const next = await continueTutor(
        snapshot.sessionId,
        snapshot.revision,
      );
      previewRequestRef.current += 1;
      setAnswers({});
      setPreview(null);
      setConfirmed(false);
      setFieldErrors({});
      setPreviewError(null);
      setSubmitError(null);
      setFeedback(null);
      focusStepRef.current = true;
      setLoadState({ status: "ready", snapshot: next });
    } catch (error: unknown) {
      setSubmitError(toApiError(error));
    } finally {
      continuingRef.current = false;
      setContinuing(false);
    }
  };

  const errorRestartable =
    loadState.status === "error" &&
    RESTARTABLE_CODES.has(loadState.error.code);

  const feedbackField =
    feedback !== null && feedback.exerciseUnchanged
      ? feedback.targetField
      : null;

  const renderActionError = (title: string) =>
    submitError !== null && (
      <div className="notice notice--error" role="alert">
        <strong>
          {submitError.code === "TUTOR_STALE_REVISION"
            ? "Session changed"
            : title}
        </strong>
        <p>{describeError(submitError)}</p>
        <span className="notice__code">Code: {submitError.code}</span>
        <div className="practice-actions">
          {submitError.code === "TUTOR_STALE_REVISION" ? (
            <button
              type="button"
              className="button"
              onClick={reloadLatestSession}
              disabled={busy}
            >
              Reload latest session
            </button>
          ) : (
            <button
              type="button"
              className="button"
              onClick={() =>
                snapshot?.phase === "reteach"
                  ? void continueSession()
                  : void submitCurrent()
              }
              disabled={
                busy ||
                (snapshot?.phase !== "reteach" &&
                  (!confirmed || preview === null))
              }
            >
              {snapshot?.phase === "reteach"
                ? "Retry continuing"
                : "Retry saving attempt"}
            </button>
          )}
        </div>
      </div>
    );

  return (
    <section className="view tutor-view" aria-labelledby="tutor-heading">
      <header className="view__header practice-hero tutor-hero">
        <div className="practice-hero__content">
          <p className="eyebrow">Adaptive single-skill tutoring</p>
          <h2 id="tutor-heading">Tutor</h2>
          <p className="lede">
            Work through one skill at a time. Preview and confirm interpreted
            formulas before checking. Prepared hints, diagnosis probes and
            reteaching work offline without calling a model.
          </p>
          {snapshot !== null && item !== null && (
            <dl className="practice-facts">
              <div>
                <dt>Skill</dt>
                <dd>{item.conceptName}</dd>
              </div>
              <div>
                <dt>Step</dt>
                <dd>
                  {snapshot.phase === "diagnosis"
                    ? "Diagnosis probe"
                    : "Guided item"}
                </dd>
              </div>
              <div>
                <dt>Hints shown</dt>
                <dd>{snapshot.hintLevel} of 2</dd>
              </div>
              <div>
                <dt>Incorrect attempts</dt>
                <dd>{snapshot.wrongCount}</dd>
              </div>
              {snapshot.phase === "diagnosis" && (
                <div>
                  <dt>Diagnosis probes</dt>
                  <dd>{snapshot.probeCount} completed</dd>
                </div>
              )}
            </dl>
          )}
        </div>
      </header>

      {loadState.status === "loading" && (
        <p className="loading-line" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          Loading tutor session…
        </p>
      )}

      {loadState.status === "error" && (
        <>
          <div className="notice notice--error" role="alert">
            <strong>Could not load Tutor</strong>
            <p>{describeError(loadState.error)}</p>
            <span className="notice__code">Code: {loadState.error.code}</span>
            <div className="practice-actions">
              {errorRestartable ? (
                <button
                  type="button"
                  className="button button--primary"
                  onClick={() => void restartSession()}
                  disabled={restarting}
                >
                  {restarting ? "Restarting session…" : "Restart session"}
                </button>
              ) : (
                <button
                  type="button"
                  className="button"
                  onClick={() => setLoadNonce((nonce) => nonce + 1)}
                  disabled={restarting}
                >
                  Try again
                </button>
              )}
            </div>
          </div>
          {restartError !== null && (
            <div className="notice notice--error" role="alert">
              <strong>Could not restart Tutor</strong>
              <p>{describeError(restartError)}</p>
              <span className="notice__code">Code: {restartError.code}</span>
            </div>
          )}
        </>
      )}

      {snapshot !== null && feedback !== null && (
        <section
          className={`tutor-feedback tutor-feedback--${feedback.verdict.status}${feedback.exerciseUnchanged ? "" : " tutor-feedback--previous"}`}
          aria-labelledby="tutor-feedback-heading"
          aria-live="polite"
          aria-atomic="true"
        >
          <p className="eyebrow">
            {feedback.exerciseUnchanged
              ? `Saved attempt #${feedback.attemptId}`
              : `${feedback.previousPhase === "diagnosis" ? "Previous probe outcome" : "Previous attempt outcome"} · Attempt #${feedback.attemptId}`}
          </p>
          <h3
            id="tutor-feedback-heading"
            ref={feedbackHeadingRef}
            tabIndex={-1}
          >
            {feedback.verdict.status === "verified"
              ? "Verified"
              : feedback.verdict.status === "incorrect"
                ? "Incorrect"
                : "Unverified"}
          </h3>
          <p className="tutor-feedback__status">{feedbackText(feedback)}</p>
          {feedback.verdict.status === "verified" && (
            <p className="hint">
              Verified means numerical evidence on seeded sample points, not a
              symbolic proof.
            </p>
          )}
          {feedback.verdict.status === "unverified" &&
            feedback.exerciseUnchanged && (
              <p className="hint">
                Your draft is still here. Edit the highlighted field and preview
                again.
              </p>
            )}
          {!feedback.exerciseUnchanged && (
            <p className="hint">
              Previous outcome recorded. The new step is ready below.
            </p>
          )}
        </section>
      )}

      {snapshot !== null && snapshot.phase === "reteach" && (
        <section
          className="tutor-reteach"
          aria-labelledby="tutor-reteach-heading"
        >
          <p className="eyebrow">Parallel worked example</p>
          <h3
            id="tutor-reteach-heading"
            ref={stepHeadingRef}
            tabIndex={-1}
          >
            Reteach: {snapshot.reteach?.conceptName ?? "Review"}
          </h3>
          {snapshot.reteach?.uncertainty != null && (
            <p className="notice notice--neutral" role="status">
              {uncertaintyMessage(snapshot.reteach.uncertainty)}
            </p>
          )}
          {snapshot.reteach !== null ? (
            <>
              <h4>{snapshot.reteach.workedExample.title}</h4>
              <div className="lede">
                <MathText
                  text={formatAuthoredMath(
                    snapshot.reteach.workedExample.prompt,
                  )}
                />
              </div>
              <ol className="tutor-reteach__steps">
                {snapshot.reteach.workedExample.steps.map((step, index) => (
                  <li key={index}>
                    <div className="tutor-reteach__step">
                      <MathText text={formatAuthoredMath(step)} />
                    </div>
                  </li>
                ))}
              </ol>
              <div className="tutor-reteach__answer">
                <span>Example answer: </span>
                <MathText
                  inline
                  text={formatAuthoredMath(
                    snapshot.reteach.workedExample.answer,
                  )}
                />
              </div>
            </>
          ) : (
            <p className="notice notice--neutral" role="status">
              Reteach details are unavailable for this review.
            </p>
          )}
          <div className="practice-actions tutor-actions">
            <button
              type="button"
              className="button button--primary"
              onClick={() => void continueSession()}
              disabled={busy}
            >
              {continuing ? "Continuing…" : "Continue"}
            </button>
          </div>
          {continuing && (
            <p className="loading-line" role="status" aria-live="polite">
              <span className="spinner" aria-hidden="true" />
              Continuing to the next item…
            </p>
          )}
          {renderActionError("Could not continue")}
        </section>
      )}

      {snapshot !== null && snapshot.phase === "complete" && (
        <section
          className="tutor-complete"
          aria-labelledby="tutor-complete-heading"
        >
          <p className="eyebrow">All skills complete</p>
          <h3
            id="tutor-complete-heading"
            ref={stepHeadingRef}
            tabIndex={-1}
          >
            Tutor complete
          </h3>
          <p>
            Every skill meets the mastery threshold. You can keep practicing
            freely whenever you want.
          </p>
          <p className="hint">
            Prepared content works offline. Mastery estimates are not a claim
            of learning improvement.
          </p>
          <div className="practice-actions tutor-actions">
            <button
              type="button"
              className="button button--primary"
              onClick={() => onOpenPractice?.()}
            >
              Go to Practice
            </button>
          </div>
        </section>
      )}

      {snapshot !== null &&
        snapshot.phase !== "complete" &&
        snapshot.phase !== "reteach" &&
        item !== null && (
          <>
            <article
              className="practice-exercise tutor-exercise"
              aria-labelledby="tutor-item-title"
            >
              <p className="eyebrow">
                {snapshot.phase === "diagnosis"
                  ? `Diagnosis probe · ${item.conceptName}`
                  : item.conceptName}
              </p>
              <h3
                id="tutor-item-title"
                ref={stepHeadingRef}
                tabIndex={-1}
              >
                {item.title}
              </h3>
              <div className="lede">
                <MathText text={formatAuthoredMath(item.prompt)} />
              </div>
            </article>

            {snapshot.hint !== null && (
              <section
                className="tutor-hint"
                aria-labelledby="tutor-hint-heading"
                aria-live="polite"
              >
                <p className="eyebrow">
                  Hint {snapshot.hint.level} of 2
                </p>
                <h3 id="tutor-hint-heading">
                  {snapshot.hint.kind === "guidingQuestion"
                    ? "Guiding question"
                    : "Rule reminder"}
                </h3>
                <div className="tutor-hint__text">
                  <MathText text={formatAuthoredMath(snapshot.hint.text)} />
                </div>
                <span className="tutor-hint__source">
                  {snapshot.hint.source === "prepared"
                    ? "Prepared offline hint"
                    : "Ollama phrasing"}
                </span>
              </section>
            )}

            <div className="practice-form tutor-form" aria-label="Answer draft">
              <div className="tutor-phrasing">
                <label className="tutor-phrasing__toggle">
                  <input
                    type="checkbox"
                    checked={phraseHints}
                    onChange={(event) =>
                      onPhraseHintsChange?.(event.target.checked)
                    }
                    disabled={submitting || continuing || restarting}
                  />
                  <span>Use local Ollama to phrase hints</span>
                </label>
                <p className="hint">
                  Off by default. Prepared hints work offline with zero model
                  calls. When enabled, the selected model ({selectedModel}) may
                  rephrase a hint with a timeout and one retry; unavailable or
                  unsafe phrasing falls back to authored text.
                </p>
              </div>
              <div className="practice-fields tutor-fields">
                {fields.map((field) => {
                  const errorMessage = fieldErrors[field];
                  const hint = FIELD_HINTS[field];
                  const inputId = `tutor-field-${field}`;
                  const hintId = `${inputId}-hint`;
                  const errorId = `${inputId}-error`;
                  const describedBy =
                    [
                      hint === undefined ? null : hintId,
                      errorMessage === undefined ? null : errorId,
                    ]
                      .filter((value): value is string => value !== null)
                      .join(" ") || undefined;
                  return (
                    <div
                      className={`practice-field${errorMessage === undefined ? "" : " practice-field--error"}`}
                      key={field}
                    >
                      <label htmlFor={inputId}>{fieldLabel(field)}</label>
                      <input
                        id={inputId}
                        name={field}
                        ref={(element) => {
                          fieldRefs.current[field] = element;
                        }}
                        type="text"
                        value={answers[field] ?? ""}
                        onChange={(event) =>
                          updateAnswer(field, event.target.value)
                        }
                        disabled={
                          submitting || continuing || restarting
                        }
                        aria-invalid={
                          errorMessage !== undefined ||
                          feedbackField === field
                            ? true
                            : undefined
                        }
                        aria-describedby={describedBy}
                        autoComplete="off"
                        spellCheck={false}
                      />
                      {hint !== undefined && (
                        <span className="practice-field__hint" id={hintId}>
                          {hint}
                        </span>
                      )}
                      {errorMessage !== undefined && (
                        <p
                          className="practice-field__error"
                          id={errorId}
                          role="alert"
                        >
                          {fieldLabel(field)}: {errorMessage}
                        </p>
                      )}
                    </div>
                  );
                })}
              </div>

              <div className="practice-actions tutor-actions">
                <button
                  type="button"
                  className="button"
                  onClick={() => void runPreview()}
                  disabled={busy}
                >
                  {previewing ? "Previewing…" : "Preview"}
                </button>
                <button
                  type="button"
                  className="button"
                  onClick={confirmPreview}
                  disabled={
                    preview === null ||
                    confirmed ||
                    previewing ||
                    submitting ||
                    continuing ||
                    restarting
                  }
                >
                  Confirm formulas
                </button>
                <button
                  type="button"
                  className="button button--primary"
                  onClick={() => void submitCurrent()}
                  disabled={
                    preview === null ||
                    !confirmed ||
                    previewing ||
                    submitting ||
                    continuing ||
                    restarting
                  }
                >
                  {submitting ? "Checking and saving…" : "Check answer"}
                </button>
              </div>

              {previewing && (
                <p className="loading-line" role="status" aria-live="polite">
                  <span className="spinner" aria-hidden="true" />
                  Previewing formulas…
                </p>
              )}

              {previewError !== null && (
                <div className="notice notice--error" role="alert">
                  <strong>Could not preview the draft</strong>
                  <p>{describeError(previewError)}</p>
                  <span className="notice__code">
                    Code: {previewError.code}
                  </span>
                </div>
              )}

              {preview !== null && (
                <section
                  className="practice-preview tutor-preview"
                  aria-labelledby="tutor-preview-heading"
                  aria-live="polite"
                >
                  <h3 id="tutor-preview-heading">Interpreted formulas</h3>
                  <ul className="practice-preview__list">
                    {preview.fields.map((previewField) => (
                      <li
                        className="practice-preview__item"
                        key={previewField.field}
                      >
                        <span className="practice-preview__label">
                          {fieldLabel(previewField.field)}
                        </span>
                        <MathText
                          text={`\\(${previewField.display}\\)`}
                        />
                        <span className="practice-preview__normalized">
                          {previewField.normalized}
                        </span>
                      </li>
                    ))}
                  </ul>
                  {confirmed && (
                    <p className="hint" role="status">
                      Formulas confirmed. Ready to check.
                    </p>
                  )}
                </section>
              )}

              {submitting && (
                <p className="loading-line" role="status" aria-live="polite">
                  <span className="spinner" aria-hidden="true" />
                  Checking and saving attempt…
                </p>
              )}

              {renderActionError("Attempt was not saved")}
            </div>
          </>
        )}

      {snapshot !== null &&
        snapshot.phase !== "complete" &&
        snapshot.phase !== "reteach" &&
        item === null && (
          <div className="notice notice--neutral" role="status">
            <strong>No item is available</strong>
            <p>
              This tutor step has no current item. Reload the session to
              continue.
            </p>
            <div className="practice-actions">
              <button
                type="button"
                className="button"
                onClick={reloadLatestSession}
                disabled={busy}
              >
                Reload latest session
              </button>
            </div>
          </div>
        )}
    </section>
  );
}

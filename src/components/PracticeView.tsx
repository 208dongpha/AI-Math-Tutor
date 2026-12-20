import { useCallback, useEffect, useRef, useState } from "react";

import {
  listPracticeExercises,
  previewPracticeAnswer,
  submitPracticeAnswer,
  toApiError,
} from "../api";
import { describeError } from "../messages";
import type {
  ApiError,
  DecompositionStage,
  PracticeAnswers,
  PracticeExercise,
  PracticePreview,
  PracticeSubmission,
} from "../types";
import { MathText } from "./MathText";

type CatalogState =
  | { status: "loading" }
  | { status: "ready"; exercises: PracticeExercise[] }
  | { status: "error"; error: ApiError };

type FieldConfig = {
  name: string;
  label: string;
  hint?: string;
};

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

function fieldConfigs(exercise: PracticeExercise): FieldConfig[] {
  const variable = exercise.variable;
  const outer = exercise.outerVariable ?? "t";
  switch (exercise.inputForm) {
    case "direct":
      return [
        {
          name: "answer",
          label: "Answer",
          hint: `Derivative with respect to ${variable}`,
        },
      ];
    case "product":
      return [
        { name: "u", label: "u", hint: "First factor" },
        { name: "v", label: "v", hint: "Second factor" },
        { name: "uPrime", label: "u'", hint: "Derivative of u" },
        { name: "vPrime", label: "v'", hint: "Derivative of v" },
        {
          name: "result",
          label: "Result",
          hint: "Product rule result u'v + uv'",
        },
      ];
    case "quotient":
      return [
        { name: "u", label: "u (numerator)" },
        { name: "v", label: "v (denominator)" },
        { name: "uPrime", label: "u'" },
        { name: "vPrime", label: "v'" },
        {
          name: "result",
          label: "Result",
          hint: "Quotient rule result (u'v - uv') / v²",
        },
      ];
    case "composition":
      return [
        { name: "outer", label: `Outer h(${outer})` },
        { name: "inner", label: `Inner g(${variable})` },
        { name: "outerPrime", label: `Outer derivative h'(${outer})` },
        { name: "innerPrime", label: `Inner derivative g'(${variable})` },
        {
          name: "result",
          label: "Result",
          hint: "Chain rule result h'(g(x)) · g'(x)",
        },
      ];
  }
}

function formatBound(value: number): string {
  return String(value);
}

function fieldLabel(fields: FieldConfig[], name: string): string {
  return fields.find((field) => field.name === name)?.label ?? name;
}

function PracticeResult({
  submission,
  fields,
}: {
  submission: PracticeSubmission;
  fields: FieldConfig[];
}) {
  const { attemptId, verdict } = submission;
  return (
    <section
      className={`practice-result practice-result--${verdict.status}`}
      aria-labelledby="practice-result-heading"
      aria-live="polite"
    >
      <p className="eyebrow">Saved attempt #{attemptId}</p>
      <h3 id="practice-result-heading">
        {verdict.status === "verified"
          ? "Verified"
          : verdict.status === "incorrect"
            ? "Incorrect"
            : "Unverified"}
      </h3>
      {verdict.status === "verified" && (
        <>
          <p>
            Numerical match on {verdict.evidence.validPoints} valid points.
          </p>
          <p className="hint">
            Verified means numerical evidence on seeded sample points, not a
            symbolic proof.
          </p>
        </>
      )}
      {verdict.status === "incorrect" && (
        <>
          <p>
            {verdict.stage === null
              ? "The sampled answer does not match the expected derivative."
              : STAGE_FIELDS[verdict.stage] === undefined
                ? `Mismatch at stage ${STAGE_LABELS[verdict.stage]}.`
                : `Check ${fieldLabel(fields, STAGE_FIELDS[verdict.stage] ?? "result")}: mismatch at stage ${STAGE_LABELS[verdict.stage]}.`}
          </p>
          <dl className="practice-result__values">
            <div>
              <dt>Sample x</dt>
              <dd>{String(verdict.evidence.x)}</dd>
            </div>
            <div>
              <dt>Expected</dt>
              <dd>{String(verdict.evidence.expected)}</dd>
            </div>
            <div>
              <dt>Actual</dt>
              <dd>
                {verdict.evidence.actual.kind === "finite"
                  ? String(verdict.evidence.actual.value)
                  : "Undefined"}
              </dd>
            </div>
          </dl>
        </>
      )}
      {verdict.status === "unverified" && (
        <p role="alert">
          {verdict.field === null
            ? verdict.message
            : `Check ${fieldLabel(fields, verdict.field)}: ${verdict.message}`}
        </p>
      )}
    </section>
  );
}

export function PracticeView() {
  const [catalog, setCatalog] = useState<CatalogState>({ status: "loading" });
  const [exerciseIndex, setExerciseIndex] = useState(0);
  const [answers, setAnswers] = useState<PracticeAnswers>({});
  const [preview, setPreview] = useState<PracticePreview | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [previewing, setPreviewing] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});
  const [previewError, setPreviewError] = useState<ApiError | null>(null);
  const [submitError, setSubmitError] = useState<ApiError | null>(null);
  const [result, setResult] = useState<PracticeSubmission | null>(null);
  const submittingRef = useRef(false);

  const resetDraft = useCallback(() => {
    setAnswers({});
    setPreview(null);
    setConfirmed(false);
    setFieldErrors({});
    setPreviewError(null);
    setSubmitError(null);
    setResult(null);
  }, []);

  const loadCatalog = useCallback(async () => {
    setCatalog({ status: "loading" });
    setExerciseIndex(0);
    resetDraft();
    try {
      const exercises = await listPracticeExercises();
      setCatalog({ status: "ready", exercises });
    } catch (error) {
      setCatalog({ status: "error", error: toApiError(error) });
    }
  }, [resetDraft]);

  useEffect(() => {
    void loadCatalog();
  }, [loadCatalog]);

  const exercise =
    catalog.status === "ready"
      ? (catalog.exercises[exerciseIndex] ?? null)
      : null;
  const fields = exercise === null ? [] : fieldConfigs(exercise);
  const busy = previewing || submitting;

  if (catalog.status === "loading") {
    return (
      <section className="view practice-view" aria-labelledby="practice-heading">
        <header className="view__header">
          <div>
            <p className="eyebrow">Guided derivative practice</p>
            <h2 id="practice-heading">Practice</h2>
          </div>
        </header>
        <p className="loading-line" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          Loading exercises…
        </p>
      </section>
    );
  }

  if (catalog.status === "error") {
    return (
      <section className="view practice-view" aria-labelledby="practice-heading">
        <header className="view__header">
          <div>
            <p className="eyebrow">Guided derivative practice</p>
            <h2 id="practice-heading">Practice</h2>
          </div>
        </header>
        <div className="notice notice--error" role="alert">
          <strong>Could not load Practice</strong>
          <p>{describeError(catalog.error)}</p>
          <span className="notice__code">Code: {catalog.error.code}</span>
        </div>
        <div>
          <button
            type="button"
            className="button"
            onClick={() => void loadCatalog()}
          >
            Try again
          </button>
        </div>
      </section>
    );
  }

  if (exercise === null || catalog.exercises.length === 0) {
    return (
      <section className="view practice-view" aria-labelledby="practice-heading">
        <header className="view__header">
          <div>
            <p className="eyebrow">Guided derivative practice</p>
            <h2 id="practice-heading">Practice</h2>
          </div>
        </header>
        <p className="empty">No practice exercises are available.</p>
      </section>
    );
  }

  const exerciseFields = fields;
  const resultStageField =
    result?.verdict.status === "incorrect" && result.verdict.stage !== null
      ? (STAGE_FIELDS[result.verdict.stage] ?? null)
      : result?.verdict.status === "unverified" && result.verdict.field !== null
        ? result.verdict.field
        : null;
  const resultFieldError =
    result?.verdict.status === "unverified" && result.verdict.field !== null
      ? { [result.verdict.field]: result.verdict.message }
      : {};
  const visibleFieldErrors = { ...fieldErrors, ...resultFieldError };

  const updateAnswer = (field: string, value: string) => {
    setAnswers((current) => ({ ...current, [field]: value }));
    setPreview(null);
    setConfirmed(false);
    setFieldErrors({});
    setPreviewError(null);
    setSubmitError(null);
    setResult(null);
  };

  const runPreview = async () => {
    if (previewing || submitting) {
      return;
    }
    setPreviewing(true);
    setPreview(null);
    setConfirmed(false);
    setFieldErrors({});
    setPreviewError(null);
    setSubmitError(null);
    setResult(null);
    try {
      const response = await previewPracticeAnswer(exercise.id, answers);
      setPreview(response);
    } catch (error) {
      const apiError = toApiError(error);
      if (
        apiError.field !== undefined &&
        exerciseFields.some((field) => field.name === apiError.field)
      ) {
        setFieldErrors({ [apiError.field]: describeError(apiError) });
      } else {
        setPreviewError(apiError);
      }
    } finally {
      setPreviewing(false);
    }
  };

  const confirmPreview = () => {
    if (preview !== null && !busy) {
      setConfirmed(true);
    }
  };

  const submitCurrent = async () => {
    if (
      !confirmed ||
      submittingRef.current ||
      previewing ||
      submitting ||
      result !== null
    ) {
      return;
    }
    submittingRef.current = true;
    setSubmitting(true);
    setSubmitError(null);
    setFieldErrors({});
    try {
      const submission = await submitPracticeAnswer(exercise.id, answers);
      setResult(submission);
      setConfirmed(false);
    } catch (error) {
      const apiError = toApiError(error);
      if (
        apiError.field !== undefined &&
        exerciseFields.some((field) => field.name === apiError.field)
      ) {
        setFieldErrors({ [apiError.field]: describeError(apiError) });
      }
      setSubmitError(apiError);
    } finally {
      submittingRef.current = false;
      setSubmitting(false);
    }
  };

  const nextExercise = () => {
    if (busy || catalog.status !== "ready") {
      return;
    }
    setExerciseIndex(
      (index) => (index + 1) % Math.max(catalog.exercises.length, 1),
    );
    resetDraft();
  };

  return (
    <section className="view practice-view" aria-labelledby="practice-heading">
      <header className="view__header practice-hero">
        <div className="practice-hero__content">
          <p className="eyebrow">Guided derivative practice</p>
          <h2 id="practice-heading">Practice</h2>
          <p className="lede">
            Read the function, enter the requested steps, preview and confirm the
            interpreted formulas, then check the answer.
          </p>
          <dl className="practice-facts">
            <div>
              <dt>Concept</dt>
              <dd>{exercise.conceptName}</dd>
            </div>
            <div>
              <dt>Interval</dt>
              <dd>
                ({formatBound(exercise.interval.lower)},{" "}
                {formatBound(exercise.interval.upper)})
              </dd>
            </div>
            <div>
              <dt>Allowed functions</dt>
              <dd>
                {exercise.allowedFunctions.length > 0
                  ? exercise.allowedFunctions.join(", ")
                  : "None"}
              </dd>
            </div>
          </dl>
        </div>
        <div className="practice-hero__aside">
          <span className="badge">
            Exercise {exerciseIndex + 1} of {catalog.exercises.length}
          </span>
          <button
            type="button"
            className="button"
            onClick={nextExercise}
            disabled={busy}
          >
            Next exercise
          </button>
        </div>
      </header>

      <article className="practice-exercise" aria-labelledby="practice-exercise-title">
        <p className="eyebrow">{exercise.conceptName}</p>
        <h3 id="practice-exercise-title">{exercise.title}</h3>
        <p className="lede">{exercise.prompt}</p>
        <div className="practice-function" aria-label="Exercise function">
          <span className="practice-function__label">
            f({exercise.variable}) =
          </span>
          <MathText text={`\\(${exercise.functionDisplay}\\)`} />
        </div>
      </article>

      <div className="practice-form" aria-label="Answer draft">
        <div className="practice-fields">
          {exerciseFields.map((field) => {
            const errorMessage = visibleFieldErrors[field.name];
            const isResultField =
              resultStageField === field.name && errorMessage === undefined;
            const inputId = `practice-field-${field.name}`;
            const hintId = `${inputId}-hint`;
            const errorId = `${inputId}-error`;
            const describedBy =
              [
                field.hint === undefined ? null : hintId,
                errorMessage === undefined ? null : errorId,
              ]
                .filter((value): value is string => value !== null)
                .join(" ") || undefined;
            return (
              <div
                className={`practice-field${errorMessage === undefined ? "" : " practice-field--error"}`}
                key={field.name}
              >
                <label htmlFor={inputId}>{field.label}</label>
                <input
                  id={inputId}
                  name={field.name}
                  type="text"
                  value={answers[field.name] ?? ""}
                  onChange={(event) =>
                    updateAnswer(field.name, event.target.value)
                  }
                  disabled={busy}
                  aria-invalid={
                    errorMessage !== undefined || isResultField
                      ? true
                      : undefined
                  }
                  aria-describedby={describedBy}
                  autoComplete="off"
                  spellCheck={false}
                />
                {field.hint !== undefined && (
                  <span className="practice-field__hint" id={hintId}>
                    {field.hint}
                  </span>
                )}
                {errorMessage !== undefined && (
                  <p className="practice-field__error" id={errorId} role="alert">
                    {field.label}: {errorMessage}
                  </p>
                )}
              </div>
            );
          })}
        </div>

        <div className="practice-actions">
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
            disabled={preview === null || confirmed || busy}
          >
            Confirm formulas
          </button>
          <button
            type="button"
            className="button button--primary"
            onClick={() => void submitCurrent()}
            disabled={!confirmed || busy || result !== null}
          >
            {submitting ? "Checking and saving…" : "Check answer"}
          </button>
        </div>

        {previewError !== null && (
          <div className="notice notice--error" role="alert">
            <strong>Could not preview the draft</strong>
            <p>{describeError(previewError)}</p>
            <span className="notice__code">Code: {previewError.code}</span>
          </div>
        )}

        {preview !== null && (
          <section
            className="practice-preview"
            aria-labelledby="practice-preview-heading"
            aria-live="polite"
          >
            <h3 id="practice-preview-heading">Interpreted formulas</h3>
            <ul className="practice-preview__list">
              {preview.fields.map((previewField) => (
                <li className="practice-preview__item" key={previewField.field}>
                  <span className="practice-preview__label">
                    {fieldLabel(exerciseFields, previewField.field)}
                  </span>
                  <MathText text={`\\(${previewField.display}\\)`} />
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

        {submitError !== null && (
          <div className="notice notice--error" role="alert">
            <strong>Attempt was not saved</strong>
            <p>{describeError(submitError)}</p>
            <span className="notice__code">Code: {submitError.code}</span>
            <div className="practice-actions">
              <button
                type="button"
                className="button"
                onClick={() => void submitCurrent()}
                disabled={busy || !confirmed || result !== null}
              >
                Retry saving attempt
              </button>
            </div>
          </div>
        )}

        {result !== null && (
          <PracticeResult submission={result} fields={exerciseFields} />
        )}
      </div>
    </section>
  );
}

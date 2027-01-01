import { useCallback, useEffect, useRef, useState } from "react";

import {
  listPracticeExercises,
  previewPracticeAnswer,
  submitPracticeAnswer,
  toApiError,
} from "../api";
import { formatAuthoredMath } from "../authoredMath";
import { useI18n, type TranslationKey } from "../i18n";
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

const STAGE_KEYS: Record<DecompositionStage, TranslationKey> = {
  exercise: "practiceStageExercise",
  recomposition: "practiceStageRecomposition",
  uDerivative: "practiceStageUDerivative",
  vDerivative: "practiceStageVDerivative",
  outerDerivative: "practiceStageOuterDerivative",
  innerDerivative: "practiceStageInnerDerivative",
  result: "practiceStageResult",
};

const STAGE_FIELDS: Partial<Record<DecompositionStage, string>> = {
  uDerivative: "uPrime",
  vDerivative: "vPrime",
  outerDerivative: "outerPrime",
  innerDerivative: "innerPrime",
  result: "result",
};

function fieldConfigs(
  exercise: PracticeExercise,
  t: ReturnType<typeof useI18n>["t"],
): FieldConfig[] {
  const variable = exercise.variable;
  const outer = exercise.outerVariable ?? "t";
  switch (exercise.inputForm) {
    case "direct":
      return [
        {
          name: "answer",
          label: t("practiceFieldAnswer"),
          hint: t("practiceFieldAnswerHint", { variable }),
        },
      ];
    case "product":
      return [
        { name: "u", label: t("practiceFieldU"), hint: t("practiceFieldUHint") },
        { name: "v", label: t("practiceFieldV"), hint: t("practiceFieldVHint") },
        {
          name: "uPrime",
          label: t("practiceFieldUPrime"),
          hint: t("practiceFieldUPrimeHint"),
        },
        {
          name: "vPrime",
          label: t("practiceFieldVPrime"),
          hint: t("practiceFieldVPrimeHint"),
        },
        {
          name: "result",
          label: t("practiceFieldResult"),
          hint: t("practiceFieldResultProductHint"),
        },
      ];
    case "quotient":
      return [
        { name: "u", label: t("practiceFieldUNumerator") },
        { name: "v", label: t("practiceFieldVDenominator") },
        { name: "uPrime", label: t("practiceFieldUPrime") },
        { name: "vPrime", label: t("practiceFieldVPrime") },
        {
          name: "result",
          label: t("practiceFieldResult"),
          hint: t("practiceFieldResultQuotientHint"),
        },
      ];
    case "composition":
      return [
        {
          name: "outer",
          label: t("practiceFieldOuter", { outer }),
        },
        {
          name: "inner",
          label: t("practiceFieldInner", { variable }),
        },
        {
          name: "outerPrime",
          label: t("practiceFieldOuterPrime", { outer }),
        },
        {
          name: "innerPrime",
          label: t("practiceFieldInnerPrime", { variable }),
        },
        {
          name: "result",
          label: t("practiceFieldResult"),
          hint: t("practiceFieldResultChainHint"),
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
  const { t } = useI18n();
  const { attemptId, verdict } = submission;
  return (
    <section
      className={`practice-result practice-result--${verdict.status}`}
      aria-labelledby="practice-result-heading"
      aria-live="polite"
    >
      <p className="eyebrow">
        {t("practiceSavedAttempt", { id: attemptId })}
      </p>
      <h3 id="practice-result-heading">
        {verdict.status === "verified"
          ? t("practiceVerified")
          : verdict.status === "incorrect"
            ? t("practiceIncorrect")
            : t("practiceUnverified")}
      </h3>
      {verdict.status === "verified" && (
        <>
          <p>
            {t("practiceNumericMatch", {
              points: verdict.evidence.validPoints,
            })}
          </p>
          <p className="hint">{t("practiceNumericProofHint")}</p>
        </>
      )}
      {verdict.status === "incorrect" && (
        <>
          <p>
            {verdict.stage === null
              ? t("practiceIncorrectNoStage")
              : STAGE_FIELDS[verdict.stage] === undefined
                ? t("practiceMismatchStage", {
                    stage: t(STAGE_KEYS[verdict.stage]),
                  })
                : t("practiceCheckFieldStage", {
                    field: fieldLabel(
                      fields,
                      STAGE_FIELDS[verdict.stage] ?? "result",
                    ),
                    stage: t(STAGE_KEYS[verdict.stage]),
                  })}
          </p>
          <dl className="practice-result__values">
            <div>
              <dt>{t("practiceSampleX")}</dt>
              <dd>{String(verdict.evidence.x)}</dd>
            </div>
            <div>
              <dt>{t("practiceExpected")}</dt>
              <dd>{String(verdict.evidence.expected)}</dd>
            </div>
            <div>
              <dt>{t("practiceActual")}</dt>
              <dd>
                {verdict.evidence.actual.kind === "finite"
                  ? String(verdict.evidence.actual.value)
                  : t("practiceUndefined")}
              </dd>
            </div>
          </dl>
        </>
      )}
      {verdict.status === "unverified" && (
        <p role="alert">
          {verdict.field === null
            ? verdict.message
            : t("practiceCheckFieldMessage", {
                field: fieldLabel(fields, verdict.field),
                message: verdict.message,
              })}
        </p>
      )}
    </section>
  );
}

export function PracticeView() {
  const { language, t } = useI18n();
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
  const [reloadNonce, setReloadNonce] = useState(0);
  const submittingRef = useRef(false);
  const initializedRef = useRef(false);

  const resetDraft = useCallback(() => {
    setAnswers({});
    setPreview(null);
    setConfirmed(false);
    setFieldErrors({});
    setPreviewError(null);
    setSubmitError(null);
    setResult(null);
  }, []);

  useEffect(() => {
    let cancelled = false;
    if (!initializedRef.current) {
      setCatalog({ status: "loading" });
    }
    void listPracticeExercises(language)
      .then((exercises) => {
        if (cancelled) {
          return;
        }
        if (!initializedRef.current) {
          initializedRef.current = true;
          setExerciseIndex(0);
          resetDraft();
        } else {
          setExerciseIndex((index) =>
            Math.min(index, Math.max(exercises.length - 1, 0)),
          );
        }
        setCatalog({ status: "ready", exercises });
      })
      .catch((error: unknown) => {
        if (cancelled) {
          return;
        }
        setCatalog({ status: "error", error: toApiError(error) });
      });
    return () => {
      cancelled = true;
    };
  }, [language, reloadNonce, resetDraft]);

  const loadCatalog = useCallback(() => {
    setReloadNonce((nonce) => nonce + 1);
  }, []);

  const exercise =
    catalog.status === "ready"
      ? (catalog.exercises[exerciseIndex] ?? null)
      : null;
  const fields = exercise === null ? [] : fieldConfigs(exercise, t);
  const busy = previewing || submitting;

  if (catalog.status === "loading") {
    return (
      <section className="view practice-view" aria-labelledby="practice-heading">
        <header className="view__header">
          <div>
            <p className="eyebrow">{t("practiceEyebrow")}</p>
            <h2 id="practice-heading">{t("practiceHeading")}</h2>
          </div>
        </header>
        <p className="loading-line" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          {t("practiceLoading")}
        </p>
      </section>
    );
  }

  if (catalog.status === "error") {
    return (
      <section className="view practice-view" aria-labelledby="practice-heading">
        <header className="view__header">
          <div>
            <p className="eyebrow">{t("practiceEyebrow")}</p>
            <h2 id="practice-heading">{t("practiceHeading")}</h2>
          </div>
        </header>
        <div className="notice notice--error" role="alert">
          <strong>{t("practiceLoadError")}</strong>
          <p>{describeError(catalog.error, language)}</p>
          <span className="notice__code">
            {t("codeLabel", { code: catalog.error.code })}
          </span>
        </div>
        <div>
          <button
            type="button"
            className="button"
            onClick={() => void loadCatalog()}
          >
            {t("practiceTryAgain")}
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
            <p className="eyebrow">{t("practiceEyebrow")}</p>
            <h2 id="practice-heading">{t("practiceHeading")}</h2>
          </div>
        </header>
        <p className="empty">{t("practiceNoExercises")}</p>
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
        setFieldErrors({
          [apiError.field]: describeError(apiError, language),
        });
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
        setFieldErrors({
          [apiError.field]: describeError(apiError, language),
        });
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
          <p className="eyebrow">{t("practiceEyebrow")}</p>
          <h2 id="practice-heading">{t("practiceHeading")}</h2>
          <p className="lede">{t("practiceLede")}</p>
          <dl className="practice-facts">
            <div>
              <dt>{t("practiceFactConcept")}</dt>
              <dd>{exercise.conceptName}</dd>
            </div>
            <div>
              <dt>{t("practiceFactInterval")}</dt>
              <dd>
                ({formatBound(exercise.interval.lower)},{" "}
                {formatBound(exercise.interval.upper)})
              </dd>
            </div>
            <div>
              <dt>{t("practiceFactAllowedFunctions")}</dt>
              <dd>
                {exercise.allowedFunctions.length > 0
                  ? exercise.allowedFunctions.join(", ")
                  : t("practiceNone")}
              </dd>
            </div>
          </dl>
        </div>
        <div className="practice-hero__aside">
          <span className="badge">
            {t("practiceExerciseCount", {
              current: exerciseIndex + 1,
              total: catalog.exercises.length,
            })}
          </span>
          <button
            type="button"
            className="button"
            onClick={nextExercise}
            disabled={busy}
          >
            {t("practiceNextExercise")}
          </button>
        </div>
      </header>

      <article className="practice-exercise" aria-labelledby="practice-exercise-title">
        <p className="eyebrow">{exercise.conceptName}</p>
        <h3 id="practice-exercise-title">
          <MathText inline text={formatAuthoredMath(exercise.title)} />
        </h3>
        <div className="lede">
          <MathText text={formatAuthoredMath(exercise.prompt)} />
        </div>
        <div
          className="practice-function"
          aria-label={t("practiceExerciseFunction")}
        >
          <span className="practice-function__label">
            f({exercise.variable}) =
          </span>
          <MathText text={`\\(${exercise.functionDisplay}\\)`} />
        </div>
      </article>

      <div className="practice-form" aria-label={t("practiceAnswerDraft")}>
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
            {previewing ? t("practicePreviewing") : t("practicePreview")}
          </button>
          <button
            type="button"
            className="button"
            onClick={confirmPreview}
            disabled={preview === null || confirmed || busy}
          >
            {t("practiceConfirm")}
          </button>
          <button
            type="button"
            className="button button--primary"
            onClick={() => void submitCurrent()}
            disabled={!confirmed || busy || result !== null}
          >
            {submitting ? t("practiceChecking") : t("practiceCheck")}
          </button>
        </div>

        {previewError !== null && (
          <div className="notice notice--error" role="alert">
            <strong>{t("practicePreviewError")}</strong>
            <p>{describeError(previewError, language)}</p>
            <span className="notice__code">
              {t("codeLabel", { code: previewError.code })}
            </span>
          </div>
        )}

        {preview !== null && (
          <section
            className="practice-preview"
            aria-labelledby="practice-preview-heading"
            aria-live="polite"
          >
            <h3 id="practice-preview-heading">{t("practicePreviewHeading")}</h3>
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
                {t("practiceConfirmed")}
              </p>
            )}
          </section>
        )}

        {submitting && (
          <p className="loading-line" role="status" aria-live="polite">
            <span className="spinner" aria-hidden="true" />
            {t("practiceCheckingLine")}
          </p>
        )}

        {submitError !== null && (
          <div className="notice notice--error" role="alert">
            <strong>{t("practiceSaveError")}</strong>
            <p>{describeError(submitError, language)}</p>
            <span className="notice__code">
              {t("codeLabel", { code: submitError.code })}
            </span>
            <div className="practice-actions">
              <button
                type="button"
                className="button"
                onClick={() => void submitCurrent()}
                disabled={busy || !confirmed || result !== null}
              >
                {t("practiceRetrySave")}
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

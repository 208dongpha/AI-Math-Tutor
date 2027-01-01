import { useCallback, useEffect, useRef, useState } from "react";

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
import { useI18n, type Language, type TranslationKey } from "../i18n";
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

const STAGE_KEYS: Record<DecompositionStage, TranslationKey> = {
  exercise: "tutorStageExercise",
  recomposition: "tutorStageRecomposition",
  uDerivative: "tutorStageUDerivative",
  vDerivative: "tutorStageVDerivative",
  outerDerivative: "tutorStageOuterDerivative",
  innerDerivative: "tutorStageInnerDerivative",
  result: "tutorStageResult",
};

const STAGE_FIELDS: Partial<Record<DecompositionStage, string>> = {
  uDerivative: "uPrime",
  vDerivative: "vPrime",
  outerDerivative: "outerPrime",
  innerDerivative: "innerPrime",
  result: "result",
};

const FIELD_LABEL_KEYS: Record<string, TranslationKey> = {
  answer: "tutorFieldAnswer",
  u: "tutorFieldU",
  v: "tutorFieldV",
  uPrime: "tutorFieldUPrime",
  vPrime: "tutorFieldVPrime",
  outer: "tutorFieldOuter",
  inner: "tutorFieldInner",
  outerPrime: "tutorFieldOuterPrime",
  innerPrime: "tutorFieldInnerPrime",
  result: "tutorFieldResult",
};

const FIELD_HINT_KEYS: Record<string, TranslationKey> = {
  answer: "tutorFieldHintAnswer",
  u: "tutorFieldHintU",
  v: "tutorFieldHintV",
  uPrime: "tutorFieldHintUPrime",
  vPrime: "tutorFieldHintVPrime",
  outer: "tutorFieldHintOuter",
  inner: "tutorFieldHintInner",
  outerPrime: "tutorFieldHintOuterPrime",
  innerPrime: "tutorFieldHintInnerPrime",
  result: "tutorFieldHintResult",
};

type Translator = (
  key: TranslationKey,
  values?: Record<string, string | number>,
) => string;

function fieldLabel(field: string, t: Translator): string {
  const key = FIELD_LABEL_KEYS[field];
  return key === undefined ? field : t(key);
}

function fieldHint(field: string, t: Translator): string | undefined {
  const key = FIELD_HINT_KEYS[field];
  return key === undefined ? undefined : t(key);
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

function sameTutorPosition(
  current: TutorSessionSnapshot,
  next: TutorSessionSnapshot,
): boolean {
  return (
    current.sessionId === next.sessionId &&
    current.revision === next.revision &&
    current.phase === next.phase &&
    current.item?.id === next.item?.id
  );
}

function isOlderTutorSnapshot(
  current: TutorSessionSnapshot,
  incoming: TutorSessionSnapshot,
): boolean {
  if (incoming.sessionId < current.sessionId) {
    return true;
  }
  return (
    incoming.sessionId === current.sessionId &&
    incoming.revision < current.revision
  );
}

function uncertaintyMessage(
  uncertainty: "noHypotheses" | "budgetExhausted",
  t: Translator,
): string {
  return uncertainty === "noHypotheses"
    ? t("tutorUncertaintyNoHypotheses")
    : t("tutorUncertaintyBudget");
}

function feedbackText(feedback: Feedback, t: Translator): string {
  const { verdict } = feedback;
  if (verdict.status === "verified") {
    return t("tutorNumericMatch", {
      points: verdict.evidence.validPoints,
    });
  }
  if (verdict.status === "incorrect") {
    if (verdict.stage === null) {
      return feedback.exerciseUnchanged
        ? t("tutorIncorrectDraft")
        : t("tutorPreviousIncorrect");
    }
    const stageField = STAGE_FIELDS[verdict.stage];
    const stage = t(STAGE_KEYS[verdict.stage]);
    if (!feedback.exerciseUnchanged) {
      return t("tutorPreviousIncorrectStage", { stage });
    }
    if (stageField === undefined) {
      return t("tutorIncorrectStage", { stage });
    }
    return t("tutorMismatchStage", {
      field: fieldLabel(stageField, t),
      stage,
    });
  }
  if (!feedback.exerciseUnchanged) {
    return t("tutorPreviousUnverified", { message: verdict.message });
  }
  return verdict.field === null
    ? verdict.message
    : t("tutorCheckField", {
        field: fieldLabel(verdict.field, t),
        message: verdict.message,
      });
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
  const { language, t } = useI18n();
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
  const snapshotRef = useRef<TutorSessionSnapshot | null>(null);
  const snapshotLanguageRef = useRef<Language>(language);
  const languageRef = useRef<Language>(language);
  const loadSequenceRef = useRef(0);
  const pendingLoadRef = useRef<{
    id: number;
    language: Language;
  } | null>(null);
  languageRef.current = language;

  const applyLoadedSnapshot = useCallback(
    (snapshot: TutorSessionSnapshot, loadedLanguage: Language) => {
      const preserveDraft =
        snapshotRef.current !== null &&
        sameTutorPosition(snapshotRef.current, snapshot);
      previewRequestRef.current += 1;
      setPreviewing(false);
      if (!preserveDraft) {
        setAnswers({});
        setPreview(null);
        setConfirmed(false);
        setFieldErrors({});
        setPreviewError(null);
        setSubmitError(null);
        setRestartError(null);
        setFeedback(null);
        focusStepRef.current = true;
      }
      snapshotRef.current = snapshot;
      snapshotLanguageRef.current = loadedLanguage;
      setLoadState({ status: "ready", snapshot });
    },
    [],
  );

  const ensureCurrentLanguageSnapshot = useCallback(
    (
      targetLanguage: Language,
      semanticSnapshot: TutorSessionSnapshot,
      semanticLanguage: Language,
    ) => {
      const existing = snapshotRef.current;
      if (
        existing !== null &&
        snapshotLanguageRef.current === targetLanguage &&
        (sameTutorPosition(existing, semanticSnapshot) ||
          isOlderTutorSnapshot(existing, semanticSnapshot))
      ) {
        return;
      }
      // Remember the newer semantic position even while its display copy is
      // localized in the previous language; the refresh below replaces display
      // copy and preserves the retry draft when the position is unchanged.
      snapshotRef.current = semanticSnapshot;
      snapshotLanguageRef.current = semanticLanguage;
      const pending = pendingLoadRef.current;
      if (
        pending !== null &&
        pending.language === targetLanguage &&
        pending.id === loadSequenceRef.current
      ) {
        return;
      }
      setLoadState({ status: "loading" });
      const requestId = ++loadSequenceRef.current;
      const promise = startOrResumeTutor(targetLanguage);
      pendingLoadRef.current = {
        id: requestId,
        language: targetLanguage,
      };
      void promise
        .then((snapshot) => {
          if (requestId !== loadSequenceRef.current) {
            return;
          }
          if (pendingLoadRef.current?.id === requestId) {
            pendingLoadRef.current = null;
          }
          if (
            snapshotRef.current !== null &&
            isOlderTutorSnapshot(snapshotRef.current, snapshot)
          ) {
            setLoadNonce((nonce) => nonce + 1);
            return;
          }
          applyLoadedSnapshot(snapshot, targetLanguage);
        })
        .catch((error: unknown) => {
          if (requestId !== loadSequenceRef.current) {
            return;
          }
          if (pendingLoadRef.current?.id === requestId) {
            pendingLoadRef.current = null;
          }
          setLoadState({ status: "error", error: toApiError(error) });
        });
    },
    [applyLoadedSnapshot],
  );

  useEffect(() => {
    let cancelled = false;
    setLoadState({ status: "loading" });
    const requestId = ++loadSequenceRef.current;
    const promise = startOrResumeTutor(language);
    pendingLoadRef.current = { id: requestId, language };
    void promise
      .then((snapshot) => {
        if (cancelled || requestId !== loadSequenceRef.current) {
          return;
        }
        if (pendingLoadRef.current?.id === requestId) {
          pendingLoadRef.current = null;
        }
        if (
          snapshotRef.current !== null &&
          isOlderTutorSnapshot(snapshotRef.current, snapshot)
        ) {
          setLoadNonce((nonce) => nonce + 1);
          return;
        }
        applyLoadedSnapshot(snapshot, language);
      })
      .catch((error: unknown) => {
        if (cancelled || requestId !== loadSequenceRef.current) {
          return;
        }
        if (pendingLoadRef.current?.id === requestId) {
          pendingLoadRef.current = null;
        }
        setLoadState({ status: "error", error: toApiError(error) });
      });
    return () => {
      cancelled = true;
    };
  }, [loadNonce, language, applyLoadedSnapshot]);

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
    const requestLanguage = language;
    restartingRef.current = true;
    setRestarting(true);
    setRestartError(null);
    try {
      const next = await restartTutorSession(requestLanguage);
      const currentLanguage = languageRef.current;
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
      if (currentLanguage === requestLanguage) {
        loadSequenceRef.current += 1;
        pendingLoadRef.current = null;
        snapshotRef.current = next;
        snapshotLanguageRef.current = currentLanguage;
        setLoadState({ status: "ready", snapshot: next });
      } else {
        ensureCurrentLanguageSnapshot(
          currentLanguage,
          next,
          requestLanguage,
        );
      }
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
        setFieldErrors({
          [apiError.field]: describeError(apiError, language),
        });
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
    const requestLanguage = language;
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
        { phraseHints, model: selectedModel, language: requestLanguage },
      );
      const currentLanguage = languageRef.current;
      const unchangedExercise =
        (submission.session.phase === "present" ||
          submission.session.phase === "diagnosis") &&
        submission.session.phase === previousPhase &&
        submission.session.item?.id === previousItemId;
      const keepDraft =
        submission.verdict.status !== "verified" && unchangedExercise;
      setAnswers(keepDraft ? submittedAnswers : {});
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
      if (currentLanguage === requestLanguage) {
        loadSequenceRef.current += 1;
        pendingLoadRef.current = null;
        snapshotRef.current = submission.session;
        snapshotLanguageRef.current = currentLanguage;
        setLoadState({ status: "ready", snapshot: submission.session });
      } else {
        ensureCurrentLanguageSnapshot(
          currentLanguage,
          submission.session,
          requestLanguage,
        );
      }
    } catch (error: unknown) {
      const apiError = toApiError(error);
      if (
        apiError.field !== undefined &&
        submittedFields.includes(apiError.field)
      ) {
        setFieldErrors({
          [apiError.field]: describeError(apiError, languageRef.current),
        });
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
    const requestLanguage = language;
    continuingRef.current = true;
    setContinuing(true);
    setSubmitError(null);
    try {
      const next = await continueTutor(
        snapshot.sessionId,
        snapshot.revision,
        requestLanguage,
      );
      const currentLanguage = languageRef.current;
      previewRequestRef.current += 1;
      setAnswers({});
      setPreview(null);
      setConfirmed(false);
      setFieldErrors({});
      setPreviewError(null);
      setSubmitError(null);
      setFeedback(null);
      focusStepRef.current = true;
      if (currentLanguage === requestLanguage) {
        loadSequenceRef.current += 1;
        pendingLoadRef.current = null;
        snapshotRef.current = next;
        snapshotLanguageRef.current = currentLanguage;
        setLoadState({ status: "ready", snapshot: next });
      } else {
        ensureCurrentLanguageSnapshot(
          currentLanguage,
          next,
          requestLanguage,
        );
      }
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
            ? t("tutorSessionChanged")
            : title}
        </strong>
        <p>{describeError(submitError, language)}</p>
        <span className="notice__code">
          {t("codeLabel", { code: submitError.code })}
        </span>
        <div className="practice-actions">
          {submitError.code === "TUTOR_STALE_REVISION" ? (
            <button
              type="button"
              className="button"
              onClick={reloadLatestSession}
              disabled={busy}
            >
              {t("tutorReloadLatest")}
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
                ? t("tutorRetryContinue")
                : t("tutorRetrySave")}
            </button>
          )}
        </div>
      </div>
    );

  return (
    <section className="view tutor-view" aria-labelledby="tutor-heading">
      <header className="view__header practice-hero tutor-hero">
        <div className="practice-hero__content">
          <p className="eyebrow">{t("tutorEyebrow")}</p>
          <h2 id="tutor-heading">{t("tutorHeading")}</h2>
          <p className="lede">{t("tutorLede")}</p>
          {snapshot !== null && item !== null && (
            <dl className="practice-facts">
              <div>
                <dt>{t("tutorFactSkill")}</dt>
                <dd>{item.conceptName}</dd>
              </div>
              <div>
                <dt>{t("tutorFactStep")}</dt>
                <dd>
                  {snapshot.phase === "diagnosis"
                    ? t("tutorDiagnosisProbe")
                    : t("tutorGuidedItem")}
                </dd>
              </div>
              <div>
                <dt>{t("tutorFactHints")}</dt>
                <dd>
                  {t("tutorHintCount", { count: snapshot.hintLevel })}
                </dd>
              </div>
              <div>
                <dt>{t("tutorIncorrectAttempts")}</dt>
                <dd>{snapshot.wrongCount}</dd>
              </div>
              {snapshot.phase === "diagnosis" && (
                <div>
                  <dt>{t("tutorDiagnosisProbes")}</dt>
                  <dd>
                    {t("tutorProbesCompleted", { count: snapshot.probeCount })}
                  </dd>
                </div>
              )}
            </dl>
          )}
        </div>
      </header>

      {loadState.status === "loading" && (
        <p className="loading-line" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          {t("tutorLoading")}
        </p>
      )}

      {loadState.status === "error" && (
        <>
          <div className="notice notice--error" role="alert">
            <strong>{t("tutorLoadError")}</strong>
            <p>{describeError(loadState.error, language)}</p>
            <span className="notice__code">
              {t("codeLabel", { code: loadState.error.code })}
            </span>
            <div className="practice-actions">
              {errorRestartable ? (
                <button
                  type="button"
                  className="button button--primary"
                  onClick={() => void restartSession()}
                  disabled={restarting}
                >
                  {restarting ? t("tutorRestarting") : t("tutorRestart")}
                </button>
              ) : (
                <button
                  type="button"
                  className="button"
                  onClick={() => setLoadNonce((nonce) => nonce + 1)}
                  disabled={restarting}
                >
                  {t("tutorTryAgain")}
                </button>
              )}
            </div>
          </div>
          {restartError !== null && (
            <div className="notice notice--error" role="alert">
              <strong>{t("tutorRestartError")}</strong>
              <p>{describeError(restartError, language)}</p>
              <span className="notice__code">
                {t("codeLabel", { code: restartError.code })}
              </span>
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
              ? t("practiceSavedAttempt", { id: feedback.attemptId })
              : `${feedback.previousPhase === "diagnosis" ? t("tutorPreviousProbeOutcome") : t("tutorPreviousAttemptOutcome")} · ${t("tutorAttemptLabel", { id: feedback.attemptId })}`}
          </p>
          <h3
            id="tutor-feedback-heading"
            ref={feedbackHeadingRef}
            tabIndex={-1}
          >
            {feedback.verdict.status === "verified"
              ? t("tutorVerified")
              : feedback.verdict.status === "incorrect"
                ? t("practiceIncorrect")
                : t("practiceUnverified")}
          </h3>
          <p className="tutor-feedback__status">
            {feedbackText(feedback, t)}
          </p>
          {feedback.verdict.status === "verified" && (
            <p className="hint">{t("tutorNumericProofHint")}</p>
          )}
          {feedback.verdict.status === "unverified" &&
            feedback.exerciseUnchanged && (
              <p className="hint">{t("tutorDraftStillHere")}</p>
            )}
          {!feedback.exerciseUnchanged && (
            <p className="hint">{t("tutorPreviousRecorded")}</p>
          )}
        </section>
      )}

      {snapshot !== null && snapshot.phase === "reteach" && (
        <section
          className="tutor-reteach"
          aria-labelledby="tutor-reteach-heading"
        >
          <p className="eyebrow">{t("tutorReteachEyebrow")}</p>
          <h3
            id="tutor-reteach-heading"
            ref={stepHeadingRef}
            tabIndex={-1}
          >
            {t("tutorReteachHeading", {
              concept: snapshot.reteach?.conceptName ?? t("tutorReviewFallback"),
            })}
          </h3>
          {snapshot.reteach?.uncertainty != null && (
            <p className="notice notice--neutral" role="status">
              {uncertaintyMessage(snapshot.reteach.uncertainty, t)}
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
                <span>{t("tutorExampleAnswer")}</span>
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
              {t("tutorReteachUnavailable")}
            </p>
          )}
          <div className="practice-actions tutor-actions">
            <button
              type="button"
              className="button button--primary"
              onClick={() => void continueSession()}
              disabled={busy}
            >
              {continuing ? t("tutorContinuing") : t("tutorContinue")}
            </button>
          </div>
          {continuing && (
            <p className="loading-line" role="status" aria-live="polite">
              <span className="spinner" aria-hidden="true" />
              {t("tutorContinueLine")}
            </p>
          )}
          {renderActionError(t("tutorContinueError"))}
        </section>
      )}

      {snapshot !== null && snapshot.phase === "complete" && (
        <section
          className="tutor-complete"
          aria-labelledby="tutor-complete-heading"
        >
          <p className="eyebrow">{t("tutorCompleteEyebrow")}</p>
          <h3
            id="tutor-complete-heading"
            ref={stepHeadingRef}
            tabIndex={-1}
          >
            {t("tutorCompleteHeading")}
          </h3>
          <p>{t("tutorCompleteBody")}</p>
          <p className="hint">{t("tutorCompleteHint")}</p>
          <div className="practice-actions tutor-actions">
            <button
              type="button"
              className="button button--primary"
              onClick={() => onOpenPractice?.()}
            >
              {t("tutorOpenPractice")}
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
                  ? `${t("tutorPhaseDiagnosis")} · ${item.conceptName}`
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
                  {t("tutorHintLabel", { level: snapshot.hint.level })}
                </p>
                <h3 id="tutor-hint-heading">
                  {snapshot.hint.kind === "guidingQuestion"
                    ? t("tutorHintHeadingGuiding")
                    : t("tutorHintHeadingRule")}
                </h3>
                <div className="tutor-hint__text">
                  <MathText text={formatAuthoredMath(snapshot.hint.text)} />
                </div>
                <span className="tutor-hint__source">
                  {snapshot.hint.source === "prepared"
                    ? t("tutorPreparedOfflineHint")
                    : t("tutorOllamaPhrasing")}
                </span>
              </section>
            )}

            <div
              className="practice-form tutor-form"
              aria-label={t("tutorAnswerDraft")}
            >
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
                  <span>{t("tutorPhrasingLabel")}</span>
                </label>
                <p className="hint">
                  {t("tutorPhrasingHint", { model: selectedModel })}
                </p>
              </div>
              <div className="practice-fields tutor-fields">
                {fields.map((field) => {
                  const errorMessage = fieldErrors[field];
                  const hint = fieldHint(field, t);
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
                      <label htmlFor={inputId}>
                        {fieldLabel(field, t)}
                      </label>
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
                          {fieldLabel(field, t)}: {errorMessage}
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
                  {previewing ? t("tutorPreviewing") : t("tutorPreview")}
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
                  {t("tutorConfirm")}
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
                  {submitting ? t("tutorChecking") : t("tutorCheck")}
                </button>
              </div>

              {previewing && (
                <p className="loading-line" role="status" aria-live="polite">
                  <span className="spinner" aria-hidden="true" />
                  {t("tutorPreviewLoading")}
                </p>
              )}

              {previewError !== null && (
                <div className="notice notice--error" role="alert">
                  <strong>{t("tutorPreviewError")}</strong>
                  <p>{describeError(previewError, language)}</p>
                  <span className="notice__code">
                    {t("codeLabel", { code: previewError.code })}
                  </span>
                </div>
              )}

              {preview !== null && (
                <section
                  className="practice-preview tutor-preview"
                  aria-labelledby="tutor-preview-heading"
                  aria-live="polite"
                >
                  <h3 id="tutor-preview-heading">
                    {t("tutorPreviewHeading")}
                  </h3>
                  <ul className="practice-preview__list">
                    {preview.fields.map((previewField) => (
                      <li
                        className="practice-preview__item"
                        key={previewField.field}
                      >
                        <span className="practice-preview__label">
                          {fieldLabel(previewField.field, t)}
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
                      {t("tutorConfirmed")}
                    </p>
                  )}
                </section>
              )}

              {submitting && (
                <p className="loading-line" role="status" aria-live="polite">
                  <span className="spinner" aria-hidden="true" />
                  {t("tutorCheckingLine")}
                </p>
              )}

              {renderActionError(t("tutorSaveError"))}
            </div>
          </>
        )}

      {snapshot !== null &&
        snapshot.phase !== "complete" &&
        snapshot.phase !== "reteach" &&
        item === null && (
          <div className="notice notice--neutral" role="status">
            <strong>{t("tutorNoItemTitle")}</strong>
            <p>{t("tutorNoItemBody")}</p>
            <div className="practice-actions">
              <button
                type="button"
                className="button"
                onClick={reloadLatestSession}
                disabled={busy}
              >
                {t("tutorReloadLatest")}
              </button>
            </div>
          </div>
        )}
    </section>
  );
}

import { invoke } from "@tauri-apps/api/core";

import type { Language } from "./i18n";
import type {
  ApiError,
  DatabaseHealth,
  GenerationResult,
  OllamaStatus,
  PracticeAnswers,
  PracticeExercise,
  PracticePreview,
  PracticeSubmission,
  TutorAnswers,
  TutorPreview,
  TutorSessionSnapshot,
  TutorSubmission,
} from "./types";

export const SUPPORTED_MODELS = ["qwen3.5:4b", "qwen3.5:9b"] as const;

export type SupportedModel = (typeof SUPPORTED_MODELS)[number];

export const DEFAULT_MODEL: SupportedModel = "qwen3.5:4b";

export function getDatabaseHealth(): Promise<DatabaseHealth> {
  return invoke<DatabaseHealth>("get_database_health");
}

export function getOllamaStatus(): Promise<OllamaStatus> {
  return invoke<OllamaStatus>("get_ollama_status");
}

export function runLlmDiagnostic(model: string): Promise<GenerationResult> {
  return invoke<GenerationResult>("run_llm_diagnostic", { model });
}

export function listPracticeExercises(
  language: Language = "en",
): Promise<PracticeExercise[]> {
  return invoke<PracticeExercise[]>("list_practice_exercises", { language });
}

export function previewPracticeAnswer(
  exerciseId: string,
  answers: PracticeAnswers,
): Promise<PracticePreview> {
  return invoke<PracticePreview>("preview_practice_answer", {
    exerciseId,
    answers,
  });
}

export function submitPracticeAnswer(
  exerciseId: string,
  answers: PracticeAnswers,
): Promise<PracticeSubmission> {
  return invoke<PracticeSubmission>("submit_practice_answer", {
    exerciseId,
    answers,
  });
}

export function startOrResumeTutor(
  language: Language = "en",
): Promise<TutorSessionSnapshot> {
  return invoke<TutorSessionSnapshot>("start_or_resume_tutor", { language });
}

export function restartTutorSession(
  language: Language = "en",
): Promise<TutorSessionSnapshot> {
  return invoke<TutorSessionSnapshot>("restart_tutor_session", { language });
}

export function previewTutorAnswer(
  itemId: string,
  answers: TutorAnswers,
): Promise<TutorPreview> {
  return invoke<TutorPreview>("preview_tutor_answer", { itemId, answers });
}

export type TutorHintRequestOptions = {
  phraseHints?: boolean;
  model?: string;
  language?: Language;
};

export function submitTutorAnswer(
  sessionId: number,
  revision: number,
  answers: TutorAnswers,
  options: TutorHintRequestOptions = {},
): Promise<TutorSubmission> {
  return invoke<TutorSubmission>("submit_tutor_answer", {
    sessionId,
    revision,
    answers,
    phraseHints: options.phraseHints ?? false,
    model: options.model ?? DEFAULT_MODEL,
    language: options.language ?? "en",
  });
}

export function continueTutor(
  sessionId: number,
  revision: number,
  language: Language = "en",
): Promise<TutorSessionSnapshot> {
  return invoke<TutorSessionSnapshot>("continue_tutor", {
    sessionId,
    revision,
    language,
  });
}

export function toApiError(error: unknown): ApiError {
  if (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    "message" in error &&
    typeof error.code === "string" &&
    typeof error.message === "string"
  ) {
    const field =
      "field" in error && typeof error.field === "string"
        ? error.field
        : undefined;
    return {
      code: error.code,
      message: error.message,
      ...(field === undefined ? {} : { field }),
    };
  }

  if (typeof error === "string") {
    // Tauri returns a plain string when a command is not registered. The M1
    // backend serializes its own failures as { code, message }, so a string
    // here means the core boundary is not ready, not a storage failure.
    return { code: "CORE_UNAVAILABLE", message: error };
  }

  return {
    code: "FRONTEND_ERROR",
    message: "The desktop core did not return a structured error.",
  };
}

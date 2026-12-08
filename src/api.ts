import { invoke } from "@tauri-apps/api/core";

import type {
  ApiError,
  DatabaseHealth,
  GenerationResult,
  OllamaStatus,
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

export function toApiError(error: unknown): ApiError {
  if (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    "message" in error &&
    typeof error.code === "string" &&
    typeof error.message === "string"
  ) {
    return { code: error.code, message: error.message };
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

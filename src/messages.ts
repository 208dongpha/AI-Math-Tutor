import type { ApiError } from "./types";

const ERROR_GUIDANCE: Record<string, string> = {
  INVALID_CONFIG:
    "The local configuration is invalid. Check TUTOR_DB_PATH and restart the app.",
  INVALID_INPUT:
    "The request to the core is invalid. Select the model again and retry.",
  DB_OPEN_FAILED:
    "The local database could not be opened. Check write permission for the data directory and retry.",
  DB_CORRUPT:
    "The database file is corrupt. The app does not delete or replace it; back it up and handle it manually.",
  DB_BUSY:
    "The database is busy. Close another process using the same file and retry.",
  DB_SCHEMA_UNSUPPORTED:
    "The database was created by a newer version. Use the matching app version or back up the file before acting.",
  OLLAMA_UNAVAILABLE:
    "Ollama is not reachable at 127.0.0.1:11434. Start Ollama, then select Check again.",
  MODEL_MISSING:
    "The selected model is not installed. The machine owner must pull it, then check again.",
  LLM_TIMEOUT:
    "Ollama exceeded the response deadline. Retry when the machine is less busy.",
  LLM_PROTOCOL_ERROR:
    "Ollama returned an unexpected response. Check the Ollama version and retry.",
  LLM_REQUEST_FAILED:
    "The request to Ollama failed. Confirm Ollama is running and retry.",
  EXERCISE_NOT_FOUND:
    "That exercise is no longer in the local catalog. Select Next exercise and try again.",
  INVALID_PRACTICE_REQUEST:
    "The practice request was incomplete. Preview the current draft and try again.",
  INVALID_PRACTICE_EXPRESSION:
    "One expression could not be read. Check the highlighted field and preview again.",
  CONTENT_CATALOG_INVALID:
    "The local exercise catalog could not be loaded. Check the app installation and try again.",
  PRACTICE_SERIALIZATION_FAILED:
    "The attempt could not be prepared for saving. Retry checking the answer.",
  CORE_UNAVAILABLE:
    "The core is not ready. Retry after the desktop app finishes starting.",
  FRONTEND_ERROR:
    "The core is not ready. Retry after the desktop app finishes starting.",
};

const FALLBACK_GUIDANCE =
  "The core returned no valid response. Check again later.";

export function describeError(error: ApiError): string {
  return ERROR_GUIDANCE[error.code] ?? FALLBACK_GUIDANCE;
}

const numberFormat = new Intl.NumberFormat("en-US", {
  maximumFractionDigits: 2,
});

export function formatNumber(value: number): string {
  return numberFormat.format(value);
}

export function formatRate(value: number | null): string {
  return value === null ? "Unavailable" : `${formatNumber(value)} tokens/second`;
}

export function formatDurationMs(value: number): string {
  return `${formatNumber(value)} ms`;
}

export function formatFirstText(value: number): string {
  return formatDurationMs(value);
}

export function formatDigest(value: string): string {
  return value.length > 16 ? `${value.slice(0, 16)}…` : value;
}

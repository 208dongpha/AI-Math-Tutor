export type DatabaseHealth = {
  schemaVersion: number;
  journalMode: string;
  fts5: boolean;
};

export type ModelInfo = {
  name: string;
  digest: string;
};

export type OllamaStatus = {
  reachable: boolean;
  supportedModels: string[];
  installedModels: ModelInfo[];
  selectedModel: string;
  selectedModelAvailable: boolean;
};

export type GenerationMetrics = {
  outputTokens: number | null;
  generationDurationNs: number | null;
  tokensPerSecond: number | null;
  firstTextMs: number;
  totalMs: number;
  attempts: number;
};

export type GenerationResult = {
  text: string;
  metrics: GenerationMetrics;
};

export type ApiError = {
  code: string;
  message: string;
};

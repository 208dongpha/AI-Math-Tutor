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
  field?: string;
};

export type InputForm = "direct" | "product" | "quotient" | "composition";

export type PracticeInterval = {
  lower: number;
  upper: number;
};

export type PracticeExercise = {
  id: string;
  conceptId: string;
  conceptName: string;
  title: string;
  prompt: string;
  inputForm: InputForm;
  function: string;
  functionDisplay: string;
  variable: string;
  outerVariable: string | null;
  interval: PracticeInterval;
  seed: number;
  allowedFunctions: string[];
};

export type PracticeAnswers = Record<string, string>;

export type FieldPreview = {
  field: string;
  normalized: string;
  display: string;
};

export type PracticePreview = {
  exerciseId: string;
  fields: FieldPreview[];
};

export type ObservedValue =
  | { kind: "finite"; value: number }
  | { kind: "undefined" };

export type Counterexample = {
  x: number;
  expected: number;
  actual: ObservedValue;
};

export type NumericEvidence = {
  validPoints: number;
};

export type DecompositionStage =
  | "exercise"
  | "recomposition"
  | "uDerivative"
  | "vDerivative"
  | "outerDerivative"
  | "innerDerivative"
  | "result";

export type PracticeVerdict =
  | { status: "verified"; evidence: NumericEvidence }
  | { status: "incorrect"; stage: DecompositionStage | null; evidence: Counterexample }
  | {
      status: "unverified";
      stage: DecompositionStage | null;
      reason: unknown;
      field: string | null;
      message: string;
    };

export type PracticeSubmission = {
  attemptId: number;
  verdict: PracticeVerdict;
};

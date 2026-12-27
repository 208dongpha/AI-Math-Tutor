import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useState } from "react";

import {
  DEFAULT_MODEL,
  SUPPORTED_MODELS,
  getDatabaseHealth,
  getOllamaStatus,
  runLlmDiagnostic,
  toApiError,
} from "./api";
import type { SupportedModel } from "./api";
import { ChatView } from "./components/ChatView";
import { MathText } from "./components/MathText";
import { PracticeView } from "./components/PracticeView";
import { TutorView } from "./components/TutorView";
import {
  BrandMark,
  ChatIcon,
  CloseWindowIcon,
  CollapseSidebarIcon,
  ConnectionIcon,
  ExpandSidebarIcon,
  InspectorIcon,
  MaximizeWindowIcon,
  MinimizeWindowIcon,
  OverviewIcon,
  PlayIcon,
  PracticeIcon,
  RefreshIcon,
  RestoreWindowIcon,
  SettingsIcon,
  TutorIcon,
} from "./components/Icons";
import {
  I18nProvider,
  LANGUAGES,
  useI18n,
  type Language,
  type TranslationKey,
} from "./i18n";
import {
  describeError,
  formatDigest,
  formatDurationMs,
  formatFirstText,
  formatNumber,
  formatRate,
} from "./messages";
import { hasTauriBridge } from "./runtime";
import {
  THEMES,
  applyTheme,
  persistTheme,
  resolveInitialTheme,
} from "./theme";
import type { Theme } from "./theme";
import type {
  ApiError,
  DatabaseHealth,
  GenerationResult,
  OllamaStatus,
} from "./types";

type ViewId =
  | "chat"
  | "overview"
  | "tutor"
  | "practice"
  | "connection"
  | "settings";

export const SIDEBAR_COLLAPSED_STORAGE_KEY =
  "ai-math-tutor.sidebar-collapsed";

export function resolveInitialSidebarCollapsed(): boolean {
  try {
    return window.localStorage.getItem(SIDEBAR_COLLAPSED_STORAGE_KEY) === "true";
  } catch {
    return false;
  }
}

function persistSidebarCollapsed(collapsed: boolean): void {
  try {
    window.localStorage.setItem(
      SIDEBAR_COLLAPSED_STORAGE_KEY,
      collapsed ? "true" : "false",
    );
  } catch {
    // Storage can be disabled; the session choice still applies.
  }
}

type LoadState<T> =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ready"; data: T }
  | { status: "error"; error: ApiError };

type Tone = "neutral" | "pending" | "ok" | "warn";

type Translator = (
  key: TranslationKey,
  values?: Record<string, string | number>,
) => string;

const VIEWS: ReadonlyArray<{ id: ViewId; labelKey: TranslationKey }> = [
  { id: "chat", labelKey: "navChat" },
  { id: "tutor", labelKey: "navTutor" },
  { id: "practice", labelKey: "navPractice" },
  { id: "overview", labelKey: "navOverview" },
  { id: "connection", labelKey: "navConnection" },
  { id: "settings", labelKey: "navSettings" },
];

function toLoadState<T>(result: PromiseSettledResult<T>): LoadState<T> {
  if (result.status === "fulfilled") {
    return { status: "ready", data: result.value };
  }
  return { status: "error", error: toApiError(result.reason) };
}

export function isSelectedModelInstalled(
  models: ReadonlyArray<{ name: string }>,
  selected: string,
): boolean {
  return models.some((model) => model.name === selected);
}

function isCoreUnavailable(state: LoadState<unknown>): boolean {
  return (
    state.status === "error" &&
    (state.error.code === "CORE_UNAVAILABLE" ||
      state.error.code === "FRONTEND_ERROR")
  );
}

function overallStatus(
  database: LoadState<DatabaseHealth>,
  ollama: LoadState<OllamaStatus>,
  selectedInstalled: boolean,
  t: Translator,
): { label: string; tone: Tone } {
  if (database.status === "loading" || ollama.status === "loading") {
    return { label: t("statusChecking"), tone: "pending" };
  }

  const databaseCore = isCoreUnavailable(database);
  const ollamaCore = isCoreUnavailable(ollama);
  const realDatabaseError = database.status === "error" && !databaseCore;
  const realOllamaError = ollama.status === "error" && !ollamaCore;

  if (realDatabaseError || realOllamaError) {
    return { label: t("statusNeedsAttention"), tone: "warn" };
  }
  if (databaseCore || ollamaCore) {
    return { label: t("statusNotReady"), tone: "neutral" };
  }
  if (database.status === "idle" && ollama.status === "idle") {
    return { label: t("statusNotChecked"), tone: "neutral" };
  }
  if (
    database.status === "ready" &&
    ollama.status === "ready" &&
    ollama.data.reachable &&
    selectedInstalled
  ) {
    return { label: t("statusReady"), tone: "ok" };
  }
  return { label: t("statusNotReady"), tone: "warn" };
}

function ViewIcon({ id }: { id: ViewId }) {
  if (id === "chat") {
    return <ChatIcon />;
  }
  if (id === "overview") {
    return <OverviewIcon />;
  }
  if (id === "tutor") {
    return <TutorIcon />;
  }
  if (id === "practice") {
    return <PracticeIcon />;
  }
  if (id === "connection") {
    return <ConnectionIcon />;
  }
  return <SettingsIcon />;
}

function StatusPill({ label, tone }: { label: string; tone: Tone }) {
  return (
    <span
      className={`status-pill status-pill--${tone}`}
      role="status"
      aria-live="polite"
      data-tauri-drag-region=""
    >
      {label}
    </span>
  );
}

function WindowControls({ maximized }: { maximized: boolean }) {
  const { t } = useI18n();
  if (!hasTauriBridge()) {
    return null;
  }

  const appWindow = getCurrentWindow();

  return (
    <div className="window-controls">
      <button
        type="button"
        className="window-control"
        aria-label={t("minimizeWindow")}
        title={t("minimizeTitle")}
        onClick={() => void appWindow.minimize()}
      >
        <MinimizeWindowIcon />
      </button>
      <button
        type="button"
        className="window-control"
        aria-label={maximized ? t("restoreWindow") : t("maximizeWindow")}
        title={maximized ? t("restoreTitle") : t("maximizeTitle")}
        onClick={() => void appWindow.toggleMaximize()}
      >
        {maximized ? <RestoreWindowIcon /> : <MaximizeWindowIcon />}
      </button>
      <button
        type="button"
        className="window-control window-control--close"
        aria-label={t("closeWindow")}
        title={t("closeTitle")}
        onClick={() => void appWindow.close()}
      >
        <CloseWindowIcon />
      </button>
    </div>
  );
}

function ErrorNotice({ error }: { error: ApiError }) {
  const { language, t } = useI18n();
  return (
    <div className="notice notice--error" role="alert">
      <strong>{t("errorCouldNotComplete")}</strong>
      <p>{describeError(error, language)}</p>
      <span className="notice__code">
        {t("codeLabel", { code: error.code })}
      </span>
    </div>
  );
}

function CoreNotice() {
  const { t } = useI18n();
  return (
    <div className="notice notice--neutral" role="status">
      <strong>{t("coreNotReadyTitle")}</strong>
      <p>{t("coreNotReadyBody")}</p>
    </div>
  );
}

function MetricRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="metric-row">
      <dt>{label}</dt>
      <dd>{value}</dd>
    </div>
  );
}

function DiagnosticResult({ result }: { result: GenerationResult }) {
  const { language, t } = useI18n();
  return (
    <div className="diagnostic-result" aria-live="polite">
      <div className="diagnostic-output">
        <MathText
          text={
            result.text.length > 0
              ? result.text
              : language === "vi"
                ? "(Mô hình trả về phản hồi rỗng.)"
                : "(The model returned an empty response.)"
          }
        />
      </div>
      <dl className="metrics" aria-label={t("metricLatestRun")}>
        <MetricRow
          label={t("metricOutputTokens")}
          value={
            result.metrics.outputTokens === null
              ? t("metricUnavailable")
              : formatNumber(result.metrics.outputTokens)
          }
        />
        <MetricRow
          label={t("metricGenerationTime")}
          value={
            result.metrics.generationDurationNs === null
              ? t("metricUnavailable")
              : `${formatNumber(result.metrics.generationDurationNs / 1_000_000)} ms`
          }
        />
        <MetricRow
          label={t("metricRate")}
          value={formatRate(result.metrics.tokensPerSecond, language)}
        />
        <MetricRow
          label={t("metricFirstText")}
          value={formatFirstText(result.metrics.firstTextMs)}
        />
        <MetricRow
          label={t("metricTotalTime")}
          value={formatDurationMs(result.metrics.totalMs)}
        />
        <MetricRow
          label={t("metricAttempts")}
          value={formatNumber(result.metrics.attempts)}
        />
      </dl>
    </div>
  );
}

function DiagnosticPanel({
  selectedModel,
  selectedInstalled,
  ollama,
  diagnostic,
  busy,
  onRun,
  onRunModelChange,
}: {
  selectedModel: SupportedModel;
  selectedInstalled: boolean;
  ollama: LoadState<OllamaStatus>;
  diagnostic: LoadState<GenerationResult>;
  busy: boolean;
  onRun: () => void;
  onRunModelChange: (model: SupportedModel) => void;
}) {
  const { t } = useI18n();
  return (
    <section className="panel" aria-labelledby="diagnostic-heading">
      <div className="panel__header">
        <div>
          <p className="eyebrow">{t("diagnosticEyebrow")}</p>
          <h3 id="diagnostic-heading">{t("diagnosticHeading")}</h3>
        </div>
        <span className="badge">M1</span>
      </div>

      <div className="diagnostic-controls">
        <div className="field">
          <label htmlFor="overview-model">{t("diagnosticApprovedModel")}</label>
          <select
            id="overview-model"
            value={selectedModel}
            disabled={busy}
            onChange={(event) => {
              const next = SUPPORTED_MODELS.find(
                (model) => model === event.target.value,
              );
              if (next !== undefined) {
                onRunModelChange(next);
              }
            }}
          >
            {SUPPORTED_MODELS.map((model) => (
              <option key={model} value={model}>
                {model}
              </option>
            ))}
          </select>
        </div>
        <button
          type="button"
          className="button button--primary"
          onClick={onRun}
          disabled={busy || !selectedInstalled}
        >
          <PlayIcon />
          {busy ? t("diagnosticRunning") : t("diagnosticRun")}
        </button>
      </div>

      {!selectedInstalled && ollama.status === "ready" && (
        <p className="hint">
          {t("diagnosticMissingModel", { model: selectedModel })}
        </p>
      )}

      {diagnostic.status === "idle" && (
        <p className="empty">{t("diagnosticIdle")}</p>
      )}
      {diagnostic.status === "loading" && (
        <p className="loading-line" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          {t("diagnosticWaiting")}
        </p>
      )}
      {diagnostic.status === "error" && <ErrorNotice error={diagnostic.error} />}
      {diagnostic.status === "ready" && (
        <DiagnosticResult result={diagnostic.data} />
      )}
    </section>
  );
}

function ConnectionDetails({
  database,
  ollama,
  selectedModel,
  selectedInstalled,
}: {
  database: LoadState<DatabaseHealth>;
  ollama: LoadState<OllamaStatus>;
  selectedModel: SupportedModel;
  selectedInstalled: boolean;
}) {
  const { t } = useI18n();
  return (
    <div className="detail-grid">
      <section className="panel" aria-labelledby="database-heading">
        <div className="panel__header">
          <h3 id="database-heading">{t("databaseHeading")}</h3>
          <span className="badge">SQLite</span>
        </div>
        {database.status === "idle" && (
          <p className="empty">{t("databaseIdle")}</p>
        )}
        {database.status === "loading" && (
          <p className="loading-line" role="status">
            <span className="spinner" aria-hidden="true" />
            {t("databaseOpening")}
          </p>
        )}
        {database.status === "error" &&
          (isCoreUnavailable(database) ? (
            <CoreNotice />
          ) : (
            <ErrorNotice error={database.error} />
          ))}
        {database.status === "ready" && (
          <dl className="detail-list">
            <MetricRow
              label={t("schemaLabel")}
              value={formatNumber(database.data.schemaVersion)}
            />
            <MetricRow
              label={t("journalMode")}
              value={database.data.journalMode}
            />
            <MetricRow
              label={t("fts5Label")}
              value={database.data.fts5 ? t("available") : t("unavailable")}
            />
          </dl>
        )}
      </section>

      <section className="panel" aria-labelledby="ollama-heading">
        <div className="panel__header">
          <h3 id="ollama-heading">{t("ollamaHeading")}</h3>
          <span className="badge">127.0.0.1:11434</span>
        </div>
        {ollama.status === "idle" && (
          <p className="empty">{t("ollamaIdle")}</p>
        )}
        {ollama.status === "loading" && (
          <p className="loading-line" role="status">
            <span className="spinner" aria-hidden="true" />
            {t("ollamaConnecting")}
          </p>
        )}
        {ollama.status === "error" &&
          (isCoreUnavailable(ollama) ? (
            <CoreNotice />
          ) : (
            <ErrorNotice error={ollama.error} />
          ))}
        {ollama.status === "ready" && (
          <>
            <dl className="detail-list">
              <MetricRow
                label={t("fieldConnection")}
                value={
                  ollama.data.reachable
                    ? t("fieldConnected")
                    : t("fieldFailed")
                }
              />
              <MetricRow
                label={t("fieldSelectedModel")}
                value={selectedModel}
              />
              <MetricRow
                label={t("fieldModelStatus")}
                value={
                  selectedInstalled
                    ? t("statusInstalled")
                    : t("statusNotInstalled")
                }
              />
              <MetricRow
                label={t("fieldInstalledModels")}
                value={formatNumber(ollama.data.installedModels.length)}
              />
            </dl>
            {ollama.data.installedModels.length > 0 ? (
              <ul
                className="model-list"
                aria-label={t("installedModelsList")}
              >
                {ollama.data.installedModels.map((model) => (
                  <li key={`${model.name}-${model.digest}`}>
                    <span className="model-list__name">{model.name}</span>
                    <code title={model.digest}>{formatDigest(model.digest)}</code>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="empty">{t("noModelsInstalled")}</p>
            )}
          </>
        )}
      </section>
    </div>
  );
}

function ThemeControl({
  theme,
  onChange,
}: {
  theme: Theme;
  onChange: (theme: Theme) => void;
}) {
  const { t } = useI18n();
  return (
    <section className="panel" aria-labelledby="theme-settings-heading">
      <div className="panel__header">
        <h3 id="theme-settings-heading">{t("themeHeading")}</h3>
      </div>
      <div className="segmented" role="group" aria-label={t("themeHeading")}>
        {THEMES.map((option) => (
          <button
            key={option.id}
            type="button"
            aria-pressed={theme === option.id}
            onClick={() => onChange(option.id)}
          >
            {option.id === "dark" ? t("themeDark") : t("themeLight")}
          </button>
        ))}
      </div>
      <p className="hint">{t("themeHint")}</p>
    </section>
  );
}

function LanguageControl({
  language,
  onChange,
}: {
  language: Language;
  onChange: (language: Language) => void;
}) {
  const { t } = useI18n();
  return (
    <section className="panel" aria-labelledby="language-settings-heading">
      <div className="panel__header">
        <h3 id="language-settings-heading">{t("languageHeading")}</h3>
      </div>
      <div className="segmented" role="group" aria-label={t("languageLabel")}>
        {LANGUAGES.map((option) => (
          <button
            key={option.id}
            type="button"
            aria-pressed={language === option.id}
            onClick={() => onChange(option.id)}
          >
            {option.label}
          </button>
        ))}
      </div>
      <p className="hint">{t("languageHint")}</p>
    </section>
  );
}

function SettingsView({
  selectedModel,
  onChangeModel,
  theme,
  onChangeTheme,
}: {
  selectedModel: SupportedModel;
  onChangeModel: (model: SupportedModel) => void;
  theme: Theme;
  onChangeTheme: (theme: Theme) => void;
}) {
  const { language, setLanguage, t } = useI18n();
  return (
    <section className="view" aria-labelledby="settings-heading">
      <header className="view__header">
        <div>
          <p className="eyebrow">{t("settingsEyebrow")}</p>
          <h2 id="settings-heading">{t("settingsHeading")}</h2>
          <p className="lede">{t("settingsLede")}</p>
        </div>
      </header>

      <section className="panel" aria-labelledby="model-settings-heading">
        <div className="panel__header">
          <h3 id="model-settings-heading">{t("settingsModelsHeading")}</h3>
          <span className="badge">qwen3.5</span>
        </div>
        <div className="field field--narrow">
          <label htmlFor="settings-model">{t("settingsModelLabel")}</label>
          <select
            id="settings-model"
            value={selectedModel}
            onChange={(event) => {
              const next = SUPPORTED_MODELS.find(
                (model) => model === event.target.value,
              );
              if (next !== undefined) {
                onChangeModel(next);
              }
            }}
          >
            {SUPPORTED_MODELS.map((model) => (
              <option key={model} value={model}>
                {model}
              </option>
            ))}
          </select>
        </div>
        <p className="hint">{t("settingsModelHint")}</p>
      </section>

      <ThemeControl theme={theme} onChange={onChangeTheme} />
      <LanguageControl language={language} onChange={setLanguage} />

      <section className="panel" aria-labelledby="local-data-heading">
        <div className="panel__header">
          <h3 id="local-data-heading">{t("localDataHeading")}</h3>
        </div>
        <p className="prose">{t("localDataBody")}</p>
        <p className="hint">{t("localDataHint")}</p>
      </section>

      <section className="panel" aria-labelledby="commands-heading">
        <div className="panel__header">
          <h3 id="commands-heading">{t("commandsHeading")}</h3>
        </div>
        <ul className="command-list">
          <li>
            <code>ollama serve</code>
            <span>{t("commandServe")}</span>
          </li>
          <li>
            <code>ollama pull qwen3.5:4b</code>
            <span>{t("commandPullDefault")}</span>
          </li>
          <li>
            <code>ollama pull qwen3.5:9b</code>
            <span>{t("commandPullOptional")}</span>
          </li>
        </ul>
        <p className="hint">{t("commandsHint")}</p>
      </section>
    </section>
  );
}

function AppShell() {
  const { language, setLanguage, t } = useI18n();
  const [view, setView] = useState<ViewId>("chat");
  const [selectedModel, setSelectedModel] =
    useState<SupportedModel>(DEFAULT_MODEL);
  const [phraseHints, setPhraseHints] = useState(false);
  const [database, setDatabase] = useState<LoadState<DatabaseHealth>>({
    status: "idle",
  });
  const [ollama, setOllama] = useState<LoadState<OllamaStatus>>({
    status: "idle",
  });
  const [diagnostic, setDiagnostic] = useState<LoadState<GenerationResult>>({
    status: "idle",
  });
  const [inspectorOpen, setInspectorOpen] = useState(false);
  const [sidebarOpen, setSidebarOpen] = useState(false);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(
    resolveInitialSidebarCollapsed,
  );
  const [theme, setTheme] = useState<Theme>(resolveInitialTheme);
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    applyTheme(theme);
  }, [theme]);

  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  const toggleSidebarCollapsed = () => {
    setSidebarCollapsed((current) => {
      const next = !current;
      persistSidebarCollapsed(next);
      return next;
    });
  };

  useEffect(() => {
    if (!hasTauriBridge()) {
      return;
    }

    const appWindow = getCurrentWindow();
    let disposed = false;
    let unlisten: (() => void) | undefined;

    const sync = () => {
      void appWindow
        .isMaximized()
        .then((value) => {
          if (!disposed) {
            setMaximized(value);
          }
        })
        .catch(() => undefined);
    };

    sync();
    void appWindow
      .onResized(sync)
      .then((stop) => {
        if (disposed) {
          stop();
        } else {
          unlisten = stop;
        }
      })
      .catch(() => undefined);

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  const chooseTheme = (next: Theme) => {
    setTheme(next);
    persistTheme(next);
  };

  const refresh = useCallback(async () => {
    setDatabase({ status: "loading" });
    setOllama({ status: "loading" });
    const [databaseResult, ollamaResult] = await Promise.allSettled([
      getDatabaseHealth(),
      getOllamaStatus(),
    ]);
    setDatabase(toLoadState(databaseResult));
    setOllama(toLoadState(ollamaResult));
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setInspectorOpen(false);
        setSidebarOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const selectModel = (model: SupportedModel) => {
    setSelectedModel(model);
    setDiagnostic({ status: "idle" });
  };

  const runDiagnostic = useCallback(async () => {
    setDiagnostic({ status: "loading" });
    try {
      const result = await runLlmDiagnostic(selectedModel);
      setDiagnostic({ status: "ready", data: result });
    } catch (error) {
      setDiagnostic({ status: "error", error: toApiError(error) });
    }
  }, [selectedModel]);

  const switchView = (next: ViewId) => {
    setView(next);
    setSidebarOpen(false);
  };

  const installedModels =
    ollama.status === "ready" ? ollama.data.installedModels : [];
  const selectedInstalled = isSelectedModelInstalled(
    installedModels,
    selectedModel,
  );
  const status = overallStatus(database, ollama, selectedInstalled, t);
  const busy = diagnostic.status === "loading";

  const databaseCore = isCoreUnavailable(database);
  const ollamaCore = isCoreUnavailable(ollama);

  const databaseLabel =
    database.status === "ready"
      ? t("schemaVersion", { version: database.data.schemaVersion })
      : database.status === "loading"
        ? t("statusChecking")
        : database.status === "error"
          ? databaseCore
            ? t("statusNotReady")
            : t("statusError")
          : t("statusNotChecked");

  const ollamaLabel =
    ollama.status === "ready" && ollama.data.reachable
      ? t("statusRunning")
      : ollama.status === "loading"
        ? t("statusChecking")
        : ollama.status === "error"
          ? ollamaCore
            ? t("statusNotReady")
            : t("statusNotConnected")
          : t("statusNotChecked");

  const modelLabel = selectedInstalled
    ? t("statusInstalled")
    : ollama.status === "ready"
      ? t("statusNotInstalled")
      : t("statusNotChecked");

  return (
    <div
      className="app"
      data-inspector={inspectorOpen ? "open" : "closed"}
      data-sidebar={sidebarOpen ? "open" : "closed"}
      data-sidebar-collapsed={sidebarCollapsed ? "true" : "false"}
    >
      <header className="topbar" data-tauri-drag-region="">
        <div className="brand" data-tauri-drag-region="">
          <span className="brand__mark" aria-hidden="true" data-tauri-drag-region="">
            <BrandMark />
          </span>
          <span className="brand__text" data-tauri-drag-region="">
            <strong data-tauri-drag-region="">AI Math Tutor</strong>
            <span data-tauri-drag-region="">{t("brandSubtitle")}</span>
          </span>
        </div>
        <div className="topbar__spacer" data-tauri-drag-region="" />
        <StatusPill label={status.label} tone={status.tone} />
        <button
          type="button"
          className="icon-button inspector-toggle"
          aria-label={t("informationPanel")}
          aria-expanded={inspectorOpen}
          aria-controls="right-inspector"
          onClick={() => setInspectorOpen((open) => !open)}
        >
          <InspectorIcon />
        </button>
        <WindowControls maximized={maximized} />
      </header>

      <div className="app__body">
        <div className="rail">
          <button
            type="button"
            className="rail__menu-toggle"
            aria-label={t("openNavigation")}
            aria-expanded={sidebarOpen}
            aria-controls="workspace-sidebar"
            onClick={() => setSidebarOpen((open) => !open)}
          >
            <BrandMark />
          </button>
        </div>

        {sidebarOpen && (
          <button
            type="button"
            className="backdrop backdrop--sidebar"
            aria-label={t("closeNavigation")}
            tabIndex={-1}
            onClick={() => setSidebarOpen(false)}
          />
        )}

        <aside
          className={`sidebar${sidebarCollapsed ? " sidebar--collapsed" : ""}`}
          id="workspace-sidebar"
          aria-label={t("workspaceLabel")}
        >
          <div className="sidebar__header">
            <p className="sidebar__label">{t("navViews")}</p>
            <button
              type="button"
              className="sidebar__toggle"
              aria-label={
                sidebarCollapsed ? t("expandSidebar") : t("collapseSidebar")
              }
              aria-expanded={!sidebarCollapsed}
              aria-controls="workspace-sidebar"
              title={
                sidebarCollapsed ? t("expandSidebar") : t("collapseSidebar")
              }
              onClick={toggleSidebarCollapsed}
            >
              {sidebarCollapsed ? (
                <ExpandSidebarIcon />
              ) : (
                <CollapseSidebarIcon />
              )}
            </button>
          </div>
          <nav aria-label={t("workspaceViews")}>
            <ul className="nav-list">
              {VIEWS.map((item) => {
                const label = t(item.labelKey);
                return (
                  <li key={item.id}>
                    <button
                      type="button"
                      className="nav-button"
                      aria-label={label}
                      title={sidebarCollapsed ? label : undefined}
                      aria-current={view === item.id ? "page" : undefined}
                      onClick={() => switchView(item.id)}
                    >
                      <ViewIcon id={item.id} />
                      <span>{label}</span>
                    </button>
                  </li>
                );
              })}
            </ul>
          </nav>

          <div className="sidebar__bottom">
            <label htmlFor="sidebar-model">{t("modelLabel")}</label>
            <select
              id="sidebar-model"
              aria-label={t("modelLabel")}
              value={selectedModel}
              onChange={(event) => {
                const next = SUPPORTED_MODELS.find(
                  (model) => model === event.target.value,
                );
                if (next !== undefined) {
                  selectModel(next);
                }
              }}
            >
              {SUPPORTED_MODELS.map((model) => (
                <option key={model} value={model}>
                  {model}
                </option>
              ))}
            </select>
            <p className="sidebar__hint">{modelLabel}</p>
            <label htmlFor="sidebar-language">{t("languageLabel")}</label>
            <select
              id="sidebar-language"
              aria-label={t("languageLabel")}
              value={language}
              onChange={(event) => {
                const next = LANGUAGES.find(
                  (option) => option.id === event.target.value,
                );
                if (next !== undefined) {
                  setLanguage(next.id);
                }
              }}
            >
              {LANGUAGES.map((option) => (
                <option key={option.id} value={option.id}>
                  {option.label}
                </option>
              ))}
            </select>
          </div>
        </aside>

        {inspectorOpen && (
          <button
            type="button"
            className="backdrop backdrop--inspector"
            aria-label={t("closeInformationPanel")}
            tabIndex={-1}
            onClick={() => setInspectorOpen(false)}
          />
        )}

        <main className="workspace" id="main-content">
          {view === "chat" && (
            <ChatView
              onOpenTutor={() => switchView("tutor")}
              onOpenPractice={() => switchView("practice")}
            />
          )}

          {view === "overview" && (
            <section className="view" aria-labelledby="overview-heading">
              <header className="view__header">
                <div>
                  <p className="eyebrow">{t("overviewEyebrow")}</p>
                  <h2 id="overview-heading">{t("overviewHeading")}</h2>
                  <p className="lede">{t("overviewLede")}</p>
                </div>
                <button
                  type="button"
                  className="button"
                  onClick={() => void refresh()}
                  disabled={database.status === "loading" || ollama.status === "loading"}
                >
                  <RefreshIcon />
                  {t("checkAgain")}
                </button>
              </header>

              <div className="readiness-grid">
                <div className="readiness-item">
                  <span className="readiness-item__label">
                    {t("readinessModel")}
                  </span>
                  <strong>{selectedModel}</strong>
                  <span className="readiness-item__meta">{modelLabel}</span>
                </div>
                <div className="readiness-item">
                  <span className="readiness-item__label">
                    {t("readinessDatabase")}
                  </span>
                  <strong>{databaseLabel}</strong>
                  <span className="readiness-item__meta">
                    {t("localSqlite")}
                  </span>
                </div>
                <div className="readiness-item">
                  <span className="readiness-item__label">
                    {t("readinessOllama")}
                  </span>
                  <strong>{ollamaLabel}</strong>
                  <span className="readiness-item__meta">
                    {t("noCloudConnection")}
                  </span>
                </div>
              </div>

              <DiagnosticPanel
                selectedModel={selectedModel}
                selectedInstalled={selectedInstalled}
                ollama={ollama}
                diagnostic={diagnostic}
                busy={busy}
                onRun={() => void runDiagnostic()}
                onRunModelChange={selectModel}
              />
            </section>
          )}

          {view === "tutor" && (
            <TutorView
              selectedModel={selectedModel}
              phraseHints={phraseHints}
              onPhraseHintsChange={setPhraseHints}
              onOpenPractice={() => switchView("practice")}
            />
          )}

          {view === "practice" && <PracticeView />}

          {view === "connection" && (
            <section className="view" aria-labelledby="connection-heading">
              <header className="view__header">
                <div>
                  <p className="eyebrow">{t("connectionEyebrow")}</p>
                  <h2 id="connection-heading">{t("connectionHeading")}</h2>
                  <p className="lede">{t("connectionLede")}</p>
                </div>
                <button
                  type="button"
                  className="button"
                  onClick={() => void refresh()}
                  disabled={database.status === "loading" || ollama.status === "loading"}
                >
                  <RefreshIcon />
                  {t("checkAgain")}
                </button>
              </header>
              <ConnectionDetails
                database={database}
                ollama={ollama}
                selectedModel={selectedModel}
                selectedInstalled={selectedInstalled}
              />
            </section>
          )}

          {view === "settings" && (
            <SettingsView
              selectedModel={selectedModel}
              onChangeModel={selectModel}
              theme={theme}
              onChangeTheme={chooseTheme}
            />
          )}
        </main>

        <aside
          className="inspector"
          id="right-inspector"
          aria-label={t("informationPanel")}
        >
          <div className="inspector__header">
            <h2>{t("informationHeading")}</h2>
            <button
              type="button"
              className="icon-button inspector__close"
              aria-label={t("closeInformationPanel")}
              onClick={() => setInspectorOpen(false)}
            >
              ×
            </button>
          </div>

          <section className="inspector__section" aria-labelledby="inspector-model">
            <h3 id="inspector-model">{t("inspectorModel")}</h3>
            <dl className="detail-list">
              <MetricRow label={t("inspectorSelected")} value={selectedModel} />
              <MetricRow label={t("inspectorStatus")} value={modelLabel} />
            </dl>
          </section>

          <section className="inspector__section" aria-labelledby="inspector-db">
            <h3 id="inspector-db">{t("inspectorDatabase")}</h3>
            {database.status === "ready" ? (
              <dl className="detail-list">
                <MetricRow
                  label={t("inspectorSchema")}
                  value={formatNumber(database.data.schemaVersion)}
                />
                <MetricRow
                  label={t("inspectorJournal")}
                  value={database.data.journalMode}
                />
                <MetricRow
                  label={t("inspectorFts5")}
                  value={database.data.fts5 ? t("inspectorYes") : t("inspectorNo")}
                />
              </dl>
            ) : database.status === "error" ? (
              <p className="inspector__muted">
                {databaseCore
                  ? t("inspectorCoreNotReady")
                  : t("inspectorDatabaseFailed")}
              </p>
            ) : (
              <p className="inspector__muted">{t("inspectorNoData")}</p>
            )}
          </section>

          <section className="inspector__section" aria-labelledby="inspector-ollama">
            <h3 id="inspector-ollama">{t("inspectorOllama")}</h3>
            {ollama.status === "ready" ? (
              <dl className="detail-list">
                <MetricRow
                  label={t("fieldConnection")}
                  value={
                    ollama.data.reachable
                      ? t("fieldConnected")
                      : t("fieldFailed")
                  }
                />
                <MetricRow
                  label={t("inspectorInstalled")}
                  value={formatNumber(ollama.data.installedModels.length)}
                />
              </dl>
            ) : ollama.status === "error" ? (
              <p className="inspector__muted">
                {ollamaCore
                  ? t("inspectorCoreNotReady")
                  : t("inspectorOllamaDisconnected")}
              </p>
            ) : (
              <p className="inspector__muted">{t("inspectorNoData")}</p>
            )}
          </section>

          <section className="inspector__section" aria-labelledby="inspector-metrics">
            <h3 id="inspector-metrics">{t("inspectorLatestMetrics")}</h3>
            {diagnostic.status === "ready" ? (
              <dl className="detail-list">
                <MetricRow
                  label={t("metricRate")}
                  value={formatRate(
                    diagnostic.data.metrics.tokensPerSecond,
                    language,
                  )}
                />
                <MetricRow
                  label={t("metricFirstText")}
                  value={formatFirstText(diagnostic.data.metrics.firstTextMs)}
                />
                <MetricRow
                  label={t("metricTotalTime")}
                  value={formatDurationMs(diagnostic.data.metrics.totalMs)}
                />
                <MetricRow
                  label={t("metricAttempts")}
                  value={formatNumber(diagnostic.data.metrics.attempts)}
                />
              </dl>
            ) : (
              <p className="inspector__muted">{t("inspectorNoMetrics")}</p>
            )}
          </section>
        </aside>
      </div>

      <footer className="statusbar">
        <span>{t("footerLocal")}</span>
        <span>{t("footerModules")}</span>
      </footer>
    </div>
  );
}

export default function App() {
  return (
    <I18nProvider>
      <AppShell />
    </I18nProvider>
  );
}

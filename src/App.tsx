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
import { MathText } from "./components/MathText";
import {
  BrandMark,
  CloseWindowIcon,
  ConnectionIcon,
  InspectorIcon,
  MaximizeWindowIcon,
  MenuIcon,
  MinimizeWindowIcon,
  OverviewIcon,
  PlayIcon,
  RefreshIcon,
  RestoreWindowIcon,
  SettingsIcon,
} from "./components/Icons";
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

type ViewId = "overview" | "connection" | "settings";

type LoadState<T> =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ready"; data: T }
  | { status: "error"; error: ApiError };

type Tone = "neutral" | "pending" | "ok" | "warn";

const VIEWS: ReadonlyArray<{ id: ViewId; label: string }> = [
  { id: "overview", label: "Overview" },
  { id: "connection", label: "Connection check" },
  { id: "settings", label: "Settings" },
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
): { label: string; tone: Tone } {
  if (database.status === "loading" || ollama.status === "loading") {
    return { label: "Checking", tone: "pending" };
  }

  const databaseCore = isCoreUnavailable(database);
  const ollamaCore = isCoreUnavailable(ollama);
  const realDatabaseError = database.status === "error" && !databaseCore;
  const realOllamaError = ollama.status === "error" && !ollamaCore;

  if (realDatabaseError || realOllamaError) {
    return { label: "Needs attention", tone: "warn" };
  }
  if (databaseCore || ollamaCore) {
    return { label: "Not ready", tone: "neutral" };
  }
  if (database.status === "idle" && ollama.status === "idle") {
    return { label: "Not checked", tone: "neutral" };
  }
  if (
    database.status === "ready" &&
    ollama.status === "ready" &&
    ollama.data.reachable &&
    selectedInstalled
  ) {
    return { label: "Ready", tone: "ok" };
  }
  return { label: "Not ready", tone: "warn" };
}

function ViewIcon({ id }: { id: ViewId }) {
  if (id === "overview") {
    return <OverviewIcon />;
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
  if (!hasTauriBridge()) {
    return null;
  }

  const appWindow = getCurrentWindow();

  return (
    <div className="window-controls">
      <button
        type="button"
        className="window-control"
        aria-label="Minimize window"
        title="Minimize"
        onClick={() => void appWindow.minimize()}
      >
        <MinimizeWindowIcon />
      </button>
      <button
        type="button"
        className="window-control"
        aria-label={maximized ? "Restore window" : "Maximize window"}
        title={maximized ? "Restore" : "Maximize"}
        onClick={() => void appWindow.toggleMaximize()}
      >
        {maximized ? <RestoreWindowIcon /> : <MaximizeWindowIcon />}
      </button>
      <button
        type="button"
        className="window-control window-control--close"
        aria-label="Close window"
        title="Close"
        onClick={() => void appWindow.close()}
      >
        <CloseWindowIcon />
      </button>
    </div>
  );
}

function ErrorNotice({ error }: { error: ApiError }) {
  return (
    <div className="notice notice--error" role="alert">
      <strong>Could not complete</strong>
      <p>{describeError(error)}</p>
      <span className="notice__code">Code: {error.code}</span>
    </div>
  );
}

function CoreNotice() {
  return (
    <div className="notice notice--neutral" role="status">
      <strong>Core is not ready</strong>
      <p>
        The M1 foundation commands are not connected yet. This is not a database
        or Ollama failure.
      </p>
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
  return (
    <div className="diagnostic-result" aria-live="polite">
      <div className="diagnostic-output">
        <MathText
          text={
            result.text.length > 0
              ? result.text
              : "(The model returned an empty response.)"
          }
        />
      </div>
      <dl className="metrics" aria-label="Latest run metrics">
        <MetricRow
          label="Output tokens"
          value={
            result.metrics.outputTokens === null
              ? "Unavailable"
              : formatNumber(result.metrics.outputTokens)
          }
        />
        <MetricRow
          label="Generation time"
          value={
            result.metrics.generationDurationNs === null
              ? "Unavailable"
              : `${formatNumber(result.metrics.generationDurationNs / 1_000_000)} ms`
          }
        />
        <MetricRow
          label="Rate"
          value={formatRate(result.metrics.tokensPerSecond)}
        />
        <MetricRow
          label="First text"
          value={formatFirstText(result.metrics.firstTextMs)}
        />
        <MetricRow
          label="Total time"
          value={formatDurationMs(result.metrics.totalMs)}
        />
        <MetricRow
          label="Attempts"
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
  return (
    <section className="panel" aria-labelledby="diagnostic-heading">
      <div className="panel__header">
        <div>
          <p className="eyebrow">One local request</p>
          <h3 id="diagnostic-heading">Model diagnostic</h3>
        </div>
        <span className="badge">M1</span>
      </div>

      <div className="diagnostic-controls">
        <div className="field">
          <label htmlFor="overview-model">Approved model</label>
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
          {busy ? "Running diagnostic" : "Run diagnostic"}
        </button>
      </div>

      {!selectedInstalled && ollama.status === "ready" && (
        <p className="hint">
          {selectedModel} is not in the installed model list. The machine owner
          must pull it, then select Check again.
        </p>
      )}

      {diagnostic.status === "idle" && (
        <p className="empty">
          No diagnostic has run. This button sends one short, fixed request to
          local Ollama and sends no data off the machine.
        </p>
      )}
      {diagnostic.status === "loading" && (
        <p className="loading-line" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          Waiting for Ollama to respond…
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
  return (
    <div className="detail-grid">
      <section className="panel" aria-labelledby="database-heading">
        <div className="panel__header">
          <h3 id="database-heading">Local database</h3>
          <span className="badge">SQLite</span>
        </div>
        {database.status === "idle" && (
          <p className="empty">The database has not been checked.</p>
        )}
        {database.status === "loading" && (
          <p className="loading-line" role="status">
            <span className="spinner" aria-hidden="true" />
            Opening the database…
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
              label="Schema version"
              value={formatNumber(database.data.schemaVersion)}
            />
            <MetricRow label="Journal mode" value={database.data.journalMode} />
            <MetricRow
              label="FTS5"
              value={database.data.fts5 ? "Available" : "Unavailable"}
            />
          </dl>
        )}
      </section>

      <section className="panel" aria-labelledby="ollama-heading">
        <div className="panel__header">
          <h3 id="ollama-heading">Local Ollama</h3>
          <span className="badge">127.0.0.1:11434</span>
        </div>
        {ollama.status === "idle" && (
          <p className="empty">Ollama has not been checked.</p>
        )}
        {ollama.status === "loading" && (
          <p className="loading-line" role="status">
            <span className="spinner" aria-hidden="true" />
            Connecting to Ollama…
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
                label="Connection"
                value={ollama.data.reachable ? "Connected" : "Failed"}
              />
              <MetricRow label="Selected model" value={selectedModel} />
              <MetricRow
                label="Model status"
                value={selectedInstalled ? "Installed" : "Not installed"}
              />
              <MetricRow
                label="Installed models"
                value={formatNumber(ollama.data.installedModels.length)}
              />
            </dl>
            {ollama.data.installedModels.length > 0 ? (
              <ul className="model-list" aria-label="Installed models on this machine">
                {ollama.data.installedModels.map((model) => (
                  <li key={`${model.name}-${model.digest}`}>
                    <span className="model-list__name">{model.name}</span>
                    <code title={model.digest}>{formatDigest(model.digest)}</code>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="empty">No models are installed.</p>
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
  return (
    <section className="panel" aria-labelledby="theme-settings-heading">
      <div className="panel__header">
        <h3 id="theme-settings-heading">Theme</h3>
      </div>
      <div className="segmented" role="group" aria-label="Theme">
        {THEMES.map((option) => (
          <button
            key={option.id}
            type="button"
            aria-pressed={theme === option.id}
            onClick={() => onChange(option.id)}
          >
            {option.label}
          </button>
        ))}
      </div>
      <p className="hint">
        The saved choice stays on this machine. With no saved choice, the app
        follows the operating system.
      </p>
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
  return (
    <section className="view" aria-labelledby="settings-heading">
      <header className="view__header">
        <div>
          <p className="eyebrow">M1 configuration</p>
          <h2 id="settings-heading">Settings</h2>
          <p className="lede">
            M1 checks the local foundation only. Practice and chat belong to
            later modules, so this interface does not simulate them.
          </p>
        </div>
      </header>

      <section className="panel" aria-labelledby="model-settings-heading">
        <div className="panel__header">
          <h3 id="model-settings-heading">Approved models</h3>
          <span className="badge">qwen3.5</span>
        </div>
        <div className="field field--narrow">
          <label htmlFor="settings-model">Model for this session</label>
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
        <p className="hint">
          The app does not download or replace models. The machine owner runs
          the pull command and is responsible for disk usage.
        </p>
      </section>

      <ThemeControl theme={theme} onChange={onChangeTheme} />

      <section className="panel" aria-labelledby="local-data-heading">
        <div className="panel__header">
          <h3 id="local-data-heading">Local data</h3>
        </div>
        <p className="prose">
          The database lives in the operating system's local application data
          directory or at the path named by <code>TUTOR_DB_PATH</code>. No
          request sends learning content to a cloud service.
        </p>
        <p className="hint">
          An empty <code>TUTOR_DB_PATH</code> value is a configuration error,
          not a request to use the default path.
        </p>
      </section>

      <section className="panel" aria-labelledby="commands-heading">
        <div className="panel__header">
          <h3 id="commands-heading">Commands the machine owner runs</h3>
        </div>
        <ul className="command-list">
          <li>
            <code>ollama serve</code>
            <span>Start the local Ollama service.</span>
          </li>
          <li>
            <code>ollama pull qwen3.5:4b</code>
            <span>Pull the default model if it is missing.</span>
          </li>
          <li>
            <code>ollama pull qwen3.5:9b</code>
            <span>Pull the optional model if the machine has enough resources.</span>
          </li>
        </ul>
        <p className="hint">
          The app only shows commands; it does not run them or download models.
        </p>
      </section>
    </section>
  );
}

export default function App() {
  const [view, setView] = useState<ViewId>("overview");
  const [selectedModel, setSelectedModel] =
    useState<SupportedModel>(DEFAULT_MODEL);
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
  const [theme, setTheme] = useState<Theme>(resolveInitialTheme);
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    applyTheme(theme);
  }, [theme]);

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
  const status = overallStatus(database, ollama, selectedInstalled);
  const busy = diagnostic.status === "loading";

  const databaseCore = isCoreUnavailable(database);
  const ollamaCore = isCoreUnavailable(ollama);

  const databaseLabel =
    database.status === "ready"
      ? `Schema v${database.data.schemaVersion}`
      : database.status === "loading"
        ? "Checking"
        : database.status === "error"
          ? databaseCore
            ? "Not ready"
            : "Error"
          : "Not checked";

  const ollamaLabel =
    ollama.status === "ready" && ollama.data.reachable
      ? "Running"
      : ollama.status === "loading"
        ? "Checking"
        : ollama.status === "error"
          ? ollamaCore
            ? "Not ready"
            : "Not connected"
          : "Not checked";

  const modelLabel = selectedInstalled
    ? "Installed"
    : ollama.status === "ready"
      ? "Not installed"
      : "Not checked";

  return (
    <div
      className="app"
      data-inspector={inspectorOpen ? "open" : "closed"}
      data-sidebar={sidebarOpen ? "open" : "closed"}
    >
      <header className="topbar" data-tauri-drag-region="">
        <button
          type="button"
          className="icon-button menu-toggle"
          aria-label="Open navigation"
          aria-expanded={sidebarOpen}
          aria-controls="workspace-sidebar"
          onClick={() => setSidebarOpen((open) => !open)}
        >
          <MenuIcon />
        </button>
        <div className="brand" data-tauri-drag-region="">
          <span className="brand__mark" aria-hidden="true" data-tauri-drag-region="">
            <BrandMark />
          </span>
          <span className="brand__text" data-tauri-drag-region="">
            <strong data-tauri-drag-region="">AI Math Tutor</strong>
            <span data-tauri-drag-region="">Local foundation</span>
          </span>
        </div>
        <div className="topbar__spacer" data-tauri-drag-region="" />
        <StatusPill label={status.label} tone={status.tone} />
        <button
          type="button"
          className="icon-button inspector-toggle"
          aria-label="Information panel"
          aria-expanded={inspectorOpen}
          aria-controls="right-inspector"
          onClick={() => setInspectorOpen((open) => !open)}
        >
          <InspectorIcon />
        </button>
        <WindowControls maximized={maximized} />
      </header>

      <div className="app__body">
        <nav className="rail" aria-label="Quick navigation">
          {VIEWS.map((item) => (
            <button
              key={item.id}
              type="button"
              className="rail__button"
              aria-label={item.label}
              aria-current={view === item.id ? "page" : undefined}
              title={item.label}
              onClick={() => switchView(item.id)}
            >
              <ViewIcon id={item.id} />
            </button>
          ))}
          <div className="rail__spacer" />
          <button
            type="button"
            className="rail__button"
            aria-label="Open information panel"
            aria-expanded={inspectorOpen}
            aria-controls="right-inspector"
            title="Information panel"
            onClick={() => setInspectorOpen((open) => !open)}
          >
            <InspectorIcon />
          </button>
        </nav>

        <aside className="sidebar" id="workspace-sidebar" aria-label="Workspace">
          <p className="sidebar__label">Views</p>
          <nav aria-label="Foundation views">
            <ul className="nav-list">
              {VIEWS.map((item) => (
                <li key={item.id}>
                  <button
                    type="button"
                    className="nav-button"
                    aria-current={view === item.id ? "page" : undefined}
                    onClick={() => switchView(item.id)}
                  >
                    <ViewIcon id={item.id} />
                    <span>{item.label}</span>
                  </button>
                </li>
              ))}
            </ul>
          </nav>

          <div className="sidebar__bottom">
            <label htmlFor="sidebar-model">Model</label>
            <select
              id="sidebar-model"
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
          </div>
        </aside>

        {sidebarOpen && (
          <button
            type="button"
            className="backdrop backdrop--sidebar"
            aria-label="Close navigation"
            tabIndex={-1}
            onClick={() => setSidebarOpen(false)}
          />
        )}
        {inspectorOpen && (
          <button
            type="button"
            className="backdrop backdrop--inspector"
            aria-label="Close information panel"
            tabIndex={-1}
            onClick={() => setInspectorOpen(false)}
          />
        )}

        <main className="workspace" id="main-content">
          {view === "overview" && (
            <section className="view" aria-labelledby="overview-heading">
              <header className="view__header">
                <div>
                  <p className="eyebrow">Foundation diagnostics</p>
                  <h2 id="overview-heading">Overview</h2>
                  <p className="lede">
                    Check the local database, Ollama, and installed models
                    before using later modules.
                  </p>
                </div>
                <button
                  type="button"
                  className="button"
                  onClick={() => void refresh()}
                  disabled={database.status === "loading" || ollama.status === "loading"}
                >
                  <RefreshIcon />
                  Check again
                </button>
              </header>

              <div className="readiness-grid">
                <div className="readiness-item">
                  <span className="readiness-item__label">Model</span>
                  <strong>{selectedModel}</strong>
                  <span className="readiness-item__meta">{modelLabel}</span>
                </div>
                <div className="readiness-item">
                  <span className="readiness-item__label">Database</span>
                  <strong>{databaseLabel}</strong>
                  <span className="readiness-item__meta">Local SQLite</span>
                </div>
                <div className="readiness-item">
                  <span className="readiness-item__label">Ollama</span>
                  <strong>{ollamaLabel}</strong>
                  <span className="readiness-item__meta">No cloud connection</span>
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

          {view === "connection" && (
            <section className="view" aria-labelledby="connection-heading">
              <header className="view__header">
                <div>
                  <p className="eyebrow">Real state from the core</p>
                  <h2 id="connection-heading">Connection check</h2>
                  <p className="lede">
                    Only data returned by Tauri commands is shown. An empty
                    state means not checked, not ready.
                  </p>
                </div>
                <button
                  type="button"
                  className="button"
                  onClick={() => void refresh()}
                  disabled={database.status === "loading" || ollama.status === "loading"}
                >
                  <RefreshIcon />
                  Check again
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
          aria-label="Information panel"
        >
          <div className="inspector__header">
            <h2>Information</h2>
            <button
              type="button"
              className="icon-button inspector__close"
              aria-label="Close information panel"
              onClick={() => setInspectorOpen(false)}
            >
              ×
            </button>
          </div>

          <section className="inspector__section" aria-labelledby="inspector-model">
            <h3 id="inspector-model">Model</h3>
            <dl className="detail-list">
              <MetricRow label="Selected" value={selectedModel} />
              <MetricRow label="Status" value={modelLabel} />
            </dl>
          </section>

          <section className="inspector__section" aria-labelledby="inspector-db">
            <h3 id="inspector-db">Database</h3>
            {database.status === "ready" ? (
              <dl className="detail-list">
                <MetricRow
                  label="Schema"
                  value={formatNumber(database.data.schemaVersion)}
                />
                <MetricRow
                  label="Journal"
                  value={database.data.journalMode}
                />
                <MetricRow
                  label="FTS5"
                  value={database.data.fts5 ? "Yes" : "No"}
                />
              </dl>
            ) : database.status === "error" ? (
              <p className="inspector__muted">
                {databaseCore
                  ? "Core is not ready."
                  : "The database could not be opened."}
              </p>
            ) : (
              <p className="inspector__muted">No data yet.</p>
            )}
          </section>

          <section className="inspector__section" aria-labelledby="inspector-ollama">
            <h3 id="inspector-ollama">Ollama</h3>
            {ollama.status === "ready" ? (
              <dl className="detail-list">
                <MetricRow
                  label="Connection"
                  value={ollama.data.reachable ? "Connected" : "Failed"}
                />
                <MetricRow
                  label="Installed"
                  value={formatNumber(ollama.data.installedModels.length)}
                />
              </dl>
            ) : ollama.status === "error" ? (
              <p className="inspector__muted">
                {ollamaCore
                  ? "Core is not ready."
                  : "Ollama is not connected."}
              </p>
            ) : (
              <p className="inspector__muted">No data yet.</p>
            )}
          </section>

          <section className="inspector__section" aria-labelledby="inspector-metrics">
            <h3 id="inspector-metrics">Latest metrics</h3>
            {diagnostic.status === "ready" ? (
              <dl className="detail-list">
                <MetricRow
                  label="Rate"
                  value={formatRate(diagnostic.data.metrics.tokensPerSecond)}
                />
                <MetricRow
                  label="First text"
                  value={formatFirstText(diagnostic.data.metrics.firstTextMs)}
                />
                <MetricRow
                  label="Total"
                  value={formatDurationMs(diagnostic.data.metrics.totalMs)}
                />
                <MetricRow
                  label="Attempts"
                  value={formatNumber(diagnostic.data.metrics.attempts)}
                />
              </dl>
            ) : (
              <p className="inspector__muted">No measurements yet.</p>
            )}
          </section>
        </aside>
      </div>

      <footer className="statusbar">
        <span>Local data · Nothing leaves this machine</span>
        <span>M1 · Foundation diagnostics</span>
      </footer>
    </div>
  );
}

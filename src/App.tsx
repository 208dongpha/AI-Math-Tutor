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
import {
  BrandMark,
  ConnectionIcon,
  InspectorIcon,
  MenuIcon,
  OverviewIcon,
  PlayIcon,
  RefreshIcon,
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
  { id: "overview", label: "Tổng quan" },
  { id: "connection", label: "Kiểm tra kết nối" },
  { id: "settings", label: "Cài đặt" },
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
    return { label: "Đang kiểm tra", tone: "pending" };
  }

  const databaseCore = isCoreUnavailable(database);
  const ollamaCore = isCoreUnavailable(ollama);
  const realDatabaseError = database.status === "error" && !databaseCore;
  const realOllamaError = ollama.status === "error" && !ollamaCore;

  if (realDatabaseError || realOllamaError) {
    return { label: "Cần chú ý", tone: "warn" };
  }
  if (databaseCore || ollamaCore) {
    return { label: "Chưa sẵn sàng", tone: "neutral" };
  }
  if (database.status === "idle" && ollama.status === "idle") {
    return { label: "Chưa kiểm tra", tone: "neutral" };
  }
  if (
    database.status === "ready" &&
    ollama.status === "ready" &&
    ollama.data.reachable &&
    selectedInstalled
  ) {
    return { label: "Sẵn sàng", tone: "ok" };
  }
  return { label: "Chưa sẵn sàng", tone: "warn" };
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
    <span className={`status-pill status-pill--${tone}`} role="status" aria-live="polite">
      <span className="status-pill__dot" aria-hidden="true" />
      {label}
    </span>
  );
}

function ErrorNotice({ error }: { error: ApiError }) {
  return (
    <div className="notice notice--error" role="alert">
      <strong>Không thể hoàn tất</strong>
      <p>{describeError(error)}</p>
      <span className="notice__code">Mã: {error.code}</span>
    </div>
  );
}

function CoreNotice() {
  return (
    <div className="notice notice--neutral" role="status">
      <strong>Lớp lõi chưa sẵn sàng</strong>
      <p>
        Các lệnh nền tảng của M1 chưa được nối. Đây không phải lỗi cơ sở dữ
        liệu hay Ollama.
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
      <pre className="diagnostic-output">
        {result.text.length > 0
          ? result.text
          : "(Model trả về nội dung rỗng.)"}
      </pre>
      <dl className="metrics" aria-label="Số đo lần chạy gần nhất">
        <MetricRow
          label="Token đầu ra"
          value={
            result.metrics.outputTokens === null
              ? "Không có"
              : formatNumber(result.metrics.outputTokens)
          }
        />
        <MetricRow
          label="Thời gian sinh"
          value={
            result.metrics.generationDurationNs === null
              ? "Không có"
              : `${formatNumber(result.metrics.generationDurationNs / 1_000_000)} ms`
          }
        />
        <MetricRow
          label="Tốc độ"
          value={formatRate(result.metrics.tokensPerSecond)}
        />
        <MetricRow
          label="Chữ đầu tiên"
          value={formatFirstText(result.metrics.firstTextMs)}
        />
        <MetricRow
          label="Tổng thời gian"
          value={formatDurationMs(result.metrics.totalMs)}
        />
        <MetricRow
          label="Số lần thử"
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
          <p className="eyebrow">Một yêu cầu cục bộ</p>
          <h3 id="diagnostic-heading">Chẩn đoán model</h3>
        </div>
        <span className="badge">M1</span>
      </div>

      <div className="diagnostic-controls">
        <div className="field">
          <label htmlFor="overview-model">Model đã duyệt</label>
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
          {busy ? "Đang chạy chẩn đoán" : "Chạy chẩn đoán"}
        </button>
      </div>

      {!selectedInstalled && ollama.status === "ready" && (
        <p className="hint">
          Model {selectedModel} chưa có trong danh sách đã cài. Chủ máy cần tự
          tải model rồi bấm Kiểm tra lại.
        </p>
      )}

      {diagnostic.status === "idle" && (
        <p className="empty">
          Chưa chạy chẩn đoán. Nút này gửi một yêu cầu ngắn, cố định tới Ollama
          trên máy và không gửi dữ liệu ra ngoài.
        </p>
      )}
      {diagnostic.status === "loading" && (
        <p className="loading-line" role="status" aria-live="polite">
          <span className="spinner" aria-hidden="true" />
          Đang chờ Ollama trả lời…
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
          <h3 id="database-heading">Cơ sở dữ liệu cục bộ</h3>
          <span className="badge">SQLite</span>
        </div>
        {database.status === "idle" && (
          <p className="empty">Chưa kiểm tra cơ sở dữ liệu.</p>
        )}
        {database.status === "loading" && (
          <p className="loading-line" role="status">
            <span className="spinner" aria-hidden="true" />
            Đang mở cơ sở dữ liệu…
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
              label="Phiên bản lược đồ"
              value={formatNumber(database.data.schemaVersion)}
            />
            <MetricRow label="Journal mode" value={database.data.journalMode} />
            <MetricRow
              label="FTS5"
              value={database.data.fts5 ? "Khả dụng" : "Không khả dụng"}
            />
          </dl>
        )}
      </section>

      <section className="panel" aria-labelledby="ollama-heading">
        <div className="panel__header">
          <h3 id="ollama-heading">Ollama trên máy</h3>
          <span className="badge">127.0.0.1:11434</span>
        </div>
        {ollama.status === "idle" && <p className="empty">Chưa kiểm tra Ollama.</p>}
        {ollama.status === "loading" && (
          <p className="loading-line" role="status">
            <span className="spinner" aria-hidden="true" />
            Đang kết nối Ollama…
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
                label="Kết nối"
                value={ollama.data.reachable ? "Thành công" : "Thất bại"}
              />
              <MetricRow label="Model đang chọn" value={selectedModel} />
              <MetricRow
                label="Trạng thái model"
                value={selectedInstalled ? "Đã cài" : "Chưa cài"}
              />
              <MetricRow
                label="Số model đã cài"
                value={formatNumber(ollama.data.installedModels.length)}
              />
            </dl>
            {ollama.data.installedModels.length > 0 ? (
              <ul className="model-list" aria-label="Model đã cài trên máy">
                {ollama.data.installedModels.map((model) => (
                  <li key={`${model.name}-${model.digest}`}>
                    <span className="model-list__name">{model.name}</span>
                    <code title={model.digest}>{formatDigest(model.digest)}</code>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="empty">Chưa có model nào được cài.</p>
            )}
          </>
        )}
      </section>
    </div>
  );
}

function SettingsView({
  selectedModel,
  onChangeModel,
}: {
  selectedModel: SupportedModel;
  onChangeModel: (model: SupportedModel) => void;
}) {
  return (
    <section className="view" aria-labelledby="settings-heading">
      <header className="view__header">
        <div>
          <p className="eyebrow">Cấu hình M1</p>
          <h2 id="settings-heading">Cài đặt</h2>
          <p className="lede">
            M1 chỉ kiểm tra nền tảng cục bộ. Các phần luyện tập và trò chuyện
            thuộc module sau, nên giao diện này chưa giả lập chúng.
          </p>
        </div>
      </header>

      <section className="panel" aria-labelledby="model-settings-heading">
        <div className="panel__header">
          <h3 id="model-settings-heading">Model được duyệt</h3>
          <span className="badge">qwen3.5</span>
        </div>
        <div className="field field--narrow">
          <label htmlFor="settings-model">Chọn model cho phiên làm việc</label>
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
          Ứng dụng không tự tải hoặc thay model. Chủ máy tự chạy lệnh tải model
          và chịu trách nhiệm về dung lượng đĩa.
        </p>
      </section>

      <section className="panel" aria-labelledby="local-data-heading">
        <div className="panel__header">
          <h3 id="local-data-heading">Dữ liệu cục bộ</h3>
        </div>
        <p>
          Cơ sở dữ liệu nằm trong thư mục dữ liệu ứng dụng của hệ điều hành,
          hoặc tại đường dẫn do biến <code>TUTOR_DB_PATH</code> chỉ định. Không
          có yêu cầu nào gửi nội dung học tập ra dịch vụ đám mây.
        </p>
        <p className="hint">
          Giá trị <code>TUTOR_DB_PATH</code> rỗng là lỗi cấu hình, không phải
          yêu cầu dùng đường dẫn mặc định.
        </p>
      </section>

      <section className="panel" aria-labelledby="commands-heading">
        <div className="panel__header">
          <h3 id="commands-heading">Lệnh do chủ máy tự chạy</h3>
        </div>
        <ul className="command-list">
          <li>
            <code>ollama serve</code>
            <span>Mở dịch vụ Ollama cục bộ.</span>
          </li>
          <li>
            <code>ollama pull qwen3.5:4b</code>
            <span>Tải model mặc định nếu chưa có.</span>
          </li>
          <li>
            <code>ollama pull qwen3.5:9b</code>
            <span>Tải model tùy chọn nếu máy đủ tài nguyên.</span>
          </li>
        </ul>
        <p className="hint">
          Ứng dụng chỉ hiển thị lệnh; không tự chạy lệnh và không tự tải model.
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
      ? `Lược đồ v${database.data.schemaVersion}`
      : database.status === "loading"
        ? "Đang kiểm tra"
        : database.status === "error"
          ? databaseCore
            ? "Chưa sẵn sàng"
            : "Có lỗi"
          : "Chưa kiểm tra";

  const ollamaLabel =
    ollama.status === "ready" && ollama.data.reachable
      ? "Đang chạy"
      : ollama.status === "loading"
        ? "Đang kiểm tra"
        : ollama.status === "error"
          ? ollamaCore
            ? "Chưa sẵn sàng"
            : "Chưa kết nối"
          : "Chưa kiểm tra";

  const modelLabel = selectedInstalled
    ? "Đã cài"
    : ollama.status === "ready"
      ? "Chưa cài"
      : "Chưa kiểm tra";

  return (
    <div
      className="app"
      data-inspector={inspectorOpen ? "open" : "closed"}
      data-sidebar={sidebarOpen ? "open" : "closed"}
    >
      <header className="topbar">
        <button
          type="button"
          className="icon-button menu-toggle"
          aria-label="Mở danh mục"
          aria-expanded={sidebarOpen}
          aria-controls="workspace-sidebar"
          onClick={() => setSidebarOpen((open) => !open)}
        >
          <MenuIcon />
        </button>
        <div className="brand">
          <span className="brand__mark" aria-hidden="true">
            <BrandMark />
          </span>
          <span className="brand__text">
            <strong>AI Math Tutor</strong>
            <span>Nền tảng cục bộ</span>
          </span>
        </div>
        <div className="topbar__spacer" />
        <StatusPill label={status.label} tone={status.tone} />
        <button
          type="button"
          className="icon-button inspector-toggle"
          aria-label="Bảng thông tin"
          aria-expanded={inspectorOpen}
          aria-controls="right-inspector"
          onClick={() => setInspectorOpen((open) => !open)}
        >
          <InspectorIcon />
        </button>
      </header>

      <div className="app__body">
        <nav className="rail" aria-label="Điều hướng nhanh">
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
            aria-label="Mở bảng thông tin"
            aria-expanded={inspectorOpen}
            aria-controls="right-inspector"
            title="Bảng thông tin"
            onClick={() => setInspectorOpen((open) => !open)}
          >
            <InspectorIcon />
          </button>
        </nav>

        <aside className="sidebar" id="workspace-sidebar" aria-label="Khu vực làm việc">
          <p className="sidebar__label">Chế độ xem</p>
          <nav aria-label="Chế độ xem nền tảng">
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
            aria-label="Đóng danh mục"
            tabIndex={-1}
            onClick={() => setSidebarOpen(false)}
          />
        )}
        {inspectorOpen && (
          <button
            type="button"
            className="backdrop backdrop--inspector"
            aria-label="Đóng bảng thông tin"
            tabIndex={-1}
            onClick={() => setInspectorOpen(false)}
          />
        )}

        <main className="workspace" id="main-content">
          {view === "overview" && (
            <section className="view" aria-labelledby="overview-heading">
              <header className="view__header">
                <div>
                  <p className="eyebrow">Chẩn đoán nền tảng</p>
                  <h2 id="overview-heading">Tổng quan</h2>
                  <p className="lede">
                    Kiểm tra cơ sở dữ liệu cục bộ, Ollama và model đã cài trước
                    khi dùng các module sau.
                  </p>
                </div>
                <button
                  type="button"
                  className="button"
                  onClick={() => void refresh()}
                  disabled={database.status === "loading" || ollama.status === "loading"}
                >
                  <RefreshIcon />
                  Kiểm tra lại
                </button>
              </header>

              <div className="readiness-grid">
                <article className="readiness-card">
                  <span className="readiness-card__label">Model</span>
                  <strong>{selectedModel}</strong>
                  <span className="readiness-card__meta">{modelLabel}</span>
                </article>
                <article className="readiness-card">
                  <span className="readiness-card__label">Cơ sở dữ liệu</span>
                  <strong>{databaseLabel}</strong>
                  <span className="readiness-card__meta">SQLite cục bộ</span>
                </article>
                <article className="readiness-card">
                  <span className="readiness-card__label">Ollama</span>
                  <strong>{ollamaLabel}</strong>
                  <span className="readiness-card__meta">Không dùng đám mây</span>
                </article>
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
                  <p className="eyebrow">Trạng thái thật từ lớp lõi</p>
                  <h2 id="connection-heading">Kiểm tra kết nối</h2>
                  <p className="lede">
                    Chỉ hiển thị dữ liệu nhận được từ lệnh Tauri. Trạng thái
                    trống nghĩa là chưa kiểm tra, không phải đã sẵn sàng.
                  </p>
                </div>
                <button
                  type="button"
                  className="button"
                  onClick={() => void refresh()}
                  disabled={database.status === "loading" || ollama.status === "loading"}
                >
                  <RefreshIcon />
                  Kiểm tra lại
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
            />
          )}
        </main>

        <aside
          className="inspector"
          id="right-inspector"
          aria-label="Bảng thông tin"
        >
          <div className="inspector__header">
            <h2>Thông tin</h2>
            <button
              type="button"
              className="icon-button inspector__close"
              aria-label="Đóng bảng thông tin"
              onClick={() => setInspectorOpen(false)}
            >
              ×
            </button>
          </div>

          <section className="inspector__section" aria-labelledby="inspector-model">
            <h3 id="inspector-model">Model</h3>
            <dl className="detail-list">
              <MetricRow label="Đang chọn" value={selectedModel} />
              <MetricRow label="Trạng thái" value={modelLabel} />
            </dl>
          </section>

          <section className="inspector__section" aria-labelledby="inspector-db">
            <h3 id="inspector-db">Cơ sở dữ liệu</h3>
            {database.status === "ready" ? (
              <dl className="detail-list">
                <MetricRow
                  label="Lược đồ"
                  value={formatNumber(database.data.schemaVersion)}
                />
                <MetricRow
                  label="Journal"
                  value={database.data.journalMode}
                />
                <MetricRow
                  label="FTS5"
                  value={database.data.fts5 ? "Có" : "Không"}
                />
              </dl>
            ) : database.status === "error" ? (
              <p className="inspector__muted">
                {databaseCore
                  ? "Lớp lõi chưa sẵn sàng."
                  : "Có lỗi khi mở cơ sở dữ liệu."}
              </p>
            ) : (
              <p className="inspector__muted">Chưa có dữ liệu.</p>
            )}
          </section>

          <section className="inspector__section" aria-labelledby="inspector-ollama">
            <h3 id="inspector-ollama">Ollama</h3>
            {ollama.status === "ready" ? (
              <dl className="detail-list">
                <MetricRow
                  label="Kết nối"
                  value={ollama.data.reachable ? "Thành công" : "Thất bại"}
                />
                <MetricRow
                  label="Đã cài"
                  value={formatNumber(ollama.data.installedModels.length)}
                />
              </dl>
            ) : ollama.status === "error" ? (
              <p className="inspector__muted">
                {ollamaCore
                  ? "Lớp lõi chưa sẵn sàng."
                  : "Chưa kết nối được Ollama."}
              </p>
            ) : (
              <p className="inspector__muted">Chưa có dữ liệu.</p>
            )}
          </section>

          <section className="inspector__section" aria-labelledby="inspector-metrics">
            <h3 id="inspector-metrics">Số đo gần nhất</h3>
            {diagnostic.status === "ready" ? (
              <dl className="detail-list">
                <MetricRow
                  label="Tốc độ"
                  value={formatRate(diagnostic.data.metrics.tokensPerSecond)}
                />
                <MetricRow
                  label="Chữ đầu"
                  value={formatFirstText(diagnostic.data.metrics.firstTextMs)}
                />
                <MetricRow
                  label="Tổng"
                  value={formatDurationMs(diagnostic.data.metrics.totalMs)}
                />
                <MetricRow
                  label="Số lần thử"
                  value={formatNumber(diagnostic.data.metrics.attempts)}
                />
              </dl>
            ) : (
              <p className="inspector__muted">Chưa có số đo.</p>
            )}
          </section>
        </aside>
      </div>

      <footer className="statusbar">
        <span>Dữ liệu cục bộ · Không gửi dữ liệu ra ngoài</span>
        <span>M1 · Chẩn đoán nền tảng</span>
      </footer>
    </div>
  );
}

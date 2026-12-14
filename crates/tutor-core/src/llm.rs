//! Local model boundary: request/result types, a testable trait and the
//! loopback-only Ollama HTTP adapter.
//!
//! The adapter parses newline-delimited JSON itself so it can measure the first
//! non-empty content frame at the Rust boundary. It never retries invalid input,
//! a missing model or a protocol error, and it never follows a redirect to a
//! non-loopback host.

use std::future::Future;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::time::timeout;

use crate::error::LlmError;
use crate::metrics::{GenerationMetrics, tokens_per_second};

/// Default approved model.
pub const DEFAULT_MODEL: &str = "qwen3.5:4b";
/// Models that M1 may select without downloading or substituting another model.
pub const SUPPORTED_MODELS: [&str; 2] = ["qwen3.5:4b", "qwen3.5:9b"];
/// Fixed loopback endpoint used by the desktop application.
pub const OLLAMA_BASE_URL: &str = "http://127.0.0.1:11434";
/// Fixed, non-sensitive diagnostic prompt.
pub const DIAGNOSTIC_PROMPT: &str = "Explain in two short sentences why the derivative of x^2 is 2x. Use LaTeX delimiters: \\(...\\) for inline math and \\[...\\] for one display equation. Do not include personal data.";

/// Connection timeout for the HTTP client.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
/// Deadline for one generation attempt, including the streamed body.
pub const DEFAULT_REQUEST_DEADLINE: Duration = Duration::from_secs(120);
/// Upper bound for the model-list request.
const TAGS_DEADLINE_CAP: Duration = Duration::from_secs(10);
/// Maximum prompt size accepted by the boundary.
const MAX_PROMPT_BYTES: usize = 4096;
/// Maximum model name size accepted by the boundary.
const MAX_MODEL_BYTES: usize = 128;
/// Maximum streamed response size.
const MAX_RESPONSE_BYTES: usize = 1_048_576;
/// Maximum size of one decoded NDJSON line.
const MAX_LINE_BYTES: usize = 65_536;
/// One initial attempt plus at most one retry.
const MAX_ATTEMPTS: u8 = 2;

/// An installed model reported by `/api/tags`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInfo {
    /// Model name exactly as installed, for example `qwen3.5:4b`.
    pub name: String,
    /// Upstream digest, used as evidence that the intended model was used.
    pub digest: String,
}

/// Input to one generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerationRequest {
    /// Installed model name.
    pub model: String,
    /// Bounded prompt text.
    pub prompt: String,
}

/// Completed generation and its measured statistics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerationResult {
    /// Complete response text.
    pub text: String,
    /// Measurements for this action.
    pub metrics: GenerationMetrics,
}

/// Reachability and installed-model state for the diagnostics view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OllamaStatus {
    /// True when `/api/tags` answered successfully.
    pub reachable: bool,
    /// Approved model names.
    pub supported_models: Vec<String>,
    /// Models reported as installed.
    pub installed_models: Vec<ModelInfo>,
    /// Model selected for the app session.
    pub selected_model: String,
    /// Whether the selected model appears with an exact name.
    pub selected_model_available: bool,
}

/// Testable local model boundary.
///
/// Implementations may be deterministic fakes in tests or the HTTP adapter in
/// the desktop application. The trait is static-dispatch only.
pub trait LlmClient: Send + Sync {
    /// Lists installed models or returns a typed connectivity/model error.
    fn available_models(&self) -> impl Future<Output = Result<Vec<ModelInfo>, LlmError>> + Send;

    /// Runs one bounded generation, including the approved retry policy.
    fn generate(
        &self,
        request: GenerationRequest,
    ) -> impl Future<Output = Result<GenerationResult, LlmError>> + Send;
}

/// Adapter settings.
///
/// Production uses [`OllamaConfig::default`]. A custom configuration exists so
/// tests can point at a local mock server; the constructor rejects non-loopback
/// hosts.
#[derive(Debug, Clone)]
pub struct OllamaConfig {
    /// Base URL, normally [`OLLAMA_BASE_URL`].
    pub base_url: String,
    /// TCP connection timeout.
    pub connect_timeout: Duration,
    /// Per-attempt generation deadline.
    pub request_deadline: Duration,
}

impl Default for OllamaConfig {
    fn default() -> Self {
        Self {
            base_url: OLLAMA_BASE_URL.to_owned(),
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            request_deadline: DEFAULT_REQUEST_DEADLINE,
        }
    }
}

/// Loopback-only Ollama adapter.
#[derive(Debug)]
pub struct OllamaClient {
    config: OllamaConfig,
    client: reqwest::Client,
}

impl OllamaClient {
    /// Creates the production adapter on the fixed loopback endpoint.
    pub fn new() -> Result<Self, LlmError> {
        Self::with_config(OllamaConfig::default())
    }

    /// Creates an adapter with explicit settings, rejecting non-loopback hosts.
    pub fn with_config(config: OllamaConfig) -> Result<Self, LlmError> {
        validate_base_url(&config.base_url)?;

        let client = reqwest::Client::builder()
            .connect_timeout(config.connect_timeout)
            .redirect(reqwest::redirect::Policy::none())
            // Never inherit a system proxy: the local-only guarantee must not
            // depend on proxy environment/registry configuration.
            .no_proxy()
            .build()
            .map_err(|_| LlmError::RequestFailed)?;

        Ok(Self { config, client })
    }

    fn endpoint(&self, path: &str) -> String {
        format!("{}{path}", self.config.base_url.trim_end_matches('/'))
    }

    async fn fetch_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
        let deadline = self.config.request_deadline.min(TAGS_DEADLINE_CAP);
        match timeout(deadline, self.request_models()).await {
            Err(_) => Err(LlmError::Timeout),
            Ok(result) => result,
        }
    }

    async fn request_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
        let response = self
            .client
            .get(self.endpoint("/api/tags"))
            .send()
            .await
            .map_err(map_transport)?;

        let status = response.status();
        if !status.is_success() {
            return Err(LlmError::RequestFailed);
        }

        let body = read_bounded(response, MAX_RESPONSE_BYTES).await?;
        let tags: TagsResponse = serde_json::from_slice(&body).map_err(|_| LlmError::Protocol)?;

        Ok(tags
            .models
            .into_iter()
            .map(|model| ModelInfo {
                name: model.name,
                digest: model.digest,
            })
            .collect())
    }

    async fn generate_with_retry(
        &self,
        request: GenerationRequest,
    ) -> Result<GenerationResult, LlmError> {
        validate_request(&request)?;

        let action_start = Instant::now();
        let mut attempts = 0_u8;

        loop {
            attempts = attempts.saturating_add(1);
            match self.attempt_generate(&request, action_start).await {
                Ok(success) => {
                    let total_ms = elapsed_ms(action_start);
                    let metrics = GenerationMetrics {
                        output_tokens: success.output_tokens,
                        generation_duration_ns: success.generation_duration_ns,
                        tokens_per_second: tokens_per_second(
                            success.output_tokens,
                            success.generation_duration_ns,
                        ),
                        first_text_ms: success.first_text_ms,
                        total_ms,
                        attempts,
                    };
                    return Ok(GenerationResult {
                        text: success.text,
                        metrics,
                    });
                }
                Err(attempt_error) => {
                    if attempt_error.retryable && attempts < MAX_ATTEMPTS {
                        continue;
                    }
                    return Err(attempt_error.error);
                }
            }
        }
    }

    async fn attempt_generate(
        &self,
        request: &GenerationRequest,
        action_start: Instant,
    ) -> Result<AttemptSuccess, AttemptError> {
        match timeout(
            self.config.request_deadline,
            self.attempt_inner(request, action_start),
        )
        .await
        {
            Err(_) => Err(AttemptError {
                error: LlmError::Timeout,
                retryable: true,
            }),
            Ok(result) => result,
        }
    }

    async fn attempt_inner(
        &self,
        request: &GenerationRequest,
        action_start: Instant,
    ) -> Result<AttemptSuccess, AttemptError> {
        let body = ChatRequest {
            model: &request.model,
            messages: vec![ChatMessage {
                role: "user",
                content: &request.prompt,
            }],
            stream: true,
            // The approved qwen3.5 models default to thinking output, which can
            // consume the bounded token budget before any visible content. Both
            // supported models advertise a disabled thinking level.
            think: false,
            options: ChatOptions {
                seed: 42,
                temperature: 0.0,
                num_predict: 256,
            },
        };

        let response = self
            .client
            .post(self.endpoint("/api/chat"))
            .json(&body)
            .send()
            .await
            .map_err(|error| AttemptError {
                error: map_transport(error),
                retryable: true,
            })?;

        let status = response.status();
        if !status.is_success() {
            let retryable = status.is_server_error();
            let error = if status.as_u16() == 404 {
                LlmError::ModelMissing
            } else {
                LlmError::RequestFailed
            };
            return Err(AttemptError { error, retryable });
        }

        let mut stream = response.bytes_stream();
        let mut buffer: Vec<u8> = Vec::new();
        let mut text = String::new();
        let mut first_text_ms: Option<u64> = None;
        let mut total_bytes = 0_usize;

        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|error| AttemptError {
                error: map_transport(error),
                retryable: true,
            })?;
            total_bytes = total_bytes.saturating_add(chunk.len());
            if total_bytes > MAX_RESPONSE_BYTES {
                return Err(protocol_error());
            }
            buffer.extend_from_slice(&chunk);

            while let Some(index) = buffer.iter().position(|byte| *byte == b'\n') {
                let line: Vec<u8> = buffer.drain(..=index).collect();
                if let Some(terminal) =
                    handle_line(&line, action_start, &mut text, &mut first_text_ms)?
                {
                    let first_text_ms = first_text_ms.ok_or_else(protocol_error)?;
                    return Ok(AttemptSuccess {
                        text,
                        first_text_ms,
                        output_tokens: terminal.output_tokens,
                        generation_duration_ns: terminal.generation_duration_ns,
                    });
                }
            }

            if buffer.len() > MAX_LINE_BYTES {
                return Err(protocol_error());
            }
        }

        if !buffer.is_empty()
            && let Some(terminal) =
                handle_line(&buffer, action_start, &mut text, &mut first_text_ms)?
        {
            let first_text_ms = first_text_ms.ok_or_else(protocol_error)?;
            return Ok(AttemptSuccess {
                text,
                first_text_ms,
                output_tokens: terminal.output_tokens,
                generation_duration_ns: terminal.generation_duration_ns,
            });
        }

        // EOF without `done: true` is a protocol failure, not a successful
        // partial response.
        Err(protocol_error())
    }
}

impl LlmClient for OllamaClient {
    async fn available_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
        self.fetch_models().await
    }

    async fn generate(&self, request: GenerationRequest) -> Result<GenerationResult, LlmError> {
        self.generate_with_retry(request).await
    }
}

/// Reports installed models and the exact availability of the selected model.
pub async fn ollama_status<C: LlmClient + ?Sized>(
    client: &C,
    selected_model: &str,
) -> Result<OllamaStatus, LlmError> {
    let installed_models = client.available_models().await?;
    let selected_model_available = installed_models
        .iter()
        .any(|model| model.name == selected_model);

    Ok(OllamaStatus {
        reachable: true,
        supported_models: SUPPORTED_MODELS
            .iter()
            .map(|model| (*model).to_owned())
            .collect(),
        installed_models,
        selected_model: selected_model.to_owned(),
        selected_model_available,
    })
}

/// Validates the selected model and runs the fixed, non-sensitive diagnostic.
///
/// A missing model is detected from `/api/tags` before generation, so it never
/// retries and never triggers a model download or substitution.
pub async fn run_diagnostic<C: LlmClient + ?Sized>(
    client: &C,
    model: &str,
) -> Result<GenerationResult, LlmError> {
    if !is_supported_model(model) {
        return Err(LlmError::InvalidInput(
            "the selected model is not approved for M1".to_owned(),
        ));
    }

    let installed_models = client.available_models().await?;
    if !installed_models.iter().any(|info| info.name == model) {
        return Err(LlmError::ModelMissing);
    }

    client
        .generate(GenerationRequest {
            model: model.to_owned(),
            prompt: DIAGNOSTIC_PROMPT.to_owned(),
        })
        .await
}

/// Whether a model name is approved for this module.
pub fn is_supported_model(model: &str) -> bool {
    SUPPORTED_MODELS.contains(&model)
}

fn validate_base_url(base_url: &str) -> Result<(), LlmError> {
    let url = reqwest::Url::parse(base_url)
        .map_err(|_| LlmError::InvalidInput("invalid Ollama endpoint".to_owned()))?;

    if !url.scheme().eq_ignore_ascii_case("http") {
        return Err(LlmError::InvalidInput(
            "the Ollama endpoint must use local HTTP".to_owned(),
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(LlmError::InvalidInput(
            "the Ollama endpoint must not contain credentials".to_owned(),
        ));
    }

    let host = url.host_str().unwrap_or_default();
    let host = host
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .unwrap_or(host);
    let loopback = host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|address| address.is_loopback());
    if !loopback {
        return Err(LlmError::InvalidInput(
            "the Ollama endpoint must be loopback only".to_owned(),
        ));
    }

    Ok(())
}

fn validate_request(request: &GenerationRequest) -> Result<(), LlmError> {
    if request.model.trim().is_empty() {
        return Err(LlmError::InvalidInput("a model is required".to_owned()));
    }
    if request.model.len() > MAX_MODEL_BYTES {
        return Err(LlmError::InvalidInput(
            "the model name is too long".to_owned(),
        ));
    }
    if request.prompt.trim().is_empty() {
        return Err(LlmError::InvalidInput("a prompt is required".to_owned()));
    }
    if request.prompt.len() > MAX_PROMPT_BYTES {
        return Err(LlmError::InvalidInput("the prompt is too long".to_owned()));
    }
    Ok(())
}

fn map_transport(error: reqwest::Error) -> LlmError {
    // A connect timeout means the service is unreachable, not that a model
    // generation exceeded its deadline, so the connect flag wins.
    if error.is_connect() {
        LlmError::Unavailable
    } else if error.is_timeout() {
        LlmError::Timeout
    } else {
        LlmError::RequestFailed
    }
}

async fn read_bounded(response: reqwest::Response, limit: usize) -> Result<Vec<u8>, LlmError> {
    let mut stream = response.bytes_stream();
    let mut body = Vec::new();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(map_transport)?;
        if body.len().saturating_add(chunk.len()) > limit {
            return Err(LlmError::Protocol);
        }
        body.extend_from_slice(&chunk);
    }

    Ok(body)
}

fn handle_line(
    line: &[u8],
    action_start: Instant,
    text: &mut String,
    first_text_ms: &mut Option<u64>,
) -> Result<Option<Terminal>, AttemptError> {
    let trimmed = trim_ascii(line);
    if trimmed.is_empty() {
        return Ok(None);
    }

    let frame: ChatFrame = serde_json::from_slice(trimmed).map_err(|_| protocol_error())?;

    if frame.error.is_some() {
        return Err(protocol_error());
    }

    if let Some(message) = frame.message
        && !message.content.is_empty()
    {
        if first_text_ms.is_none() {
            *first_text_ms = Some(elapsed_ms(action_start));
        }
        text.push_str(&message.content);
    }

    if frame.done {
        if text.is_empty() {
            return Err(protocol_error());
        }
        return Ok(Some(Terminal {
            output_tokens: frame.eval_count,
            generation_duration_ns: frame.eval_duration,
        }));
    }

    Ok(None)
}

fn trim_ascii(bytes: &[u8]) -> &[u8] {
    let mut start = 0;
    let mut end = bytes.len();

    while start < end && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    while end > start && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }

    &bytes[start..end]
}

fn elapsed_ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn protocol_error() -> AttemptError {
    AttemptError {
        error: LlmError::Protocol,
        retryable: false,
    }
}

struct AttemptError {
    error: LlmError,
    retryable: bool,
}

struct AttemptSuccess {
    text: String,
    first_text_ms: u64,
    output_tokens: Option<u64>,
    generation_duration_ns: Option<u64>,
}

struct Terminal {
    output_tokens: Option<u64>,
    generation_duration_ns: Option<u64>,
}

#[derive(Deserialize)]
struct TagsResponse {
    #[serde(default)]
    models: Vec<TagsModel>,
}

#[derive(Deserialize)]
struct TagsModel {
    #[serde(default)]
    name: String,
    #[serde(default)]
    digest: String,
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<ChatMessage<'a>>,
    stream: bool,
    think: bool,
    options: ChatOptions,
}

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Serialize)]
struct ChatOptions {
    seed: i64,
    temperature: f64,
    num_predict: u32,
}

#[derive(Deserialize)]
struct ChatFrame {
    #[serde(default)]
    message: Option<ChatFrameMessage>,
    #[serde(default)]
    done: bool,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    eval_count: Option<u64>,
    #[serde(default)]
    eval_duration: Option<u64>,
}

#[derive(Deserialize)]
struct ChatFrameMessage {
    #[serde(default)]
    content: String,
}

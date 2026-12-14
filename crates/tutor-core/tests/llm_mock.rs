use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use tutor_core::{
    DIAGNOSTIC_PROMPT, GenerationRequest, LlmClient, LlmError, OLLAMA_BASE_URL, OllamaClient,
    OllamaConfig, OllamaStatus, is_supported_model, ollama_status, run_diagnostic,
};

mod support;

#[tokio::test]
async fn tags_returns_exact_names_and_digests() {
    let body = serde_json::json!({
        "models": [
            {"name": "qwen3.5:4b", "digest": "digest-4b"},
            {"name": "qwen3.5:9b", "digest": "digest-9b"}
        ]
    })
    .to_string();
    let server = support::MockServer::start(vec![support::MockResponse::json(200, body)]);
    let client = support::test_client(&server, Duration::from_secs(5));

    let models = client.available_models().await.expect("tags");
    assert_eq!(models.len(), 2);
    assert_eq!(models[0].name, "qwen3.5:4b");
    assert_eq!(models[0].digest, "digest-4b");
    assert_eq!(models[1].name, "qwen3.5:9b");
    assert_eq!(server.requests(), 1);
}

#[tokio::test]
async fn stream_split_inside_utf8_still_decodes_and_measures_first_text() {
    let body = format!(
        "{}{}{}{}",
        support::empty_frame(),
        support::thinking_frame(),
        support::content_frame("café — derivative of x² is 2x."),
        support::done_frame(100, 2_000_000_000)
    );
    let bytes = body.as_bytes();
    // Multilingual fixture: split inside a two-byte `é` and a three-byte em dash.
    let split = body.find('é').expect("two-byte UTF-8 character") + 1;
    let dash_split = body.find('—').expect("three-byte UTF-8 character") + 1;
    let chunks = vec![
        (Duration::ZERO, bytes[..split].to_vec()),
        (Duration::from_millis(80), bytes[split..dash_split].to_vec()),
        (Duration::ZERO, bytes[dash_split..].to_vec()),
    ];
    let server = support::MockServer::start(vec![support::MockResponse::raw_chunks(200, chunks)]);
    let client = support::test_client(&server, Duration::from_secs(5));

    let result = client
        .generate(GenerationRequest {
            model: "qwen3.5:4b".to_owned(),
            prompt: "diagnostic".to_owned(),
        })
        .await
        .expect("generation");

    assert_eq!(result.text, "café — derivative of x² is 2x.");
    assert_eq!(result.metrics.output_tokens, Some(100));
    assert_eq!(result.metrics.generation_duration_ns, Some(2_000_000_000));
    assert_eq!(result.metrics.tokens_per_second, Some(50.0));
    assert_eq!(result.metrics.attempts, 1);
    assert!(
        result.metrics.first_text_ms >= 40,
        "first text should include the delayed chunk: {}",
        result.metrics.first_text_ms
    );
    assert!(result.metrics.total_ms >= result.metrics.first_text_ms);
    assert_eq!(server.requests(), 1);
}

#[tokio::test]
async fn chat_request_disables_thinking_and_keeps_fixed_options() {
    let body = format!(
        "{}{}",
        support::content_frame("answer"),
        support::done_frame(10, 1_000_000_000)
    );
    let server = support::MockServer::start(vec![support::MockResponse::json(200, body)]);
    let client = support::test_client(&server, Duration::from_secs(5));

    client
        .generate(GenerationRequest {
            model: "qwen3.5:4b".to_owned(),
            prompt: DIAGNOSTIC_PROMPT.to_owned(),
        })
        .await
        .expect("generation");

    let request_body = server.last_request_body().expect("captured request body");
    let request: serde_json::Value =
        serde_json::from_str(&request_body).expect("request JSON body");
    assert_eq!(request["think"], false);
    assert_eq!(request["stream"], true);
    assert_eq!(request["options"]["seed"], 42);
    assert_eq!(request["options"]["temperature"], 0.0);
    assert_eq!(request["options"]["num_predict"], 256);
    assert_eq!(request["messages"][0]["content"], DIAGNOSTIC_PROMPT);
    assert!(DIAGNOSTIC_PROMPT.contains("\\("));
    assert!(DIAGNOSTIC_PROMPT.contains("\\["));
    assert!(DIAGNOSTIC_PROMPT.contains("Do not include personal data."));
}

#[tokio::test]
async fn eof_without_done_is_a_protocol_error_without_retry() {
    let server = support::MockServer::start(vec![support::MockResponse::json(
        200,
        support::content_frame("partial"),
    )]);
    let client = support::test_client(&server, Duration::from_secs(5));

    let error = client
        .generate(GenerationRequest {
            model: "qwen3.5:4b".to_owned(),
            prompt: "diagnostic".to_owned(),
        })
        .await
        .expect_err("missing terminal frame");

    assert_eq!(error, LlmError::Protocol);
    assert_eq!(server.requests(), 1);
}

#[tokio::test]
async fn upstream_error_object_on_http_200_is_a_protocol_error() {
    let server = support::MockServer::start(vec![support::MockResponse::json(
        200,
        "{\"error\":\"model exploded\"}\n",
    )]);
    let client = support::test_client(&server, Duration::from_secs(5));

    let error = client
        .generate(GenerationRequest {
            model: "qwen3.5:4b".to_owned(),
            prompt: "diagnostic".to_owned(),
        })
        .await
        .expect_err("error frame");

    assert_eq!(error, LlmError::Protocol);
    assert_eq!(server.requests(), 1);
}

#[tokio::test]
async fn transient_500_is_retried_once_and_uses_only_the_successful_attempt() {
    let success = format!(
        "{}{}",
        support::content_frame("second attempt"),
        support::done_frame(10, 1_000_000_000)
    );
    let server = support::MockServer::start(vec![
        support::MockResponse::json(500, "{\"error\":\"busy\"}\n"),
        support::MockResponse::json(200, success),
    ]);
    let client = support::test_client(&server, Duration::from_secs(5));

    let result = client
        .generate(GenerationRequest {
            model: "qwen3.5:4b".to_owned(),
            prompt: "diagnostic".to_owned(),
        })
        .await
        .expect("retry succeeds");

    assert_eq!(result.text, "second attempt");
    assert_eq!(result.metrics.attempts, 2);
    assert_eq!(result.metrics.tokens_per_second, Some(10.0));
    assert_eq!(server.requests(), 2);
}

#[tokio::test]
async fn invalid_json_frame_is_protocol_error_without_retry() {
    let body = format!("{}{}", support::content_frame("partial"), "{\"broken\":\n");
    let server = support::MockServer::start(vec![support::MockResponse::json(200, body)]);
    let client = support::test_client(&server, Duration::from_secs(5));

    let error = client
        .generate(GenerationRequest {
            model: "qwen3.5:4b".to_owned(),
            prompt: "diagnostic".to_owned(),
        })
        .await
        .expect_err("invalid JSON frame must fail");

    assert_eq!(error, LlmError::Protocol);
    assert_eq!(error.code(), "LLM_PROTOCOL_ERROR");
    assert_eq!(server.requests(), 1, "protocol errors must not retry");
}

#[tokio::test]
async fn retry_ceiling_stops_after_two_server_errors() {
    let server = support::MockServer::start(vec![
        support::MockResponse::json(500, "{\"error\":\"first\"}\n"),
        support::MockResponse::json(500, "{\"error\":\"second\"}\n"),
    ]);
    let client = support::test_client(&server, Duration::from_secs(5));

    let error = client
        .generate(GenerationRequest {
            model: "qwen3.5:4b".to_owned(),
            prompt: "diagnostic".to_owned(),
        })
        .await
        .expect_err("two failures");

    assert_eq!(error, LlmError::RequestFailed);
    assert_eq!(server.requests(), 2);
}

#[tokio::test]
async fn missing_model_is_not_retried() {
    let server = support::MockServer::start(vec![support::MockResponse::json(
        404,
        "{\"error\":\"model not found\"}\n",
    )]);
    let client = support::test_client(&server, Duration::from_secs(5));

    let error = client
        .generate(GenerationRequest {
            model: "qwen3.5:4b".to_owned(),
            prompt: "diagnostic".to_owned(),
        })
        .await
        .expect_err("missing model");

    assert_eq!(error, LlmError::ModelMissing);
    assert_eq!(server.requests(), 1);
}

#[tokio::test]
async fn invalid_input_is_not_retried() {
    let server = support::MockServer::start(vec![support::MockResponse::json(200, "")]);
    let client = support::test_client(&server, Duration::from_secs(5));

    let error = client
        .generate(GenerationRequest {
            model: "qwen3.5:4b".to_owned(),
            prompt: "x".repeat(5000),
        })
        .await
        .expect_err("oversized prompt");

    assert_eq!(error.code(), "INVALID_INPUT");
    assert_eq!(server.requests(), 0);
}

#[tokio::test]
async fn bad_request_is_not_retried() {
    let server = support::MockServer::start(vec![support::MockResponse::json(
        400,
        "{\"error\":\"bad request\"}\n",
    )]);
    let client = support::test_client(&server, Duration::from_secs(5));

    let error = client
        .generate(GenerationRequest {
            model: "qwen3.5:4b".to_owned(),
            prompt: "diagnostic".to_owned(),
        })
        .await
        .expect_err("bad request");

    assert_eq!(error, LlmError::RequestFailed);
    assert_eq!(server.requests(), 1);
}

#[tokio::test]
async fn timeout_discards_partial_output_and_retries_once() {
    let first = vec![
        (
            Duration::ZERO,
            support::content_frame("partial first attempt"),
        ),
        (
            Duration::from_secs(2),
            support::done_frame(99, 1_000_000_000),
        ),
    ];
    let second = format!(
        "{}{}",
        support::content_frame("complete second attempt"),
        support::done_frame(20, 1_000_000_000)
    );
    let server = support::MockServer::start(vec![
        support::MockResponse::chunks(200, first),
        support::MockResponse::json(200, second),
    ]);
    let client = support::test_client(&server, Duration::from_millis(150));

    let result = client
        .generate(GenerationRequest {
            model: "qwen3.5:4b".to_owned(),
            prompt: "diagnostic".to_owned(),
        })
        .await
        .expect("second attempt succeeds");

    assert_eq!(result.text, "complete second attempt");
    assert_eq!(result.metrics.attempts, 2);
    assert!(
        result.metrics.first_text_ms >= 100,
        "first text must include the failed attempt: {}",
        result.metrics.first_text_ms
    );
    assert_eq!(server.requests(), 2);
}

fn constructor_result(base_url: &str) -> Result<OllamaClient, LlmError> {
    OllamaClient::with_config(OllamaConfig {
        base_url: base_url.to_owned(),
        connect_timeout: Duration::from_secs(1),
        request_deadline: Duration::from_secs(1),
    })
}

#[test]
fn loopback_constructor_accepts_numeric_loopback_and_exact_localhost() {
    for url in [
        "http://127.0.0.1:11434",
        "http://[::1]:11434",
        "http://localhost:11434",
    ] {
        assert!(
            constructor_result(url).is_ok(),
            "loopback URL must be accepted: {url}"
        );
    }
}

#[test]
fn loopback_constructor_rejects_prefixed_and_external_hosts() {
    for url in [
        "http://127.attacker.example:11434",
        "http://127.0.0.1.evil:11434",
        "http://example.com:11434",
        "http://10.0.0.1:11434",
        "http://0.0.0.0:11434",
        "http://[2001:db8::1]:11434",
    ] {
        let error = constructor_result(url).expect_err("external host must be rejected");
        assert_eq!(error.code(), "INVALID_INPUT", "{url}");
    }
}

#[test]
fn loopback_constructor_rejects_credentials_and_disallowed_schemes() {
    for url in [
        "http://user:pass@127.0.0.1:11434",
        "http://user@127.0.0.1:11434",
        "https://127.0.0.1:11434",
        "ftp://127.0.0.1:11434",
    ] {
        let error = constructor_result(url).expect_err("unsafe URL must be rejected");
        assert_eq!(error.code(), "INVALID_INPUT", "{url}");
    }
}

#[tokio::test]
async fn non_loopback_endpoint_is_rejected() {
    let error = constructor_result("http://example.com:11434").expect_err("remote endpoint");
    assert_eq!(error.code(), "INVALID_INPUT");
    assert_eq!(OLLAMA_BASE_URL, "http://127.0.0.1:11434");
}

#[tokio::test]
async fn unavailable_service_maps_to_ollama_unavailable() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind free port");
    let addr = listener.local_addr().expect("free address");
    drop(listener);

    let client = OllamaClient::with_config(OllamaConfig {
        base_url: format!("http://{addr}"),
        connect_timeout: Duration::from_millis(250),
        request_deadline: Duration::from_millis(250),
    })
    .expect("loopback client");

    let error = client
        .generate(GenerationRequest {
            model: "qwen3.5:4b".to_owned(),
            prompt: "diagnostic".to_owned(),
        })
        .await
        .expect_err("connection refused");

    assert_eq!(error, LlmError::Unavailable);
}

#[derive(Default)]
struct FakeClient {
    models: Vec<tutor_core::ModelInfo>,
    models_error: Option<LlmError>,
    generate_error: Option<LlmError>,
    model_calls: AtomicUsize,
    generate_calls: AtomicUsize,
    last_request: Mutex<Option<GenerationRequest>>,
}

impl LlmClient for FakeClient {
    fn available_models(
        &self,
    ) -> impl std::future::Future<Output = Result<Vec<tutor_core::ModelInfo>, LlmError>> + Send
    {
        self.model_calls.fetch_add(1, Ordering::SeqCst);
        let error = self.models_error.clone();
        let models = self.models.clone();
        async move {
            if let Some(error) = error {
                Err(error)
            } else {
                Ok(models)
            }
        }
    }

    fn generate(
        &self,
        request: GenerationRequest,
    ) -> impl std::future::Future<Output = Result<tutor_core::GenerationResult, LlmError>> + Send
    {
        self.generate_calls.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut slot) = self.last_request.lock() {
            *slot = Some(request.clone());
        }
        let error = self.generate_error.clone();
        async move {
            if let Some(error) = error {
                Err(error)
            } else {
                Ok(tutor_core::GenerationResult {
                    text: "fake response".to_owned(),
                    metrics: tutor_core::GenerationMetrics {
                        output_tokens: Some(20),
                        generation_duration_ns: Some(1_000_000_000),
                        tokens_per_second: Some(20.0),
                        first_text_ms: 5,
                        total_ms: 25,
                        attempts: 1,
                    },
                })
            }
        }
    }
}

#[tokio::test]
async fn diagnostic_uses_the_trait_and_fixed_prompt() {
    let client = FakeClient {
        models: vec![tutor_core::ModelInfo {
            name: "qwen3.5:4b".to_owned(),
            digest: "digest".to_owned(),
        }],
        ..FakeClient::default()
    };

    let result = run_diagnostic(&client, "qwen3.5:4b")
        .await
        .expect("fake diagnostic");

    assert_eq!(result.text, "fake response");
    assert_eq!(result.metrics.tokens_per_second, Some(20.0));
    assert_eq!(client.model_calls.load(Ordering::SeqCst), 1);
    assert_eq!(client.generate_calls.load(Ordering::SeqCst), 1);
    let request = client
        .last_request
        .lock()
        .expect("last request")
        .clone()
        .expect("recorded request");
    assert_eq!(request.model, "qwen3.5:4b");
    assert_eq!(request.prompt, DIAGNOSTIC_PROMPT);
    assert!(is_supported_model("qwen3.5:4b"));
    assert!(!is_supported_model("qwen3.5:4b:latest"));
}

#[tokio::test]
async fn status_requires_an_exact_model_name() {
    let client = FakeClient {
        models: vec![tutor_core::ModelInfo {
            name: "qwen3.5:4b:latest".to_owned(),
            digest: "digest".to_owned(),
        }],
        ..FakeClient::default()
    };

    let status: OllamaStatus = ollama_status(&client, "qwen3.5:4b").await.expect("status");

    assert!(status.reachable);
    assert!(!status.selected_model_available);
    assert_eq!(
        status.supported_models,
        vec!["qwen3.5:4b".to_owned(), "qwen3.5:9b".to_owned()]
    );
}

#[tokio::test]
async fn missing_or_unapproved_models_fail_before_generation() {
    let missing = FakeClient::default();
    let error = run_diagnostic(&missing, "qwen3.5:4b")
        .await
        .expect_err("missing model");
    assert_eq!(error, LlmError::ModelMissing);

    let unapproved = FakeClient::default();
    let error = run_diagnostic(&unapproved, "other:1b")
        .await
        .expect_err("unapproved model");
    assert_eq!(error.code(), "INVALID_INPUT");
}

#[tokio::test]
async fn status_and_generation_errors_stay_typed() {
    let client = FakeClient {
        models_error: Some(LlmError::Unavailable),
        ..FakeClient::default()
    };
    let error = ollama_status(&client, "qwen3.5:4b")
        .await
        .expect_err("unavailable");
    assert_eq!(error, LlmError::Unavailable);

    let client = FakeClient {
        models: vec![tutor_core::ModelInfo {
            name: "qwen3.5:4b".to_owned(),
            digest: "digest".to_owned(),
        }],
        generate_error: Some(LlmError::Timeout),
        ..FakeClient::default()
    };
    let error = run_diagnostic(&client, "qwen3.5:4b")
        .await
        .expect_err("timeout");
    assert_eq!(error, LlmError::Timeout);
}

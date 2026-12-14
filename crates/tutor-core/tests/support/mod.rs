//! Deterministic local mock HTTP server for adapter tests.
//!
//! Each response is served on its own connection with `Connection: close`.
//! Chunks can be delayed and split at arbitrary byte boundaries, including in
//! the middle of a UTF-8 code point.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use tutor_core::{OllamaClient, OllamaConfig};

pub struct MockChunk {
    pub delay: Duration,
    pub data: Vec<u8>,
}

pub struct MockResponse {
    pub status: u16,
    pub chunks: Vec<MockChunk>,
}

impl MockResponse {
    pub fn json(status: u16, body: impl Into<String>) -> Self {
        Self::chunks(status, vec![(Duration::ZERO, body.into())])
    }

    pub fn chunks(status: u16, chunks: Vec<(Duration, String)>) -> Self {
        Self {
            status,
            chunks: chunks
                .into_iter()
                .map(|(delay, data)| MockChunk {
                    delay,
                    data: data.into_bytes(),
                })
                .collect(),
        }
    }

    pub fn raw_chunks(status: u16, chunks: Vec<(Duration, Vec<u8>)>) -> Self {
        Self {
            status,
            chunks: chunks
                .into_iter()
                .map(|(delay, data)| MockChunk { delay, data })
                .collect(),
        }
    }
}

pub struct MockServer {
    addr: SocketAddr,
    requests: Arc<AtomicUsize>,
    bodies: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl MockServer {
    pub fn start(responses: Vec<MockResponse>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let addr = listener.local_addr().expect("mock server address");
        let queue = Arc::new(Mutex::new(VecDeque::from(responses)));
        let total = queue.lock().expect("mock queue").len();
        let requests = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&requests);
        let bodies = Arc::new(Mutex::new(Vec::new()));
        let body_log = Arc::clone(&bodies);

        thread::spawn(move || {
            for _ in 0..total {
                let Ok((stream, _)) = listener.accept() else {
                    break;
                };
                let response = queue.lock().expect("mock queue").pop_front();
                let Some(response) = response else {
                    break;
                };
                counter.fetch_add(1, Ordering::SeqCst);
                let body_log = Arc::clone(&body_log);
                thread::spawn(move || serve(stream, response, body_log));
            }
        });

        Self {
            addr,
            requests,
            bodies,
        }
    }

    pub fn base_url(&self) -> String {
        format!("http://{}", self.addr)
    }

    pub fn requests(&self) -> usize {
        self.requests.load(Ordering::SeqCst)
    }

    pub fn last_request_body(&self) -> Option<String> {
        self.bodies
            .lock()
            .ok()?
            .last()
            .map(|body| String::from_utf8_lossy(body).into_owned())
    }
}

pub fn test_client(server: &MockServer, deadline: Duration) -> OllamaClient {
    OllamaClient::with_config(OllamaConfig {
        base_url: server.base_url(),
        connect_timeout: Duration::from_secs(1),
        request_deadline: deadline,
    })
    .expect("test Ollama client")
}

pub fn content_frame(content: &str) -> String {
    format!(
        "{}\n",
        serde_json::json!({
            "message": {"role": "assistant", "content": content},
            "done": false
        })
    )
}

pub fn thinking_frame() -> String {
    format!(
        "{}\n",
        serde_json::json!({
            "message": {"role": "assistant", "content": "", "thinking": "internal"},
            "done": false
        })
    )
}

pub fn empty_frame() -> String {
    format!(
        "{}\n",
        serde_json::json!({
            "message": {"role": "assistant", "content": ""},
            "done": false
        })
    )
}

pub fn done_frame(output_tokens: u64, duration_ns: u64) -> String {
    format!(
        "{}\n",
        serde_json::json!({
            "message": {"role": "assistant", "content": ""},
            "done": true,
            "eval_count": output_tokens,
            "eval_duration": duration_ns
        })
    )
}

fn serve(mut stream: TcpStream, response: MockResponse, bodies: Arc<Mutex<Vec<Vec<u8>>>>) {
    let Some((initial, headers)) = read_request(&mut stream) else {
        return;
    };

    let header_end =
        find_bytes(&initial, b"\r\n\r\n").map_or(initial.len(), |position| position + 4);
    let content_length = parse_content_length(&headers).unwrap_or(0);
    let mut body = initial[header_end..].to_vec();
    let mut scratch = [0_u8; 1024];
    while body.len() < content_length {
        let Ok(read) = stream.read(&mut scratch) else {
            return;
        };
        if read == 0 {
            break;
        }
        body.extend_from_slice(&scratch[..read]);
    }
    if let Ok(mut log) = bodies.lock() {
        log.push(body);
    }

    let total: usize = response.chunks.iter().map(|chunk| chunk.data.len()).sum();
    let reason = match response.status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "Status",
    };
    let header = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/x-ndjson\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        response.status, reason, total
    );

    if stream.write_all(header.as_bytes()).is_err() {
        return;
    }
    let _ = stream.flush();

    for chunk in response.chunks {
        if !chunk.delay.is_zero() {
            thread::sleep(chunk.delay);
        }
        if stream.write_all(&chunk.data).is_err() {
            return;
        }
        let _ = stream.flush();
    }
}

fn read_request(stream: &mut TcpStream) -> Option<(Vec<u8>, String)> {
    let mut request = Vec::new();
    let mut scratch = [0_u8; 1024];

    loop {
        let read = stream.read(&mut scratch).ok()?;
        if read == 0 {
            return None;
        }
        request.extend_from_slice(&scratch[..read]);

        if let Some(position) = find_bytes(&request, b"\r\n\r\n") {
            let end = position + 4;
            let headers = String::from_utf8_lossy(&request[..end]).into_owned();
            return Some((request, headers));
        }

        if request.len() > 1_048_576 {
            return None;
        }
    }
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn parse_content_length(headers: &str) -> Option<usize> {
    headers.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        if name.eq_ignore_ascii_case("content-length") {
            value.trim().parse().ok()
        } else {
            None
        }
    })
}

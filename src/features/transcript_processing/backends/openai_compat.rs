//! Backend A (and later C): an OpenAI-compatible chat completions server such as LM Studio,
//! Ollama or llama-server. The answer is streamed so that cancel can close the connection,
//! which is the only way this API offers to stop generation.

use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{json, Value};

use crate::core::error::CoreError;
use crate::core::interfaces::{LlmOutcome, LlmRequest, TranscriptLlmBackend};

pub struct OpenAiCompatBackend {
    base_url: String,
    model: String,
}

impl OpenAiCompatBackend {
    pub fn new(base_url: &str, model: &str) -> Self {
        Self { base_url: base_url.trim_end_matches('/').to_owned(), model: model.to_owned() }
    }

    fn url(&self) -> String {
        format!("{}/v1/chat/completions", self.base_url)
    }

    fn body(&self, r: &LlmRequest) -> Value {
        let mut body = json!({
            "messages": [
                { "role": "system", "content": r.system },
                { "role": "user", "content": r.user },
            ],
            "temperature": r.temperature,
            "stream": true,
        });
        if !self.model.is_empty() {
            body["model"] = json!(self.model);
        }
        if !r.reasoning {
            body["reasoning_effort"] = json!("none");
        }
        body
    }

    fn request_error(&self, e: ureq::Error, secs: u32) -> CoreError {
        match e {
            ureq::Error::Timeout(_) => CoreError::LlmTimeout(secs),
            ureq::Error::StatusCode(code) => CoreError::LlmHttp(code),
            ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Io(_) => {
                CoreError::LlmUnreachable(self.base_url.clone())
            }
            other => CoreError::LlmMalformed(other.to_string()),
        }
    }

    fn read_error(&self, e: std::io::Error, secs: u32) -> CoreError {
        if e.kind() == std::io::ErrorKind::TimedOut || e.to_string().to_lowercase().contains("timeout") {
            CoreError::LlmTimeout(secs)
        } else {
            CoreError::LlmUnreachable(self.base_url.clone())
        }
    }
}

impl TranscriptLlmBackend for OpenAiCompatBackend {
    fn name(&self) -> &str {
        "openai_compat"
    }

    fn stream_completion(&self, request: &LlmRequest, cancel: &AtomicBool) -> Result<LlmOutcome, CoreError> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(LlmOutcome::Cancelled);
        }
        let secs = u32::try_from(request.timeout.as_secs()).unwrap_or(u32::MAX);
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(request.timeout))
            .http_status_as_error(false)
            .build()
            .into();
        let mut resp = agent
            .post(&self.url())
            .header("Content-Type", "application/json")
            .send(self.body(request).to_string())
            .map_err(|e| self.request_error(e, secs))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(CoreError::LlmHttp(status));
        }
        let mut text = String::new();
        let mut plain = String::new();
        let mut streamed = false;
        for line in BufReader::new(resp.body_mut().as_reader()).lines() {
            if cancel.load(Ordering::Relaxed) {
                return Ok(LlmOutcome::Cancelled);
            }
            let line = line.map_err(|e| self.read_error(e, secs))?;
            match parse_line(&line)? {
                Some(Chunk::Content(c)) => {
                    streamed = true;
                    text.push_str(&c);
                }
                Some(Chunk::Done) => break,
                None if !line.starts_with(':') => plain.push_str(&line),
                None => {}
            }
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(LlmOutcome::Cancelled);
        }
        if !streamed && !plain.trim().is_empty() {
            text = whole_answer(&plain)?;
        }
        Ok(LlmOutcome::Completed(text))
    }
}

#[derive(Debug, PartialEq)]
enum Chunk {
    Content(String),
    Done,
}

/// One line of a server-sent event stream; reasoning deltas carry no content and are skipped.
fn parse_line(line: &str) -> Result<Option<Chunk>, CoreError> {
    let Some(data) = line.strip_prefix("data:").map(str::trim) else {
        return Ok(None);
    };
    if data == "[DONE]" {
        return Ok(Some(Chunk::Done));
    }
    if data.is_empty() {
        return Ok(None);
    }
    let v: Value = serde_json::from_str(data).map_err(|_| CoreError::LlmMalformed("invalid stream chunk".into()))?;
    if v.get("error").is_some() {
        return Err(CoreError::LlmMalformed("the server reported an error in the stream".into()));
    }
    let content = v.pointer("/choices/0/delta/content").and_then(Value::as_str).unwrap_or_default();
    Ok(Some(Chunk::Content(content.to_owned())))
}

/// A server that ignored `stream: true` and sent one JSON answer.
fn whole_answer(body: &str) -> Result<String, CoreError> {
    let v: Value = serde_json::from_str(body).map_err(|_| CoreError::LlmMalformed("invalid answer".into()))?;
    v.pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| CoreError::LlmMalformed("answer without message content".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    fn request() -> LlmRequest {
        LlmRequest {
            system: "sys".into(),
            user: "usr".into(),
            temperature: 0.0,
            reasoning: false,
            timeout: Duration::from_secs(5),
        }
    }

    fn chunk(content: &str) -> String {
        json!({ "choices": [{ "delta": { "content": content } }] }).to_string()
    }

    /// Serves one request; returns the base URL and, from the thread, the request body and the
    /// number of chunks written before the client went away.
    fn serve(status: &'static str, chunks: Vec<String>, delay: Duration) -> (String, thread::JoinHandle<(String, usize)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let handle = thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut buf = Vec::new();
            let mut byte = [0u8; 1];
            while !buf.ends_with(b"\r\n\r\n") {
                sock.read_exact(&mut byte).unwrap();
                buf.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&buf).to_lowercase();
            let len: usize = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .map_or(0, |v| v.trim().parse().unwrap());
            let mut body = vec![0u8; len];
            sock.read_exact(&mut body).unwrap();
            let head = format!("HTTP/1.1 {status}\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n");
            let mut written = 0;
            if sock.write_all(head.as_bytes()).is_ok() {
                for c in &chunks {
                    if sock.write_all(format!("data: {c}\n\n").as_bytes()).and_then(|()| sock.flush()).is_err() {
                        break;
                    }
                    written += 1;
                    thread::sleep(delay);
                }
            }
            (String::from_utf8(body).unwrap(), written)
        });
        (url, handle)
    }

    #[test]
    fn stream_is_assembled_and_request_is_right() {
        let chunks = vec![chunk("Hel"), chunk("lo."), "[DONE]".into()];
        let (url, server) = serve("200 OK", chunks, Duration::ZERO);
        let backend = OpenAiCompatBackend::new(&format!("{url}/"), "nemotron");
        let out = backend.stream_completion(&request(), &AtomicBool::new(false)).unwrap();
        assert_eq!(out, LlmOutcome::Completed("Hello.".into()));
        let body: Value = serde_json::from_str(&server.join().unwrap().0).unwrap();
        assert_eq!(body["stream"], json!(true));
        assert_eq!(body["reasoning_effort"], json!("none"));
        assert_eq!(body["model"], json!("nemotron"));
        assert_eq!(body["messages"][0]["content"], json!("sys"));
    }

    #[test]
    fn cancel_closes_the_stream() {
        let chunks: Vec<String> = (0..200).map(|i| chunk(&format!("w{i} "))).collect();
        let (url, server) = serve("200 OK", chunks, Duration::from_millis(20));
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(150));
            flag.store(true, Ordering::Relaxed);
        });
        let out = OpenAiCompatBackend::new(&url, "").stream_completion(&request(), &cancel).unwrap();
        assert_eq!(out, LlmOutcome::Cancelled);
        let (_, written) = server.join().unwrap();
        assert!(written < 200, "the server kept streaming after cancel");
    }

    #[test]
    fn http_error_and_unreachable_server() {
        let (url, _server) = serve("500 Internal Server Error", vec![], Duration::ZERO);
        let err = OpenAiCompatBackend::new(&url, "").stream_completion(&request(), &AtomicBool::new(false));
        assert_eq!(err, Err(CoreError::LlmHttp(500)));

        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let url = format!("http://127.0.0.1:{port}");
        let err = OpenAiCompatBackend::new(&url, "").stream_completion(&request(), &AtomicBool::new(false));
        assert_eq!(err, Err(CoreError::LlmUnreachable(url)));
    }

    #[test]
    fn reasoning_on_sends_no_effort_and_empty_model_is_omitted() {
        let mut r = request();
        r.reasoning = true;
        let body = OpenAiCompatBackend::new("http://x", "").body(&r);
        assert!(body.get("reasoning_effort").is_none() && body.get("model").is_none());
    }

    /// `cargo test -- --ignored live_` with LM Studio on 127.0.0.1:1234 and
    /// `RUSTYFISH_LIVE_LLM=<model id>`.
    #[test]
    #[ignore = "needs a running LM Studio"]
    fn live_rewrite_and_cancel() {
        use crate::core::llm_profiles::FOR_HUMAN;
        use crate::core::types::LlmSettings;
        use std::time::Instant;

        let model = std::env::var("RUSTYFISH_LIVE_LLM").expect("RUSTYFISH_LIVE_LLM");
        let backend = OpenAiCompatBackend::new("http://127.0.0.1:1234", &model);
        let text = "Ну короче, я сегодня буду на полчаса позже, пробки жуткие.";
        let request = super::super::super::prompt::build(&FOR_HUMAN, "ru", text, &LlmSettings::default());
        let t = Instant::now();
        let out = backend.stream_completion(&request, &AtomicBool::new(false)).unwrap();
        eprintln!("rewrite: {out:?} in {:.2?}", t.elapsed());
        assert!(matches!(&out, LlmOutcome::Completed(t) if !t.trim().is_empty()));

        let mut long = request.clone();
        long.system = "Write a very long story of at least 3000 words.".into();
        long.user = "A story about a koi fish.".into();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(1500));
            flag.store(true, Ordering::Relaxed);
        });
        let t = Instant::now();
        let out = backend.stream_completion(&long, &cancel).unwrap();
        eprintln!("long: {out:?} after {:.2?}", t.elapsed());
        assert_eq!(out, LlmOutcome::Cancelled);
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn lines() {
        assert_eq!(parse_line("data: [DONE]").unwrap(), Some(Chunk::Done));
        assert_eq!(parse_line(": keep-alive").unwrap(), None);
        let reasoning = json!({ "choices": [{ "delta": { "reasoning_content": "hmm" } }] }).to_string();
        assert_eq!(parse_line(&format!("data: {reasoning}")).unwrap(), Some(Chunk::Content(String::new())));
        assert!(parse_line("data: {broken").is_err());
        assert!(parse_line(r#"data: {"error":{"message":"x"}}"#).is_err());
        let whole = json!({ "choices": [{ "message": { "content": "All." } }] }).to_string();
        assert_eq!(whole_answer(&whole).unwrap(), "All.");
    }
}

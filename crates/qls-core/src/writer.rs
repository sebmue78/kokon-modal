//! Fork: the larger Prompt+ writer, Gemma 4 12B in llama.cpp's own server (`llama-server`, official
//! builds, `catalog::writer_downloads`). Opt-in in Settings (`AppConfig::prompt_plus_writer`). Kokon's engine
//! writes only with Qwen3-VL, so this second process writes the text and the job then runs as before.
//! It is started for a Prompt+ text and stopped before the image is made, so the image model has the
//! graphics card's memory to itself (Gemma takes 10.9 GB on CUDA; llama.cpp fits it into the free memory
//! and keeps the rest of its layers in RAM when the image model leaves too little).

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::catalog;
use crate::config::AppConfig;
use crate::error::{AppError, ErrorCode};
use crate::sdcpp::{SseParser, TextGenDone, TextGenRequest, TextUsage};

/// Context of the writer: the longest Kokon instructions (about 2,000 tokens), up to four images and
/// 1,024 tokens of answer fit (the writer test, 2026-12-04, used the same size).
const CONTEXT: u32 = 16384;

/// The command line of `llama-server` for Gemma 4 and its image projector. No `-ngl`: llama.cpp's
/// default (`--fit`) puts as many layers on the GPU as its free memory holds. `-ub 2048`: with the
/// default 512 llama.cpp caps an image at 512 tokens, too few for Gemma 4 to read a painted area.
pub fn server_args(model: &Path, mmproj: &Path, port: u16) -> Vec<String> {
    let mut a: Vec<String> = ["--host", "127.0.0.1", "--port"].map(String::from).to_vec();
    a.push(port.to_string());
    a.extend(["-m".into(), model.display().to_string(), "--mmproj".into(), mmproj.display().to_string()]);
    a.extend(["-c", &CONTEXT.to_string(), "-b", "2048", "-ub", "2048", "-fa", "on", "--jinja", "--no-ui", "-np", "1"].map(String::from));
    a
}

/// The OpenAI-style chat request for one Prompt+ text: the system turn, then the images (labelled
/// `<image1>`, `<image2>`, ... when several, as Kokon's engine shows them) and the prompt, with Kokon's
/// sampling and seed.
pub fn chat_body(req: &TextGenRequest) -> serde_json::Value {
    let mut content = Vec::new();
    let several = req.images.len() > 1;
    for (i, img) in req.images.iter().enumerate() {
        if several {
            content.push(serde_json::json!({ "type": "text", "text": format!("<image{}>", i + 1) }));
        }
        content.push(serde_json::json!({ "type": "image_url", "image_url": { "url": format!("data:image/png;base64,{img}") } }));
    }
    content.push(serde_json::json!({ "type": "text", "text": req.prompt }));
    let mut messages = Vec::new();
    if !req.system_prompt.is_empty() {
        messages.push(serde_json::json!({ "role": "system", "content": req.system_prompt }));
    }
    messages.push(serde_json::json!({ "role": "user", "content": content }));
    let s = &req.sampling;
    let mut body = serde_json::json!({
        "messages": messages,
        "max_tokens": req.max_tokens,
        "temperature": s.temperature,
        "top_p": s.top_p,
        "top_k": s.top_k,
        "presence_penalty": s.presence_penalty,
        "stream": true,
        "stream_options": { "include_usage": true },
        "chat_template_kwargs": { "enable_thinking": false },
    });
    if s.seed >= 0 {
        body["seed"] = s.seed.into();
    }
    body
}

struct Running {
    child: std::process::Child,
    port: u16,
    exe: PathBuf,
}

/// The writer's `llama-server`, owned by this app.
pub struct LlamaWriter {
    running: Mutex<Option<Running>>,
    start_lock: tokio::sync::Mutex<()>,
    log_path: PathBuf,
    http: reqwest::Client,
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

impl LlamaWriter {
    pub fn new(data_dir: &Path) -> Self {
        let http = reqwest::Client::builder().no_proxy().connect_timeout(Duration::from_secs(3)).build().expect("http client");
        Self { running: Mutex::new(None), start_lock: tokio::sync::Mutex::new(()), log_path: data_dir.join("logs").join("llama-server.log"), http }
    }

    fn alive_port(&self, exe: &Path) -> Option<u16> {
        let mut g = self.running.lock().unwrap();
        let r = g.as_mut()?;
        if r.exe == exe && matches!(r.child.try_wait(), Ok(None)) {
            return Some(r.port);
        }
        if let Some(mut old) = g.take() {
            let _ = old.child.kill();
            let _ = old.child.wait();
        }
        None
    }

    /// Starts the writer (or keeps the running one) and returns its port once it answers.
    pub async fn ensure_ready(&self, cfg: &AppConfig, cancelled: impl Fn() -> bool) -> Result<u16, AppError> {
        let _g = self.start_lock.lock().await;
        let exe = catalog::llama_server_exe(cfg.gpu_backend, &cfg.sdcpp_dir);
        if let Some(port) = self.alive_port(&exe) {
            return Ok(port);
        }
        let fail = |m: &str, d: String| AppError::new(ErrorCode::ServerStartFailed, m.to_string()).detail(d);
        if !cfg.gemma_writer_ready() {
            return Err(AppError::new(ErrorCode::NotFound, "Gemma 4 is not installed (Settings → General → Prompt+)."));
        }
        let port = crate::process::free_port().ok_or_else(|| fail("No free network port for the Prompt+ writer.", String::new()))?;
        let model = catalog::GEMMA4_MODEL.path(&cfg.sdcpp_dir);
        let mmproj = catalog::GEMMA4_MMPROJ.path(&cfg.sdcpp_dir);
        if let Some(d) = self.log_path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let log = std::fs::File::create(&self.log_path).map_err(|e| AppError::io("create the writer log", &self.log_path, e))?;
        let args = server_args(&model, &mmproj, port);
        tracing::info!("starting {} {}", exe.display(), args.join(" "));
        let mut cmd = std::process::Command::new(&exe);
        cmd.args(&args)
            .current_dir(exe.parent().unwrap_or(cfg.sdcpp_dir.as_path()))
            .stdin(std::process::Stdio::null())
            .stdout(log.try_clone().map_err(AppError::internal)?)
            .stderr(log);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let child = cmd.spawn().map_err(|e| fail("Could not start the Prompt+ writer (llama-server).", e.to_string()))?;
        *self.running.lock().unwrap() = Some(Running { child, port, exe: exe.clone() });
        let started = Instant::now();
        loop {
            {
                let mut g = self.running.lock().unwrap();
                if let Some(r) = g.as_mut()
                    && let Ok(Some(status)) = r.child.try_wait()
                {
                    g.take();
                    return Err(fail("The Prompt+ writer stopped while starting.", format!("{}\n(exit status {status})", self.log_tail(30))));
                }
            }
            // 503 while the model loads, 200 once it is ready.
            if let Ok(r) = self.http.get(format!("http://127.0.0.1:{port}/health")).timeout(Duration::from_secs(2)).send().await
                && r.status().is_success()
            {
                tracing::info!("Prompt+ writer ready on port {port} after {:.1} s", started.elapsed().as_secs_f32());
                return Ok(port);
            }
            if cancelled() {
                self.stop();
                return Err(AppError::new(ErrorCode::Cancelled, "Cancelled."));
            }
            if started.elapsed() > Duration::from_secs(300) {
                self.stop();
                return Err(fail("The Prompt+ writer took too long to start.", self.log_tail(30)));
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
    }

    /// Stops the writer, if it runs (before an image is made, and when the app quits).
    pub fn stop(&self) {
        if let Some(mut r) = self.running.lock().unwrap().take() {
            let _ = r.child.kill();
            let _ = r.child.wait();
            tracing::info!("Prompt+ writer stopped");
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.lock().unwrap().is_some()
    }

    fn log_tail(&self, n: usize) -> String {
        let text = std::fs::read_to_string(&self.log_path).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        lines[lines.len().saturating_sub(n)..].join("\n")
    }

    /// Writes one Prompt+ text, streamed like the engine's `text_gen` (`on_delta`, `idle`, `cancelled`).
    pub async fn text_gen(&self, port: u16, req: &TextGenRequest, idle: Duration, on_delta: impl FnMut(&str), cancelled: impl Fn() -> bool) -> Result<TextGenDone, AppError> {
        chat_stream(&self.http, port, req, idle, on_delta, cancelled).await
    }
}

impl Drop for LlamaWriter {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Streams a chat completion (OpenAI server-sent events) into a [`TextGenDone`].
pub async fn chat_stream(http: &reqwest::Client, port: u16, req: &TextGenRequest, idle: Duration, mut on_delta: impl FnMut(&str), cancelled: impl Fn() -> bool) -> Result<TextGenDone, AppError> {
    use futures_util::StreamExt;
    let failed = |d: String| AppError::new(ErrorCode::GenerationFailed, "The prompt enhancer failed.").detail(d);
    let cancel_err = || AppError::new(ErrorCode::Cancelled, "Cancelled.");
    let r = http
        .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
        .json(&chat_body(req))
        .send()
        .await
        .map_err(|e| AppError::new(ErrorCode::ServerUnavailable, "The Prompt+ writer is not reachable.").detail(e.to_string()))?;
    if !r.status().is_success() {
        let status = r.status().as_u16();
        let text = r.text().await.unwrap_or_default();
        return Err(failed(format!("HTTP {status}: {text}")));
    }
    let mut stream = r.bytes_stream();
    let mut parser = SseParser::default();
    let mut last = Instant::now();
    let (mut text, mut finish, mut usage) = (String::new(), String::new(), TextUsage::default());
    loop {
        let chunk = tokio::select! {
            c = stream.next() => c,
            _ = tokio::time::sleep(Duration::from_millis(200)) => {
                if cancelled() {
                    return Err(cancel_err());
                }
                if last.elapsed() > idle {
                    return Err(failed(format!("no answer for {} s", idle.as_secs())));
                }
                continue;
            }
        };
        let bytes = match chunk {
            Some(Ok(b)) => b,
            Some(Err(e)) => return Err(failed(format!("connection broke: {e}"))),
            None => break,
        };
        last = Instant::now();
        for (_, data) in parser.push(&bytes) {
            if data.trim() == "[DONE]" {
                return Ok(TextGenDone { text, finish_reason: finish, seed: req.sampling.seed, usage, ..Default::default() });
            }
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&data) else { continue };
            if let Some(e) = v.get("error") {
                return Err(failed(e["message"].as_str().map(str::to_owned).unwrap_or_else(|| e.to_string())));
            }
            if let Some(c) = v["choices"].get(0) {
                if let Some(d) = c["delta"]["content"].as_str()
                    && !d.is_empty()
                {
                    text.push_str(d);
                    on_delta(d);
                }
                if let Some(f) = c["finish_reason"].as_str() {
                    finish = f.to_string();
                }
            }
            if let Some(u) = v.get("usage").filter(|u| u.is_object()) {
                usage = TextUsage { prompt_tokens: u["prompt_tokens"].as_u64().unwrap_or(0) as u32, completion_tokens: u["completion_tokens"].as_u64().unwrap_or(0) as u32 };
            }
        }
        if cancelled() {
            return Err(cancel_err());
        }
    }
    if finish.is_empty() {
        return Err(failed("the stream ended without an answer".into()));
    }
    Ok(TextGenDone { text, finish_reason: finish, seed: req.sampling.seed, usage, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdcpp::TextSampling;

    fn req(images: usize) -> TextGenRequest {
        TextGenRequest {
            prompt: "a cat".into(),
            system_prompt: "sys".into(),
            images: (0..images).map(|i| format!("IMG{i}")).collect(),
            max_tokens: 512,
            sampling: TextSampling { temperature: 0.7, top_p: 0.8, top_k: 20, presence_penalty: 1.5, seed: 7 },
            stream: false,
        }
    }

    #[test]
    fn args_fit_the_writer_test() {
        let a = server_args(Path::new("g.gguf"), Path::new("m.gguf"), 4321).join(" ");
        assert!(a.contains("--port 4321") && a.contains("-m g.gguf --mmproj m.gguf") && a.contains("-ub 2048") && a.contains("-c 16384"));
        assert!(!a.contains("-ngl"), "llama.cpp fits the layers into the free memory itself");
    }

    #[test]
    fn chat_body_keeps_kokons_request() {
        let b = chat_body(&req(1));
        assert_eq!(b["messages"][0]["content"], "sys");
        let user = &b["messages"][1]["content"];
        assert_eq!(user[0]["image_url"]["url"], "data:image/png;base64,IMG0");
        assert_eq!(user[1]["text"], "a cat");
        assert_eq!((b["seed"].as_i64(), b["top_k"].as_u64(), b["max_tokens"].as_u64()), (Some(7), Some(20), Some(512)));
        assert_eq!(b["chat_template_kwargs"]["enable_thinking"], false);
        // Several images are named as the engine names them.
        let b = chat_body(&req(2));
        let user = &b["messages"][1]["content"];
        assert_eq!((user[0]["text"].as_str(), user[2]["text"].as_str(), user[4]["text"].as_str()), (Some("<image1>"), Some("<image2>"), Some("a cat")));
        // No system turn, no seed.
        let mut r = req(0);
        r.system_prompt.clear();
        r.sampling.seed = -1;
        let b = chat_body(&r);
        assert_eq!(b["messages"][0]["role"], "user");
        assert!(b.get("seed").is_none());
    }

    #[tokio::test]
    async fn chat_stream_reads_openai_events() {
        let ev = |d: &str| format!("data: {d}\n\n");
        let chunks = vec![
            ev(r#"{"choices":[{"delta":{"role":"assistant","content":""}}]}"#),
            ev(r#"{"choices":[{"delta":{"content":"A tabby"}}]}"#),
            ev(r#"{"choices":[{"delta":{"content":" cat."},"finish_reason":"stop"}]}"#),
            ev(r#"{"choices":[],"usage":{"prompt_tokens":40,"completion_tokens":3}}"#),
            ev("[DONE]"),
        ];
        let (port, body) = crate::sdcpp::fake_server(200, "text/event-stream", chunks, Duration::from_millis(2)).await;
        let mut seen = Vec::new();
        let done = chat_stream(&reqwest::Client::new(), port, &req(0), Duration::from_secs(10), |d| seen.push(d.to_string()), || false).await.unwrap();
        assert_eq!(seen, ["A tabby", " cat."]);
        assert_eq!((done.text.as_str(), done.finish_reason.as_str(), done.usage.completion_tokens, done.seed), ("A tabby cat.", "stop", 3, 7));
        let sent: serde_json::Value = serde_json::from_str(&body.await.unwrap()).unwrap();
        assert_eq!(sent["stream"], true);
        // An error event.
        let (port, _) = crate::sdcpp::fake_server(200, "text/event-stream", vec![ev(r#"{"error":{"message":"out of memory"}}"#)], Duration::ZERO).await;
        let e = chat_stream(&reqwest::Client::new(), port, &req(0), Duration::from_secs(10), |_| {}, || false).await.unwrap_err();
        assert_eq!((e.code, e.detail.as_deref()), (ErrorCode::GenerationFailed, Some("out of memory")));
    }
}

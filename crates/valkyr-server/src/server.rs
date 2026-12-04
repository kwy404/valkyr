//! The HTTP listener: a tiny_http server, a small worker pool and a
//! maintenance thread (idle eviction and periodic state saves).

use crate::api::{dispatch, ApiRequest, Reply};
use crate::config::ServerConfig;
use crate::state::{ApiError, App, Clock};
use std::fmt;
use std::io::Read;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Why the server did not start.
#[derive(Debug)]
pub enum StartError {
    /// State or audit log could not be loaded.
    State(String),
    /// The listener could not bind.
    Bind(String),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StartError::State(m) => write!(f, "cannot load state: {m}"),
            StartError::Bind(m) => write!(f, "cannot listen: {m}"),
        }
    }
}

impl std::error::Error for StartError {}

/// A running server.
pub struct Running {
    addr: SocketAddr,
    app: Arc<App>,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl fmt::Debug for Running {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Running").field("addr", &self.addr).finish()
    }
}

/// Starts the service with the wall clock.
///
/// # Errors
/// See [`StartError`].
pub fn start(config: ServerConfig) -> Result<Running, StartError> {
    start_with_clock(config, None)
}

/// Starts the service with an optional custom clock (tests).
///
/// # Errors
/// See [`StartError`].
pub fn start_with_clock(config: ServerConfig, clock: Option<Clock>) -> Result<Running, StartError> {
    let app = Arc::new(App::new(config, clock).map_err(StartError::State)?);
    let http = Arc::new(
        tiny_http::Server::http(app.config.server.bind.as_str())
            .map_err(|e| StartError::Bind(format!("{}: {e}", app.config.server.bind)))?,
    );
    let addr = http
        .server_addr()
        .to_ip()
        .ok_or_else(|| StartError::Bind("not an IP listener".into()))?;
    let stop = app.stopping.clone();
    let mut threads = Vec::new();
    for i in 0..app.config.server.workers {
        let (http, app, stop) = (http.clone(), app.clone(), stop.clone());
        let t = std::thread::Builder::new()
            .name(format!("valkyr-http-{i}"))
            .spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match http.recv_timeout(Duration::from_millis(200)) {
                        Ok(Some(rq)) => serve(&app, rq),
                        Ok(None) => {}
                        Err(_) => std::thread::sleep(Duration::from_millis(20)),
                    }
                }
            })
            .map_err(|e| StartError::Bind(e.to_string()))?;
        threads.push(t);
    }
    {
        let (app, stop) = (app.clone(), stop.clone());
        let t = std::thread::Builder::new()
            .name("valkyr-upkeep".into())
            .spawn(move || upkeep(&app, &stop))
            .map_err(|e| StartError::Bind(e.to_string()))?;
        threads.push(t);
    }
    app.audit("system", "server.start", &addr.to_string(), crate::VERSION);
    Ok(Running {
        addr,
        app,
        stop,
        threads,
    })
}

fn upkeep(app: &App, stop: &AtomicBool) {
    let save_every = Duration::from_secs(app.config.server.save_interval_secs);
    let evict_every = Duration::from_secs(30);
    let maintain_every = Duration::from_secs(1);
    let (mut last_save, mut last_evict) = (Instant::now(), Instant::now());
    let mut last_maintain = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(100));
        if last_maintain.elapsed() >= maintain_every {
            app.maintain();
            last_maintain = Instant::now();
        }
        if last_evict.elapsed() >= evict_every {
            app.evict_idle();
            last_evict = Instant::now();
        }
        if last_save.elapsed() >= save_every {
            if let Err(e) = app.save_state() {
                eprintln!("valkyr: periodic save failed: {e}");
            }
            last_save = Instant::now();
        }
    }
}

fn security_headers(r: &mut Reply) {
    r.headers.push(("X-Content-Type-Options", "nosniff".into()));
    r.headers.push(("Cache-Control", "no-store".into()));
    r.headers.push(("Referrer-Policy", "no-referrer".into()));
}

fn header(rq: &tiny_http::Request, name: &'static str) -> Option<String> {
    rq.headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map(|h| h.value.as_str().to_string())
}

fn respond(rq: tiny_http::Request, mut reply: Reply, head_only: bool) {
    security_headers(&mut reply);
    let mut resp = tiny_http::Response::from_data(if head_only { Vec::new() } else { reply.body })
        .with_status_code(reply.status);
    if !reply.content_type.is_empty() {
        if let Ok(h) = tiny_http::Header::from_bytes("Content-Type", reply.content_type) {
            resp = resp.with_header(h);
        }
    }
    for (k, v) in &reply.headers {
        if let Ok(h) = tiny_http::Header::from_bytes(k.as_bytes(), v.as_bytes()) {
            resp = resp.with_header(h);
        }
    }
    let _ = rq.respond(resp);
}

/// Hands a `GET /v1/stream` request to its own thread.
fn serve_stream(app: &Arc<App>, rq: tiny_http::Request, req: &ApiRequest) {
    let filter = match crate::api::stream_filter(app, req) {
        Ok(f) => f,
        Err(e) => {
            app.metrics.add_request(e.status);
            return respond(rq, Reply::error(&e), false);
        }
    };
    let Some(sub) = app.stream.subscribe(filter) else {
        let e = ApiError::new(
            503,
            "too_many_streams",
            format!(
                "{} streams are open (stream.max_clients)",
                app.config.stream.max_clients
            ),
        );
        app.metrics.add_request(503);
        return respond(rq, Reply::error(&e), false);
    };
    app.metrics.add_request(200);
    let app2 = app.clone();
    let spawned = std::thread::Builder::new()
        .name(format!("valkyr-stream-{}", sub.id))
        .spawn(move || {
            let heartbeat = Duration::from_secs(app2.config.stream.heartbeat_secs);
            let out = rq.into_writer();
            crate::stream::pump(&app2.stream, sub, out, heartbeat, &app2.stopping);
        });
    if spawned.is_err() {
        eprintln!("valkyr: cannot start a stream thread");
    }
}

fn serve(app: &Arc<App>, mut rq: tiny_http::Request) {
    let limit = app.config.server.max_body_bytes;
    let url = rq.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((url.as_str(), ""));
    let mut req = ApiRequest {
        method: rq.method().as_str().to_ascii_uppercase(),
        path: path.to_string(),
        query: query.to_string(),
        authorization: header(&rq, "authorization"),
        idempotency_key: header(&rq, "idempotency-key"),
        body: Vec::new(),
    };
    if req.method == "GET" && req.path.trim_end_matches('/') == "/v1/stream" {
        return serve_stream(app, rq, &req);
    }
    let reply = if rq.body_length().is_some_and(|n| n > limit) {
        Reply::error(&ApiError::new(
            413,
            "body_too_large",
            format!("request bodies are limited to {limit} bytes"),
        ))
    } else {
        let mut buf = Vec::new();
        match rq.as_reader().take(limit as u64 + 1).read_to_end(&mut buf) {
            Ok(_) if buf.len() > limit => Reply::error(&ApiError::new(
                413,
                "body_too_large",
                format!("request bodies are limited to {limit} bytes"),
            )),
            Ok(_) => {
                req.body = buf;
                dispatch(app, &req)
            }
            Err(e) => Reply::error(&ApiError::bad_request(format!("cannot read body: {e}"))),
        }
    };
    let head_only = req.method == "HEAD";
    respond(rq, reply, head_only);
}

impl Running {
    /// Bound address (useful with port 0).
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Base URL, for example `http://127.0.0.1:7420`.
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Service state.
    pub fn app(&self) -> &Arc<App> {
        &self.app
    }

    /// Stops the workers, saves state, flushes webhooks.
    pub fn shutdown(mut self) {
        self.stop_inner();
    }

    fn stop_inner(&mut self) {
        if self.stop.swap(true, Ordering::Relaxed) {
            return;
        }
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
        if let Err(e) = self.app.save_state() {
            eprintln!("valkyr: final save failed: {e}");
        }
        self.app
            .audit("system", "server.stop", &self.addr.to_string(), "");
        self.app.webhooks.shutdown();
    }

    /// Blocks until the process is terminated.
    pub fn wait(self) {
        loop {
            std::thread::park();
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop_inner();
    }
}

use axum::{extract::Request, middleware::Next, response::Response};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

static REQUESTS: AtomicU64 = AtomicU64::new(0);
static CLIENT_ERRORS: AtomicU64 = AtomicU64::new(0);
static SERVER_ERRORS: AtomicU64 = AtomicU64::new(0);

pub async fn observe(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let start = Instant::now();
    let response = next.run(request).await;
    let status = response.status().as_u16();
    REQUESTS.fetch_add(1, Ordering::Relaxed);
    if (400..500).contains(&status) {
        CLIENT_ERRORS.fetch_add(1, Ordering::Relaxed);
    } else if status >= 500 {
        SERVER_ERRORS.fetch_add(1, Ordering::Relaxed);
    }
    let latency_ms = start.elapsed().as_millis() as u64;
    if matches!(path.as_str(), "/health" | "/ready" | "/metrics") {
        tracing::debug!(%method, %path, status, latency_ms, "request");
    } else {
        tracing::info!(%method, %path, status, latency_ms, "request");
    }
    response
}

pub async fn metrics() -> String {
    format!(
        "http_requests_total {}\nhttp_responses_client_error_total {}\nhttp_responses_server_error_total {}\n",
        REQUESTS.load(Ordering::Relaxed),
        CLIENT_ERRORS.load(Ordering::Relaxed),
        SERVER_ERRORS.load(Ordering::Relaxed),
    )
}

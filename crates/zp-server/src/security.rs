//! Lapisan keamanan HTTP yang berlaku untuk semua request.
//!
//! 1. **Cek Host** (anti DNS-rebinding): header `Host` (dan `X-Forwarded-Host`
//!    dari `tailscale serve`) harus ada di `allowed_hosts`, atau alamat loopback
//!    server itu sendiri.
//! 2. **Cek Origin** (anti CSRF): request yang mengubah data dan membawa header
//!    `Origin` harus berasal dari host yang sama.
//! 3. **Header keamanan**: CSP ketat, larang iframe, tanpa referrer, no-store.

use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::error::ApiError;
use crate::state::AppState;

/// Content-Security-Policy untuk UI. `wasm-unsafe-eval` diperlukan untuk WebAssembly.
pub const CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; \
img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; \
form-action 'self'; frame-ancestors 'none'";

fn host_allowed(state: &AppState, host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    let port = state.config.listen.port();
    let loopback = [
        format!("127.0.0.1:{port}"),
        format!("localhost:{port}"),
        format!("[::1]:{port}"),
    ];
    loopback.contains(&host)
        || state.config.allowed_hosts.iter().any(|h| {
            let h = h.to_ascii_lowercase();
            host == h || host == format!("{h}:443")
        })
}

fn header_str(req: &Request, name: header::HeaderName) -> Option<&str> {
    req.headers().get(name).and_then(|v| v.to_str().ok())
}

/// Middleware cek Host + Origin.
pub async fn guard(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let Some(host) = header_str(&req, header::HOST).map(str::to_owned) else {
        return ApiError::Forbidden("host tidak diizinkan").into_response();
    };
    if !host_allowed(&state, &host) {
        tracing::warn!(%host, "host ditolak");
        return ApiError::Forbidden("host tidak diizinkan").into_response();
    }
    let fwd = req
        .headers()
        .get("x-forwarded-host")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    if let Some(f) = &fwd
        && !host_allowed(&state, f)
    {
        tracing::warn!(host = %f, "x-forwarded-host ditolak");
        return ApiError::Forbidden("host tidak diizinkan").into_response();
    }
    let effective = fwd.unwrap_or(host).to_ascii_lowercase();

    let mutating = !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if mutating && let Some(origin) = header_str(&req, header::ORIGIN) {
        let origin = origin.to_ascii_lowercase();
        let ok = origin == format!("https://{effective}")
            || origin == format!("https://{}", effective.trim_end_matches(":443"))
            || (origin == format!("http://{effective}") && host_allowed_loopback(&effective));
        if !ok {
            tracing::warn!(%origin, "origin ditolak");
            return ApiError::Forbidden("origin tidak diizinkan").into_response();
        }
    }
    next.run(req).await
}

fn host_allowed_loopback(host: &str) -> bool {
    host.starts_with("127.0.0.1:") || host.starts_with("localhost:") || host.starts_with("[::1]:")
}

/// Middleware penambah header keamanan.
pub async fn headers(req: Request, next: Next) -> Response {
    let is_api = req.uri().path().starts_with("/api/");
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    let set = |h: &mut axum::http::HeaderMap, k: &'static str, v: &'static str| {
        h.insert(k, HeaderValue::from_static(v));
    };
    set(h, "content-security-policy", CSP);
    set(h, "x-content-type-options", "nosniff");
    set(h, "x-frame-options", "DENY");
    set(h, "referrer-policy", "no-referrer");
    set(
        h,
        "permissions-policy",
        "camera=(), microphone=(), geolocation=(), payment=()",
    );
    set(h, "cross-origin-opener-policy", "same-origin");
    set(h, "cross-origin-resource-policy", "same-origin");
    set(h, "strict-transport-security", "max-age=31536000");
    if is_api {
        set(h, "cache-control", "no-store");
    }
    res
}

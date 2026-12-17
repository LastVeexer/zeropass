//! Menyajikan antarmuka web (hasil `npm run build` di `web/build`).
//!
//! Build **release**: semua file UI ditanam ke dalam `zeropass.exe`, jadi exe
//! adalah satu-satunya file yang perlu dipasang. Build **debug**: file dibaca
//! langsung dari `web/build` di disk (fitur bawaan `rust-embed`), jadi cukup
//! `npm run build` lalu muat ulang browser.
//!
//! Jika `web/build` belum ada saat kompilasi, exe tetap jadi tetapi hanya API
//! yang tersedia (halaman utama menampilkan pesan).

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

/// File UI yang ditanam.
#[derive(RustEmbed)]
#[folder = "../../web/build"]
#[allow_missing = true]
pub struct Assets;

/// Isi `index.html` (dipakai untuk menghitung hash CSP saat start).
pub fn index_html() -> Option<String> {
    Assets::get("index.html").map(|f| String::from_utf8_lossy(&f.data).into_owned())
}

/// `true` jika UI tersedia.
pub fn available() -> bool {
    Assets::get("index.html").is_some()
}

fn file_response(path: &str, if_none_match: Option<&str>) -> Option<Response> {
    let file = Assets::get(path)?;
    let etag = format!("\"{}\"", crate::util::hex(&file.metadata.sha256_hash()[..16]));
    // File di /_app/immutable/ punya hash di namanya: aman di-cache selamanya.
    let cache =
        if path.starts_with("_app/immutable/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    if if_none_match == Some(etag.as_str()) {
        let mut res = StatusCode::NOT_MODIFIED.into_response();
        res.headers_mut().insert(header::ETAG, HeaderValue::from_str(&etag).ok()?);
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
        return Some(res);
    }
    let mime = file.metadata.mimetype().to_string();
    let mut res = Response::new(Body::from(file.data.into_owned()));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_str(&mime).ok()?);
    h.insert(header::ETAG, HeaderValue::from_str(&etag).ok()?);
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    Some(res)
}

/// Handler fallback untuk semua path selain `/api/*`.
pub async fn serve(uri: Uri, headers: axum::http::HeaderMap) -> Response {
    let inm = headers.get(header::IF_NONE_MATCH).and_then(|v| v.to_str().ok());
    let path = uri.path().trim_start_matches('/');
    if path.split('/').any(|seg| seg == "..") {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if !path.is_empty()
        && let Some(res) = file_response(path, inm)
    {
        return res;
    }
    // Path tanpa ekstensi = rute SPA (/vault, /settings, ...) → index.html.
    let last = path.rsplit('/').next().unwrap_or("");
    if path.is_empty() || !last.contains('.') {
        if let Some(res) = file_response("index.html", inm) {
            return res;
        }
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            "UI ZeroPass tidak ada di build ini. Jalankan `npm run build` di folder web lalu build ulang.",
        )
            .into_response();
    }
    StatusCode::NOT_FOUND.into_response()
}

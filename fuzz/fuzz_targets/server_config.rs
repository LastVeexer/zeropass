//! `config.toml` dan nilai header yang diurai server.
#![no_main]
use axum::http::{HeaderMap, HeaderValue, header};
use libfuzzer_sys::fuzz_target;
use zp_server::config::Config;

fuzz_target!(|data: &[u8]| {
    let Ok(s) = std::str::from_utf8(data) else { return };
    if let Ok(c) = toml::from_str::<Config>(s) {
        let _ = c.validate();
    }
    if let Ok(v) = HeaderValue::from_str(s) {
        let mut h = HeaderMap::new();
        h.insert(header::COOKIE, v);
        let _ = zp_server::auth::read_session_token(&h);
    }
    let _ = zp_server::security::csp_for_index(s);
});

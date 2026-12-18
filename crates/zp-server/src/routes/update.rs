//! Endpoint update (wajib login). Lihat [`crate::update`] dan `docs/UPDATE.md`.

use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use serde::Deserialize;
use serde_json::json;

use crate::auth::{self, Session};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use crate::update::{self, UpdateError};
use crate::util::b64_bytes;
use crate::{backup, db};

async fn summary(state: &AppState) -> ApiResult<serde_json::Value> {
    let cfg = state.config.clone();
    let check = state.update.info().await;
    let (token_set, job, pending) = tokio::task::spawn_blocking(move || {
        (update::token_path(&cfg).exists(), update::job_status(&cfg), update::job_pending(&cfg))
    })
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(json!({
        "current": crate::VERSION,
        "repo": state.config.update.repo,
        "key_id": state.update.key_id(),
        "token_set": token_set,
        "check": check,
        "pending": pending,
        "job": job,
    }))
}

/// `GET /api/update`
pub async fn status(State(state): State<AppState>, _s: Session) -> ApiResult<Json<serde_json::Value>> {
    summary(&state).await.map(Json)
}

/// `POST /api/update/check`: cek GitHub sekarang.
pub async fn check(State(state): State<AppState>, _s: Session) -> ApiResult<Json<serde_json::Value>> {
    state.update.check(&state.config, state.now()).await;
    summary(&state).await.map(Json)
}

/// Body `PUT /api/update/token`.
#[derive(Deserialize)]
pub struct TokenReq {
    /// Token GitHub fine-grained (read-only).
    pub token: String,
}

/// `PUT /api/update/token`: simpan token GitHub (terenkripsi DPAPI).
pub async fn set_token(
    State(state): State<AppState>,
    _s: Session,
    headers: HeaderMap,
    Json(req): Json<TokenReq>,
) -> ApiResult<Json<serde_json::Value>> {
    let token = req.token.trim().to_string();
    if !update::valid_token(&token) {
        return Err(ApiError::BadRequest("format token GitHub tidak valid"));
    }
    let path = update::token_path(&state.config);
    tokio::task::spawn_blocking(move || crate::dpapi::write_secret_file(&path, token.as_bytes()))
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let (now, info) = (state.now(), auth::client_info(&headers));
    state.with_db(move |c| db::audit(c, now, "update_token_set", &info).map_err(ApiError::from)).await?;
    summary(&state).await.map(Json)
}

/// `DELETE /api/update/token`
pub async fn delete_token(
    State(state): State<AppState>,
    _s: Session,
    headers: HeaderMap,
) -> ApiResult<Json<serde_json::Value>> {
    let path = update::token_path(&state.config);
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| ApiError::Internal(e.to_string()))?;
    }
    let (now, info) = (state.now(), auth::client_info(&headers));
    state.with_db(move |c| db::audit(c, now, "update_token_removed", &info).map_err(ApiError::from)).await?;
    summary(&state).await.map(Json)
}

/// Body `POST /api/update/apply`.
#[derive(Deserialize)]
pub struct ApplyReq {
    /// Auth Key dari master password (re-autentikasi).
    #[serde(with = "b64_bytes")]
    pub auth_key: Vec<u8>,
}

/// `POST /api/update/apply`: verifikasi ulang master password, unduh dan
/// siapkan update, lalu serahkan ke `ZeroPass Updater`.
pub async fn apply(
    State(state): State<AppState>,
    _s: Session,
    headers: HeaderMap,
    Json(req): Json<ApplyReq>,
) -> ApiResult<Json<serde_json::Value>> {
    let now = state.now();
    let info = auth::client_info(&headers);
    {
        let info = info.clone();
        state.with_db(move |c| super::account::reauth(c, now, &req.auth_key, &info)).await?;
    }
    let st = state.clone();
    let result = state
        .update
        .stage(&state.config, now, async move |kind: String| {
            let dir = st.config.backup_dir();
            st.with_db(move |c| Ok(backup::create(c, &dir, &kind, now)?.name))
                .await
                .map_err(|e| UpdateError::Msg(format!("backup pra-update gagal: {e}")))
        })
        .await;
    match result {
        Ok(r) => {
            let detail = format!("{} -> {} {info}", r.from_version, r.version);
            state
                .with_db(move |c| db::audit(c, now, "update_requested", &detail).map_err(ApiError::from))
                .await?;
            Ok(Json(json!({ "id": r.id, "version": r.version })))
        }
        Err(e) => {
            tracing::warn!(error = %e, "update tidak bisa disiapkan");
            Err(ApiError::UpdateFailed(e.to_string()))
        }
    }
}

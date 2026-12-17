//! `GET/POST /api/backups`: daftar backup dan "Backup sekarang".
//! Tidak ada endpoint restore: pemulihan sengaja hanya lewat `restore.ps1`.

use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use serde_json::json;

use crate::auth::{self, Session};
use crate::backup;
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Jarak minimum antar backup manual.
const MANUAL_COOLDOWN_MS: i64 = 60_000;

/// `GET /api/backups`
pub async fn list(State(state): State<AppState>, _s: Session) -> ApiResult<Json<serde_json::Value>> {
    let dir = state.config.backup_dir();
    let items = tokio::task::spawn_blocking({
        let dir = dir.clone();
        move || backup::list(&dir)
    })
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;
    Ok(Json(json!({
        "dir": dir.display().to_string(),
        "retention_days": state.config.backup_retention_days,
        "items": items,
    })))
}

/// `POST /api/backups`: buat backup manual sekarang.
pub async fn create(
    State(state): State<AppState>,
    _s: Session,
    headers: HeaderMap,
) -> ApiResult<Json<backup::BackupInfo>> {
    let now = state.now();
    let dir = state.config.backup_dir();
    let info = auth::client_info(&headers);
    state
        .with_db(move |c| {
            if let Some(last) = backup::list(&dir).iter().find(|b| b.kind == "manual")
                && now - last.created_at < MANUAL_COOLDOWN_MS
            {
                return Err(ApiError::TooManyAttempts(
                    (MANUAL_COOLDOWN_MS - (now - last.created_at)) / 1000 + 1,
                ));
            }
            let b = backup::create(c, &dir, "manual", now)?;
            db::audit(c, now, "backup_manual", &info)?;
            Ok(Json(b))
        })
        .await
}

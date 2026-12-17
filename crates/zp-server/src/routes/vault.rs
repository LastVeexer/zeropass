//! Endpoint vault: ambil semua entri terenkripsi, simpan, hapus, pulihkan.
//!
//! Server hanya melihat ID, nomor revisi, dan blob terenkripsi. Konflik
//! penyimpanan (dua perangkat mengubah entri yang sama) dideteksi dengan
//! nomor `revision` (optimistic locking): klien wajib mengirim revisi yang
//! terakhir ia lihat.

use axum::Json;
use axum::extract::{Path, Query, State};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::MAX_ITEM_BLOB;
use crate::auth::Session;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use crate::util::b64_bytes;

/// Satu entri seperti yang dilihat server.
#[derive(Serialize)]
pub struct ItemRow {
    /// UUID.
    pub id: String,
    /// Nomor revisi.
    pub revision: i64,
    /// Ciphertext.
    #[serde(with = "b64_bytes")]
    pub blob: Vec<u8>,
    /// Dibuat (ms).
    pub created_at: i64,
    /// Diubah (ms).
    pub updated_at: i64,
    /// Waktu masuk tempat sampah (ms) atau null.
    pub deleted_at: Option<i64>,
}

/// Jawaban `GET /api/vault`.
#[derive(Serialize)]
pub struct VaultRes {
    /// Vault Key terbungkus master password.
    #[serde(with = "b64_bytes")]
    pub vk_wrapped_master: Vec<u8>,
    /// Semua entri (termasuk yang di tempat sampah).
    pub items: Vec<ItemRow>,
}

/// `GET /api/vault`
pub async fn get_vault(State(state): State<AppState>, _s: Session) -> ApiResult<Json<VaultRes>> {
    state
        .with_db(|c| {
            let vk: Vec<u8> = c.query_row("SELECT vk_wrapped_master FROM account WHERE id = 1", [], |r| r.get(0))?;
            let mut stmt = c.prepare(
                "SELECT id, revision, blob, created_at, updated_at, deleted_at FROM items ORDER BY created_at",
            )?;
            let items = stmt
                .query_map([], |r| {
                    Ok(ItemRow {
                        id: r.get(0)?,
                        revision: r.get(1)?,
                        blob: r.get(2)?,
                        created_at: r.get(3)?,
                        updated_at: r.get(4)?,
                        deleted_at: r.get(5)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(VaultRes { vk_wrapped_master: vk, items })
        })
        .await
        .map(Json)
}

fn normalize_id(id: &str) -> ApiResult<String> {
    zp_crypto::item::validate_item_id(id)
        .map_err(|_| ApiError::BadRequest("ID entri tidak valid"))?;
    Ok(id.to_ascii_lowercase())
}

fn current_revision(c: &Connection, id: &str) -> ApiResult<Option<(i64, Option<i64>)>> {
    Ok(c.query_row(
        "SELECT revision, deleted_at FROM items WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()?)
}

/// Body `PUT /api/items/{id}`.
#[derive(Deserialize)]
pub struct PutItemReq {
    /// Revisi yang terakhir dilihat klien (0 untuk entri baru).
    pub revision: i64,
    /// Ciphertext baru.
    #[serde(with = "b64_bytes")]
    pub blob: Vec<u8>,
}

/// `PUT /api/items/{id}`: buat atau ubah entri.
pub async fn put_item(
    State(state): State<AppState>,
    _s: Session,
    Path(id): Path<String>,
    Json(req): Json<PutItemReq>,
) -> ApiResult<Json<serde_json::Value>> {
    let id = normalize_id(&id)?;
    if req.blob.len() > MAX_ITEM_BLOB {
        return Err(ApiError::TooLarge);
    }
    if req.blob.len() < zp_crypto::aead::OVERHEAD || req.blob[0] != zp_crypto::FORMAT_VERSION {
        return Err(ApiError::BadRequest("blob tidak valid"));
    }
    let now = state.now();
    let rev = state
        .with_db(move |c| {
            let tx = c.transaction()?;
            let new_rev = match current_revision(&tx, &id)? {
                None if req.revision == 0 => {
                    tx.execute(
                        "INSERT INTO items (id, revision, blob, created_at, updated_at) VALUES (?1, 1, ?2, ?3, ?3)",
                        (&id, &req.blob, now),
                    )?;
                    1
                }
                Some((cur, _)) if cur == req.revision => {
                    tx.execute(
                        "UPDATE items SET revision = ?1, blob = ?2, updated_at = ?3 WHERE id = ?4",
                        (cur + 1, &req.blob, now, &id),
                    )?;
                    cur + 1
                }
                _ => return Err(ApiError::Conflict("entri sudah diubah di perangkat lain")),
            };
            tx.commit()?;
            Ok(new_rev)
        })
        .await?;
    Ok(Json(json!({ "revision": rev })))
}

/// Query `DELETE /api/items/{id}`.
#[derive(Deserialize)]
pub struct DeleteQuery {
    /// `true` = hapus permanen (hanya untuk entri yang sudah di tempat sampah).
    #[serde(default)]
    pub permanent: bool,
}

/// `DELETE /api/items/{id}`: pindah ke tempat sampah, atau hapus permanen.
pub async fn delete_item(
    State(state): State<AppState>,
    _s: Session,
    Path(id): Path<String>,
    Query(q): Query<DeleteQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let id = normalize_id(&id)?;
    let now = state.now();
    state
        .with_db(move |c| {
            let (rev, deleted) = current_revision(c, &id)?.ok_or(ApiError::NotFound)?;
            if q.permanent {
                if deleted.is_none() {
                    return Err(ApiError::BadRequest("pindahkan ke tempat sampah dulu"));
                }
                c.execute("DELETE FROM items WHERE id = ?1", [&id])?;
                Ok(Json(json!({ "deleted": true })))
            } else {
                c.execute(
                    "UPDATE items SET deleted_at = ?1, revision = ?2, updated_at = ?1 WHERE id = ?3",
                    (now, rev + 1, &id),
                )?;
                Ok(Json(json!({ "revision": rev + 1 })))
            }
        })
        .await
}

/// `POST /api/items/{id}/restore`: keluarkan dari tempat sampah.
pub async fn restore_item(
    State(state): State<AppState>,
    _s: Session,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let id = normalize_id(&id)?;
    let now = state.now();
    state
        .with_db(move |c| {
            let (rev, _) = current_revision(c, &id)?.ok_or(ApiError::NotFound)?;
            c.execute(
                "UPDATE items SET deleted_at = NULL, revision = ?1, updated_at = ?2 WHERE id = ?3",
                (rev + 1, now, &id),
            )?;
            Ok(Json(json!({ "revision": rev + 1 })))
        })
        .await
}

/// Menghapus permanen entri yang sudah terlalu lama di tempat sampah.
pub fn purge_trash(c: &Connection, now: i64, retention_days: i64) -> ApiResult<usize> {
    Ok(c.execute(
        "DELETE FROM items WHERE deleted_at IS NOT NULL AND deleted_at < ?1",
        [now - retention_days * 86_400_000],
    )?)
}

-- ZeroPass skema awal. Server hanya menyimpan data terenkripsi dan hash.
CREATE TABLE account (
    id                   INTEGER PRIMARY KEY CHECK (id = 1),   -- satu pengguna
    kdf_m_kib            INTEGER NOT NULL,
    kdf_t                INTEGER NOT NULL,
    kdf_p                INTEGER NOT NULL,
    salt                 BLOB    NOT NULL,
    auth_hash            TEXT    NOT NULL,                     -- Argon2id(Auth Key), format PHC
    recovery_auth_hash   TEXT    NOT NULL,                     -- Argon2id(Recovery Auth Key)
    vk_wrapped_master    BLOB    NOT NULL,
    vk_wrapped_recovery  BLOB    NOT NULL,
    totp_secret_enc      BLOB,                                 -- NULL = 2FA mati
    totp_pending_enc     BLOB,                                 -- rahasia yang belum dikonfirmasi
    totp_last_step       INTEGER NOT NULL DEFAULT 0,           -- anti-replay kode TOTP
    created_at           INTEGER NOT NULL,
    updated_at           INTEGER NOT NULL
);

CREATE TABLE items (
    id          TEXT    PRIMARY KEY,                           -- UUID dari browser
    revision    INTEGER NOT NULL,
    blob        BLOB    NOT NULL,                              -- ciphertext ZP1
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL,
    deleted_at  INTEGER                                        -- tempat sampah
);

CREATE TABLE sessions (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    token_hash    BLOB    NOT NULL UNIQUE,                     -- SHA-256(token cookie)
    created_at    INTEGER NOT NULL,
    last_seen_at  INTEGER NOT NULL,
    expires_at    INTEGER NOT NULL,
    user_agent    TEXT    NOT NULL DEFAULT ''
);

CREATE TABLE login_attempts (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    ts       INTEGER NOT NULL,
    success  INTEGER NOT NULL,
    kind     TEXT    NOT NULL                                  -- 'login' | 'recovery' | 'reauth'
);
CREATE INDEX login_attempts_ts ON login_attempts (ts);

CREATE TABLE audit_log (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    ts      INTEGER NOT NULL,
    event   TEXT    NOT NULL,
    detail  TEXT    NOT NULL DEFAULT ''
);

CREATE TABLE settings (
    key    TEXT PRIMARY KEY,
    value  TEXT NOT NULL
);

//! user::service — the server's auth rules (server-only). Reuses `sp::auth`:
//! argon2 password verification and signed, expiring session tokens. No database
//! needed in phase 1 — the session is a sealed token carried in a cookie.

use std::sync::OnceLock;

/// What a sealed session cookie carries. Kept tiny and non-secret (it's signed,
/// not encrypted): just who it belongs to.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Session {
    pub uid: i64,
}

/// Server auth config, read once from the environment. Dev fallbacks let the app
/// run locally; production sets both.
pub struct Config {
    pub secret: Vec<u8>,
    pub password_hash: String,
}

static CONFIG: OnceLock<Config> = OnceLock::new();

pub fn config() -> &'static Config {
    CONFIG.get_or_init(|| {
        let secret = std::env::var("FRMS_PWA_SECRET")
            .unwrap_or_else(|_| {
                eprintln!("warning: FRMS_PWA_SECRET unset — using a dev secret; set it in production");
                "dev-insecure-secret-change-me".to_string()
            })
            .into_bytes();

        let password_hash = std::env::var("FRMS_PWA_PASSWORD_HASH").unwrap_or_else(|_| {
            eprintln!("warning: FRMS_PWA_PASSWORD_HASH unset — dev login password is 'frms'");
            auth::hash_password("frms").expect("hash dev password")
        });

        Config { secret, password_hash }
    })
}

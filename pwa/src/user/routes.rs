//! user::routes — the server's HTTP addresses for this object (server-only).
//!
//! Login verifies the password and sets a signed session cookie; `me` is the
//! gate — it refuses anyone whose cookie doesn't open. Every private route must
//! check the session the same way; hiding a button is never protection (spec §9).

use std::time::Duration;

use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};

use super::service::{self, Session};
use super::{LoginRequest, User};

/// How long a session lasts before the cookie expires and login is needed again.
const SESSION_SECS: u64 = 12 * 3600;

/// This object's slice of the server router, merged in `bin/server.rs`.
pub fn router() -> Router {
    Router::new()
        .route("/api/user/login", post(login))
        .route("/api/user/logout", post(logout))
        .route("/api/user/me", get(me))
}

/// The signed-in user for a request, or `None` if the cookie is missing,
/// malformed or expired. The one place every route checks the session.
pub fn authed(headers: &HeaderMap) -> Option<User> {
    let cfg = service::config();
    let cookies = headers.get(header::COOKIE)?.to_str().ok()?;
    let token = cookies
        .split(';')
        .filter_map(|kv| kv.trim().strip_prefix("session="))
        .next()?;
    let session: Session = auth::open_token(&cfg.secret, token).ok()?;
    // One user for now; every record still stores who it belongs to (spec §9).
    Some(User { id: session.uid, name: "you".to_string() })
}

async fn login(Json(req): Json<LoginRequest>) -> Response {
    let cfg = service::config();
    if !auth::verify_password(&req.password, &cfg.password_hash) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let session = Session { uid: 1 };
    let token = match auth::seal_token(&cfg.secret, &session, Duration::from_secs(SESSION_SECS)) {
        Ok(t) => t,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    // HttpOnly so page code can't read it; SameSite=Strict. `Secure` is added
    // once HAProxy terminates TLS for the public host (omitted for localhost).
    let cookie = format!("session={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={SESSION_SECS}");
    (StatusCode::OK, set_cookie(cookie), Json(User { id: 1, name: "you".to_string() })).into_response()
}

async fn logout() -> Response {
    let cookie = "session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0".to_string();
    (StatusCode::OK, set_cookie(cookie)).into_response()
}

async fn me(headers: HeaderMap) -> Response {
    match authed(&headers) {
        Some(user) => Json(user).into_response(),
        None => StatusCode::UNAUTHORIZED.into_response(),
    }
}

fn set_cookie(value: String) -> HeaderMap {
    let mut headers = HeaderMap::new();
    if let Ok(v) = value.parse() {
        headers.insert(header::SET_COOKIE, v);
    }
    headers
}

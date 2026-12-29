//! user::api — the app's calls to the server (app-only). The phone talks only to
//! the PWA server; the session lives in an HttpOnly cookie the browser attaches
//! automatically, so these calls never touch the token themselves.

use gloo_net::http::Request;

use super::{LoginRequest, User};

/// Who the current session belongs to. `Err` means not signed in (or the request
/// failed) — the caller shows the login screen.
pub async fn me() -> Result<User, String> {
    let resp = Request::get("/api/user/me").send().await.map_err(|e| e.to_string())?;
    if resp.ok() {
        resp.json::<User>().await.map_err(|e| e.to_string())
    } else {
        Err(format!("not signed in ({})", resp.status()))
    }
}

/// Exchange a password for a session cookie. On success the server returns the
/// signed-in user.
pub async fn login(password: String) -> Result<User, String> {
    let resp = Request::post("/api/user/login")
        .json(&LoginRequest { password })
        .map_err(|e| e.to_string())?
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.ok() {
        resp.json::<User>().await.map_err(|e| e.to_string())
    } else {
        Err("Wrong password".to_string())
    }
}

/// Clear the session cookie on the server.
pub async fn logout() -> Result<(), String> {
    Request::post("/api/user/logout").send().await.map_err(|e| e.to_string())?;
    Ok(())
}

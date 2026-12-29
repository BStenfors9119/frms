//! user — login, passkeys, devices, sessions.
//!
//! `mod.rs` holds the shared data and names what other folders may use. The app-
//! and server-only files are feature-gated here so each program compiles with
//! only its half: the phone never sees the password check or the signing secret.

#[cfg(feature = "app")]
pub mod api;
#[cfg(feature = "app")]
pub mod pres;
#[cfg(feature = "server")]
pub mod routes;
#[cfg(feature = "server")]
pub mod service;

/// A person who can sign in. Shared by both programs, so the app and server can
/// never disagree about its shape.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct User {
    pub id: i64,
    pub name: String,
}

/// The login form's payload. Phase 1 is a password; passkeys add their own
/// fields later.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct LoginRequest {
    pub password: String,
}

//! frms PWA — shared crate for both programs.
//!
//! One `src/` builds two binaries through Cargo features: `app` (WebAssembly,
//! bundled by Trunk) and `server` (native Axum). Each domain object owns a
//! folder, and its `mod.rs` marks which files belong to the app and which to the
//! server, so server code, SQL and secrets never cross into the phone build.

pub mod user;

// App-only domain folders (Leptos/WebAssembly); the server never compiles these.
#[cfg(feature = "app")]
pub mod layout;
#[cfg(feature = "app")]
pub mod shared;

//! server — the PWA's backend entry point (native, feature = "server").
//!
//! The phone talks only to this server; it holds the `sp::agent` token and the
//! database, and serves the app's files. Phase 1: Axum with the `user` routes,
//! plus the Trunk-built `dist/` served as static files with an SPA fallback, so
//! one process delivers both the app and its API.

use axum::Router;
use frms_pwa::user;
use tower_http::services::{ServeDir, ServeFile};

#[tokio::main]
async fn main() {
    // Static app files from Trunk's dist/. Unknown paths fall back to index.html
    // so client-side routes (e.g. /jobs) still load the app, not a 404.
    let app_files =
        ServeDir::new("dist").not_found_service(ServeFile::new("dist/index.html"));

    let app = Router::new()
        .merge(user::routes::router())
        .fallback_service(app_files);

    let addr = "127.0.0.1:8096";
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind frms-pwa server");
    println!("frms-pwa server listening on http://{addr}");
    axum::serve(listener, app).await.expect("serve");
}

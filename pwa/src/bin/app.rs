//! app — the phone app's entry point (WebAssembly, feature = "app").
//!
//! Trunk builds this to WebAssembly and loads it from `index.html`. On start it
//! asks the server who it is: not signed in → the login screen; signed in → the
//! app shell. It also registers the service worker (from Rust, so no extra
//! JavaScript file is needed).

use leptos::prelude::*;
use leptos::mount::mount_to_body;
use leptos::task::spawn_local;

use frms_pwa::shared::AuthState;
use frms_pwa::{layout, user};

fn main() {
    console_error_panic_hook::set_once();
    register_service_worker();
    mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    let auth = RwSignal::new(AuthState::Loading);

    // Ask the server who we are. The session cookie (if any) rides along.
    spawn_local(async move {
        let next = match user::api::me().await {
            Ok(user) => AuthState::In(user),
            Err(_) => AuthState::Out,
        };
        auth.set(next);
    });

    view! {
        {move || match auth.get() {
            AuthState::Loading => view! { <div class="app-splash">"frms"</div> }.into_any(),
            AuthState::Out => view! { <user::pres::Login auth=auth /> }.into_any(),
            AuthState::In(user) => view! { <layout::Shell me=user auth=auth /> }.into_any(),
        }}
    }
}

/// Register the one allowed JavaScript file so the app installs and opens
/// offline. Fire-and-forget: the browser owns the returned promise.
fn register_service_worker() {
    if let Some(window) = web_sys::window() {
        let _ = window.navigator().service_worker().register("/service-worker.js");
    }
}

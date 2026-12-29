//! layout — the page frame: header, the signed-in shell, and the bottom toolbar
//! (app side). Screens for each tab arrive in their own object folders later.

use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::shared::AuthState;
use crate::user::{self, User};

/// The signed-in app: header, a scrolling body, and the six-tab bottom toolbar.
/// Phase 1 shows the Now screen's empty state; the other tabs are placeholders.
#[component]
pub fn Shell(me: User, auth: RwSignal<AuthState>) -> impl IntoView {
    let name = me.name.clone();

    let sign_out = move |_| {
        spawn_local(async move {
            let _ = user::api::logout().await;
            auth.set(AuthState::Out);
        });
    };

    let tabs = ["Now", "Jobs", "Agents", "Talk", "Notes", "Settings"];

    view! {
        <div class="app-shell">
            <header class="app-header">
                <span class="app-title">"frms"</span>
                <button class="app-signout" on:click=sign_out>"Sign out"</button>
            </header>

            <main class="app-main">
                <p class="app-greeting">{format!("Hi, {name}")}</p>
                <div class="app-empty">
                    <p class="app-empty-title">"Nothing waiting on you"</p>
                    <p class="app-empty-sub">"Running jobs will show up here."</p>
                </div>
            </main>

            <nav class="nav">
                {tabs.into_iter().enumerate().map(|(i, t)| {
                    let cls = if i == 0 { "nav-btn nav-active" } else { "nav-btn" };
                    view! {
                        <button class=cls>
                            <span class="nav-dot"></span>
                            <span class="nav-label">{t}</span>
                        </button>
                    }
                }).collect_view()}
            </nav>
        </div>
    }
}

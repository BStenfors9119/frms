//! user::pres — the user object's screens (app-only). Phase 1: the login card.

use leptos::prelude::*;
use leptos::task::spawn_local;

use super::api;
use crate::shared::AuthState;

/// The sign-in screen. On success it writes the signed-in user into `auth`,
/// which swaps the root over to the app shell.
#[component]
pub fn Login(auth: RwSignal<AuthState>) -> impl IntoView {
    let password = RwSignal::new(String::new());
    let error = RwSignal::new(Option::<String>::None);
    let busy = RwSignal::new(false);

    let submit = move || {
        if busy.get() {
            return;
        }
        busy.set(true);
        error.set(None);
        let pw = password.get();
        spawn_local(async move {
            match api::login(pw).await {
                Ok(user) => auth.set(AuthState::In(user)),
                Err(e) => {
                    error.set(Some(e));
                    busy.set(false);
                }
            }
        });
    };

    view! {
        <main class="user-login">
            <div class="user-login-card">
                <h1 class="user-login-title">"frms"</h1>
                <p class="user-login-sub">"Sign in to your agents"</p>
                <input
                    class="user-login-input"
                    type="password"
                    placeholder="Password"
                    autocomplete="current-password"
                    prop:value=move || password.get()
                    on:input=move |ev| password.set(event_target_value(&ev))
                    on:keydown=move |ev| if ev.key() == "Enter" { submit() }
                />
                {move || error.get().map(|e| view! { <p class="user-login-error">{e}</p> })}
                <button
                    class="btn btn-primary"
                    on:click=move |_| submit()
                    prop:disabled=move || busy.get()
                >
                    {move || if busy.get() { "Signing in…" } else { "Sign in" }}
                </button>
            </div>
        </main>
    }
}

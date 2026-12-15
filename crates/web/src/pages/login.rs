use crate::api::{api_get, api_post};
use crate::state::AppContext;
use cbt_shared::auth::{LoginRequest, SchoolSettingSummary, SessionBootstrap};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn LoginPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let navigate = use_navigate();

    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let loading = RwSignal::new(false);
    let err_msg = RwSignal::new(Option::<String>::None);
    let school = RwSignal::new(Option::<SchoolSettingSummary>::None);

    Effect::new(move |_| {
        spawn_local(async move {
            if let Ok(res) = api_get::<SchoolSettingSummary>("/api/v1/auth/public-info").await {
                if res.success {
                    school.set(res.data);
                }
            }
        });
    });

    let on_submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        err_msg.set(None);
        loading.set(true);
        let req = LoginRequest {
            username: username.get(),
            password: password.get(),
        };
        let nav = navigate.clone();
        spawn_local(async move {
            match api_post::<_, SessionBootstrap>("/api/v1/auth/login", &req, None).await {
                Ok(resp) if resp.success => {
                    if let Some(boot) = resp.data {
                        ctx.cbt_mode.set(boot.default_cbt_mode);
                        ctx.session.set(Some(boot));
                        ctx.auth_loaded.set(true);
                        nav("/dashboard", Default::default());
                    }
                }
                Ok(resp) => err_msg.set(Some(resp.message)),
                Err(e) => err_msg.set(Some(e)),
            }
            loading.set(false);
        });
    };

    view! {
        <div class="login-wrap">
            <div class="login-card">
                <div class="login-brand">
                    <h1>{move || school.get().map(|s| s.sekolah).unwrap_or_else(|| "CBT Rust".to_string())}</h1>
                    <p>{move || school.get().map(|s| s.nama_aplikasi).unwrap_or_else(|| "Sistem Ujian Berbasis Komputer (100% Rust)".to_string())}</p>
                </div>

                {move || err_msg.get().map(|m| view! { <div class="alert alert-error">{m}</div> })}

                <form on:submit=on_submit>
                    <div class="form-group">
                        <label>"Username"</label>
                        <input
                            class="input"
                            type="text"
                            placeholder="Masukkan username"
                            required
                            prop:value=move || username.get()
                            on:input=move |ev| username.set(event_target_value(&ev))
                        />
                    </div>
                    <div class="form-group">
                        <label>"Password"</label>
                        <input
                            class="input"
                            type="password"
                            placeholder="Masukkan password"
                            required
                            prop:value=move || password.get()
                            on:input=move |ev| password.set(event_target_value(&ev))
                        />
                    </div>
                    <button class="btn btn-primary" style="width:100%;" type="submit" disabled=move || loading.get()>
                        {move || if loading.get() { "Memverifikasi..." } else { "Masuk" }}
                    </button>
                </form>
            </div>
        </div>
    }
}

use crate::api::{api_get, api_post, encode_q};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::api::PaginatedResponse;
use cbt_shared::auth::{
    AdminUserRow, BulkToggleActiveResponse, ChangePasswordRequest, CreateAdminRequest,
    EditAdminInfoRequest, GuruUserRow, ResetUserLoginRequest, SiswaUserRow, ToggleActiveRequest,
};
use cbt_shared::master::{DataKelasPayload, KelasItem};
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn UserAdminPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let rows = RwSignal::new(Vec::<AdminUserRow>::new());
    let flash = RwSignal::new(Option::<(bool, String)>::None);
    let busy = RwSignal::new(false);

    // Modal: Tambah Admin
    let show_create = RwSignal::new(false);
    let c_user = RwSignal::new(String::new());
    let c_first = RwSignal::new(String::new());
    let c_last = RwSignal::new(String::new());
    let c_email = RwSignal::new(String::new());
    let c_pass = RwSignal::new(String::new());

    // Modal: Edit Info Admin
    let edit_target = RwSignal::new(Option::<u32>::None);
    let e_first = RwSignal::new(String::new());
    let e_last = RwSignal::new(String::new());
    let e_email = RwSignal::new(String::new());

    // Modal: Reset Login/Password Admin
    let reset_target = RwSignal::new(Option::<(u32, String)>::None);
    let r_user = RwSignal::new(String::new());
    let r_pass = RwSignal::new(String::new());

    // Modal: Ganti Password Saya
    let show_chpass = RwSignal::new(false);
    let cp_old = RwSignal::new(String::new());
    let cp_new = RwSignal::new(String::new());
    let cp_conf = RwSignal::new(String::new());

    let reload = move || {
        spawn_local(async move {
            if let Ok(r) = api_get::<Vec<AdminUserRow>>("/api/v1/users/admin").await {
                if r.success {
                    rows.set(r.data.unwrap_or_default());
                }
            }
        });
    };
    Effect::new(move |_| reload());

    let on_create = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let csrf = ctx.csrf_token();
        let req = CreateAdminRequest {
            username: c_user.get(),
            first_name: c_first.get(),
            last_name: Some(c_last.get()),
            email: Some(c_email.get()),
            password: c_pass.get(),
        };
        busy.set(true);
        spawn_local(async move {
            match api_post::<_, u32>("/api/v1/users/admin", &req, csrf.as_deref()).await {
                Ok(r) => {
                    flash.set(Some((r.success, r.message)));
                    if r.success {
                        show_create.set(false);
                        c_user.set(String::new());
                        c_first.set(String::new());
                        c_last.set(String::new());
                        c_email.set(String::new());
                        c_pass.set(String::new());
                        reload();
                    }
                }
                Err(e) => flash.set(Some((false, e))),
            }
            busy.set(false);
        });
    };

    let on_edit_info = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(uid) = edit_target.get() else { return };
        let csrf = ctx.csrf_token();
        let req = EditAdminInfoRequest {
            first_name: e_first.get(),
            last_name: Some(e_last.get()),
            email: Some(e_email.get()),
        };
        busy.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/users/admin/{uid}/edit");
            match api_post::<_, ()>(&url, &req, csrf.as_deref()).await {
                Ok(r) => {
                    flash.set(Some((r.success, r.message)));
                    if r.success {
                        edit_target.set(None);
                        reload();
                    }
                }
                Err(e) => flash.set(Some((false, e))),
            }
            busy.set(false);
        });
    };

    let on_reset_admin = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some((uid, _)) = reset_target.get() else { return };
        let csrf = ctx.csrf_token();
        let req = ResetUserLoginRequest {
            username: Some(r_user.get()),
            password: r_pass.get(),
        };
        busy.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/users/admin/{uid}/reset-password");
            match api_post::<_, String>(&url, &req, csrf.as_deref()).await {
                Ok(r) => {
                    flash.set(Some((r.success, r.message)));
                    if r.success {
                        reset_target.set(None);
                        r_pass.set(String::new());
                        reload();
                    }
                }
                Err(e) => flash.set(Some((false, e))),
            }
            busy.set(false);
        });
    };

    let on_change_my_pass = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let csrf = ctx.csrf_token();
        let req = ChangePasswordRequest {
            old_password: cp_old.get(),
            new_password: cp_new.get(),
            confirm_password: cp_conf.get(),
        };
        busy.set(true);
        spawn_local(async move {
            match api_post::<_, ()>("/api/v1/auth/change-password", &req, csrf.as_deref()).await {
                Ok(r) => {
                    flash.set(Some((r.success, r.message)));
                    if r.success {
                        show_chpass.set(false);
                        cp_old.set(String::new());
                        cp_new.set(String::new());
                        cp_conf.set(String::new());
                    }
                }
                Err(e) => flash.set(Some((false, e))),
            }
            busy.set(false);
        });
    };

    let my_uid = move || ctx.session.get().map(|s| s.user.user_id).unwrap_or(0);

    view! {
        <div class="page-head">
            <div>
                <h2>"User Management — Administrator"</h2>
                <p class="muted">"Kelola akun administrator, tambah admin baru, perbarui profil, dan reset kata sandi."</p>
            </div>
            <div style="display:flex; gap:0.5rem; flex-wrap:wrap;">
                <button class="btn btn-outline" on:click=move |_| {
                    cp_old.set(String::new());
                    cp_new.set(String::new());
                    cp_conf.set(String::new());
                    show_chpass.set(true);
                }>"Ganti Password Saya"</button>
                <button class="btn btn-primary" on:click=move |_| {
                    c_user.set(String::new());
                    c_first.set(String::new());
                    c_last.set(String::new());
                    c_email.set(String::new());
                    c_pass.set(String::new());
                    show_create.set(true);
                }>"+ Tambah Admin"</button>
            </div>
        </div>

        {move || flash.get().map(|(ok, msg)| view! {
            <div class=if ok { "alert alert-ok" } else { "alert alert-error" }>{msg}</div>
        })}

        <div class="card">
            <div class="card-header">
                <span>"Daftar Administrator"</span>
                <span class="badge badge-blue">{move || format!("{} Admin", rows.get().len())}</span>
            </div>
            <div class="card-body">
                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th>"ID"</th>
                                <th>"Username"</th>
                                <th>"Nama Lengkap"</th>
                                <th>"Email"</th>
                                <th>"Status"</th>
                                <th class="th-aksi">"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || rows.get().into_iter().map(|u| {
                                let id = u.id;
                                let next_active = !u.active;
                                let is_self = id == my_uid();
                                let uname_clone = u.username.clone();
                                let first_clone = u.first_name.clone();
                                let last_clone = u.last_name.clone();
                                let email_clone = u.email.clone().unwrap_or_default();
                                let nama = format!("{} {}", u.first_name, u.last_name).trim().to_string();
                                view! {
                                    <tr>
                                        <td>{u.id}</td>
                                        <td>
                                            <strong>{u.username}</strong>
                                            {if is_self {
                                                view! { <span class="badge badge-blue" style="margin-left:0.35rem;">"Anda"</span> }.into_any()
                                            } else {
                                                view! { <span></span> }.into_any()
                                            }}
                                        </td>
                                        <td>{nama}</td>
                                        <td class="muted">{u.email.unwrap_or_else(|| "-".into())}</td>
                                        <td>
                                            <span class=if u.active { "badge badge-green" } else { "badge badge-gray" }>
                                                {if u.active { "Aktif" } else { "Nonaktif" }}
                                            </span>
                                        </td>
                                        <td class="td-aksi">
                                            <div class="aksi-row">
                                                <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                    e_first.set(first_clone.clone());
                                                    e_last.set(last_clone.clone());
                                                    e_email.set(email_clone.clone());
                                                    edit_target.set(Some(id));
                                                }>"Edit"</button>
                                                <button class="btn btn-sm btn-info aksi-btn" on:click=move |_| {
                                                    r_user.set(uname_clone.clone());
                                                    r_pass.set(String::new());
                                                    reset_target.set(Some((id, uname_clone.clone())));
                                                }>"Reset Pass"</button>
                                                <button
                                                    class=if next_active { "btn btn-sm btn-success aksi-btn" } else { "btn btn-sm btn-warning aksi-btn" }
                                                    disabled={is_self && !next_active}
                                                    on:click=move |_| {
                                                        let csrf = ctx.csrf_token();
                                                        let req = ToggleActiveRequest { active: next_active, id_kelas: None };
                                                        spawn_local(async move {
                                                            let url = format!("/api/v1/users/admin/{id}/toggle");
                                                            match api_post::<_, ()>(&url, &req, csrf.as_deref()).await {
                                                                Ok(r) => {
                                                                    flash.set(Some((r.success, r.message)));
                                                                    reload();
                                                                }
                                                                Err(e) => flash.set(Some((false, e))),
                                                            }
                                                        });
                                                    }
                                                >
                                                    {if next_active { "Aktifkan" } else { "Nonaktifkan" }}
                                                </button>
                                            </div>
                                        </td>
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
            </div>
        </div>

        // Modal: Tambah Admin
        <Show when=move || show_create.get()>
            <div class="modal-overlay" on:click=move |ev| {
                if ev.target() == ev.current_target() {
                    show_create.set(false);
                }
            }>
                <div class="modal-box" style="max-width:480px;">
                    <div class="modal-head">
                        <h3>"Tambah Administrator Baru"</h3>
                        <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                            ev.stop_propagation();
                            show_create.set(false);
                        }>"×"</button>
                    </div>
                    <form on:submit=on_create class="modal-body" style="display:grid; gap:0.75rem;">
                        {move || flash.get().and_then(|(ok, m)| (!ok).then(|| view! {
                            <div class="alert alert-error" style="margin:0; font-size:0.82rem;">{m}</div>
                        }))}
                        <div>
                            <label class="label">"Username *"</label>
                            <input class="input" required prop:value=move || c_user.get() on:input=move |ev| c_user.set(event_target_value(&ev)) />
                        </div>
                        <div style="display:grid; grid-template-columns:1fr 1fr; gap:0.65rem;">
                            <div>
                                <label class="label">"Nama Depan *"</label>
                                <input class="input" required prop:value=move || c_first.get() on:input=move |ev| c_first.set(event_target_value(&ev)) />
                            </div>
                            <div>
                                <label class="label">"Nama Belakang"</label>
                                <input class="input" prop:value=move || c_last.get() on:input=move |ev| c_last.set(event_target_value(&ev)) />
                            </div>
                        </div>
                        <div>
                            <label class="label">"Email"</label>
                            <input class="input" type="email" prop:value=move || c_email.get() on:input=move |ev| c_email.set(event_target_value(&ev)) />
                        </div>
                        <div>
                            <label class="label">"Password Awal (min. 6 karakter) *"</label>
                            <input class="input" type="password" required minlength="6" prop:value=move || c_pass.get() on:input=move |ev| c_pass.set(event_target_value(&ev)) />
                        </div>
                        <div style="display:flex; justify-content:flex-end; gap:0.5rem; margin-top:0.25rem;">
                            <button type="button" class="btn btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                show_create.set(false);
                            }>"Batal"</button>
                            <button type="submit" class="btn btn-primary" disabled=move || busy.get()>"Simpan Admin"</button>
                        </div>
                    </form>
                </div>
            </div>
        </Show>

        // Modal: Edit Info Admin
        <Show when=move || edit_target.get().is_some()>
            <div class="modal-overlay" on:click=move |ev| {
                if ev.target() == ev.current_target() {
                    edit_target.set(None);
                }
            }>
                <div class="modal-box" style="max-width:460px;">
                    <div class="modal-head">
                        <h3>"Edit Informasi Administrator"</h3>
                        <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                            ev.stop_propagation();
                            edit_target.set(None);
                        }>"×"</button>
                    </div>
                    <form on:submit=on_edit_info class="modal-body" style="display:grid; gap:0.75rem;">
                        {move || flash.get().and_then(|(ok, m)| (!ok).then(|| view! {
                            <div class="alert alert-error" style="margin:0; font-size:0.82rem;">{m}</div>
                        }))}
                        <div>
                            <label class="label">"Nama Depan *"</label>
                            <input class="input" required prop:value=move || e_first.get() on:input=move |ev| e_first.set(event_target_value(&ev)) />
                        </div>
                        <div>
                            <label class="label">"Nama Belakang"</label>
                            <input class="input" prop:value=move || e_last.get() on:input=move |ev| e_last.set(event_target_value(&ev)) />
                        </div>
                        <div>
                            <label class="label">"Email"</label>
                            <input class="input" type="email" prop:value=move || e_email.get() on:input=move |ev| e_email.set(event_target_value(&ev)) />
                        </div>
                        <div style="display:flex; justify-content:flex-end; gap:0.5rem;">
                            <button type="button" class="btn btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                edit_target.set(None);
                            }>"Batal"</button>
                            <button type="submit" class="btn btn-primary" disabled=move || busy.get()>"Simpan Perubahan"</button>
                        </div>
                    </form>
                </div>
            </div>
        </Show>

        // Modal: Reset Login/Password Admin
        <Show when=move || reset_target.get().is_some()>
            <div class="modal-overlay" on:click=move |ev| {
                if ev.target() == ev.current_target() {
                    reset_target.set(None);
                }
            }>
                <div class="modal-box" style="max-width:440px;">
                    <div class="modal-head">
                        <h3>{move || format!("Reset Password — {}", reset_target.get().map(|(_, u)| u).unwrap_or_default())}</h3>
                        <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                            ev.stop_propagation();
                            reset_target.set(None);
                        }>"×"</button>
                    </div>
                    <form on:submit=on_reset_admin class="modal-body" style="display:grid; gap:0.75rem;">
                        {move || flash.get().and_then(|(ok, m)| (!ok).then(|| view! {
                            <div class="alert alert-error" style="margin:0; font-size:0.82rem;">{m}</div>
                        }))}
                        <div>
                            <label class="label">"Username"</label>
                            <input class="input" required prop:value=move || r_user.get() on:input=move |ev| r_user.set(event_target_value(&ev)) />
                        </div>
                        <div>
                            <label class="label">"Password Baru (min. 4 karakter) *"</label>
                            <input class="input" type="password" required minlength="4" prop:value=move || r_pass.get() on:input=move |ev| r_pass.set(event_target_value(&ev)) />
                        </div>
                        <div style="display:flex; justify-content:flex-end; gap:0.5rem;">
                            <button type="button" class="btn btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                reset_target.set(None);
                            }>"Batal"</button>
                            <button type="submit" class="btn btn-primary" disabled=move || busy.get()>"Simpan Password Baru"</button>
                        </div>
                    </form>
                </div>
            </div>
        </Show>

        // Modal: Ganti Password Saya
        <Show when=move || show_chpass.get()>
            <div class="modal-overlay" on:click=move |ev| {
                if ev.target() == ev.current_target() {
                    show_chpass.set(false);
                }
            }>
                <div class="modal-box" style="max-width:440px;">
                    <div class="modal-head">
                        <h3>"Ganti Password Akun Saya"</h3>
                        <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                            ev.stop_propagation();
                            show_chpass.set(false);
                        }>"×"</button>
                    </div>
                    <form on:submit=on_change_my_pass class="modal-body" style="display:grid; gap:0.75rem;">
                        {move || flash.get().and_then(|(ok, m)| (!ok).then(|| view! {
                            <div class="alert alert-error" style="margin:0; font-size:0.82rem;">{m}</div>
                        }))}
                        <div>
                            <label class="label">"Password Lama *"</label>
                            <input class="input" type="password" required prop:value=move || cp_old.get() on:input=move |ev| cp_old.set(event_target_value(&ev)) />
                        </div>
                        <div>
                            <label class="label">"Password Baru (min. 6 karakter) *"</label>
                            <input class="input" type="password" required minlength="6" prop:value=move || cp_new.get() on:input=move |ev| cp_new.set(event_target_value(&ev)) />
                        </div>
                        <div>
                            <label class="label">"Konfirmasi Password Baru *"</label>
                            <input class="input" type="password" required minlength="6" prop:value=move || cp_conf.get() on:input=move |ev| cp_conf.set(event_target_value(&ev)) />
                        </div>
                        <div style="display:flex; justify-content:flex-end; gap:0.5rem;">
                            <button type="button" class="btn btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                show_chpass.set(false);
                            }>"Batal"</button>
                            <button type="submit" class="btn btn-primary" disabled=move || busy.get()>"Ubah Password"</button>
                        </div>
                    </form>
                </div>
            </div>
        </Show>
    }
}

#[component]
pub fn UserGuruPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let rows = RwSignal::new(Vec::<GuruUserRow>::new());
    let search = RwSignal::new(String::new());
    let flash = RwSignal::new(Option::<(bool, String)>::None);
    let busy = RwSignal::new(false);

    // Modal: Reset Login/Pass Guru
    let reset_target = RwSignal::new(Option::<(i32, String)>::None);
    let r_user = RwSignal::new(String::new());
    let r_pass = RwSignal::new(String::new());

    // Modal: Konfirmasi Bulk Aktifkan / Nonaktifkan
    let confirm_bulk = RwSignal::new(Option::<bool>::None);

    let reload = move || {
        spawn_local(async move {
            if let Ok(r) = api_get::<Vec<GuruUserRow>>("/api/v1/users/guru").await {
                if r.success {
                    rows.set(r.data.unwrap_or_default());
                }
            }
        });
    };
    Effect::new(move |_| reload());

    let filtered = move || {
        let q = search.get().trim().to_ascii_lowercase();
        let all = rows.get();
        if q.is_empty() {
            all
        } else {
            all.into_iter()
                .filter(|g| {
                    g.nama_guru.to_ascii_lowercase().contains(&q)
                        || g.nip.to_ascii_lowercase().contains(&q)
                        || g.username
                            .as_deref()
                            .unwrap_or("")
                            .to_ascii_lowercase()
                            .contains(&q)
                })
                .collect()
        }
    };

    let on_reset_guru = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some((id_guru, _)) = reset_target.get() else { return };
        let csrf = ctx.csrf_token();
        let req = ResetUserLoginRequest {
            username: Some(r_user.get()),
            password: r_pass.get(),
        };
        busy.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/users/guru/{id_guru}/reset-password");
            match api_post::<_, String>(&url, &req, csrf.as_deref()).await {
                Ok(r) => {
                    flash.set(Some((r.success, r.message)));
                    if r.success {
                        reset_target.set(None);
                        r_pass.set(String::new());
                        reload();
                    }
                }
                Err(e) => flash.set(Some((false, e))),
            }
            busy.set(false);
        });
    };

    let run_bulk = move |activate: bool| {
        let csrf = ctx.csrf_token();
        let req = ToggleActiveRequest {
            active: activate,
            id_kelas: None,
        };
        busy.set(true);
        confirm_bulk.set(None);
        spawn_local(async move {
            match api_post::<_, BulkToggleActiveResponse>(
                "/api/v1/users/guru/bulk-toggle",
                &req,
                csrf.as_deref(),
            )
            .await
            {
                Ok(r) => {
                    flash.set(Some((r.success, r.message)));
                    reload();
                }
                Err(e) => flash.set(Some((false, e))),
            }
            busy.set(false);
        });
    };

    view! {
        <div class="page-head">
            <div>
                <h2>"User Management — Guru"</h2>
                <p class="muted">"Aktifkan/nonaktifkan akun login guru secara satuan maupun massal, serta reset username & password."</p>
            </div>
            <div style="display:flex; gap:0.5rem; flex-wrap:wrap;">
                <button class="btn btn-success" disabled=move || busy.get() on:click=move |_| confirm_bulk.set(Some(true))>
                    "Aktifkan Semua"
                </button>
                <button class="btn btn-warning" disabled=move || busy.get() on:click=move |_| confirm_bulk.set(Some(false))>
                    "Nonaktifkan Semua"
                </button>
            </div>
        </div>

        {move || flash.get().map(|(ok, msg)| view! {
            <div class=if ok { "alert alert-ok" } else { "alert alert-error" }>{msg}</div>
        })}

        <div class="card">
            <div class="card-header" style="gap:0.75rem; flex-wrap:wrap;">
                <div style="display:flex; align-items:center; gap:0.5rem; flex-wrap:wrap;">
                    <span>"Daftar Akun Guru"</span>
                    {move || {
                        let list = rows.get();
                        let aktif = list.iter().filter(|g| g.active).count();
                        let total = list.len();
                        view! {
                            <span class="badge badge-green">{format!("{aktif} Aktif")}</span>
                            <span class="badge badge-gray">{format!("{} Nonaktif", total.saturating_sub(aktif))}</span>
                        }
                    }}
                </div>
                <input
                    class="input"
                    style="max-width:280px;"
                    placeholder="Cari nama guru / NIP / username..."
                    prop:value=move || search.get()
                    on:input=move |ev| search.set(event_target_value(&ev))
                />
            </div>
            <div class="card-body">
                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th>"NIP"</th>
                                <th>"Nama Guru"</th>
                                <th>"Username"</th>
                                <th>"Status Akun"</th>
                                <th class="th-aksi">"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || filtered().into_iter().map(|g| {
                                let id_guru = g.id_guru;
                                let next_active = !g.active;
                                let nama_clone = g.nama_guru.clone();
                                let uname_clone = g.username.clone().unwrap_or_else(|| g.nip.clone());
                                let attempts = g.login_attempts;
                                view! {
                                    <tr>
                                        <td>{g.nip}</td>
                                        <td><strong>{g.nama_guru}</strong></td>
                                        <td>
                                            {g.username.unwrap_or_else(|| "-".into())}
                                            {if attempts > 0 {
                                                view! { <span class="badge badge-red" style="margin-left:0.35rem;">{format!("{attempts} gagal")}</span> }.into_any()
                                            } else {
                                                view! { <span></span> }.into_any()
                                            }}
                                        </td>
                                        <td>
                                            <span class=if g.active { "badge badge-green" } else { "badge badge-gray" }>
                                                {if g.active { "Aktif" } else { "Nonaktif" }}
                                            </span>
                                        </td>
                                        <td class="td-aksi">
                                            <div class="aksi-row">
                                                <button
                                                    class=if next_active { "btn btn-sm btn-success aksi-btn" } else { "btn btn-sm btn-warning aksi-btn" }
                                                    disabled=move || busy.get()
                                                    on:click=move |_| {
                                                        let csrf = ctx.csrf_token();
                                                        let req = ToggleActiveRequest { active: next_active, id_kelas: None };
                                                        busy.set(true);
                                                        spawn_local(async move {
                                                            let url = format!("/api/v1/users/guru/{id_guru}/toggle");
                                                            match api_post::<_, ()>(&url, &req, csrf.as_deref()).await {
                                                                Ok(r) => {
                                                                    flash.set(Some((r.success, r.message)));
                                                                    reload();
                                                                }
                                                                Err(e) => flash.set(Some((false, e))),
                                                            }
                                                            busy.set(false);
                                                        });
                                                    }
                                                >
                                                    {if next_active { "Aktifkan" } else { "Nonaktifkan" }}
                                                </button>
                                                <button class="btn btn-sm btn-info aksi-btn" on:click=move |_| {
                                                    r_user.set(uname_clone.clone());
                                                    r_pass.set(String::new());
                                                    reset_target.set(Some((id_guru, nama_clone.clone())));
                                                }>"Reset Pass"</button>
                                                {if attempts > 0 {
                                                    view! {
                                                        <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                            let csrf = ctx.csrf_token();
                                                            spawn_local(async move {
                                                                let url = format!("/api/v1/users/guru/{id_guru}/reset-login");
                                                                match api_post::<_, u64>(&url, &serde_json::json!({}), csrf.as_deref()).await {
                                                                    Ok(r) => {
                                                                        flash.set(Some((r.success, r.message)));
                                                                        reload();
                                                                    }
                                                                    Err(e) => flash.set(Some((false, e))),
                                                                }
                                                            });
                                                        }>"Reset Login"</button>
                                                    }.into_any()
                                                } else {
                                                    view! { <span></span> }.into_any()
                                                }}
                                            </div>
                                        </td>
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
            </div>
        </div>

        // Modal: Reset Login/Password Guru
        <Show when=move || reset_target.get().is_some()>
            <div class="modal-overlay" on:click=move |ev| {
                if ev.target() == ev.current_target() {
                    reset_target.set(None);
                }
            }>
                <div class="modal-box" style="max-width:450px;">
                    <div class="modal-head">
                        <h3>{move || format!("Reset Login Guru — {}", reset_target.get().map(|(_, n)| n).unwrap_or_default())}</h3>
                        <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                            ev.stop_propagation();
                            reset_target.set(None);
                        }>"×"</button>
                    </div>
                    <form on:submit=on_reset_guru class="modal-body" style="display:grid; gap:0.75rem;">
                        {move || flash.get().and_then(|(ok, m)| (!ok).then(|| view! {
                            <div class="alert alert-error" style="margin:0; font-size:0.82rem;">{m}</div>
                        }))}
                        <div>
                            <label class="label">"Username Login *"</label>
                            <input class="input" required prop:value=move || r_user.get() on:input=move |ev| r_user.set(event_target_value(&ev)) />
                        </div>
                        <div>
                            <label class="label">"Password Baru (min. 4 karakter) *"</label>
                            <input class="input" type="text" required minlength="4" placeholder="Ketik password baru..." prop:value=move || r_pass.get() on:input=move |ev| r_pass.set(event_target_value(&ev)) />
                        </div>
                        <div style="display:flex; justify-content:flex-end; gap:0.5rem;">
                            <button type="button" class="btn btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                reset_target.set(None);
                            }>"Batal"</button>
                            <button type="submit" class="btn btn-primary" disabled=move || busy.get()>"Simpan"</button>
                        </div>
                    </form>
                </div>
            </div>
        </Show>

        // Modal: Konfirmasi Bulk Guru
        <Show when=move || confirm_bulk.get().is_some()>
            <div class="modal-overlay" on:click=move |ev| {
                if ev.target() == ev.current_target() {
                    confirm_bulk.set(None);
                }
            }>
                <div class="modal-box" style="max-width:430px;">
                    <div class="modal-head">
                        <h3>{move || if confirm_bulk.get() == Some(true) { "Aktifkan Semua Akun Guru?" } else { "Nonaktifkan Semua Akun Guru?" }}</h3>
                        <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                            ev.stop_propagation();
                            confirm_bulk.set(None);
                        }>"×"</button>
                    </div>
                    <div class="modal-body" style="display:grid; gap:0.85rem;">
                        <p class="muted">
                            {move || if confirm_bulk.get() == Some(true) {
                                "Seluruh guru akan diaktifkan akun loginnya. Guru yang belum memiliki akun di tabel users akan dibuatkan otomatis."
                            } else {
                                "Seluruh akun login guru akan dinonaktifkan sementara hingga diaktifkan kembali."
                            }}
                        </p>
                        <div style="display:flex; justify-content:flex-end; gap:0.5rem;">
                            <button type="button" class="btn btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                confirm_bulk.set(None);
                            }>"Batal"</button>
                            <button
                                type="button"
                                class=move || if confirm_bulk.get() == Some(true) { "btn btn-success" } else { "btn btn-warning" }
                                on:click=move |ev| {
                                    ev.stop_propagation();
                                    if let Some(act) = confirm_bulk.get() {
                                        run_bulk(act);
                                    }
                                }
                            >
                                "Ya, Lanjutkan"
                            </button>
                        </div>
                    </div>
                </div>
            </div>
        </Show>
    }
}

#[component]
pub fn UserSiswaPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let page = RwSignal::new(1u32);
    let search = RwSignal::new(String::new());
    let kelas_filter = RwSignal::new(String::from("0"));
    let status_filter = RwSignal::new(String::from("1"));
    let active_filter = RwSignal::new(String::from("all"));
    let kelas_list = RwSignal::new(Vec::<KelasItem>::new());
    let data = RwSignal::new(Option::<PaginatedResponse<SiswaUserRow>>::None);
    let flash = RwSignal::new(Option::<(bool, String)>::None);
    let busy = RwSignal::new(false);
    let reload_tick = RwSignal::new(0u32);

    // Modal: Reset Login/Password Siswa
    let reset_target = RwSignal::new(Option::<(i32, String)>::None);
    let r_user = RwSignal::new(String::new());
    let r_pass = RwSignal::new(String::new());

    // Modal: Konfirmasi Bulk Siswa
    let confirm_bulk = RwSignal::new(Option::<bool>::None);

    // Load kelas list once for SearchSelect
    Effect::new(move |_| {
        spawn_local(async move {
            if let Ok(r) = api_get::<DataKelasPayload>("/api/v1/master/kelas").await {
                if let Some(d) = r.data {
                    kelas_list.set(d.kelas_list);
                }
            }
        });
    });

    Effect::new(move |_| {
        let p = page.get();
        let q = encode_q(&search.get());
        let kls = kelas_filter.get();
        let st = status_filter.get();
        let act = active_filter.get();
        let _tick = reload_tick.get();
        spawn_local(async move {
            let mut url = format!("/api/v1/users/siswa?page={p}&per_page=25&q={q}");
            if kls != "0" && !kls.is_empty() {
                url.push_str(&format!("&id_kelas={kls}"));
            }
            if st != "0" && !st.is_empty() {
                url.push_str(&format!("&status_induk={st}"));
            }
            if act == "1" || act == "0" {
                url.push_str(&format!("&active={act}"));
            }
            if let Ok(r) = api_get::<PaginatedResponse<SiswaUserRow>>(&url).await {
                if r.success {
                    data.set(r.data);
                }
            }
        });
    });

    let kelas_opts = Signal::derive(move || {
        let mut opts = vec![SelectOption::new("0", "Semua Kelas")];
        for k in kelas_list.get() {
            opts.push(SelectOption::new(k.id_kelas.to_string(), k.nama_kelas));
        }
        opts
    });

    let status_opts = Signal::derive(move || {
        vec![
            SelectOption::new("1", "Siswa Aktif"),
            SelectOption::new("0", "Semua Status Induk"),
            SelectOption::new("2", "Alumni / Lulus"),
            SelectOption::new("3", "Pindah"),
            SelectOption::new("4", "Keluar"),
        ]
    });

    let active_opts = Signal::derive(move || {
        vec![
            SelectOption::new("all", "Semua Status Akun"),
            SelectOption::new("1", "Akun Aktif"),
            SelectOption::new("0", "Akun Tidak Aktif"),
        ]
    });

    let on_reset_siswa = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some((id_siswa, _)) = reset_target.get() else { return };
        let csrf = ctx.csrf_token();
        let req = ResetUserLoginRequest {
            username: Some(r_user.get()),
            password: r_pass.get(),
        };
        busy.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/users/siswa/{id_siswa}/reset-password");
            match api_post::<_, String>(&url, &req, csrf.as_deref()).await {
                Ok(r) => {
                    flash.set(Some((r.success, r.message)));
                    if r.success {
                        reset_target.set(None);
                        r_pass.set(String::new());
                        reload_tick.update(|t| *t += 1);
                    }
                }
                Err(e) => flash.set(Some((false, e))),
            }
            busy.set(false);
        });
    };

    let run_bulk = move |activate: bool| {
        let csrf = ctx.csrf_token();
        let kls_id = kelas_filter.get().parse::<i32>().ok().filter(|&x| x > 0);
        let req = ToggleActiveRequest {
            active: activate,
            id_kelas: kls_id,
        };
        busy.set(true);
        confirm_bulk.set(None);
        spawn_local(async move {
            match api_post::<_, BulkToggleActiveResponse>(
                "/api/v1/users/siswa/bulk-toggle",
                &req,
                csrf.as_deref(),
            )
            .await
            {
                Ok(r) => {
                    flash.set(Some((r.success, r.message)));
                    reload_tick.update(|t| *t += 1);
                }
                Err(e) => flash.set(Some((false, e))),
            }
            busy.set(false);
        });
    };

    view! {
        <div class="page-head">
            <div>
                <h2>"User Management — Siswa"</h2>
                <p class="muted">"Kelola aktivasi akun peserta didik, reset percobaan login saat ujian, dan ubah kredensial login."</p>
            </div>
            <div style="display:flex; gap:0.5rem; flex-wrap:wrap;">
                <button class="btn btn-success" disabled=move || busy.get() on:click=move |_| confirm_bulk.set(Some(true))>
                    "Aktifkan Semua"
                </button>
                <button class="btn btn-warning" disabled=move || busy.get() on:click=move |_| confirm_bulk.set(Some(false))>
                    "Nonaktifkan Semua"
                </button>
            </div>
        </div>

        {move || flash.get().map(|(ok, msg)| view! {
            <div class=if ok { "alert alert-ok" } else { "alert alert-error" }>{msg}</div>
        })}

        <div class="card">
            <div class="card-header" style="gap:0.65rem; flex-wrap:wrap;">
                <span>"Daftar Akun Siswa"</span>
                <div style="display:flex; gap:0.5rem; flex-wrap:wrap; align-items:center;">
                    <div style="min-width:170px;">
                        <SearchSelect
                            options=kelas_opts
                            value=Signal::derive(move || kelas_filter.get())
                            on_change=Callback::new(move |v: String| {
                                kelas_filter.set(v);
                                page.set(1);
                            })
                            placeholder="Semua Kelas"
                        />
                    </div>
                    <div style="min-width:155px;">
                        <SearchSelect
                            options=status_opts
                            value=Signal::derive(move || status_filter.get())
                            on_change=Callback::new(move |v: String| {
                                status_filter.set(v);
                                page.set(1);
                            })
                            placeholder="Status Induk"
                        />
                    </div>
                    <div style="min-width:170px;">
                        <SearchSelect
                            options=active_opts
                            value=Signal::derive(move || active_filter.get())
                            on_change=Callback::new(move |v: String| {
                                active_filter.set(v);
                                page.set(1);
                            })
                            placeholder="Status Akun"
                        />
                    </div>
                    <input
                        class="input"
                        style="width:230px;"
                        placeholder="Cari nama / NIS / username..."
                        prop:value=move || search.get()
                        on:input=move |ev| {
                            search.set(event_target_value(&ev));
                            page.set(1);
                        }
                    />
                </div>
            </div>
            <div class="card-body">
                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th>"NIS"</th>
                                <th>"Nama Siswa"</th>
                                <th>"Kelas"</th>
                                <th>"Username"</th>
                                <th>"Status"</th>
                                <th class="th-aksi">"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || data.get().map(|d| {
                                if d.items.is_empty() {
                                    return view! {
                                        <tr>
                                            <td colspan="6" style="text-align:center; color:var(--muted); padding:1.25rem;">
                                                "Tidak ada akun siswa yang sesuai dengan filter."
                                            </td>
                                        </tr>
                                    }.into_any();
                                }
                                d.items.into_iter().map(|s| {
                                    let id_siswa = s.id_siswa;
                                    let next_active = !s.active;
                                    let nama_clone = s.nama.clone();
                                    let uname_clone = s.username.clone();
                                    let is_alumni = s.status_induk != 1;
                                    let attempts = s.login_attempts;
                                    view! {
                                        <tr>
                                            <td>{s.nis}</td>
                                            <td>
                                                <strong>{s.nama}</strong>
                                                {if is_alumni {
                                                    view! { <span class="badge badge-gray" style="margin-left:0.35rem;">"Alumni/Nonaktif"</span> }.into_any()
                                                } else {
                                                    view! { <span></span> }.into_any()
                                                }}
                                            </td>
                                            <td>{s.nama_kelas.unwrap_or_else(|| "-".into())}</td>
                                            <td>
                                                {s.username}
                                                {if attempts > 0 {
                                                    view! { <span class="badge badge-red" style="margin-left:0.35rem;">{format!("{attempts} gagal")}</span> }.into_any()
                                                } else {
                                                    view! { <span></span> }.into_any()
                                                }}
                                            </td>
                                            <td>
                                                <span class=if s.active { "badge badge-green" } else { "badge badge-gray" }>
                                                    {if s.active { "Aktif" } else { "Nonaktif" }}
                                                </span>
                                            </td>
                                            <td class="td-aksi">
                                                <div class="aksi-row">
                                                    <button
                                                        class=if next_active { "btn btn-sm btn-success aksi-btn" } else { "btn btn-sm btn-warning aksi-btn" }
                                                        disabled={busy.get() || (is_alumni && next_active)}
                                                        on:click=move |_| {
                                                            let csrf = ctx.csrf_token();
                                                            let req = ToggleActiveRequest { active: next_active, id_kelas: None };
                                                            busy.set(true);
                                                            spawn_local(async move {
                                                                let url = format!("/api/v1/users/siswa/{id_siswa}/toggle");
                                                                match api_post::<_, ()>(&url, &req, csrf.as_deref()).await {
                                                                    Ok(r) => {
                                                                        flash.set(Some((r.success, r.message)));
                                                                        reload_tick.update(|t| *t += 1);
                                                                    }
                                                                    Err(e) => flash.set(Some((false, e))),
                                                                }
                                                                busy.set(false);
                                                            });
                                                        }
                                                    >
                                                        {if next_active { "Aktifkan" } else { "Nonaktifkan" }}
                                                    </button>
                                                    <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                        let csrf = ctx.csrf_token();
                                                        spawn_local(async move {
                                                            let url = format!("/api/v1/users/siswa/{id_siswa}/reset-login");
                                                            match api_post::<_, u64>(&url, &serde_json::json!({}), csrf.as_deref()).await {
                                                                Ok(r) => {
                                                                    flash.set(Some((r.success, r.message)));
                                                                    reload_tick.update(|t| *t += 1);
                                                                }
                                                                Err(e) => flash.set(Some((false, e))),
                                                            }
                                                        });
                                                    }>"Reset Login"</button>
                                                    <button class="btn btn-sm btn-info aksi-btn" on:click=move |_| {
                                                        r_user.set(uname_clone.clone());
                                                        r_pass.set(String::new());
                                                        reset_target.set(Some((id_siswa, nama_clone.clone())));
                                                    }>"Reset Pass"</button>
                                                </div>
                                            </td>
                                        </tr>
                                    }
                                }).collect_view().into_any()
                            })}
                        </tbody>
                    </table>
                </div>
                {move || data.get().map(|d| view! {
                    <div style="display:flex; justify-content:space-between; align-items:center; margin-top:0.85rem; font-size:0.84rem;">
                        <span>{format!("Halaman {} dari {} (Total {} siswa)", d.page, d.total_pages, d.total)}</span>
                        <div style="display:flex; gap:0.5rem;">
                            <button class="btn btn-sm btn-outline" disabled={move || page.get() <= 1} on:click=move |_| page.update(|p| *p = p.saturating_sub(1).max(1))>"Sebelumnya"</button>
                            <button class="btn btn-sm btn-outline" disabled={move || page.get() >= d.total_pages} on:click=move |_| page.update(|p| *p += 1)>"Berikutnya"</button>
                        </div>
                    </div>
                })}
            </div>
        </div>

        // Modal: Reset Login/Password Siswa
        <Show when=move || reset_target.get().is_some()>
            <div class="modal-overlay" on:click=move |ev| {
                if ev.target() == ev.current_target() {
                    reset_target.set(None);
                }
            }>
                <div class="modal-box" style="max-width:450px;">
                    <div class="modal-head">
                        <h3>{move || format!("Reset Login Siswa — {}", reset_target.get().map(|(_, n)| n).unwrap_or_default())}</h3>
                        <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                            ev.stop_propagation();
                            reset_target.set(None);
                        }>"×"</button>
                    </div>
                    <form on:submit=on_reset_siswa class="modal-body" style="display:grid; gap:0.75rem;">
                        {move || flash.get().and_then(|(ok, m)| (!ok).then(|| view! {
                            <div class="alert alert-error" style="margin:0; font-size:0.82rem;">{m}</div>
                        }))}
                        <div>
                            <label class="label">"Username Login *"</label>
                            <input class="input" required prop:value=move || r_user.get() on:input=move |ev| r_user.set(event_target_value(&ev)) />
                        </div>
                        <div>
                            <label class="label">"Password Baru (min. 4 karakter) *"</label>
                            <input class="input" type="text" required minlength="4" placeholder="Ketik password baru..." prop:value=move || r_pass.get() on:input=move |ev| r_pass.set(event_target_value(&ev)) />
                        </div>
                        <div style="display:flex; justify-content:flex-end; gap:0.5rem;">
                            <button type="button" class="btn btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                reset_target.set(None);
                            }>"Batal"</button>
                            <button type="submit" class="btn btn-primary" disabled=move || busy.get()>"Simpan"</button>
                        </div>
                    </form>
                </div>
            </div>
        </Show>

        // Modal: Konfirmasi Bulk Siswa
        <Show when=move || confirm_bulk.get().is_some()>
            <div class="modal-overlay" on:click=move |ev| {
                if ev.target() == ev.current_target() {
                    confirm_bulk.set(None);
                }
            }>
                <div class="modal-box" style="max-width:440px;">
                    <div class="modal-head">
                        <h3>{move || if confirm_bulk.get() == Some(true) { "Aktifkan Akun Siswa Aktif?" } else { "Nonaktifkan Akun Siswa Aktif?" }}</h3>
                        <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                            ev.stop_propagation();
                            confirm_bulk.set(None);
                        }>"×"</button>
                    </div>
                    <div class="modal-body" style="display:grid; gap:0.85rem;">
                        <p class="muted">
                            {move || {
                                let scope = if kelas_filter.get() == "0" {
                                    "seluruh siswa aktif (alumni tidak akan diubah)"
                                } else {
                                    "seluruh siswa aktif pada kelas terpilih"
                                };
                                if confirm_bulk.get() == Some(true) {
                                    format!("Aksi ini akan mengaktifkan akun login untuk {scope} dan membuatkan akun bagi yang belum punya.")
                                } else {
                                    format!("Aksi ini akan menonaktifkan akun login sementara untuk {scope}.")
                                }
                            }}
                        </p>
                        <div style="display:flex; justify-content:flex-end; gap:0.5rem;">
                            <button type="button" class="btn btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                confirm_bulk.set(None);
                            }>"Batal"</button>
                            <button
                                type="button"
                                class=move || if confirm_bulk.get() == Some(true) { "btn btn-success" } else { "btn btn-warning" }
                                on:click=move |ev| {
                                    ev.stop_propagation();
                                    if let Some(act) = confirm_bulk.get() {
                                        run_bulk(act);
                                    }
                                }
                            >
                                "Ya, Lanjutkan"
                            </button>
                        </div>
                    </div>
                </div>
            </div>
        </Show>
    }
}

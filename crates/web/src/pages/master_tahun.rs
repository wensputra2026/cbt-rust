use crate::api::{api_delete, api_get, api_post, api_post_empty};
use crate::state::AppContext;
use cbt_shared::auth::SessionBootstrap;
use cbt_shared::master::{DataTahunPayload, SaveTahunRequest};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn MasterTahunPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<DataTahunPayload>::None);
    let new_tahun = RwSignal::new(String::new());
    let flash = RwSignal::new(Option::<(bool, String)>::None);

    let reload = move || {
        spawn_local(async move {
            if let Ok(res) = api_get::<DataTahunPayload>("/api/v1/master/tahun").await {
                if res.success {
                    payload.set(res.data);
                }
            }
        });
    };

    Effect::new(move |_| reload());

    let on_add = move |ev: SubmitEvent| {
        ev.prevent_default();
        let req = SaveTahunRequest {
            tahun: new_tahun.get(),
        };
        let csrf = ctx.csrf_token();
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/master/tahun", &req, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    new_tahun.set(String::new());
                    flash.set(Some((true, res.message)));
                    reload();
                }
                Ok(res) => flash.set(Some((false, res.message))),
                Err(e) => flash.set(Some((false, e))),
            }
        });
    };

    view! {
        <h2 style="margin-bottom:1rem;">"Tahun Pelajaran & Semester"</h2>
        {move || flash.get().map(|(ok, msg)| {
            let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
            view! { <div class=cls>{msg}</div> }
        })}

        <div class="grid-2">
            <div class="card">
                <div class="card-header blue">"Tahun Pelajaran"</div>
                <div class="card-body">
                    <form on:submit=on_add style="display:flex; gap:0.5rem; margin-bottom:1rem;">
                        <input
                            class="input"
                            type="text"
                            placeholder="Contoh: 2027/2028"
                            required
                            prop:value=move || new_tahun.get()
                            on:input=move |ev| new_tahun.set(event_target_value(&ev))
                        />
                        <button class="btn btn-primary" type="submit">"+ Tambah"</button>
                    </form>
                    <div class="table-wrap">
                        <table class="tbl">
                            <thead><tr><th>"Tahun Pelajaran"</th><th>"Rombel"</th><th>"Status"</th><th>"Aksi"</th></tr></thead>
                            <tbody>
                                {move || payload.get().map(|p| {
                                    p.tahun_list.into_iter().map(|t| {
                                        let id = t.id_tp;
                                        let is_active = t.active;
                                        view! {
                                            <tr>
                                                <td><strong>{t.tahun}</strong></td>
                                                <td>{t.jumlah_kelas}</td>
                                                <td>
                                                    {if is_active {
                                                        view! { <span class="badge badge-green">"AKTIF"</span> }.into_any()
                                                    } else {
                                                        view! {
                                                            <button class="btn btn-sm btn-outline" on:click=move |_| {
                                                                let csrf = ctx.csrf_token();
                                                                spawn_local(async move {
                                                                    let url = format!("/api/v1/master/tahun/{id}/activate");
                                                                    if let Ok(r) = api_post_empty::<()>(&url, csrf.as_deref()).await {
                                                                        let ok = r.success;
                                                                        flash.set(Some((ok, r.message)));
                                                                        reload();
                                                                        if ok {
                                                                            if let Ok(me) = api_get::<SessionBootstrap>("/api/v1/auth/me").await {
                                                                                if let Some(boot) = me.data { ctx.session.set(Some(boot)); }
                                                                            }
                                                                        }
                                                                    }
                                                                });
                                                            }>"AKTIFKAN"</button>
                                                        }.into_any()
                                                    }}
                                                </td>
                                                <td>
                                                    {(!is_active).then(|| view! {
                                                        <button class="btn btn-sm btn-danger" on:click=move |_| {
                                                            let csrf = ctx.csrf_token();
                                                            spawn_local(async move {
                                                                let url = format!("/api/v1/master/tahun/{id}");
                                                                if let Ok(r) = api_delete::<()>(&url, csrf.as_deref()).await {
                                                                    flash.set(Some((r.success, r.message)));
                                                                    reload();
                                                                }
                                                            });
                                                        }>"Hapus"</button>
                                                    })}
                                                </td>
                                            </tr>
                                        }
                                    }).collect_view()
                                })}
                            </tbody>
                        </table>
                    </div>
                </div>
            </div>

            <div class="card">
                <div class="card-header purple">"Semester"</div>
                <div class="card-body">
                    <div class="table-wrap">
                        <table class="tbl">
                            <thead><tr><th>"Semester"</th><th>"Nama"</th><th>"Status"</th></tr></thead>
                            <tbody>
                                {move || payload.get().map(|p| {
                                    p.semester_list.into_iter().map(|s| {
                                        let id = s.id_smt;
                                        let is_active = s.active;
                                        view! {
                                            <tr>
                                                <td><strong>{s.smt}</strong></td>
                                                <td>{s.nama_smt}</td>
                                                <td>
                                                    {if is_active {
                                                        view! { <span class="badge badge-green">"AKTIF"</span> }.into_any()
                                                    } else {
                                                        view! {
                                                            <button class="btn btn-sm btn-outline" on:click=move |_| {
                                                                let csrf = ctx.csrf_token();
                                                                spawn_local(async move {
                                                                    let url = format!("/api/v1/master/semester/{id}/activate");
                                                                    if let Ok(r) = api_post_empty::<()>(&url, csrf.as_deref()).await {
                                                                        let ok = r.success;
                                                                        flash.set(Some((ok, r.message)));
                                                                        reload();
                                                                        if ok {
                                                                            if let Ok(me) = api_get::<SessionBootstrap>("/api/v1/auth/me").await {
                                                                                if let Some(boot) = me.data { ctx.session.set(Some(boot)); }
                                                                            }
                                                                        }
                                                                    }
                                                                });
                                                            }>"AKTIFKAN"</button>
                                                        }.into_any()
                                                    }}
                                                </td>
                                            </tr>
                                        }
                                    }).collect_view()
                                })}
                            </tbody>
                        </table>
                    </div>
                </div>
            </div>
        </div>
    }
}

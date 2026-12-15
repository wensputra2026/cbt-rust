use crate::api::{api_get, api_post};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::cbt_setup::{
    CbtJenisItem, CbtRuangItem, CbtSesiItem, SaveCbtJenisRequest, SaveCbtRuangRequest,
    SaveCbtSesiRequest, SaveTokenRequest,
};
use cbt_shared::dashboard::TokenInfo;
use cbt_shared::master::BulkIdsRequest;
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn CbtJenisPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let items = RwSignal::new(Vec::<CbtJenisItem>::new());
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    let edit_id = RwSignal::new(Option::<i32>::None);
    let nama = RwSignal::new(String::new());
    let kode = RwSignal::new(String::new());

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            match api_get::<Vec<CbtJenisItem>>("/api/v1/cbt/jenis").await {
                Ok(res) if res.success => items.set(res.data.unwrap_or_default()),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let on_save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let csrf = ctx.csrf_token();
        let req = SaveCbtJenisRequest {
            id_jenis: edit_id.get(),
            nama_jenis: nama.get(),
            kode_jenis: kode.get(),
        };
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/cbt/jenis", &req, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    msg.set(Some((true, res.message)));
                    edit_id.set(None);
                    nama.set(String::new());
                    kode.set(String::new());
                    reload.update(|n| *n += 1);
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Jenis Ujian CBT"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <form on:submit=on_save class="form-grid" style="margin-bottom:1.25rem; align-items:end;">
                    <div class="form-group" style="margin:0;">
                        <label>"Nama Jenis Ujian"</label>
                        <input class="input" placeholder="Sumatif Akhir Semester" prop:value=move || nama.get() on:input=move |ev| nama.set(event_target_value(&ev)) required />
                    </div>
                    <div class="form-group" style="margin:0;">
                        <label>"Kode Jenis"</label>
                        <input class="input" placeholder="SAS" prop:value=move || kode.get() on:input=move |ev| kode.set(event_target_value(&ev)) required />
                    </div>
                    <div style="display:flex; gap:0.45rem;">
                        <button class="btn btn-primary" type="submit">
                            {move || if edit_id.get().is_some() { "Update Jenis" } else { "+ Tambah Jenis" }}
                        </button>
                        {move || edit_id.get().is_some().then(|| view! {
                            <button class="btn btn-outline" type="button" on:click=move |_| {
                                edit_id.set(None);
                                nama.set(String::new());
                                kode.set(String::new());
                            }>"Batal"</button>
                        })}
                    </div>
                </form>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th style="width:55px;">"No"</th>
                                <th>"Kode"</th>
                                <th>"Nama Jenis Ujian"</th>
                                <th style="width:160px;">"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || items.get().into_iter().enumerate().map(|(i, j)| {
                                let je = j.clone();
                                let del_id = j.id_jenis;
                                view! {
                                    <tr>
                                        <td>{i + 1}</td>
                                        <td><span class="badge badge-blue">{j.kode_jenis}</span></td>
                                        <td><strong>{j.nama_jenis}</strong></td>
                                        <td class="td-aksi">
                                            <div class="aksi-row">
                                                <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                    edit_id.set(Some(je.id_jenis));
                                                    nama.set(je.nama_jenis.clone());
                                                    kode.set(je.kode_jenis.clone());
                                                }>"Edit"</button>
                                                <button class="btn btn-sm btn-danger aksi-btn" on:click=move |_| {
                                                    let csrf = ctx.csrf_token();
                                                    let body = BulkIdsRequest { ids: vec![del_id] };
                                                    spawn_local(async move {
                                                        match api_post::<_, u64>("/api/v1/cbt/jenis/bulk-delete", &body, csrf.as_deref()).await {
                                                            Ok(res) => {
                                                                msg.set(Some((res.success, res.message)));
                                                                if res.success { reload.update(|n| *n += 1); }
                                                            }
                                                            Err(e) => msg.set(Some((false, e))),
                                                        }
                                                    });
                                                }>"Hapus"</button>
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
    }
}

#[component]
pub fn CbtSesiPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let items = RwSignal::new(Vec::<CbtSesiItem>::new());
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    let edit_id = RwSignal::new(Option::<i32>::None);
    let nama = RwSignal::new(String::new());
    let kode = RwSignal::new(String::new());
    let mulai = RwSignal::new("07:30:00".to_string());
    let akhir = RwSignal::new("09:30:00".to_string());
    let istirahat = RwSignal::new(0i32);
    let aktif = RwSignal::new(1i32);

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            match api_get::<Vec<CbtSesiItem>>("/api/v1/cbt/sesi").await {
                Ok(res) if res.success => items.set(res.data.unwrap_or_default()),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let on_save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let csrf = ctx.csrf_token();
        let req = SaveCbtSesiRequest {
            id_sesi: edit_id.get(),
            nama_sesi: nama.get(),
            kode_sesi: kode.get(),
            waktu_mulai: mulai.get(),
            waktu_akhir: akhir.get(),
            istirahat: Some(istirahat.get()),
            aktif: Some(aktif.get()),
        };
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/cbt/sesi", &req, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    msg.set(Some((true, res.message)));
                    edit_id.set(None);
                    nama.set(String::new());
                    kode.set(String::new());
                    reload.update(|n| *n += 1);
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Sesi Ujian"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <form on:submit=on_save class="form-grid" style="margin-bottom:1.25rem; align-items:end;">
                    <div class="form-group" style="margin:0;">
                        <label>"Nama Sesi"</label>
                        <input class="input" placeholder="Sesi 1" prop:value=move || nama.get() on:input=move |ev| nama.set(event_target_value(&ev)) required />
                    </div>
                    <div class="form-group" style="margin:0;">
                        <label>"Kode Sesi"</label>
                        <input class="input" placeholder="S1" prop:value=move || kode.get() on:input=move |ev| kode.set(event_target_value(&ev)) required />
                    </div>
                    <div class="form-group" style="margin:0;">
                        <label>"Waktu Mulai (HH:MM:SS)"</label>
                        <input class="input" prop:value=move || mulai.get() on:input=move |ev| mulai.set(event_target_value(&ev)) required />
                    </div>
                    <div class="form-group" style="margin:0;">
                        <label>"Waktu Akhir (HH:MM:SS)"</label>
                        <input class="input" prop:value=move || akhir.get() on:input=move |ev| akhir.set(event_target_value(&ev)) required />
                    </div>
                    <div class="form-group" style="margin:0;">
                        <label>"Status"</label>
                        <SearchSelect
                            options=Signal::derive(|| vec![
                                SelectOption::new("1", "Aktif"),
                                SelectOption::new("0", "Nonaktif"),
                            ])
                            value=Signal::derive(move || aktif.get().to_string())
                            on_change=Callback::new(move |v: String| aktif.set(v.parse().unwrap_or(1)))
                            placeholder="Pilih Status"
                        />
                    </div>
                    <div style="display:flex; gap:0.45rem;">
                        <button class="btn btn-primary" type="submit">
                            {move || if edit_id.get().is_some() { "Update Sesi" } else { "+ Tambah Sesi" }}
                        </button>
                        {move || edit_id.get().is_some().then(|| view! {
                            <button class="btn btn-outline" type="button" on:click=move |_| {
                                edit_id.set(None);
                                nama.set(String::new());
                                kode.set(String::new());
                            }>"Batal"</button>
                        })}
                    </div>
                </form>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th>"No"</th>
                                <th>"Kode"</th>
                                <th>"Nama Sesi"</th>
                                <th>"Waktu"</th>
                                <th>"Status"</th>
                                <th style="width:160px;">"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || items.get().into_iter().enumerate().map(|(i, s)| {
                                let se = s.clone();
                                let del_id = s.id_sesi;
                                view! {
                                    <tr>
                                        <td>{i + 1}</td>
                                        <td><span class="badge badge-blue">{s.kode_sesi}</span></td>
                                        <td><strong>{s.nama_sesi}</strong></td>
                                        <td>{format!("{} - {}", s.waktu_mulai, s.waktu_akhir)}</td>
                                        <td>
                                            {if s.aktif == 1 {
                                                view! { <span class="badge badge-green">"Aktif"</span> }.into_any()
                                            } else {
                                                view! { <span class="badge badge-gray">"Nonaktif"</span> }.into_any()
                                            }}
                                        </td>
                                        <td class="td-aksi">
                                            <div class="aksi-row">
                                                <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                    edit_id.set(Some(se.id_sesi));
                                                    nama.set(se.nama_sesi.clone());
                                                    kode.set(se.kode_sesi.clone());
                                                    mulai.set(se.waktu_mulai.clone());
                                                    akhir.set(se.waktu_akhir.clone());
                                                    istirahat.set(se.istirahat);
                                                    aktif.set(se.aktif);
                                                }>"Edit"</button>
                                                <button class="btn btn-sm btn-danger aksi-btn" on:click=move |_| {
                                                    let csrf = ctx.csrf_token();
                                                    let body = BulkIdsRequest { ids: vec![del_id] };
                                                    spawn_local(async move {
                                                        match api_post::<_, u64>("/api/v1/cbt/sesi/bulk-delete", &body, csrf.as_deref()).await {
                                                            Ok(res) => {
                                                                msg.set(Some((res.success, res.message)));
                                                                if res.success { reload.update(|n| *n += 1); }
                                                            }
                                                            Err(e) => msg.set(Some((false, e))),
                                                        }
                                                    });
                                                }>"Hapus"</button>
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
    }
}

#[component]
pub fn CbtRuangPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let items = RwSignal::new(Vec::<CbtRuangItem>::new());
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    let edit_id = RwSignal::new(Option::<i32>::None);
    let nama = RwSignal::new(String::new());
    let kode = RwSignal::new(String::new());

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            match api_get::<Vec<CbtRuangItem>>("/api/v1/cbt/ruang").await {
                Ok(res) if res.success => items.set(res.data.unwrap_or_default()),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let on_save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let csrf = ctx.csrf_token();
        let req = SaveCbtRuangRequest {
            id_ruang: edit_id.get(),
            nama_ruang: nama.get(),
            kode_ruang: kode.get(),
        };
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/cbt/ruang", &req, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    msg.set(Some((true, res.message)));
                    edit_id.set(None);
                    nama.set(String::new());
                    kode.set(String::new());
                    reload.update(|n| *n += 1);
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Ruang Ujian"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <form on:submit=on_save class="form-grid" style="margin-bottom:1.25rem; align-items:end;">
                    <div class="form-group" style="margin:0;">
                        <label>"Nama Ruang"</label>
                        <input class="input" placeholder="Labkom 1" prop:value=move || nama.get() on:input=move |ev| nama.set(event_target_value(&ev)) required />
                    </div>
                    <div class="form-group" style="margin:0;">
                        <label>"Kode Ruang"</label>
                        <input class="input" placeholder="LAB1" prop:value=move || kode.get() on:input=move |ev| kode.set(event_target_value(&ev)) required />
                    </div>
                    <div style="display:flex; gap:0.45rem;">
                        <button class="btn btn-primary" type="submit">
                            {move || if edit_id.get().is_some() { "Update Ruang" } else { "+ Tambah Ruang" }}
                        </button>
                        {move || edit_id.get().is_some().then(|| view! {
                            <button class="btn btn-outline" type="button" on:click=move |_| {
                                edit_id.set(None);
                                nama.set(String::new());
                                kode.set(String::new());
                            }>"Batal"</button>
                        })}
                    </div>
                </form>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th style="width:55px;">"No"</th>
                                <th>"Kode Ruang"</th>
                                <th>"Nama Ruang"</th>
                                <th style="width:160px;">"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || items.get().into_iter().enumerate().map(|(i, r)| {
                                let re = r.clone();
                                let del_id = r.id_ruang;
                                view! {
                                    <tr>
                                        <td>{i + 1}</td>
                                        <td><span class="badge badge-blue">{r.kode_ruang}</span></td>
                                        <td><strong>{r.nama_ruang}</strong></td>
                                        <td class="td-aksi">
                                            <div class="aksi-row">
                                                <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                    edit_id.set(Some(re.id_ruang));
                                                    nama.set(re.nama_ruang.clone());
                                                    kode.set(re.kode_ruang.clone());
                                                }>"Edit"</button>
                                                <button class="btn btn-sm btn-danger aksi-btn" on:click=move |_| {
                                                    let csrf = ctx.csrf_token();
                                                    let body = BulkIdsRequest { ids: vec![del_id] };
                                                    spawn_local(async move {
                                                        match api_post::<_, u64>("/api/v1/cbt/ruang/bulk-delete", &body, csrf.as_deref()).await {
                                                            Ok(res) => {
                                                                msg.set(Some((res.success, res.message)));
                                                                if res.success { reload.update(|n| *n += 1); }
                                                            }
                                                            Err(e) => msg.set(Some((false, e))),
                                                        }
                                                    });
                                                }>"Hapus"</button>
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
    }
}

#[component]
pub fn CbtTokenPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let token_info = RwSignal::new(Option::<TokenInfo>::None);
    let auto_mode = RwSignal::new(true);
    let jarak = RwSignal::new(15i32);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            match api_get::<TokenInfo>("/api/v1/cbt/token").await {
                Ok(res) if res.success => {
                    if let Some(t) = res.data {
                        auto_mode.set(t.auto);
                        jarak.set(t.jarak_menit);
                        token_info.set(Some(t));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let save_token = move |force_new: bool| {
        let csrf = ctx.csrf_token();
        let req = SaveTokenRequest {
            auto: auto_mode.get(),
            jarak_menit: jarak.get().clamp(1, 1440),
            force_new,
        };
        spawn_local(async move {
            match api_post::<_, TokenInfo>("/api/v1/cbt/token", &req, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    msg.set(Some((true, res.message)));
                    if let Some(t) = res.data {
                        token_info.set(Some(t));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    view! {
        <div class="grid-2">
            <div class="token-spotlight" style="min-height:220px;">
                <div>
                    <div class="token-label">"TOKEN UJIAN CBT (CSPRNG)"</div>
                    <div class="token-code" style="font-size:2.4rem;">
                        {move || token_info.get().map(|t| t.token).unwrap_or_else(|| "------".into())}
                    </div>
                    <div class="token-meta">
                        {move || token_info.get().map(|t| {
                            if t.auto {
                                format!("Rotasi Otomatis tiap {} menit | Terakhir diperbarui: {}", t.jarak_menit, t.updated)
                            } else {
                                format!("Mode Manual | Terakhir diperbarui: {}", t.updated)
                            }
                        }).unwrap_or_default()}
                    </div>
                </div>
                <div style="display:flex; gap:0.65rem; margin-top:1.25rem; flex-wrap:wrap;">
                    <button class="btn btn-outline" style="background:#fff; color:#312e81;" on:click=move |_| save_token(true)>
                        "Generate Token Baru (CSPRNG)"
                    </button>
                    <button class="btn btn-outline" style="background:rgba(255,255,255,0.18); color:#fff; border-color:rgba(255,255,255,0.35);" on:click=move |_| reload.update(|n| *n += 1)>
                        "Refresh"
                    </button>
                </div>
            </div>

            <div class="card">
                <div class="card-header blue"><span>"Pengaturan Token Ujian"</span></div>
                <div class="card-body">
                    {move || msg.get().map(|(ok, m)| {
                        let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                        view! { <div class=cls>{m}</div> }
                    })}
                    <div class="form-group">
                        <label>"Mode Generasi Token"</label>
                        <SearchSelect
                            options=Signal::derive(|| vec![
                                SelectOption::new("1", "Otomatis (Rotasi berkala sesuai jarak menit)"),
                                SelectOption::new("0", "Manual (Token tetap hingga digenerate ulang)"),
                            ])
                            value=Signal::derive(move || if auto_mode.get() { "1".to_string() } else { "0".to_string() })
                            on_change=Callback::new(move |v: String| auto_mode.set(v == "1"))
                            placeholder="Pilih Mode"
                        />
                    </div>
                    <div class="form-group">
                        <label>"Interval Pergantian Token (Menit)"</label>
                        <input class="input" type="number" min="1" max="1440" prop:value=move || jarak.get().to_string() on:input=move |ev| jarak.set(event_target_value(&ev).parse().unwrap_or(15)) />
                    </div>
                    <button class="btn btn-primary" on:click=move |_| save_token(false)>"Simpan Pengaturan Token"</button>
                    <p style="font-size:0.78rem; color:var(--muted); margin-top:0.85rem;">
                        "Token dihasilkan dengan OsRng CSPRNG 6 karakter bebas karakter ambigu (tanpa 0/O/1/I) dan disimpan di tabel cbt_token."
                    </p>
                </div>
            </div>
        </div>
    }
}

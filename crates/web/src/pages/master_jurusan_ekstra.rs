use crate::api::{api_delete, api_get, api_post};
use crate::components::docx_import_bar::DocxImportBar;
use crate::state::AppContext;
use cbt_shared::master::{
    BulkIdsRequest, EkstraItem, JurusanItem, SaveEkstraRequest, SaveJurusanRequest,
};
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn MasterJurusanPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let items = RwSignal::new(Vec::<JurusanItem>::new());
    let msg = RwSignal::new(Option::<(bool, String)>::None);

    let edit_id = RwSignal::new(Option::<i32>::None);
    let nama = RwSignal::new(String::new());
    let kode = RwSignal::new(String::new());
    let peminatan = RwSignal::new(String::new());
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            match api_get::<Vec<JurusanItem>>("/api/v1/master/jurusan").await {
                Ok(res) if res.success => items.set(res.data.unwrap_or_default()),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let on_save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let csrf = ctx.csrf_token();
        let pem: Vec<String> = peminatan
            .get()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let req = SaveJurusanRequest {
            id_jurusan: edit_id.get(),
            nama_jurusan: nama.get(),
            kode_jurusan: kode.get(),
            mapel_peminatan: pem,
            status: Some(1),
        };
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/master/jurusan", &req, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    msg.set(Some((true, res.message)));
                    edit_id.set(None);
                    nama.set(String::new());
                    kode.set(String::new());
                    peminatan.set(String::new());
                    reload.update(|n| *n += 1);
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Data Jurusan"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <DocxImportBar
                    label="Import Jurusan (Word / Excel)"
                    endpoint="/api/v1/master/jurusan/import-docx"
                    template_href="/uploads/import/format/format_jurusan.docx"
                    template_filename="format_jurusan.docx"
                    xlsx_endpoint="/api/v1/master/jurusan/import-xlsx"
                    xlsx_template_href="/uploads/import/format/format_jurusan.xlsx"
                    xlsx_template_filename="format_jurusan.xlsx"
                    msg=msg
                    on_done=Callback::new(move |_| reload.update(|n| *n += 1))
                />

                <form on:submit=on_save class="form-grid" style="margin-bottom:1.25rem; align-items:end;">
                    <div class="form-group" style="margin:0;">
                        <label>"Nama Jurusan"</label>
                        <input class="input" placeholder="Contoh: IPA / Merdeka" prop:value=move || nama.get() on:input=move |ev| nama.set(event_target_value(&ev)) required />
                    </div>
                    <div class="form-group" style="margin:0;">
                        <label>"Kode Jurusan"</label>
                        <input class="input" placeholder="Contoh: IPA" prop:value=move || kode.get() on:input=move |ev| kode.set(event_target_value(&ev)) required />
                    </div>
                    <div class="form-group" style="margin:0;">
                        <label>"Mapel Peminatan (pisahkan koma)"</label>
                        <input class="input" placeholder="Contoh: 12, 14, 15" prop:value=move || peminatan.get() on:input=move |ev| peminatan.set(event_target_value(&ev)) />
                    </div>
                    <div style="display:flex; gap:0.45rem;">
                        <button class="btn btn-primary" type="submit">
                            {move || if edit_id.get().is_some() { "Update Jurusan" } else { "+ Tambah Jurusan" }}
                        </button>
                        {move || edit_id.get().is_some().then(|| view! {
                            <button class="btn btn-outline" type="button" on:click=move |_| {
                                edit_id.set(None);
                                nama.set(String::new());
                                kode.set(String::new());
                                peminatan.set(String::new());
                            }>"Batal"</button>
                        })}
                    </div>
                </form>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th style="width:50px;">"No"</th>
                                <th>"Kode"</th>
                                <th>"Nama Jurusan"</th>
                                <th>"Mapel Peminatan"</th>
                                <th>"Status"</th>
                                <th style="width:160px;">"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || items.get().into_iter().enumerate().map(|(idx, j)| {
                                let j_edit = j.clone();
                                let del_id = j.id_jurusan;
                                let deletable = j.deletable == 1;
                                view! {
                                    <tr>
                                        <td>{idx + 1}</td>
                                        <td><span class="badge badge-blue">{j.kode_jurusan.clone()}</span></td>
                                        <td><strong>{j.nama_jurusan.clone()}</strong></td>
                                        <td>{if j.mapel_peminatan.is_empty() { "-".to_string() } else { j.mapel_peminatan.join(", ") }}</td>
                                        <td>
                                            {if j.status == 1 {
                                                view! { <span class="badge badge-green">"Aktif"</span> }.into_any()
                                            } else {
                                                view! { <span class="badge badge-gray">"Nonaktif"</span> }.into_any()
                                            }}
                                        </td>
                                        <td class="td-aksi">
                                            <div class="aksi-row">
                                                <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                    edit_id.set(Some(j_edit.id_jurusan));
                                                    nama.set(j_edit.nama_jurusan.clone());
                                                    kode.set(j_edit.kode_jurusan.clone());
                                                    peminatan.set(j_edit.mapel_peminatan.join(", "));
                                                }>"Edit"</button>
                                                {deletable.then(|| view! {
                                                    <button class="btn btn-sm btn-danger aksi-btn" on:click=move |_| {
                                                        let csrf = ctx.csrf_token();
                                                        let body = BulkIdsRequest { ids: vec![del_id] };
                                                        spawn_local(async move {
                                                            match api_post::<_, u64>("/api/v1/master/jurusan/bulk-delete", &body, csrf.as_deref()).await {
                                                                Ok(res) => {
                                                                    msg.set(Some((res.success, res.message)));
                                                                    if res.success { reload.update(|n| *n += 1); }
                                                                }
                                                                Err(e) => msg.set(Some((false, e))),
                                                            }
                                                        });
                                                    }>"Hapus"</button>
                                                })}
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
pub fn MasterEkstraPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let items = RwSignal::new(Vec::<EkstraItem>::new());
    let msg = RwSignal::new(Option::<(bool, String)>::None);

    let edit_id = RwSignal::new(Option::<i32>::None);
    let nama = RwSignal::new(String::new());
    let kode = RwSignal::new(String::new());
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            match api_get::<Vec<EkstraItem>>("/api/v1/master/ekstra").await {
                Ok(res) if res.success => items.set(res.data.unwrap_or_default()),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let on_save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let csrf = ctx.csrf_token();
        let req = SaveEkstraRequest {
            id_ekstra: edit_id.get(),
            nama_ekstra: nama.get(),
            kode_ekstra: kode.get(),
            mapel_agama: None,
            mapel_gabungan: None,
        };
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/master/ekstra", &req, csrf.as_deref()).await {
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
            <div class="card-header purple"><span>"Data Ekstrakurikuler"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <form on:submit=on_save class="form-grid" style="margin-bottom:1.25rem; align-items:end;">
                    <div class="form-group" style="margin:0;">
                        <label>"Nama Ekstrakurikuler"</label>
                        <input class="input" placeholder="Contoh: Pramuka" prop:value=move || nama.get() on:input=move |ev| nama.set(event_target_value(&ev)) required />
                    </div>
                    <div class="form-group" style="margin:0;">
                        <label>"Kode Ekstra"</label>
                        <input class="input" placeholder="Contoh: PRM" prop:value=move || kode.get() on:input=move |ev| kode.set(event_target_value(&ev)) required />
                    </div>
                    <div style="display:flex; gap:0.45rem;">
                        <button class="btn btn-primary" type="submit">
                            {move || if edit_id.get().is_some() { "Update Ekstra" } else { "+ Tambah Ekstra" }}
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
                                <th style="width:50px;">"No"</th>
                                <th>"Kode"</th>
                                <th>"Nama Ekstrakurikuler"</th>
                                <th style="width:160px;">"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || items.get().into_iter().enumerate().map(|(idx, e)| {
                                let e_edit = e.clone();
                                let del_id = e.id_ekstra;
                                view! {
                                    <tr>
                                        <td>{idx + 1}</td>
                                        <td><span class="badge badge-amber">{e.kode_ekstra.clone()}</span></td>
                                        <td><strong>{e.nama_ekstra.clone()}</strong></td>
                                        <td class="td-aksi">
                                            <div class="aksi-row">
                                                <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                    edit_id.set(Some(e_edit.id_ekstra));
                                                    nama.set(e_edit.nama_ekstra.clone());
                                                    kode.set(e_edit.kode_ekstra.clone());
                                                }>"Edit"</button>
                                                <button class="btn btn-sm btn-danger aksi-btn" on:click=move |_| {
                                                    let csrf = ctx.csrf_token();
                                                    spawn_local(async move {
                                                        let url = format!("/api/v1/master/ekstra/{del_id}");
                                                        match api_delete::<()>(&url, csrf.as_deref()).await {
                                                            Ok(res) => {
                                                                msg.set(Some((res.success, res.message)));
                                                                if res.success { reload.update(|n| *n += 1); }
                                                            }
                                                            Err(err) => msg.set(Some((false, err))),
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

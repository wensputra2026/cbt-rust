use crate::api::{api_delete, api_get, api_post};
use crate::components::docx_import_bar::DocxImportBar;
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::master::{
    BulkIdsRequest, DataMapelPayload, SaveKelompokRequest, SaveMapelRequest,
};
use leptos::ev::SubmitEvent;
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn MasterMapelPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<DataMapelPayload>::None);
    let flash = RwSignal::new(Option::<(bool, String)>::None);

    // Mapel form (Tambah / Edit)
    let edit_mapel_id = RwSignal::new(Option::<i32>::None);
    let nama = RwSignal::new(String::new());
    let kode = RwSignal::new(String::new());
    let kelompok = RwSignal::new("A".to_string());
    let urutan = RwSignal::new("0".to_string());
    let status = RwSignal::new("1".to_string());

    // Kelompok form (Modal Tambah / Edit)
    let show_kel_modal = RwSignal::new(false);
    let edit_kel_id = RwSignal::new(Option::<i32>::None);
    let kel_kode = RwSignal::new(String::new());
    let kel_nama = RwSignal::new(String::new());
    let kel_kat = RwSignal::new("WAJIB".to_string());
    let kel_parent = RwSignal::new("0".to_string());

    // Filter & bulk select Mapel
    let search = RwSignal::new(String::new());
    let filter_kel = RwSignal::new("ALL".to_string());
    let selected_ids = RwSignal::new(Vec::<i32>::new());

    let reload = move || {
        spawn_local(async move {
            if let Ok(res) = api_get::<DataMapelPayload>("/api/v1/master/mapel").await {
                if res.success {
                    payload.set(res.data);
                }
            }
        });
    };

    Effect::new(move |_| reload());

    let kelompok_opts = Signal::derive(move || {
        let mut opts = Vec::new();
        if let Some(p) = payload.get() {
            for k in p.kelompok_utama.iter().chain(p.sub_kelompok.iter()) {
                opts.push(SelectOption::new(
                    k.kode_kel_mapel.clone(),
                    format!("{} — {}", k.kode_kel_mapel, k.nama_kel_mapel),
                ));
            }
        }
        if opts.is_empty() {
            opts.push(SelectOption::new("A", "A — Kelompok A"));
            opts.push(SelectOption::new("B", "B — Kelompok B"));
            opts.push(SelectOption::new("C", "C — Kelompok C"));
        }
        opts
    });

    let filter_kel_opts = Signal::derive(move || {
        let mut opts = vec![SelectOption::new("ALL", "Semua Kelompok")];
        if let Some(p) = payload.get() {
            for k in p.kelompok_utama.iter().chain(p.sub_kelompok.iter()) {
                opts.push(SelectOption::new(
                    k.kode_kel_mapel.clone(),
                    format!("{} — {}", k.kode_kel_mapel, k.nama_kel_mapel),
                ));
            }
        }
        opts
    });

    let parent_kel_opts = Signal::derive(move || {
        let mut opts = vec![SelectOption::new("0", "Kelompok Utama (Tanpa Induk)")];
        if let Some(p) = payload.get() {
            for k in p.kelompok_utama {
                opts.push(SelectOption::new(
                    k.id_kel_mapel.to_string(),
                    format!("{} — {}", k.kode_kel_mapel, k.nama_kel_mapel),
                ));
            }
        }
        opts
    });

    let kategori_opts = Signal::derive(move || {
        vec![
            SelectOption::new("WAJIB", "WAJIB"),
            SelectOption::new("PAI (Kemenag)", "PAI (Kemenag)"),
            SelectOption::new("PEMINATAN AKADEMIK", "PEMINATAN AKADEMIK"),
            SelectOption::new("AKADEMIK KEJURUAN", "AKADEMIK KEJURUAN"),
            SelectOption::new("LINTAS MINAT", "LINTAS MINAT"),
        ]
    });

    let status_opts = Signal::derive(move || {
        vec![
            SelectOption::new("1", "Aktif"),
            SelectOption::new("0", "Nonaktif"),
        ]
    });

    let reset_mapel_form = move || {
        edit_mapel_id.set(None);
        nama.set(String::new());
        kode.set(String::new());
        kelompok.set("A".to_string());
        urutan.set("0".to_string());
        status.set("1".to_string());
    };

    let on_save_mapel = move |ev: SubmitEvent| {
        ev.prevent_default();
        let req = SaveMapelRequest {
            id_mapel: edit_mapel_id.get(),
            nama_mapel: nama.get(),
            kode: kode.get(),
            kelompok: kelompok.get(),
            urutan_tampil: Some(urutan.get().parse::<i32>().unwrap_or(0)),
            status: Some(status.get().parse::<i32>().unwrap_or(1)),
            mapel_agama: None,
        };
        let csrf = ctx.csrf_token();
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/master/mapel", &req, csrf.as_deref()).await {
                Ok(r) if r.success => {
                    reset_mapel_form();
                    flash.set(Some((true, r.message)));
                    reload();
                }
                Ok(r) => flash.set(Some((false, r.message))),
                Err(e) => flash.set(Some((false, e))),
            }
        });
    };

    let on_save_kelompok = move |ev: SubmitEvent| {
        ev.prevent_default();
        let req = SaveKelompokRequest {
            id_kel_mapel: edit_kel_id.get(),
            kode_kel_mapel: kel_kode.get(),
            nama_kel_mapel: kel_nama.get(),
            kategori: kel_kat.get(),
            id_parent: Some(kel_parent.get().parse::<i32>().unwrap_or(0)),
        };
        let csrf = ctx.csrf_token();
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/master/kelompok-mapel", &req, csrf.as_deref()).await {
                Ok(r) => {
                    flash.set(Some((r.success, r.message)));
                    if r.success {
                        show_kel_modal.set(false);
                        reload();
                    }
                }
                Err(e) => flash.set(Some((false, e))),
            }
        });
    };

    let filtered_mapels = move || {
        let q = search.get().trim().to_ascii_lowercase();
        let fk = filter_kel.get();
        payload
            .get()
            .map(|p| p.mapel_list)
            .unwrap_or_default()
            .into_iter()
            .filter(|m| {
                (fk == "ALL" || m.kelompok == fk)
                    && (q.is_empty()
                        || m.nama_mapel.to_ascii_lowercase().contains(&q)
                        || m.kode.to_ascii_lowercase().contains(&q)
                        || m.kelompok.to_ascii_lowercase().contains(&q))
            })
            .collect::<Vec<_>>()
    };

    view! {
        <div class="page-head">
            <div>
                <h2>"Mata Pelajaran & Kelompok Mapel"</h2>
                <p class="muted">"Kelola kelompok utama/sub-kelompok mapel, CRUD mata pelajaran, import Word/Excel, dan hapus massal."</p>
            </div>
            <button class="btn btn-primary" on:click=move |_| {
                edit_kel_id.set(None);
                kel_kode.set(String::new());
                kel_nama.set(String::new());
                kel_kat.set("WAJIB".to_string());
                kel_parent.set("0".to_string());
                show_kel_modal.set(true);
            }>"+ Tambah Kelompok"</button>
        </div>

        {move || flash.get().map(|(ok, msg)| {
            let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
            view! { <div class=cls>{msg}</div> }
        })}

        <DocxImportBar
            label="Import Mata Pelajaran (Word / Excel)"
            endpoint="/api/v1/master/mapel/import-docx"
            template_href="/uploads/import/format/format_mapel.docx"
            template_filename="format_mapel.docx"
            xlsx_endpoint="/api/v1/master/mapel/import-xlsx"
            xlsx_template_href="/uploads/import/format/format_mapel.xlsx"
            xlsx_template_filename="format_mapel.xlsx"
            msg=flash
            on_done=Callback::new(move |_| reload())
        />

        <div class="grid-2">
            <div class="card">
                <div class="card-header">
                    <span>"Kelompok Mata Pelajaran"</span>
                    <span class="badge badge-blue">
                        {move || payload.get().map(|p| p.kelompok_utama.len() + p.sub_kelompok.len()).unwrap_or(0)}
                    </span>
                </div>
                <div class="card-body">
                    <div class="table-wrap">
                        <table class="tbl">
                            <thead>
                                <tr>
                                    <th>"Kode"</th>
                                    <th>"Nama Kelompok"</th>
                                    <th>"Kategori"</th>
                                    <th class="th-aksi">"Aksi"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {move || payload.get().map(|p| {
                                    let combined: Vec<_> = p.kelompok_utama.into_iter().chain(p.sub_kelompok).collect();
                                    combined.into_iter().map(|k| {
                                        let id_k = k.id_kel_mapel;
                                        let is_sub = k.id_parent > 0;
                                        let ke = k.clone();
                                        view! {
                                            <tr>
                                                <td>
                                                    <span class=if is_sub { "badge badge-amber" } else { "badge badge-blue" }>
                                                        {k.kode_kel_mapel}
                                                    </span>
                                                </td>
                                                <td>
                                                    {if is_sub { format!("↳ {}", k.nama_kel_mapel) } else { k.nama_kel_mapel }}
                                                </td>
                                                <td class="muted">{k.kategori}</td>
                                                <td class="td-aksi">
                                                    <div class="aksi-row">
                                                        <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                            edit_kel_id.set(Some(ke.id_kel_mapel));
                                                            kel_kode.set(ke.kode_kel_mapel.clone());
                                                            kel_nama.set(ke.nama_kel_mapel.clone());
                                                            kel_kat.set(ke.kategori.clone());
                                                            kel_parent.set(ke.id_parent.to_string());
                                                            show_kel_modal.set(true);
                                                        }>"Edit"</button>
                                                        <button class="btn btn-sm btn-danger aksi-btn" on:click=move |_| {
                                                            let csrf = ctx.csrf_token();
                                                            spawn_local(async move {
                                                                let url = format!("/api/v1/master/kelompok-mapel/{id_k}");
                                                                match api_delete::<()>(&url, csrf.as_deref()).await {
                                                                    Ok(r) => {
                                                                        flash.set(Some((r.success, r.message)));
                                                                        if r.success { reload(); }
                                                                    }
                                                                    Err(e) => flash.set(Some((false, e))),
                                                                }
                                                            });
                                                        }>"Hapus"</button>
                                                    </div>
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
                <div class="card-header">
                    <span>{move || if edit_mapel_id.get().is_some() { "Edit Mata Pelajaran" } else { "Tambah Mata Pelajaran" }}</span>
                    {move || edit_mapel_id.get().map(|_| view! {
                        <button type="button" class="btn btn-sm btn-outline" on:click=move |_| reset_mapel_form()>"Batal Edit"</button>
                    })}
                </div>
                <div class="card-body">
                    <form on:submit=on_save_mapel>
                        <div class="form-group">
                            <label>"Nama Mata Pelajaran *"</label>
                            <input class="input" required prop:value=move || nama.get() on:input=move |ev| nama.set(event_target_value(&ev)) />
                        </div>
                        <div style="display:grid; grid-template-columns:1fr 1fr; gap:0.75rem;">
                            <div class="form-group">
                                <label>"Kode Mapel *"</label>
                                <input class="input" required prop:value=move || kode.get() on:input=move |ev| kode.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"No. Urut Tampil"</label>
                                <input class="input" type="number" min="0" prop:value=move || urutan.get() on:input=move |ev| urutan.set(event_target_value(&ev)) />
                            </div>
                        </div>
                        <div style="display:grid; grid-template-columns:1fr 1fr; gap:0.75rem;">
                            <div class="form-group">
                                <label>"Kelompok *"</label>
                                <SearchSelect
                                    options=kelompok_opts
                                    value=Signal::derive(move || kelompok.get())
                                    on_change=Callback::new(move |v: String| kelompok.set(v))
                                    placeholder="Pilih Kelompok"
                                />
                            </div>
                            <div class="form-group">
                                <label>"Status"</label>
                                <SearchSelect
                                    options=status_opts
                                    value=Signal::derive(move || status.get())
                                    on_change=Callback::new(move |v: String| status.set(v))
                                    placeholder="Pilih Status"
                                />
                            </div>
                        </div>
                        <button class="btn btn-primary" type="submit">
                            {move || if edit_mapel_id.get().is_some() { "Simpan Perubahan" } else { "+ Simpan Mapel" }}
                        </button>
                    </form>
                </div>
            </div>
        </div>

        <div class="card">
            <div class="card-header" style="gap:0.65rem; flex-wrap:wrap;">
                <div style="display:flex; align-items:center; gap:0.5rem; flex-wrap:wrap;">
                    <span>"Daftar Mata Pelajaran"</span>
                    <span class="badge badge-blue">{move || format!("{} Mapel", filtered_mapels().len())}</span>
                    {move || {
                        let cnt = selected_ids.get().len();
                        (cnt > 0).then(|| view! {
                            <button class="btn btn-sm btn-danger" on:click=move |_| {
                                let ids = selected_ids.get();
                                let csrf = ctx.csrf_token();
                                let req = BulkIdsRequest { ids };
                                spawn_local(async move {
                                    match api_post::<_, u64>("/api/v1/master/mapel/bulk-delete", &req, csrf.as_deref()).await {
                                        Ok(r) => {
                                            flash.set(Some((r.success, r.message)));
                                            if r.success {
                                                selected_ids.set(vec![]);
                                                reload();
                                            }
                                        }
                                        Err(e) => flash.set(Some((false, e))),
                                    }
                                });
                            }>{format!("Hapus Terpilih ({cnt})")}</button>
                        })
                    }}
                </div>
                <div style="display:flex; gap:0.5rem; flex-wrap:wrap; align-items:center;">
                    <div style="min-width:190px;">
                        <SearchSelect
                            options=filter_kel_opts
                            value=Signal::derive(move || filter_kel.get())
                            on_change=Callback::new(move |v: String| filter_kel.set(v))
                            placeholder="Semua Kelompok"
                        />
                    </div>
                    <input
                        class="input"
                        style="width:230px;"
                        placeholder="Cari nama / kode mapel..."
                        prop:value=move || search.get()
                        on:input=move |ev| search.set(event_target_value(&ev))
                    />
                </div>
            </div>
            <div class="card-body">
                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th style="width:36px;">
                                    <input
                                        type="checkbox"
                                        on:change=move |ev| {
                                            let chk = event_target_checked(&ev);
                                            if chk {
                                                let all_del: Vec<i32> = filtered_mapels()
                                                    .into_iter()
                                                    .filter(|m| m.deletable == 1)
                                                    .map(|m| m.id_mapel)
                                                    .collect();
                                                selected_ids.set(all_del);
                                            } else {
                                                selected_ids.set(vec![]);
                                            }
                                        }
                                    />
                                </th>
                                <th>"Kelompok"</th>
                                <th>"Kode"</th>
                                <th>"Nama Mata Pelajaran"</th>
                                <th>"No. Urut"</th>
                                <th>"Status"</th>
                                <th class="th-aksi">"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || filtered_mapels().into_iter().map(|m| {
                                let id = m.id_mapel;
                                let me = m.clone();
                                let del_ok = m.deletable == 1;
                                view! {
                                    <tr>
                                        <td>
                                            {if del_ok {
                                                view! {
                                                    <input
                                                        type="checkbox"
                                                        prop:checked=move || selected_ids.get().contains(&id)
                                                        on:change=move |ev| {
                                                            let chk = event_target_checked(&ev);
                                                            selected_ids.update(|v| {
                                                                if chk { if !v.contains(&id) { v.push(id); } }
                                                                else { v.retain(|&x| x != id); }
                                                            });
                                                        }
                                                    />
                                                }.into_any()
                                            } else {
                                                view! { <span class="muted">"-"</span> }.into_any()
                                            }}
                                        </td>
                                        <td><span class="badge badge-gray">{m.kelompok}</span></td>
                                        <td><strong>{m.kode}</strong></td>
                                        <td>{m.nama_mapel}</td>
                                        <td>{m.urutan_tampil.unwrap_or(m.urutan)}</td>
                                        <td>
                                            <span class=if m.status == 1 { "badge badge-green" } else { "badge badge-gray" }>
                                                {if m.status == 1 { "Aktif" } else { "Nonaktif" }}
                                            </span>
                                        </td>
                                        <td class="td-aksi">
                                            <div class="aksi-row">
                                                <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                    edit_mapel_id.set(Some(me.id_mapel));
                                                    nama.set(me.nama_mapel.clone());
                                                    kode.set(me.kode.clone());
                                                    kelompok.set(me.kelompok.clone());
                                                    urutan.set(me.urutan_tampil.unwrap_or(me.urutan).to_string());
                                                    status.set(me.status.to_string());
                                                }>"Edit"</button>
                                                {del_ok.then(|| view! {
                                                    <button class="btn btn-sm btn-danger aksi-btn" on:click=move |_| {
                                                        let csrf = ctx.csrf_token();
                                                        let req = BulkIdsRequest { ids: vec![id] };
                                                        spawn_local(async move {
                                                            if let Ok(r) = api_post::<_, u64>("/api/v1/master/mapel/bulk-delete", &req, csrf.as_deref()).await {
                                                                flash.set(Some((r.success, r.message)));
                                                                reload();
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

        // Modal: Tambah / Edit Kelompok Mapel
        <Show when=move || show_kel_modal.get()>
            <div class="modal-overlay" on:click=move |ev| {
                if ev.target() == ev.current_target() {
                    show_kel_modal.set(false);
                }
            }>
                <div class="modal-box" style="max-width:460px;">
                    <div class="modal-head">
                        <h3>{move || if edit_kel_id.get().is_some() { "Edit Kelompok Mapel" } else { "Tambah Kelompok Mapel" }}</h3>
                        <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                            ev.stop_propagation();
                            show_kel_modal.set(false);
                        }>"×"</button>
                    </div>
                    <form on:submit=on_save_kelompok class="modal-body" style="display:grid; gap:0.75rem;">
                        <div>
                            <label class="label">"Kode Kelompok (mis. A, B, C1) *"</label>
                            <input class="input" required maxlength="10" prop:value=move || kel_kode.get() on:input=move |ev| kel_kode.set(event_target_value(&ev)) />
                        </div>
                        <div>
                            <label class="label">"Nama Kelompok *"</label>
                            <input class="input" required prop:value=move || kel_nama.get() on:input=move |ev| kel_nama.set(event_target_value(&ev)) />
                        </div>
                        <div>
                            <label class="label">"Kategori"</label>
                            <SearchSelect
                                options=kategori_opts
                                value=Signal::derive(move || kel_kat.get())
                                on_change=Callback::new(move |v: String| kel_kat.set(v))
                                placeholder="Pilih Kategori"
                            />
                        </div>
                        <div>
                            <label class="label">"Induk Kelompok"</label>
                            <SearchSelect
                                options=parent_kel_opts
                                value=Signal::derive(move || kel_parent.get())
                                on_change=Callback::new(move |v: String| kel_parent.set(v))
                                placeholder="Pilih Induk"
                            />
                        </div>
                        <div style="display:flex; justify-content:flex-end; gap:0.5rem;">
                            <button type="button" class="btn btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                show_kel_modal.set(false);
                            }>"Batal"</button>
                            <button type="submit" class="btn btn-primary">"Simpan Kelompok"</button>
                        </div>
                    </form>
                </div>
            </div>
        </Show>
    }
}

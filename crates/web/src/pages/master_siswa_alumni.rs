use crate::api::{api_delete, api_get, api_post, api_post_empty, api_post_multipart, encode_q};
use crate::components::docx_import_bar::ExcelImportBar;
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::api::PaginatedResponse;
use cbt_shared::master::{
    AlumniRow, BulkIdsRequest, CreateAlumniRequest, DataAlumniPayload, DataKelasPayload,
    GenerateAlumniRequest, KelasItem, SaveSiswaRequest, SiswaDetail, SiswaListRow,
    UpdateAlumniRequest,
};
use leptos::prelude::*;
use leptos_router::hooks::use_query_map;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{FormData, HtmlInputElement};

#[component]
pub fn MasterSiswaPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let rows = RwSignal::new(Vec::<SiswaListRow>::new());
    let kelas_list = RwSignal::new(Vec::<KelasItem>::new());
    let total = RwSignal::new(0u64);
    let page = RwSignal::new(1u32);
    let search = RwSignal::new(String::new());
    let filter_kelas = RwSignal::new(0i32);
    let filter_status = RwSignal::new(1i32);
    let show_form = RwSignal::new(false);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    // Form state
    let edit_id = RwSignal::new(Option::<i32>::None);
    let nis = RwSignal::new(String::new());
    let nisn = RwSignal::new(String::new());
    let nama = RwSignal::new(String::new());
    let jk = RwSignal::new("L".to_string());
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let agama = RwSignal::new("Kristen".to_string());
    let hp = RwSignal::new(String::new());
    let alamat = RwSignal::new(String::new());
    let nama_ayah = RwSignal::new(String::new());
    let nama_ibu = RwSignal::new(String::new());
    let id_kelas = RwSignal::new(0i32);
    let foto = RwSignal::new(Option::<String>::None);
    let preview_foto = RwSignal::new(Option::<(i32, String, String, String)>::None);

    Effect::new(move |_| {
        spawn_local(async move {
            if let Ok(res) = api_get::<DataKelasPayload>("/api/v1/master/kelas").await {
                if let Some(d) = res.data {
                    kelas_list.set(d.kelas_list);
                }
            }
        });
    });

    Effect::new(move |_| {
        let _ = reload.get();
        let q = encode_q(&search.get());
        let p = page.get();
        let k = filter_kelas.get();
        let st = filter_status.get();
        spawn_local(async move {
            let url = format!(
                "/api/v1/master/siswa?q={}&id_kelas={}&status={}&page={}&per_page=25",
                q, k, st, p
            );
            match api_get::<PaginatedResponse<SiswaListRow>>(&url).await {
                Ok(res) if res.success => {
                    if let Some(d) = res.data {
                        total.set(d.total);
                        rows.set(d.items);
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let reset_form = move || {
        edit_id.set(None);
        nis.set(String::new());
        nisn.set(String::new());
        nama.set(String::new());
        jk.set("L".into());
        username.set(String::new());
        password.set(String::new());
        agama.set("Kristen".into());
        hp.set(String::new());
        alamat.set(String::new());
        nama_ayah.set(String::new());
        nama_ibu.set(String::new());
        id_kelas.set(0);
        foto.set(None);
    };

    let on_save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let csrf = ctx.csrf_token();
        let is_create = edit_id.get().is_none();
        let req = SaveSiswaRequest {
            id_siswa: edit_id.get(),
            nis: nis.get(),
            nisn: nisn.get(),
            nama: nama.get(),
            jenis_kelamin: Some(jk.get()),
            username: username.get(),
            password: (!password.get().trim().is_empty()).then(|| password.get()),
            kelas_awal: is_create.then_some(10),
            tahun_masuk: None,
            sekolah_asal: None,
            tempat_lahir: None,
            tanggal_lahir: None,
            agama: Some(agama.get()),
            hp: Some(hp.get()),
            email: None,
            alamat: Some(alamat.get()),
            nama_ayah: Some(nama_ayah.get()),
            nama_ibu: Some(nama_ibu.get()),
            nama_wali: None,
            nik: None,
            warga_negara: is_create.then(|| "WNI".into()),
            id_kelas: (id_kelas.get() > 0).then_some(id_kelas.get()),
            status_induk: is_create.then_some(1),
            create_account: Some(true),
        };
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/master/siswa", &req, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    msg.set(Some((true, res.message)));
                    reset_form();
                    show_form.set(false);
                    reload.update(|n| *n += 1);
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>{move || format!("Data Siswa ({} data)", total.get())}</span>
                <button class="btn btn-sm btn-outline" on:click=move |_| {
                    reset_form();
                    show_form.update(|v| *v = !*v);
                }>{move || if show_form.get() { "Tutup Form" } else { "+ Tambah Siswa" }}</button>
            </div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <ExcelImportBar
                    label="Import & Ekspor Siswa (Excel .xlsx)"
                    endpoint="/api/v1/master/siswa/import-xlsx"
                    template_href="/uploads/import/format/format_siswa.xlsx"
                    template_filename="format_siswa.xlsx"
                    export_href="/api/v1/master/siswa/export-xlsx"
                    msg=msg
                    on_done=Callback::new(move |_| reload.update(|n| *n += 1))
                />

                <Show when=move || show_form.get()>
                    <div class="card" style="background:#f8fafc;">
                        <div class="card-header">
                            {move || if edit_id.get().is_some() { "Edit Biodata Siswa" } else { "Tambah Siswa Baru" }}
                        </div>
                        <div class="card-body">
                            <form on:submit=on_save>
                                <div class="form-grid">
                                    <div class="form-group">
                                        <label>"NIS"</label>
                                        <input class="input" prop:value=move || nis.get() on:input=move |ev| nis.set(event_target_value(&ev)) required />
                                    </div>
                                    <div class="form-group">
                                        <label>"NISN"</label>
                                        <input class="input" prop:value=move || nisn.get() on:input=move |ev| nisn.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"Nama Lengkap"</label>
                                        <input class="input" prop:value=move || nama.get() on:input=move |ev| nama.set(event_target_value(&ev)) required />
                                    </div>
                                    <div class="form-group">
                                        <label>"Jenis Kelamin"</label>
                                        <SearchSelect
                                            options=Signal::derive(|| vec![
                                                SelectOption::new("L", "Laki-laki"),
                                                SelectOption::new("P", "Perempuan"),
                                            ])
                                            value=Signal::derive(move || jk.get())
                                            on_change=Callback::new(move |v: String| jk.set(v))
                                            placeholder="Pilih Jenis Kelamin"
                                        />
                                    </div>
                                    <div class="form-group">
                                        <label>"Username CBT"</label>
                                        <input class="input" prop:value=move || username.get() on:input=move |ev| username.set(event_target_value(&ev)) required />
                                    </div>
                                    <div class="form-group">
                                        <label>"Password (kosongkan = NIS / tetap)"</label>
                                        <input class="input" type="password" prop:value=move || password.get() on:input=move |ev| password.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"Agama"</label>
                                        <input class="input" prop:value=move || agama.get() on:input=move |ev| agama.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"Kelas Periode Aktif"</label>
                                        <SearchSelect
                                            options=Signal::derive(move || {
                                                let mut opts = vec![SelectOption::new("0", "-- Pilih Kelas --")];
                                                for k in kelas_list.get() {
                                                    opts.push(SelectOption::new(k.id_kelas.to_string(), k.nama_kelas));
                                                }
                                                opts
                                            })
                                            value=Signal::derive(move || id_kelas.get().to_string())
                                            on_change=Callback::new(move |v: String| id_kelas.set(v.parse().unwrap_or(0)))
                                            placeholder="-- Pilih Kelas --"
                                            search_placeholder="Cari kelas..."
                                        />
                                    </div>
                                    <div class="form-group">
                                        <label>"No. HP"</label>
                                        <input class="input" prop:value=move || hp.get() on:input=move |ev| hp.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"Nama Ayah"</label>
                                        <input class="input" prop:value=move || nama_ayah.get() on:input=move |ev| nama_ayah.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"Nama Ibu"</label>
                                        <input class="input" prop:value=move || nama_ibu.get() on:input=move |ev| nama_ibu.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"Alamat"</label>
                                        <input class="input" prop:value=move || alamat.get() on:input=move |ev| alamat.set(event_target_value(&ev)) />
                                    </div>
                                </div>
                                {move || edit_id.get().map(|sid| view! {
                                    <div style="display:flex; align-items:center; gap:0.85rem; margin:0.75rem 0; padding:0.7rem; background:#fff; border:1px solid var(--border); border-radius:10px; flex-wrap:wrap;">
                                        <div class="img-thumb-preview" style="width:64px; height:64px;">
                                            {move || match foto.get().filter(|s| !s.trim().is_empty()) {
                                                Some(p) => {
                                                    let src = if p.starts_with('/') { p } else { format!("/{p}") };
                                                    view! { <img src=src alt="Foto Siswa" /> }.into_any()
                                                }
                                                None => view! { <span class="muted" style="font-size:0.7rem;">"No Foto"</span> }.into_any(),
                                            }}
                                        </div>
                                        <div style="display:flex; gap:0.45rem; flex-wrap:wrap; align-items:center;">
                                            <label class="btn btn-sm btn-outline" style="cursor:pointer;">
                                                "Upload Foto Siswa"
                                                <input type="file" accept="image/png,image/jpeg,image/webp,image/gif" style="display:none;" on:change=move |ev| {
                                                    let Some(inp) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
                                                    let Some(file) = inp.files().and_then(|fl| fl.get(0)) else { return };
                                                    let Ok(form) = FormData::new() else { return };
                                                    let _ = form.append_with_blob_and_filename("file", &file, &file.name());
                                                    let csrf = ctx.csrf_token();
                                                    spawn_local(async move {
                                                        let url = format!("/api/v1/master/siswa/{sid}/upload-foto");
                                                        match api_post_multipart::<String>(&url, &form, csrf.as_deref()).await {
                                                            Ok(r) => {
                                                                if r.success {
                                                                    foto.set(r.data);
                                                                    reload.update(|n| *n += 1);
                                                                }
                                                                msg.set(Some((r.success, r.message)));
                                                            }
                                                            Err(e) => msg.set(Some((false, e))),
                                                        }
                                                    });
                                                } />
                                            </label>
                                            <button type="button" class="btn btn-sm btn-danger" on:click=move |_| {
                                                let csrf = ctx.csrf_token();
                                                spawn_local(async move {
                                                    let url = format!("/api/v1/master/siswa/{sid}/foto");
                                                    match api_delete::<()>(&url, csrf.as_deref()).await {
                                                        Ok(r) => {
                                                            if r.success {
                                                                foto.set(None);
                                                                reload.update(|n| *n += 1);
                                                            }
                                                            msg.set(Some((r.success, r.message)));
                                                        }
                                                        Err(e) => msg.set(Some((false, e))),
                                                    }
                                                });
                                            }>"Hapus Foto"</button>
                                        </div>
                                    </div>
                                })}
                                <div style="display:flex; gap:0.5rem;">
                                    <button class="btn btn-primary" type="submit">"Simpan Siswa"</button>
                                    <button class="btn btn-outline" type="button" on:click=move |_| show_form.set(false)>"Batal"</button>
                                </div>
                            </form>
                        </div>
                    </div>
                </Show>

                <div class="toolbar">
                    <input
                        class="input"
                        style="max-width:260px;"
                        placeholder="Cari nama / NIS / NISN / username..."
                        prop:value=move || search.get()
                        on:input=move |ev| { search.set(event_target_value(&ev)); page.set(1); }
                    />
                    <SearchSelect
                        style="max-width:210px;"
                        options=Signal::derive(move || {
                            let mut opts = vec![SelectOption::new("0", "Semua Kelas")];
                            for k in kelas_list.get() {
                                opts.push(SelectOption::new(k.id_kelas.to_string(), k.nama_kelas));
                            }
                            opts
                        })
                        value=Signal::derive(move || filter_kelas.get().to_string())
                        on_change=Callback::new(move |v: String| {
                            filter_kelas.set(v.parse().unwrap_or(0));
                            page.set(1);
                        })
                        placeholder="Semua Kelas"
                        search_placeholder="Cari kelas..."
                    />
                    <SearchSelect
                        style="max-width:185px;"
                        options=Signal::derive(|| vec![
                            SelectOption::new("1", "Aktif"),
                            SelectOption::new("2", "Lulus / Alumni"),
                            SelectOption::new("3", "Pindah"),
                            SelectOption::new("0", "Semua Status"),
                        ])
                        value=Signal::derive(move || filter_status.get().to_string())
                        on_change=Callback::new(move |v: String| {
                            filter_status.set(v.parse().unwrap_or(1));
                            page.set(1);
                        })
                        placeholder="Status Siswa"
                    />
                </div>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th style="width:62px; text-align:center;">"Foto"</th>
                                <th>"NIS"</th>
                                <th>"NISN"</th>
                                <th>"Nama Siswa"</th>
                                <th>"L/P"</th>
                                <th>"Kelas"</th>
                                <th>"Agama"</th>
                                <th>"Username"</th>
                                <th style="width:140px;">"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || rows.get().into_iter().map(|s| {
                                let sid = s.id_siswa;
                                let open_edit_siswa = move || {
                                    spawn_local(async move {
                                        let url = format!("/api/v1/master/siswa/{sid}");
                                        match api_get::<SiswaDetail>(&url).await {
                                            Ok(res) if res.success => {
                                                if let Some(d) = res.data {
                                                    edit_id.set(Some(d.id_siswa));
                                                    nis.set(d.nis);
                                                    nisn.set(d.nisn);
                                                    nama.set(d.nama);
                                                    jk.set(d.jenis_kelamin.unwrap_or_else(|| "L".into()));
                                                    username.set(d.username);
                                                    password.set(String::new());
                                                    agama.set(d.agama.unwrap_or_default());
                                                    hp.set(d.hp.unwrap_or_default());
                                                    alamat.set(d.alamat.unwrap_or_default());
                                                    nama_ayah.set(d.nama_ayah.unwrap_or_default());
                                                    nama_ibu.set(d.nama_ibu.unwrap_or_default());
                                                    id_kelas.set(d.id_kelas.unwrap_or(0));
                                                    foto.set(d.foto);
                                                    show_form.set(true);
                                                }
                                            }
                                            Ok(res) => msg.set(Some((false, res.message))),
                                            Err(e) => msg.set(Some((false, e))),
                                        }
                                    });
                                };
                                let initials: String = s
                                    .nama
                                    .split_whitespace()
                                    .filter_map(|w| w.chars().next())
                                    .take(2)
                                    .collect::<String>()
                                    .to_uppercase();
                                let is_female = s.jenis_kelamin.as_deref() == Some("P");
                                let avatar_style = if is_female {
                                    "width:40px; height:40px; border-radius:50%; background:#fce7f3; color:#be185d; border:1px solid #fbcfe8; font-weight:700; font-size:0.78rem; display:inline-flex; align-items:center; justify-content:center; cursor:pointer;"
                                } else {
                                    "width:40px; height:40px; border-radius:50%; background:#e0e7ff; color:#3730a3; border:1px solid #c7d2fe; font-weight:700; font-size:0.78rem; display:inline-flex; align-items:center; justify-content:center; cursor:pointer;"
                                };
                                let foto_opt = s.foto.clone();
                                let nama_prev = s.nama.clone();
                                let nis_prev = s.nis.clone();
                                view! {
                                    <tr>
                                        <td style="text-align:center; padding:0.35rem 0.5rem;">
                                            {match foto_opt {
                                                Some(url) => {
                                                    let u_click = url.clone();
                                                    let n_click = nama_prev.clone();
                                                    let nis_click = nis_prev.clone();
                                                    view! {
                                                        <img
                                                            src=url
                                                            alt=nama_prev
                                                            title="Klik untuk perbesar foto"
                                                            style="width:40px; height:40px; border-radius:50%; object-fit:cover; border:2px solid #cbd5e1; cursor:pointer; display:block; margin:0 auto;"
                                                            on:click=move |_| preview_foto.set(Some((sid, n_click.clone(), nis_click.clone(), u_click.clone())))
                                                        />
                                                    }.into_any()
                                                }
                                                None => view! {
                                                    <span
                                                        style=avatar_style
                                                        title="Belum ada foto — klik untuk unggah foto siswa"
                                                        on:click=move |_| open_edit_siswa()
                                                    >{if initials.is_empty() { "S".to_string() } else { initials }}</span>
                                                }.into_any(),
                                            }}
                                        </td>
                                        <td>{s.nis}</td>
                                        <td>{s.nisn}</td>
                                        <td><strong>{s.nama}</strong></td>
                                        <td>{s.jenis_kelamin.unwrap_or_else(|| "-".into())}</td>
                                        <td><span class="badge badge-blue">{s.nama_kelas.unwrap_or_else(|| "-".into())}</span></td>
                                        <td>{s.agama.unwrap_or_else(|| "-".into())}</td>
                                        <td>{s.username}</td>
                                        <td class="td-aksi">
                                            <div class="aksi-row">
                                                <button type="button" class="btn aksi-btn btn-outline" on:click=move |_| open_edit_siswa()>"Edit"</button>
                                                <button type="button" class="btn aksi-btn btn-danger" on:click=move |_| {
                                                    let csrf = ctx.csrf_token();
                                                    let body = BulkIdsRequest { ids: vec![sid] };
                                                    spawn_local(async move {
                                                        match api_post::<_, u64>("/api/v1/master/siswa/bulk-delete", &body, csrf.as_deref()).await {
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

                <Show when=move || preview_foto.get().is_some()>
                    {move || preview_foto.get().map(|(sid, nm, nis_txt, url)| view! {
                        <div
                            class="modal-overlay"
                            on:click=move |ev| {
                                if ev.target() == ev.current_target() {
                                    preview_foto.set(None);
                                }
                            }
                        >
                            <div class="modal-box" style="max-width:400px;">
                                <div class="modal-head">
                                    <h3>{format!("Foto Siswa — {nm}")}</h3>
                                    <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                                        ev.stop_propagation();
                                        preview_foto.set(None);
                                    }>"×"</button>
                                </div>
                                <div class="modal-body" style="text-align:center;">
                                    <img
                                        src=url
                                        alt=nm.clone()
                                        style="max-width:100%; max-height:360px; border-radius:10px; border:1px solid var(--border); object-fit:contain;"
                                    />
                                    <div style="margin-top:0.55rem; font-size:0.82rem; color:var(--muted);">
                                        {format!("NIS: {nis_txt}")}
                                    </div>
                                </div>
                                <div class="modal-foot">
                                    <button type="button" class="btn btn-outline" on:click=move |ev| {
                                        ev.stop_propagation();
                                        preview_foto.set(None);
                                    }>"Tutup"</button>
                                    <button type="button" class="btn btn-primary" on:click=move |ev| {
                                        ev.stop_propagation();
                                        preview_foto.set(None);
                                        spawn_local(async move {
                                            let url = format!("/api/v1/master/siswa/{sid}");
                                            if let Ok(res) = api_get::<SiswaDetail>(&url).await {
                                                if let Some(d) = res.data {
                                                    edit_id.set(Some(d.id_siswa));
                                                    nis.set(d.nis);
                                                    nisn.set(d.nisn);
                                                    nama.set(d.nama);
                                                    jk.set(d.jenis_kelamin.unwrap_or_else(|| "L".into()));
                                                    username.set(d.username);
                                                    password.set(String::new());
                                                    agama.set(d.agama.unwrap_or_default());
                                                    hp.set(d.hp.unwrap_or_default());
                                                    alamat.set(d.alamat.unwrap_or_default());
                                                    nama_ayah.set(d.nama_ayah.unwrap_or_default());
                                                    nama_ibu.set(d.nama_ibu.unwrap_or_default());
                                                    id_kelas.set(d.id_kelas.unwrap_or(0));
                                                    foto.set(d.foto);
                                                    show_form.set(true);
                                                }
                                            }
                                        });
                                    }>"Ganti / Kelola Foto"</button>
                                </div>
                            </div>
                        </div>
                    })}
                </Show>

                <div style="display:flex; gap:0.5rem; margin-top:0.85rem; align-items:center;">
                    <button class="btn btn-sm btn-outline" disabled={move || page.get() <= 1} on:click=move |_| page.update(|p| *p = p.saturating_sub(1).max(1))>"← Sebelumnya"</button>
                    <span style="font-size:0.84rem;">{move || format!("Halaman {}", page.get())}</span>
                    <button class="btn btn-sm btn-outline" disabled={move || (page.get() as u64) * 25 >= total.get()} on:click=move |_| page.update(|p| *p += 1)>"Berikutnya →"</button>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn MasterAlumniPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let query_map = use_query_map();

    let payload = RwSignal::new(Option::<DataAlumniPayload>::None);
    let loading = RwSignal::new(true);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    // Filter state (paritas penuh Dataalumni.php: Lulus=2, Pindah=3, Keluar=4)
    let filter_status = RwSignal::new(2i32);
    let filter_tahun = RwSignal::new(0i32);
    let filter_kelas = RwSignal::new(String::new());
    let search = RwSignal::new(String::new());
    let page_size = RwSignal::new(10usize); // 0 = Semua
    let page = RwSignal::new(1usize);

    // Inline confirmation state (action: "batalkan" | "hapus")
    let confirm_action = RwSignal::new(Option::<(i32, &'static str)>::None);

    // Panel Luluskan Kelas Manual (opsional tambahan selain Generate Otomatis TP Sebelumnya)
    let show_manual_gen = RwSignal::new(false);
    let gen_kelas = RwSignal::new(0i32);
    let gen_tahun = RwSignal::new(2026i32);
    let generating = RwSignal::new(false);

    // Modal "+ Tambah Alumni" (paritas master/alumni/data.php:175-299)
    let show_create_modal = RwSignal::new(false);
    let c_nama = RwSignal::new(String::new());
    let c_nis = RwSignal::new(String::new());
    let c_nisn = RwSignal::new(String::new());
    let c_jk = RwSignal::new("L".to_string());
    let c_tahun = RwSignal::new("2026".to_string());
    let c_kelas = RwSignal::new(String::new());
    let c_ijazah = RwSignal::new(String::new());
    let creating = RwSignal::new(false);

    // Modal "Edit Data Alumni & Kelulusan" (paritas master/alumni/edit.php)
    let edit_row = RwSignal::new(Option::<AlumniRow>::None);
    let edit_tab = RwSignal::new("kelulusan".to_string());
    let edit_tahun = RwSignal::new("2026".to_string());
    let edit_kelas = RwSignal::new(String::new());
    let edit_ijazah = RwSignal::new(String::new());
    let edit_lanjut = RwSignal::new(String::new());
    let edit_kerja = RwSignal::new(String::new());
    let edit_catatan = RwSignal::new(String::new());
    let edit_saving = RwSignal::new(false);

    // Biodata alumni (Tab 2, dimuat dari /api/v1/master/siswa/{id})
    let bio_loaded = RwSignal::new(false);
    let bio_detail = RwSignal::new(Option::<SiswaDetail>::None);
    let b_nis = RwSignal::new(String::new());
    let b_nisn = RwSignal::new(String::new());
    let b_nama = RwSignal::new(String::new());
    let b_jk = RwSignal::new("L".to_string());
    let b_agama = RwSignal::new(String::new());
    let b_tmp_lhr = RwSignal::new(String::new());
    let b_tgl_lhr = RwSignal::new(String::new());
    let b_hp = RwSignal::new(String::new());
    let b_alamat = RwSignal::new(String::new());
    let b_ayah = RwSignal::new(String::new());
    let b_ibu = RwSignal::new(String::new());
    let b_wali = RwSignal::new(String::new());

    let open_edit_modal = Callback::new(move |a: AlumniRow| {
        let sid = a.id_siswa;
        edit_tab.set("kelulusan".into());
        edit_tahun.set(a.tahun_lulus.map(|t| t.to_string()).unwrap_or_default());
        edit_kelas.set(a.kelas_akhir.clone().unwrap_or_default());
        edit_ijazah.set(a.no_ijazah.clone().unwrap_or_default());
        edit_lanjut.set(a.lanjut_ke.clone().unwrap_or_default());
        edit_kerja.set(a.bekerja_di.clone().unwrap_or_default());
        edit_catatan.set(a.catatan_penting.clone().unwrap_or_default());
        edit_row.set(Some(a));
        bio_loaded.set(false);
        bio_detail.set(None);
        spawn_local(async move {
            let url = format!("/api/v1/master/siswa/{sid}");
            match api_get::<SiswaDetail>(&url).await {
                Ok(res) if res.success => {
                    if let Some(d) = res.data {
                        b_nis.set(d.nis.clone());
                        b_nisn.set(d.nisn.clone());
                        b_nama.set(d.nama.clone());
                        b_jk.set(d.jenis_kelamin.clone().unwrap_or_else(|| "L".into()));
                        b_agama.set(d.agama.clone().unwrap_or_default());
                        b_tmp_lhr.set(d.tempat_lahir.clone().unwrap_or_default());
                        b_tgl_lhr.set(d.tanggal_lahir.clone().unwrap_or_default());
                        b_hp.set(d.hp.clone().unwrap_or_default());
                        b_alamat.set(d.alamat.clone().unwrap_or_default());
                        b_ayah.set(d.nama_ayah.clone().unwrap_or_default());
                        b_ibu.set(d.nama_ibu.clone().unwrap_or_default());
                        b_wali.set(d.nama_wali.clone().unwrap_or_default());
                        bio_detail.set(Some(d));
                    }
                    bio_loaded.set(true);
                }
                Ok(res) => {
                    msg.set(Some((false, res.message)));
                    bio_loaded.set(true);
                }
                Err(e) => {
                    msg.set(Some((false, e)));
                    bio_loaded.set(true);
                }
            }
        });
    });

    // Fetch DataAlumniPayload saat filter atau reload berubah
    Effect::new(move |_| {
        let _ = reload.get();
        let flt = filter_status.get();
        let thn = if flt == 2 { filter_tahun.get() } else { 0 };
        let kls = if flt == 2 { filter_kelas.get() } else { String::new() };
        loading.set(true);
        spawn_local(async move {
            let mut url = format!("/api/v1/master/alumni?filter={flt}");
            if thn > 0 {
                url.push_str(&format!("&tahun={thn}"));
            }
            if !kls.is_empty() {
                url.push_str(&format!("&kelas={}", encode_q(&kls)));
            }
            match api_get::<DataAlumniPayload>(&url).await {
                Ok(res) if res.success => {
                    payload.set(res.data);
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
            loading.set(false);
        });
    });

    // Dukungan link legacy `/dataalumni/edit?id=123`
    let auto_opened_id = RwSignal::new(0i32);
    Effect::new(move |_| {
        let qid = query_map
            .get()
            .get("id")
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(0);
        if qid > 0 && auto_opened_id.get_untracked() != qid {
            if let Some(p) = payload.get() {
                if let Some(found) = p.alumnis.into_iter().find(|a| a.id_siswa == qid) {
                    auto_opened_id.set(qid);
                    open_edit_modal.run(found);
                }
            }
        }
    });

    let title_status = Signal::derive(move || match filter_status.get() {
        3 => "Pindah",
        4 => "Keluar",
        _ => "Lulus",
    });

    // Daftar terfilter oleh kata kunci pencarian (client-side cepat seperti DataTables)
    let filtered_alumnis = Memo::new(move |_| {
        let list = payload.get().map(|p| p.alumnis).unwrap_or_default();
        let q = search.get().trim().to_ascii_lowercase();
        if q.is_empty() {
            list
        } else {
            list.into_iter()
                .filter(|a| {
                    a.nama.to_ascii_lowercase().contains(&q)
                        || a.nis.to_ascii_lowercase().contains(&q)
                        || a.nisn.to_ascii_lowercase().contains(&q)
                        || a.kelas_akhir
                            .as_deref()
                            .unwrap_or("")
                            .to_ascii_lowercase()
                            .contains(&q)
                        || a.no_ijazah
                            .as_deref()
                            .unwrap_or("")
                            .to_ascii_lowercase()
                            .contains(&q)
                })
                .collect()
        }
    });

    let on_generate_auto = move |_| {
        let csrf = ctx.csrf_token();
        generating.set(true);
        let req = GenerateAlumniRequest {
            kelas_ids: vec![],
            tahun_lulus: 0,
            auto_from_tp_before: true,
        };
        spawn_local(async move {
            match api_post::<_, u64>("/api/v1/master/alumni/generate", &req, csrf.as_deref()).await {
                Ok(res) => {
                    msg.set(Some((res.success, res.message)));
                    if res.success {
                        reload.update(|n| *n += 1);
                    }
                }
                Err(e) => msg.set(Some((false, e))),
            }
            generating.set(false);
        });
    };

    view! {
        <div>
            <div class="card">
                <div class="card-header purple" style="flex-wrap:wrap; gap:0.6rem;">
                    <div>
                        <div style="font-weight:700; font-size:1.05rem;">"Alumni & Kelulusan"</div>
                        <div style="font-size:0.78rem; color:var(--muted); font-weight:500;">
                            {move || format!("Data Siswa {} — Tahun Pelajaran {}", title_status.get(), payload.get().map(|p| p.tp_active_tahun).unwrap_or_default())}
                        </div>
                    </div>
                    <div style="display:flex; gap:0.45rem; flex-wrap:wrap; align-items:center;">
                        <button
                            type="button"
                            class="btn btn-sm btn-outline"
                            on:click=move |_| reload.update(|n| *n += 1)
                        >"⟳ Reload"</button>
                        <button
                            type="button"
                            class="btn btn-sm btn-outline"
                            on:click=move |_| show_manual_gen.update(|v| *v = !*v)
                        >{move || if show_manual_gen.get() { "Tutup Lulus Manual" } else { "Luluskan Kelas" }}</button>
                        <button
                            type="button"
                            class="btn btn-sm btn-success"
                            on:click=move |_| {
                                c_nama.set(String::new());
                                c_nis.set(String::new());
                                c_nisn.set(String::new());
                                c_jk.set("L".into());
                                c_tahun.set("2026".into());
                                c_kelas.set(String::new());
                                c_ijazah.set(String::new());
                                show_create_modal.set(true);
                            }
                        >"+ Tambah Alumni"</button>
                        <button
                            type="button"
                            class="btn btn-sm btn-primary"
                            disabled=move || {
                                generating.get()
                                    || payload.get().map(|p| p.jumlah_lulus_pending <= 0).unwrap_or(true)
                            }
                            title=move || {
                                let cnt = payload.get().map(|p| p.jumlah_lulus_pending).unwrap_or(0);
                                if cnt > 0 {
                                    format!("Pindahkan {cnt} siswa kelas XII TP sebelumnya ke data alumni")
                                } else {
                                    "Tidak ada siswa kelas XII TP sebelumnya yang menunggu diluluskan".into()
                                }
                            }
                            on:click=on_generate_auto
                        >{move || if generating.get() { "Memproses..." } else { "⚙ Generate Alumni" }}</button>
                    </div>
                </div>

                <div class="card-body">
                    {move || msg.get().map(|(ok, m)| {
                        let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                        view! {
                            <div class=cls style="display:flex; justify-content:space-between; align-items:center; gap:0.5rem;">
                                <span>{m}</span>
                                <button type="button" class="btn btn-sm btn-outline" on:click=move |_| msg.set(None)>"×"</button>
                            </div>
                        }
                    })}

                    // Banner kuning bila ada siswa kelas XII TP sebelumnya yang belum diluluskan (paritas data.php:35-42)
                    {move || payload.get().and_then(|p| {
                        if p.jumlah_lulus_pending > 0 {
                            let tp_prev = p.tp_before_tahun.unwrap_or_else(|| "sebelumnya".into());
                            Some(view! {
                                <div class="alert alert-warn">
                                    "Ada "<strong>{p.jumlah_lulus_pending}</strong>" Siswa yang LULUS pada Tahun Pelajaran "
                                    <strong>{tp_prev}</strong>", silakan klik tombol "
                                    <span class="badge badge-blue">"⚙ Generate Alumni"</span>
                                    " untuk memindahkan siswa lulus ke data alumni."
                                </div>
                            })
                        } else {
                            None
                        }
                    })}

                    // Info box aturan Generate Alumni (paritas data.php:44-57)
                    <div class="alert alert-info">
                        <ul style="margin:0 0 0 1.2rem; font-size:0.82rem; line-height:1.55;">
                            <li><strong>"⚙ Generate Alumni"</strong>" hanya bisa dilakukan pada tahun pelajaran baru."</li>
                            <li>
                                <strong>"⚙ Generate Alumni"</strong>
                                " digunakan untuk membuat data alumni secara otomatis berdasarkan data kelas tingkat akhir tahun pelajaran "
                                <strong>{move || payload.get().and_then(|p| p.tp_before_tahun).unwrap_or_else(|| "sebelumnya".into())}</strong>"."
                            </li>
                        </ul>
                    </div>

                    // Panel opsional luluskan kelas aktif secara manual
                    <Show when=move || show_manual_gen.get()>
                        <div class="toolbar" style="background:#f8fafc; padding:0.75rem; border-radius:10px; border:1px solid var(--border);">
                            <strong style="font-size:0.82rem;">"Luluskan Kelas Manual:"</strong>
                            <div style="min-width:240px;">
                                <SearchSelect
                                    options=Signal::derive(move || {
                                        let mut opts = vec![SelectOption::new("0", "-- Pilih Kelas Tingkat Akhir --")];
                                        if let Some(p) = payload.get() {
                                            for k in p.kelas_aktif_list {
                                                opts.push(SelectOption::new(
                                                    k.id_kelas.to_string(),
                                                    format!("{} ({} siswa)", k.nama_kelas, k.jumlah_siswa),
                                                ));
                                            }
                                        }
                                        opts
                                    })
                                    value=Signal::derive(move || gen_kelas.get().to_string())
                                    on_change=Callback::new(move |v: String| gen_kelas.set(v.parse().unwrap_or(0)))
                                    placeholder="-- Pilih Kelas Tingkat Akhir --"
                                    search_placeholder="Cari kelas..."
                                />
                            </div>
                            <input
                                class="input"
                                type="number"
                                style="max-width:110px;"
                                prop:value=move || gen_tahun.get().to_string()
                                on:input=move |ev| gen_tahun.set(event_target_value(&ev).parse().unwrap_or(2026))
                            />
                            <button
                                type="button"
                                class="btn btn-sm btn-success"
                                disabled=move || generating.get()
                                on:click=move |_| {
                                    let k = gen_kelas.get();
                                    if k <= 0 {
                                        msg.set(Some((false, "Pilih kelas terlebih dahulu.".into())));
                                        return;
                                    }
                                    let csrf = ctx.csrf_token();
                                    generating.set(true);
                                    let req = GenerateAlumniRequest {
                                        kelas_ids: vec![k],
                                        tahun_lulus: gen_tahun.get(),
                                        auto_from_tp_before: false,
                                    };
                                    spawn_local(async move {
                                        match api_post::<_, u64>("/api/v1/master/alumni/generate", &req, csrf.as_deref()).await {
                                            Ok(res) => {
                                                msg.set(Some((res.success, res.message)));
                                                if res.success {
                                                    show_manual_gen.set(false);
                                                    reload.update(|n| *n += 1);
                                                }
                                            }
                                            Err(e) => msg.set(Some((false, e))),
                                        }
                                        generating.set(false);
                                    });
                                }
                            >"Proses Kelulusan"</button>
                        </div>
                    </Show>

                    // Bar Filter (paritas data.php:60-95 — 100% SearchSelect!)
                    <div style="font-weight:600; font-size:0.84rem; margin-bottom:0.5rem; color:var(--text);">
                        "Data Alumni menurut tahun lulus dan kelas akhir"
                    </div>
                    <div class="alumni-filter-grid">
                        <div>
                            <label style="display:block; font-size:0.75rem; font-weight:600; color:var(--muted); margin-bottom:0.25rem;">"Status"</label>
                            <SearchSelect
                                options=Signal::derive(|| vec![
                                    SelectOption::new("2", "Lulus"),
                                    SelectOption::new("3", "Pindah"),
                                    SelectOption::new("4", "Keluar"),
                                ])
                                value=Signal::derive(move || filter_status.get().to_string())
                                on_change=Callback::new(move |v: String| {
                                    let next = v.parse().unwrap_or(2);
                                    filter_status.set(next);
                                    filter_tahun.set(0);
                                    filter_kelas.set(String::new());
                                    page.set(1);
                                })
                                placeholder="Pilih Status"
                                search_placeholder="Cari status..."
                            />
                        </div>

                        <Show when=move || filter_status.get() == 2>
                            <div>
                                <label style="display:block; font-size:0.75rem; font-weight:600; color:var(--muted); margin-bottom:0.25rem;">"Tahun Lulus"</label>
                                <SearchSelect
                                    options=Signal::derive(move || {
                                        let mut opts = vec![SelectOption::new("0", "Semua Tahun")];
                                        if let Some(p) = payload.get() {
                                            for t in p.tahun_lulus_list {
                                                opts.push(SelectOption::new(t.to_string(), t.to_string()));
                                            }
                                        }
                                        opts
                                    })
                                    value=Signal::derive(move || filter_tahun.get().to_string())
                                    on_change=Callback::new(move |v: String| {
                                        filter_tahun.set(v.parse().unwrap_or(0));
                                        page.set(1);
                                    })
                                    placeholder="Semua Tahun"
                                    search_placeholder="Cari tahun lulus..."
                                />
                            </div>
                        </Show>

                        <Show when=move || filter_status.get() == 2>
                            <div>
                                <label style="display:block; font-size:0.75rem; font-weight:600; color:var(--muted); margin-bottom:0.25rem;">"Kelas Akhir"</label>
                                <SearchSelect
                                    options=Signal::derive(move || {
                                        let mut opts = vec![SelectOption::new("", "Semua Kelas Akhir")];
                                        if let Some(p) = payload.get() {
                                            for k in p.kelas_akhir_list {
                                                opts.push(SelectOption::new(k.clone(), k));
                                            }
                                        }
                                        opts
                                    })
                                    value=Signal::derive(move || filter_kelas.get())
                                    on_change=Callback::new(move |v: String| {
                                        filter_kelas.set(v);
                                        page.set(1);
                                    })
                                    placeholder="Semua Kelas Akhir"
                                    search_placeholder="Cari kelas akhir..."
                                />
                            </div>
                        </Show>

                        <div>
                            <label style="display:block; font-size:0.75rem; font-weight:600; color:var(--muted); margin-bottom:0.25rem;">"Cari Alumni"</label>
                            <input
                                class="input"
                                placeholder="Cari nama / NIS / NISN / No. Ijazah..."
                                prop:value=move || search.get()
                                on:input=move |ev| {
                                    search.set(event_target_value(&ev));
                                    page.set(1);
                                }
                            />
                        </div>

                        <div>
                            <label style="display:block; font-size:0.75rem; font-weight:600; color:var(--muted); margin-bottom:0.25rem;">"Tampilkan"</label>
                            <SearchSelect
                                options=Signal::derive(|| vec![
                                    SelectOption::new("10", "10 data"),
                                    SelectOption::new("25", "25 data"),
                                    SelectOption::new("50", "50 data"),
                                    SelectOption::new("100", "100 data"),
                                    SelectOption::new("0", "Semua"),
                                ])
                                value=Signal::derive(move || page_size.get().to_string())
                                on_change=Callback::new(move |v: String| {
                                    page_size.set(v.parse().unwrap_or(10));
                                    page.set(1);
                                })
                                placeholder="10 data"
                                search_placeholder="Jumlah baris..."
                            />
                        </div>
                    </div>

                    // Tabel Data Alumni (paritas data.php:106-166)
                    {move || {
                        let all = filtered_alumnis.get();
                        let is_lulus = filter_status.get() == 2;
                        let st_title = title_status.get();

                        if loading.get() && payload.get().is_none() {
                            return view! { <div class="alert alert-info">"Memuat data alumni..."</div> }.into_any();
                        }

                        if all.is_empty() {
                            let kls_txt = filter_kelas.get();
                            let thn_val = filter_tahun.get();
                            let empty_msg = if is_lulus && (!kls_txt.is_empty() || thn_val > 0) {
                                format!(
                                    "Tidak ada data alumni {st_title} dari kelas {} di tahun {}.",
                                    if kls_txt.is_empty() { "semua kelas" } else { &kls_txt },
                                    if thn_val == 0 { "semua tahun".to_string() } else { thn_val.to_string() }
                                )
                            } else {
                                format!("Tidak ada data siswa berstatus {st_title}.")
                            };
                            return view! { <div class="alert alert-error">{empty_msg}</div> }.into_any();
                        }

                        let total_items = all.len();
                        let ps = page_size.get();
                        let total_pages = if ps == 0 { 1 } else { total_items.div_ceil(ps).max(1) };
                        let cur_page = page.get().clamp(1, total_pages);
                        let start_idx = if ps == 0 { 0 } else { (cur_page - 1) * ps };
                        let end_idx = if ps == 0 { total_items } else { (start_idx + ps).min(total_items) };
                        let slice: Vec<AlumniRow> = all[start_idx..end_idx].to_vec();

                        view! {
                            <div class="table-wrap">
                                <table class="tbl">
                                    <thead>
                                        <tr>
                                            <th style="width:52px; text-align:center;">"No."</th>
                                            <th style="width:125px;">"NISN"</th>
                                            <th style="width:95px;">"NIS"</th>
                                            <th>"Nama Alumni"</th>
                                            <th style="width:140px; text-align:center;">"Kelas Akhir"</th>
                                            <th style="width:125px; text-align:center;">{if is_lulus { "Tahun Lulus" } else if filter_status.get() == 3 { "Tgl Pindah" } else { "Tgl Keluar" }}</th>
                                            {is_lulus.then(|| view! { <th style="width:165px;">"Nomor Ijazah"</th> })}
                                            <th class="th-aksi" style="width:270px;">"Aksi"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {slice.into_iter().enumerate().map(|(idx, a)| {
                                            let row_no = start_idx + idx + 1;
                                            let sid = a.id_siswa;
                                            let a_edit = a.clone();
                                            let thn_or_tgl = if is_lulus {
                                                a.tahun_lulus.map(|t| t.to_string()).unwrap_or_else(|| "-".into())
                                            } else {
                                                let tgl = a.tgl_pindah.clone().unwrap_or_else(|| "-".into());
                                                let ket = a.pindah_ke.clone().or_else(|| a.alasan_pindah.clone()).unwrap_or_default();
                                                if ket.is_empty() { tgl } else { format!("{tgl} ({ket})") }
                                            };
                                            let batal_lbl = format!("Batalkan {st_title}");
                                            view! {
                                                <tr>
                                                    <td style="text-align:center;">{row_no}</td>
                                                    <td style="font-variant-numeric:tabular-nums;">{if a.nisn.is_empty() { "-".to_string() } else { a.nisn.clone() }}</td>
                                                    <td style="font-variant-numeric:tabular-nums;">{a.nis.clone()}</td>
                                                    <td>
                                                        <strong>{a.nama.clone()}</strong>
                                                        {a.jenis_kelamin.clone().filter(|j| !j.is_empty()).map(|j| view! {
                                                            <span class="badge badge-gray" style="margin-left:0.4rem; font-size:0.68rem;">{j}</span>
                                                        })}
                                                    </td>
                                                    <td style="text-align:center;">
                                                        <span class="badge badge-blue">{a.kelas_akhir.clone().unwrap_or_else(|| "-".into())}</span>
                                                    </td>
                                                    <td style="text-align:center;">{thn_or_tgl}</td>
                                                    {is_lulus.then(|| view! {
                                                        <td>{a.no_ijazah.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "-".into())}</td>
                                                    })}
                                                    <td class="td-aksi">
                                                        <div class="aksi-row">
                                                            {move || {
                                                                if confirm_action.get() == Some((sid, "batalkan")) {
                                                                    view! {
                                                                        <button
                                                                            type="button"
                                                                            class="btn aksi-btn btn-info"
                                                                            on:click=move |_| {
                                                                                let csrf = ctx.csrf_token();
                                                                                confirm_action.set(None);
                                                                                spawn_local(async move {
                                                                                    let url = format!("/api/v1/master/alumni/{sid}/batalkan");
                                                                                    match api_post_empty::<()>(&url, csrf.as_deref()).await {
                                                                                        Ok(res) => {
                                                                                            msg.set(Some((res.success, res.message)));
                                                                                            if res.success { reload.update(|n| *n += 1); }
                                                                                        }
                                                                                        Err(e) => msg.set(Some((false, e))),
                                                                                    }
                                                                                });
                                                                            }
                                                                        >"Ya, Aktifkan"</button>
                                                                        <button
                                                                            type="button"
                                                                            class="btn aksi-btn btn-outline"
                                                                            on:click=move |_| confirm_action.set(None)
                                                                        >"Batal"</button>
                                                                    }.into_any()
                                                                } else if confirm_action.get() == Some((sid, "hapus")) {
                                                                    view! {
                                                                        <button
                                                                            type="button"
                                                                            class="btn aksi-btn btn-danger"
                                                                            on:click=move |_| {
                                                                                let csrf = ctx.csrf_token();
                                                                                confirm_action.set(None);
                                                                                spawn_local(async move {
                                                                                    let url = format!("/api/v1/master/alumni/{sid}/delete");
                                                                                    match api_post_empty::<()>(&url, csrf.as_deref()).await {
                                                                                        Ok(res) => {
                                                                                            msg.set(Some((res.success, res.message)));
                                                                                            if res.success { reload.update(|n| *n += 1); }
                                                                                        }
                                                                                        Err(e) => msg.set(Some((false, e))),
                                                                                    }
                                                                                });
                                                                            }
                                                                        >"Ya, Hapus"</button>
                                                                        <button
                                                                            type="button"
                                                                            class="btn aksi-btn btn-outline"
                                                                            on:click=move |_| confirm_action.set(None)
                                                                        >"Batal"</button>
                                                                    }.into_any()
                                                                } else {
                                                                    let ae = a_edit.clone();
                                                                    let bl = batal_lbl.clone();
                                                                    view! {
                                                                        <button
                                                                            type="button"
                                                                            class="btn aksi-btn btn-warning"
                                                                            title="Edit Data & Kelulusan Alumni"
                                                                            on:click=move |_| open_edit_modal.run(ae.clone())
                                                                        >"Edit"</button>
                                                                        <button
                                                                            type="button"
                                                                            class="btn aksi-btn btn-info"
                                                                            title="Aktifkan kembali sebagai siswa aktif"
                                                                            on:click=move |_| confirm_action.set(Some((sid, "batalkan")))
                                                                        >{bl}</button>
                                                                        <button
                                                                            type="button"
                                                                            class="btn aksi-btn btn-danger"
                                                                            title="Hapus / Nonaktifkan Data Alumni"
                                                                            on:click=move |_| confirm_action.set(Some((sid, "hapus")))
                                                                        >"Hapus"</button>
                                                                    }.into_any()
                                                                }
                                                            }}
                                                        </div>
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>

                            <div style="display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:0.65rem; margin-top:0.85rem;">
                                <span style="font-size:0.82rem; color:var(--muted);">
                                    {format!("Menampilkan {} sampai {} dari {} alumni", start_idx + 1, end_idx, total_items)}
                                </span>
                                {(total_pages > 1).then(|| view! {
                                    <div style="display:flex; gap:0.4rem; align-items:center;">
                                        <button
                                            type="button"
                                            class="btn btn-sm btn-outline"
                                            disabled={cur_page <= 1}
                                            on:click=move |_| page.update(|p| *p = p.saturating_sub(1).max(1))
                                        >"← Sebelumnya"</button>
                                        <span style="font-size:0.82rem; font-weight:600;">
                                            {format!("Hal. {cur_page} / {total_pages}")}
                                        </span>
                                        <button
                                            type="button"
                                            class="btn btn-sm btn-outline"
                                            disabled={cur_page >= total_pages}
                                            on:click=move |_| page.update(|p| *p = (*p + 1).min(total_pages))
                                        >"Berikutnya →"</button>
                                    </div>
                                })}
                            </div>
                        }.into_any()
                    }}
                </div>
            </div>

            // Modal 1: Tambah Alumni Manual (paritas data.php:175-299, aman dari event bubbling)
            <Show when=move || show_create_modal.get()>
                <div
                    class="modal-overlay"
                    on:click=move |ev| {
                        if ev.target() == ev.current_target() {
                            show_create_modal.set(false);
                        }
                    }
                >
                    <div class="modal-box">
                        <div class="modal-head">
                            <strong>"Tambah Alumni"</strong>
                            <button
                                type="button"
                                class="btn btn-sm btn-outline"
                                on:click=move |ev| {
                                    ev.stop_propagation();
                                    show_create_modal.set(false);
                                }
                            >"×"</button>
                        </div>
                        <form on:submit=move |ev: leptos::ev::SubmitEvent| {
                            ev.prevent_default();
                            let csrf = ctx.csrf_token();
                            let req = CreateAlumniRequest {
                                nama: c_nama.get_untracked(),
                                nis: Some(c_nis.get_untracked()),
                                nisn: Some(c_nisn.get_untracked()),
                                jenis_kelamin: c_jk.get_untracked(),
                                tahun_lulus: c_tahun.get_untracked().parse().unwrap_or(2026),
                                kelas_akhir: c_kelas.get_untracked(),
                                no_ijazah: Some(c_ijazah.get_untracked()),
                            };
                            creating.set(true);
                            spawn_local(async move {
                                match api_post::<_, i32>("/api/v1/master/alumni/create", &req, csrf.as_deref()).await {
                                    Ok(res) if res.success => {
                                        msg.set(Some((true, res.message)));
                                        show_create_modal.set(false);
                                        reload.update(|n| *n += 1);
                                    }
                                    Ok(res) => msg.set(Some((false, res.message))),
                                    Err(e) => msg.set(Some((false, e))),
                                }
                                creating.set(false);
                            });
                        }>
                            <div class="modal-body">
                                <div class="form-grid">
                                    <div class="form-group">
                                        <label>"Nama Alumni *"</label>
                                        <input class="input" required prop:value=move || c_nama.get() on:input=move |ev| c_nama.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"Jenis Kelamin *"</label>
                                        <SearchSelect
                                            options=Signal::derive(|| vec![
                                                SelectOption::new("L", "Laki-laki"),
                                                SelectOption::new("P", "Perempuan"),
                                            ])
                                            value=Signal::derive(move || c_jk.get())
                                            on_change=Callback::new(move |v: String| c_jk.set(v))
                                            placeholder="Pilih Jenis Kelamin"
                                            search_placeholder="Cari..."
                                        />
                                    </div>
                                    <div class="form-group">
                                        <label>"NIS"</label>
                                        <input class="input" prop:value=move || c_nis.get() on:input=move |ev| c_nis.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"NISN"</label>
                                        <input class="input" prop:value=move || c_nisn.get() on:input=move |ev| c_nisn.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"Tahun Lulus *"</label>
                                        <input class="input" type="number" required prop:value=move || c_tahun.get() on:input=move |ev| c_tahun.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"Kelas Akhir *"</label>
                                        <input class="input" required placeholder="mis. XII Merdeka 1" prop:value=move || c_kelas.get() on:input=move |ev| c_kelas.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group" style="grid-column:1 / -1;">
                                        <label>"Nomor Ijazah"</label>
                                        <input class="input" prop:value=move || c_ijazah.get() on:input=move |ev| c_ijazah.set(event_target_value(&ev)) />
                                    </div>
                                </div>
                            </div>
                            <div class="modal-foot">
                                <button
                                    type="button"
                                    class="btn btn-sm btn-outline"
                                    on:click=move |ev| {
                                        ev.stop_propagation();
                                        show_create_modal.set(false);
                                    }
                                >"Batal"</button>
                                <button type="submit" class="btn btn-sm btn-primary" disabled=move || creating.get()>
                                    {move || if creating.get() { "Menyimpan..." } else { "Simpan Alumni" }}
                                </button>
                            </div>
                        </form>
                    </div>
                </div>
            </Show>

            // Modal 2: Edit Data Kelulusan & Biodata Alumni (paritas edit.php + editKelulusan)
            <Show when=move || edit_row.get().is_some()>
                {move || edit_row.get().map(|er| {
                    let sid = er.id_siswa;
                    let er_nama = er.nama.clone();
                    view! {
                        <div
                            class="modal-overlay"
                            on:click=move |ev| {
                                if ev.target() == ev.current_target() {
                                    edit_row.set(None);
                                }
                            }
                        >
                            <div class="modal-box" style="max-width:740px;">
                                <div class="modal-head">
                                    <strong>{format!("Edit Data Alumni — {er_nama}")}</strong>
                                    <button
                                        type="button"
                                        class="btn btn-sm btn-outline"
                                        on:click=move |ev| {
                                            ev.stop_propagation();
                                            edit_row.set(None);
                                        }
                                    >"×"</button>
                                </div>
                                <div class="modal-body">
                                    <div class="tabs" style="margin-bottom:1rem;">
                                        <button
                                            type="button"
                                            class=move || if edit_tab.get() == "kelulusan" { "tab-btn active" } else { "tab-btn" }
                                            on:click=move |_| edit_tab.set("kelulusan".into())
                                        >"Data Kelulusan"</button>
                                        <button
                                            type="button"
                                            class=move || if edit_tab.get() == "biodata" { "tab-btn active" } else { "tab-btn" }
                                            on:click=move |_| edit_tab.set("biodata".into())
                                        >"Biodata & Orang Tua"</button>
                                    </div>

                                    {move || if edit_tab.get() == "kelulusan" {
                                        view! {
                                            <div class="form-grid">
                                                <div class="form-group">
                                                    <label>"Tahun Lulus"</label>
                                                    <input class="input" type="number" prop:value=move || edit_tahun.get() on:input=move |ev| edit_tahun.set(event_target_value(&ev)) />
                                                </div>
                                                <div class="form-group">
                                                    <label>"Kelas Akhir"</label>
                                                    <input class="input" prop:value=move || edit_kelas.get() on:input=move |ev| edit_kelas.set(event_target_value(&ev)) />
                                                </div>
                                                <div class="form-group">
                                                    <label>"Nomor Ijazah"</label>
                                                    <input class="input" prop:value=move || edit_ijazah.get() on:input=move |ev| edit_ijazah.set(event_target_value(&ev)) />
                                                </div>
                                                <div class="form-group">
                                                    <label>"Lanjut Ke (PT / Instansi)"</label>
                                                    <input class="input" prop:value=move || edit_lanjut.get() on:input=move |ev| edit_lanjut.set(event_target_value(&ev)) />
                                                </div>
                                                <div class="form-group">
                                                    <label>"Bekerja Di"</label>
                                                    <input class="input" prop:value=move || edit_kerja.get() on:input=move |ev| edit_kerja.set(event_target_value(&ev)) />
                                                </div>
                                                <div class="form-group">
                                                    <label>"Catatan Penting"</label>
                                                    <input class="input" prop:value=move || edit_catatan.get() on:input=move |ev| edit_catatan.set(event_target_value(&ev)) />
                                                </div>
                                            </div>
                                        }.into_any()
                                    } else {
                                        if !bio_loaded.get() {
                                            view! { <p style="color:var(--muted);">"Memuat biodata alumni..."</p> }.into_any()
                                        } else {
                                            view! {
                                                <div class="form-grid">
                                                    <div class="form-group"><label>"NIS"</label><input class="input" prop:value=move || b_nis.get() on:input=move |ev| b_nis.set(event_target_value(&ev)) /></div>
                                                    <div class="form-group"><label>"NISN"</label><input class="input" prop:value=move || b_nisn.get() on:input=move |ev| b_nisn.set(event_target_value(&ev)) /></div>
                                                    <div class="form-group"><label>"Nama Lengkap"</label><input class="input" prop:value=move || b_nama.get() on:input=move |ev| b_nama.set(event_target_value(&ev)) /></div>
                                                    <div class="form-group">
                                                        <label>"Jenis Kelamin"</label>
                                                        <SearchSelect
                                                            options=Signal::derive(|| vec![
                                                                SelectOption::new("L", "Laki-laki"),
                                                                SelectOption::new("P", "Perempuan"),
                                                            ])
                                                            value=Signal::derive(move || b_jk.get())
                                                            on_change=Callback::new(move |v: String| b_jk.set(v))
                                                            placeholder="Pilih Jenis Kelamin"
                                                            search_placeholder="Cari..."
                                                        />
                                                    </div>
                                                    <div class="form-group">
                                                        <label>"Agama"</label>
                                                        <SearchSelect
                                                            options=Signal::derive(|| vec![
                                                                SelectOption::new("", "-- Pilih Agama --"),
                                                                SelectOption::new("Islam", "Islam"),
                                                                SelectOption::new("Kristen", "Kristen"),
                                                                SelectOption::new("Protestan", "Protestan"),
                                                                SelectOption::new("Katolik", "Katolik"),
                                                                SelectOption::new("Hindu", "Hindu"),
                                                                SelectOption::new("Budha", "Budha"),
                                                                SelectOption::new("Konghucu", "Konghucu"),
                                                                SelectOption::new("lainnya", "Lainnya"),
                                                            ])
                                                            value=Signal::derive(move || b_agama.get())
                                                            on_change=Callback::new(move |v: String| b_agama.set(v))
                                                            placeholder="-- Pilih Agama --"
                                                            search_placeholder="Cari agama..."
                                                        />
                                                    </div>
                                                    <div class="form-group"><label>"Tempat Lahir"</label><input class="input" prop:value=move || b_tmp_lhr.get() on:input=move |ev| b_tmp_lhr.set(event_target_value(&ev)) /></div>
                                                    <div class="form-group"><label>"Tanggal Lahir"</label><input class="input" type="date" prop:value=move || b_tgl_lhr.get() on:input=move |ev| b_tgl_lhr.set(event_target_value(&ev)) /></div>
                                                    <div class="form-group"><label>"No. HP"</label><input class="input" prop:value=move || b_hp.get() on:input=move |ev| b_hp.set(event_target_value(&ev)) /></div>
                                                    <div class="form-group"><label>"Alamat"</label><input class="input" prop:value=move || b_alamat.get() on:input=move |ev| b_alamat.set(event_target_value(&ev)) /></div>
                                                    <div class="form-group"><label>"Nama Ayah"</label><input class="input" prop:value=move || b_ayah.get() on:input=move |ev| b_ayah.set(event_target_value(&ev)) /></div>
                                                    <div class="form-group"><label>"Nama Ibu"</label><input class="input" prop:value=move || b_ibu.get() on:input=move |ev| b_ibu.set(event_target_value(&ev)) /></div>
                                                    <div class="form-group"><label>"Nama Wali"</label><input class="input" prop:value=move || b_wali.get() on:input=move |ev| b_wali.set(event_target_value(&ev)) /></div>
                                                </div>
                                            }.into_any()
                                        }
                                    }}
                                </div>
                                <div class="modal-foot">
                                    <button
                                        type="button"
                                        class="btn btn-sm btn-outline"
                                        on:click=move |ev| {
                                            ev.stop_propagation();
                                            edit_row.set(None);
                                        }
                                    >"Batal"</button>
                                    <button
                                        type="button"
                                        class="btn btn-sm btn-primary"
                                        disabled=move || edit_saving.get()
                                        on:click=move |ev| {
                                            ev.stop_propagation();
                                            let csrf = ctx.csrf_token();
                                            edit_saving.set(true);
                                            if edit_tab.get_untracked() == "kelulusan" {
                                                let req = UpdateAlumniRequest {
                                                    id_siswa: sid,
                                                    tahun_lulus: edit_tahun.get_untracked().parse().ok(),
                                                    no_ijazah: Some(edit_ijazah.get_untracked()),
                                                    kelas_akhir: Some(edit_kelas.get_untracked()),
                                                    lanjut_ke: Some(edit_lanjut.get_untracked()),
                                                    bekerja_di: Some(edit_kerja.get_untracked()),
                                                    catatan_penting: Some(edit_catatan.get_untracked()),
                                                };
                                                spawn_local(async move {
                                                    match api_post::<_, ()>("/api/v1/master/alumni/update", &req, csrf.as_deref()).await {
                                                        Ok(res) => {
                                                            msg.set(Some((res.success, res.message)));
                                                            if res.success {
                                                                edit_row.set(None);
                                                                reload.update(|n| *n += 1);
                                                            }
                                                        }
                                                        Err(e) => msg.set(Some((false, e))),
                                                    }
                                                    edit_saving.set(false);
                                                });
                                            } else if let Some(d) = bio_detail.get_untracked() {
                                                let req = SaveSiswaRequest {
                                                    id_siswa: Some(sid),
                                                    nis: b_nis.get_untracked(),
                                                    nisn: b_nisn.get_untracked(),
                                                    nama: b_nama.get_untracked(),
                                                    jenis_kelamin: Some(b_jk.get_untracked()),
                                                    username: d.username,
                                                    password: None,
                                                    kelas_awal: Some(d.kelas_awal),
                                                    tahun_masuk: d.tahun_masuk,
                                                    sekolah_asal: d.sekolah_asal,
                                                    tempat_lahir: Some(b_tmp_lhr.get_untracked()),
                                                    tanggal_lahir: Some(b_tgl_lhr.get_untracked()),
                                                    agama: Some(b_agama.get_untracked()),
                                                    hp: Some(b_hp.get_untracked()),
                                                    email: d.email,
                                                    alamat: Some(b_alamat.get_untracked()),
                                                    nama_ayah: Some(b_ayah.get_untracked()),
                                                    nama_ibu: Some(b_ibu.get_untracked()),
                                                    nama_wali: Some(b_wali.get_untracked()),
                                                    nik: Some(d.nik),
                                                    warga_negara: Some(d.warga_negara),
                                                    id_kelas: None,
                                                    status_induk: Some(d.status_induk),
                                                    create_account: Some(false),
                                                };
                                                spawn_local(async move {
                                                    match api_post::<_, i32>("/api/v1/master/siswa", &req, csrf.as_deref()).await {
                                                        Ok(res) => {
                                                            msg.set(Some((res.success, res.message)));
                                                            if res.success {
                                                                edit_row.set(None);
                                                                reload.update(|n| *n += 1);
                                                            }
                                                        }
                                                        Err(e) => msg.set(Some((false, e))),
                                                    }
                                                    edit_saving.set(false);
                                                });
                                            } else {
                                                edit_saving.set(false);
                                            }
                                        }
                                    >{move || if edit_saving.get() { "Menyimpan..." } else { "Simpan Perubahan" }}</button>
                                </div>
                            </div>
                        </div>
                    }
                })}
            </Show>
        </div>
    }
}

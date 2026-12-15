use crate::api::{api_delete, api_get, api_post, api_post_multipart};
use crate::components::docx_import_bar::DocxImportBar;
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::master::{DataGuruPayload, SaveGuruRequest};
use leptos::prelude::*;
use leptos_router::components::A;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{FormData, HtmlInputElement};

#[component]
pub fn MasterGuruPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<DataGuruPayload>::None);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let show_form = RwSignal::new(false);
    let reload = RwSignal::new(0u32);
    let search = RwSignal::new(String::new());

    // Form biodata guru
    let edit_id = RwSignal::new(Option::<i32>::None);
    let nip = RwSignal::new(String::new());
    let nama = RwSignal::new(String::new());
    let kode = RwSignal::new(String::new());
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let email = RwSignal::new(String::new());
    let no_hp = RwSignal::new(String::new());
    let jk = RwSignal::new("L".to_string());
    let foto = RwSignal::new(Option::<String>::None);

    let jk_opts = Signal::derive(|| {
        vec![
            SelectOption::new("L", "Laki-laki"),
            SelectOption::new("P", "Perempuan"),
        ]
    });

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            match api_get::<DataGuruPayload>("/api/v1/master/guru").await {
                Ok(res) if res.success => payload.set(res.data),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let reset_form = move || {
        edit_id.set(None);
        nip.set(String::new());
        nama.set(String::new());
        kode.set(String::new());
        username.set(String::new());
        password.set(String::new());
        email.set(String::new());
        no_hp.set(String::new());
        jk.set("L".into());
        foto.set(None);
    };

    let on_save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let csrf = ctx.csrf_token();
        let req = SaveGuruRequest {
            id_guru: edit_id.get(),
            nip: nip.get(),
            nama_guru: nama.get(),
            kode_guru: (!kode.get().trim().is_empty()).then(|| kode.get()),
            username: (!username.get().trim().is_empty()).then(|| username.get()),
            password: (!password.get().trim().is_empty()).then(|| password.get()),
            email: (!email.get().trim().is_empty()).then(|| email.get()),
            no_hp: (!no_hp.get().trim().is_empty()).then(|| no_hp.get()),
            jenis_kelamin: Some(jk.get()),
            agama: None,
            tempat_lahir: None,
            tgl_lahir: None,
            alamat_jalan: None,
            status_aktif: Some("Aktif".into()),
            create_account: Some(true),
        };
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/master/guru", &req, csrf.as_deref()).await {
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
                <span>"Data Guru & Jabatan"</span>
                <button class="btn btn-sm btn-outline" style="background:#fff; color:#1e293b;" on:click=move |_| {
                    reset_form();
                    show_form.update(|v| *v = !*v);
                }>{move || if show_form.get() { "Tutup Form" } else { "+ Tambah Guru" }}</button>
            </div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <DocxImportBar
                    label="Import Data Guru (Word / Excel)"
                    endpoint="/api/v1/master/guru/import-docx"
                    template_href="/uploads/import/format/format_guru.docx"
                    template_filename="format_guru.docx"
                    xlsx_endpoint="/api/v1/master/guru/import-xlsx"
                    xlsx_template_href="/uploads/import/format/format_guru.xlsx"
                    xlsx_template_filename="format_guru.xlsx"
                    msg=msg
                    on_done=Callback::new(move |_| reload.update(|n| *n += 1))
                />

                <Show when=move || show_form.get()>
                    <div class="card" style="background:#f8fafc;">
                        <div class="card-header">{move || if edit_id.get().is_some() { "Edit Data Guru" } else { "Tambah Guru Baru" }}</div>
                        <div class="card-body">
                            <form on:submit=on_save>
                                <div class="form-grid">
                                    <div class="form-group">
                                        <label>"NIP / NUPTK"</label>
                                        <input class="input" prop:value=move || nip.get() on:input=move |ev| nip.set(event_target_value(&ev)) required />
                                    </div>
                                    <div class="form-group">
                                        <label>"Nama Guru"</label>
                                        <input class="input" prop:value=move || nama.get() on:input=move |ev| nama.set(event_target_value(&ev)) required />
                                    </div>
                                    <div class="form-group">
                                        <label>"Kode Guru"</label>
                                        <input class="input" prop:value=move || kode.get() on:input=move |ev| kode.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"Username"</label>
                                        <input class="input" prop:value=move || username.get() on:input=move |ev| username.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"Password (opsional)"</label>
                                        <input class="input" type="password" prop:value=move || password.get() on:input=move |ev| password.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"Email"</label>
                                        <input class="input" prop:value=move || email.get() on:input=move |ev| email.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"No. HP"</label>
                                        <input class="input" prop:value=move || no_hp.get() on:input=move |ev| no_hp.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"Jenis Kelamin"</label>
                                        <SearchSelect
                                            options=jk_opts
                                            value=Signal::derive(move || jk.get())
                                            on_change=Callback::new(move |v| jk.set(v))
                                            placeholder="Pilih Jenis Kelamin"
                                        />
                                    </div>
                                </div>
                                {move || edit_id.get().map(|gid| view! {
                                    <div style="display:flex; align-items:center; gap:0.85rem; margin:0.75rem 0; padding:0.7rem; background:#fff; border:1px solid var(--border); border-radius:10px; flex-wrap:wrap;">
                                        <div class="img-thumb-preview" style="width:64px; height:64px;">
                                            {move || match foto.get().filter(|s| !s.trim().is_empty()) {
                                                Some(p) => {
                                                    let src = if p.starts_with('/') { p } else { format!("/{p}") };
                                                    view! { <img src=src alt="Foto Guru" /> }.into_any()
                                                }
                                                None => view! { <span class="muted" style="font-size:0.7rem;">"No Foto"</span> }.into_any(),
                                            }}
                                        </div>
                                        <div style="display:flex; gap:0.45rem; flex-wrap:wrap; align-items:center;">
                                            <label class="btn btn-sm btn-outline" style="cursor:pointer;">
                                                "Upload Foto Guru"
                                                <input type="file" accept="image/png,image/jpeg,image/webp,image/gif" style="display:none;" on:change=move |ev| {
                                                    let Some(inp) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
                                                    let Some(file) = inp.files().and_then(|fl| fl.get(0)) else { return };
                                                    let Ok(form) = FormData::new() else { return };
                                                    let _ = form.append_with_blob_and_filename("file", &file, &file.name());
                                                    let csrf = ctx.csrf_token();
                                                    spawn_local(async move {
                                                        let url = format!("/api/v1/master/guru/{gid}/upload-foto");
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
                                                    let url = format!("/api/v1/master/guru/{gid}/foto");
                                                    if let Ok(r) = api_delete::<()>(&url, csrf.as_deref()).await {
                                                        if r.success {
                                                            foto.set(None);
                                                            reload.update(|n| *n += 1);
                                                        }
                                                        msg.set(Some((r.success, r.message)));
                                                    }
                                                });
                                            }>"Hapus Foto"</button>
                                        </div>
                                    </div>
                                })}
                                <div style="display:flex; gap:0.5rem;">
                                    <button class="btn btn-primary" type="submit">"Simpan Guru"</button>
                                    <button class="btn btn-outline" type="button" on:click=move |_| show_form.set(false)>"Batal"</button>
                                </div>
                            </form>
                        </div>
                    </div>
                </Show>

                <div class="toolbar">
                    <input
                        class="input"
                        style="max-width:300px;"
                        placeholder="Cari nama guru / NIP / jabatan..."
                        prop:value=move || search.get()
                        on:input=move |ev| search.set(event_target_value(&ev))
                    />
                </div>

                {move || {
                    let Some(p) = payload.get() else {
                        return view! { <p>"Memuat data guru..."</p> }.into_any();
                    };
                    let q = search.get().trim().to_ascii_lowercase();
                    let list: Vec<_> = p
                        .guru_list
                        .into_iter()
                        .filter(|g| {
                            q.is_empty()
                                || g.nama_guru.to_ascii_lowercase().contains(&q)
                                || g.nip.to_ascii_lowercase().contains(&q)
                                || g.nama_jabatan.as_deref().unwrap_or("").to_ascii_lowercase().contains(&q)
                        })
                        .collect();
                    view! {
                        <div class="table-wrap">
                            <table class="tbl">
                                <thead>
                                    <tr>
                                        <th style="width:45px;">"No"</th>
                                        <th>"NIP"</th>
                                        <th>"Nama Guru"</th>
                                        <th>"Jabatan"</th>
                                        <th>"Wali Kelas"</th>
                                        <th>"Mapel & Ekstra Diampu"</th>
                                        <th>"Akun"</th>
                                        <th style="width:230px;">"Aksi"</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {list.into_iter().enumerate().map(|(i, g)| {
                                        let g_edit = g.clone();
                                        let gid = g.id_guru;
                                        let jab_href = format!("/dataguru/editJabatan/{gid}");
                                        let mut badges: Vec<(bool, String)> = g
                                            .mapel_kelas
                                            .iter()
                                            .map(|m| (false, format!("{} ({} kls)", m.nama_mapel, m.kelas_ids.len())))
                                            .collect();
                                        for e in &g.ekstra_kelas {
                                            badges.push((true, format!("{} ({} kls)", e.nama_ekstra, e.kelas_ids.len())));
                                        }
                                        view! {
                                            <tr>
                                                <td>{i + 1}</td>
                                                <td>{g.nip.clone()}</td>
                                                <td><strong>{g.nama_guru.clone()}</strong></td>
                                                <td><span class="badge badge-blue">{g.nama_jabatan.clone().unwrap_or_else(|| "Guru".into())}</span></td>
                                                <td>{g.wali_kelas_nama.clone().unwrap_or_else(|| "-".into())}</td>
                                                <td>
                                                    <div class="pill-list">
                                                        {if badges.is_empty() {
                                                            view! { <span style="color:var(--muted);">"-"</span> }.into_any()
                                                        } else {
                                                            badges.into_iter().map(|(is_ek, b)| {
                                                                let cls = if is_ek { "badge badge-amber" } else { "badge badge-gray" };
                                                                view! { <span class=cls>{b}</span> }
                                                            }).collect_view().into_any()
                                                        }}
                                                    </div>
                                                </td>
                                                <td>
                                                    {if g.active_account {
                                                        view! { <span class="badge badge-green">"Aktif"</span> }.into_any()
                                                    } else {
                                                        view! { <span class="badge badge-gray">"Nonaktif"</span> }.into_any()
                                                    }}
                                                </td>
                                                <td class="td-aksi">
                                                    <div class="aksi-row">
                                                        <A href=jab_href attr:class="btn btn-sm btn-primary aksi-btn">"Jabatan"</A>
                                                        <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                            edit_id.set(Some(g_edit.id_guru));
                                                            nip.set(g_edit.nip.clone());
                                                            nama.set(g_edit.nama_guru.clone());
                                                            kode.set(g_edit.kode_guru.clone().unwrap_or_default());
                                                            username.set(g_edit.username.clone().unwrap_or_default());
                                                            password.set(String::new());
                                                            email.set(g_edit.email.clone().unwrap_or_default());
                                                            no_hp.set(g_edit.no_hp.clone().unwrap_or_default());
                                                            jk.set(g_edit.jenis_kelamin.clone().unwrap_or_else(|| "L".into()));
                                                            foto.set(g_edit.foto.clone());
                                                            show_form.set(true);
                                                        }>"Edit"</button>
                                                        <button class="btn btn-sm btn-danger aksi-btn" on:click=move |_| {
                                                            let csrf = ctx.csrf_token();
                                                            spawn_local(async move {
                                                                let url = format!("/api/v1/master/guru/{gid}");
                                                                match api_delete::<()>(&url, csrf.as_deref()).await {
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
                    }.into_any()
                }}
            </div>
        </div>
    }
}

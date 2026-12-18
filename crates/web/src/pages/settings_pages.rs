use crate::api::{api_delete, api_get, api_post, api_post_multipart, encode_q};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::api::PaginatedResponse;
use cbt_shared::auth::{SessionBootstrap, UserRole};
use cbt_shared::settings::{
    ActivityLogDetailRow, CreateCommentRequest, CreatePostRequest, PengumumanPayload,
    SaveRunningTextRequest, SaveSchoolProfileRequest, SchoolProfile,
};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{FormData, HtmlInputElement};

#[component]
pub fn SekolahPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let loaded = RwSignal::new(false);

    let kode_sekolah = RwSignal::new(String::new());
    let sekolah = RwSignal::new(String::new());
    let npsn = RwSignal::new(String::new());
    let nss = RwSignal::new(String::new());
    let jenjang = RwSignal::new(3i32);
    let kepsek = RwSignal::new(String::new());
    let nip = RwSignal::new(String::new());
    let alamat = RwSignal::new(String::new());
    let desa = RwSignal::new(String::new());
    let kecamatan = RwSignal::new(String::new());
    let kota = RwSignal::new(String::new());
    let provinsi = RwSignal::new(String::new());
    let telp = RwSignal::new(String::new());
    let fax = RwSignal::new(String::new());
    let web = RwSignal::new(String::new());
    let email = RwSignal::new(String::new());
    let nama_aplikasi = RwSignal::new(String::new());
    let waktu = RwSignal::new(String::new());
    let server = RwSignal::new(String::new());
    let satuan = RwSignal::new(String::new());
    let anti_cheat = RwSignal::new(true);
    let logo_kiri = RwSignal::new(Option::<String>::None);
    let logo_kanan = RwSignal::new(Option::<String>::None);
    let tanda_tangan = RwSignal::new(Option::<String>::None);
    let uploading = RwSignal::new(false);

    Effect::new(move |_| {
        spawn_local(async move {
            match api_get::<SchoolProfile>("/api/v1/settings/sekolah").await {
                Ok(res) if res.success => {
                    if let Some(p) = res.data {
                        kode_sekolah.set(p.kode_sekolah);
                        sekolah.set(p.sekolah);
                        npsn.set(p.npsn);
                        nss.set(p.nss);
                        jenjang.set(p.jenjang);
                        kepsek.set(p.kepsek);
                        nip.set(p.nip);
                        alamat.set(p.alamat);
                        desa.set(p.desa);
                        kecamatan.set(p.kecamatan);
                        kota.set(p.kota);
                        provinsi.set(p.provinsi);
                        telp.set(p.telp);
                        fax.set(p.fax);
                        web.set(p.web);
                        email.set(p.email);
                        nama_aplikasi.set(p.nama_aplikasi);
                        waktu.set(p.waktu);
                        server.set(p.server);
                        satuan.set(p.satuan_pendidikan);
                        anti_cheat.set(p.anti_cheat_active);
                        logo_kiri.set(p.logo_kiri);
                        logo_kanan.set(p.logo_kanan);
                        tanda_tangan.set(p.tanda_tangan);
                        loaded.set(true);
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let upload_slot = move |slot: &'static str, target_sig: RwSignal<Option<String>>, ev: leptos::ev::Event| {
        let Some(input) = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else {
            return;
        };
        let Some(file) = input.files().and_then(|fl| fl.get(0)) else {
            return;
        };
        let Ok(form) = FormData::new() else { return };
        let _ = form.append_with_str("slot", slot);
        let _ = form.append_with_blob_and_filename("file", &file, &file.name());
        let csrf = ctx.csrf_token();
        uploading.set(true);
        spawn_local(async move {
            match api_post_multipart::<String>("/api/v1/settings/sekolah/upload-image", &form, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    if let Some(path) = res.data {
                        target_sig.set(Some(path));
                    }
                    msg.set(Some((true, res.message)));
                    if let Ok(me) = api_get::<SessionBootstrap>("/api/v1/auth/me").await {
                        if let Some(boot) = me.data {
                            ctx.session.set(Some(boot));
                        }
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
            uploading.set(false);
        });
    };

    let on_save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let csrf = ctx.csrf_token();
        let req = SaveSchoolProfileRequest {
            kode_sekolah: kode_sekolah.get(),
            sekolah: sekolah.get(),
            npsn: npsn.get(),
            nss: nss.get(),
            jenjang: jenjang.get(),
            kepsek: kepsek.get(),
            nip: nip.get(),
            alamat: alamat.get(),
            desa: desa.get(),
            kecamatan: kecamatan.get(),
            kota: kota.get(),
            provinsi: provinsi.get(),
            kode_pos: None,
            telp: telp.get(),
            fax: fax.get(),
            web: web.get(),
            email: email.get(),
            nama_aplikasi: nama_aplikasi.get(),
            waktu: waktu.get(),
            server: server.get(),
            satuan_pendidikan: satuan.get(),
            anti_cheat_active: anti_cheat.get(),
        };
        spawn_local(async move {
            match api_post::<_, ()>("/api/v1/settings/sekolah", &req, csrf.as_deref()).await {
                Ok(res) => {
                    let ok = res.success;
                    msg.set(Some((ok, res.message)));
                    if ok {
                        if let Ok(me) = api_get::<SessionBootstrap>("/api/v1/auth/me").await {
                            if let Some(boot) = me.data {
                                ctx.session.set(Some(boot));
                            }
                        }
                    }
                }
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Profile Sekolah & Pengaturan Aplikasi"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <Show when=move || loaded.get() fallback=|| view! { <p>"Memuat profil sekolah..."</p> }>
                    <div class="img-upload-grid" style="margin-bottom:1.25rem;">
                        <div class="img-upload-card">
                            <div style="font-weight:600; font-size:0.84rem;">"Logo Kiri (Sidebar & Favicon)"</div>
                            <div class="img-thumb-preview">
                                {move || match logo_kiri.get().filter(|s| !s.trim().is_empty()) {
                                    Some(l) => {
                                        let src = if l.starts_with('/') { l } else { format!("/{l}") };
                                        view! { <img src=src alt="Logo Kiri" /> }.into_any()
                                    }
                                    None => view! { <span class="muted">"Belum ada"</span> }.into_any(),
                                }}
                            </div>
                            <label class="btn btn-sm btn-outline" style="cursor:pointer;">
                                {move || if uploading.get() { "Mengunggah..." } else { "Upload Logo Kiri" }}
                                <input type="file" accept="image/png,image/jpeg,image/webp,image/gif" style="display:none;" on:change=move |ev| upload_slot("logo_kiri", logo_kiri, ev) />
                            </label>
                        </div>

                        <div class="img-upload-card">
                            <div style="font-weight:600; font-size:0.84rem;">"Logo Kanan (Kop Dokumen)"</div>
                            <div class="img-thumb-preview">
                                {move || match logo_kanan.get().filter(|s| !s.trim().is_empty()) {
                                    Some(l) => {
                                        let src = if l.starts_with('/') { l } else { format!("/{l}") };
                                        view! { <img src=src alt="Logo Kanan" /> }.into_any()
                                    }
                                    None => view! { <span class="muted">"Belum ada"</span> }.into_any(),
                                }}
                            </div>
                            <label class="btn btn-sm btn-outline" style="cursor:pointer;">
                                {move || if uploading.get() { "Mengunggah..." } else { "Upload Logo Kanan" }}
                                <input type="file" accept="image/png,image/jpeg,image/webp,image/gif" style="display:none;" on:change=move |ev| upload_slot("logo_kanan", logo_kanan, ev) />
                            </label>
                        </div>

                        <div class="img-upload-card">
                            <div style="font-weight:600; font-size:0.84rem;">"Tanda Tangan Kepala Sekolah"</div>
                            <div class="img-thumb-preview">
                                {move || match tanda_tangan.get().filter(|s| !s.trim().is_empty()) {
                                    Some(l) => {
                                        let src = if l.starts_with('/') { l } else { format!("/{l}") };
                                        view! { <img src=src alt="Tanda Tangan Kepsek" /> }.into_any()
                                    }
                                    None => view! { <span class="muted">"Belum ada"</span> }.into_any(),
                                }}
                            </div>
                            <label class="btn btn-sm btn-outline" style="cursor:pointer;">
                                {move || if uploading.get() { "Mengunggah..." } else { "Upload Tanda Tangan" }}
                                <input type="file" accept="image/png,image/jpeg,image/webp,image/gif" style="display:none;" on:change=move |ev| upload_slot("tanda_tangan", tanda_tangan, ev) />
                            </label>
                        </div>
                    </div>

                    <form on:submit=on_save>
                        <div class="form-grid">
                            <div class="form-group">
                                <label>"Nama Aplikasi"</label>
                                <input class="input" prop:value=move || nama_aplikasi.get() on:input=move |ev| nama_aplikasi.set(event_target_value(&ev)) required />
                            </div>
                            <div class="form-group">
                                <label>"Nama Sekolah"</label>
                                <input class="input" prop:value=move || sekolah.get() on:input=move |ev| sekolah.set(event_target_value(&ev)) required />
                            </div>
                            <div class="form-group">
                                <label>"Kode Sekolah"</label>
                                <input class="input" prop:value=move || kode_sekolah.get() on:input=move |ev| kode_sekolah.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"NPSN"</label>
                                <input class="input" prop:value=move || npsn.get() on:input=move |ev| npsn.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"NSS"</label>
                                <input class="input" prop:value=move || nss.get() on:input=move |ev| nss.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"Jenjang"</label>
                                <SearchSelect
                                    options=Signal::derive(|| vec![
                                        SelectOption::new("1", "SD / MI"),
                                        SelectOption::new("2", "SMP / MTs"),
                                        SelectOption::new("3", "SMA / MA / SMK"),
                                    ])
                                    value=Signal::derive(move || jenjang.get().to_string())
                                    on_change=Callback::new(move |v: String| jenjang.set(v.parse().unwrap_or(3)))
                                    placeholder="Pilih Jenjang"
                                />
                            </div>
                            <div class="form-group">
                                <label>"Kepala Sekolah"</label>
                                <input class="input" prop:value=move || kepsek.get() on:input=move |ev| kepsek.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"NIP Kepala Sekolah"</label>
                                <input class="input" prop:value=move || nip.get() on:input=move |ev| nip.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"Alamat"</label>
                                <input class="input" prop:value=move || alamat.get() on:input=move |ev| alamat.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"Desa / Kelurahan"</label>
                                <input class="input" prop:value=move || desa.get() on:input=move |ev| desa.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"Kecamatan"</label>
                                <input class="input" prop:value=move || kecamatan.get() on:input=move |ev| kecamatan.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"Kota / Kabupaten"</label>
                                <input class="input" prop:value=move || kota.get() on:input=move |ev| kota.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"Provinsi"</label>
                                <input class="input" prop:value=move || provinsi.get() on:input=move |ev| provinsi.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"Telepon"</label>
                                <input class="input" prop:value=move || telp.get() on:input=move |ev| telp.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"Email"</label>
                                <input class="input" prop:value=move || email.get() on:input=move |ev| email.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"Website"</label>
                                <input class="input" prop:value=move || web.get() on:input=move |ev| web.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"Zona Waktu / Server"</label>
                                <input class="input" prop:value=move || waktu.get() on:input=move |ev| waktu.set(event_target_value(&ev)) />
                            </div>
                            <div class="form-group">
                                <label>"Anti-Cheat CBT"</label>
                                <SearchSelect
                                    options=Signal::derive(|| vec![
                                        SelectOption::new("1", "Aktif (Catat & Monitor Pelanggaran)"),
                                        SelectOption::new("0", "Nonaktif"),
                                    ])
                                    value=Signal::derive(move || if anti_cheat.get() { "1".to_string() } else { "0".to_string() })
                                    on_change=Callback::new(move |v: String| anti_cheat.set(v == "1"))
                                    placeholder="Pilih Status Anti-Cheat"
                                />
                            </div>
                        </div>
                        <button class="btn btn-primary" type="submit">"Simpan Profil Sekolah"</button>
                    </form>
                </Show>
            </div>
        </div>
    }
}

#[component]
pub fn PengumumanPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<PengumumanPayload>::None);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    let kepada = RwSignal::new("semua".to_string());
    let post_text = RwSignal::new(String::new());
    let rt_text = RwSignal::new(String::new());

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            match api_get::<PengumumanPayload>("/api/v1/settings/pengumuman").await {
                Ok(res) if res.success => payload.set(res.data),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let is_admin = move || ctx.session.get().map(|s| s.user.role == UserRole::Admin).unwrap_or(false);
    let can_post = move || {
        ctx.session
            .get()
            .map(|s| matches!(s.user.role, UserRole::Admin | UserRole::Guru))
            .unwrap_or(false)
    };

    view! {
        {move || msg.get().map(|(ok, m)| {
            let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
            view! { <div class=cls>{m}</div> }
        })}

        <div class="grid-2">
            <div class="card">
                <div class="card-header blue"><span>"Pengumuman"</span></div>
                <div class="card-body">
                    <Show when=can_post>
                        <form
                            style="margin-bottom:1.25rem;"
                            on:submit=move |ev: leptos::ev::SubmitEvent| {
                                ev.prevent_default();
                                let csrf = ctx.csrf_token();
                                let req = CreatePostRequest {
                                    kepada: kepada.get(),
                                    text: post_text.get(),
                                };
                                spawn_local(async move {
                                    match api_post::<_, i32>("/api/v1/settings/pengumuman", &req, csrf.as_deref()).await {
                                        Ok(res) if res.success => {
                                            msg.set(Some((true, res.message)));
                                            post_text.set(String::new());
                                            reload.update(|n| *n += 1);
                                        }
                                        Ok(res) => msg.set(Some((false, res.message))),
                                        Err(e) => msg.set(Some((false, e))),
                                    }
                                });
                            }
                        >
                            <div class="form-group">
                                <label>"Kepada"</label>
                                <SearchSelect
                                    options=Signal::derive(|| vec![
                                        SelectOption::new("semua", "Semua (Guru & Siswa)"),
                                        SelectOption::new("guru", "Guru Saja"),
                                        SelectOption::new("siswa", "Siswa Saja"),
                                    ])
                                    value=Signal::derive(move || kepada.get())
                                    on_change=Callback::new(move |v: String| kepada.set(v))
                                    placeholder="Pilih Penerima"
                                />
                            </div>
                            <div class="form-group">
                                <label>"Isi Pengumuman"</label>
                                <textarea class="input" rows="3" prop:value=move || post_text.get() on:input=move |ev| post_text.set(event_target_value(&ev)) required />
                            </div>
                            <button class="btn btn-primary" type="submit">"Terbitkan Pengumuman"</button>
                        </form>
                    </Show>

                    {move || {
                        let Some(p) = payload.get() else {
                            return view! { <p>"Memuat pengumuman..."</p> }.into_any();
                        };
                        if p.posts.is_empty() {
                            return view! { <p style="color:var(--muted);">"Belum ada pengumuman."</p> }.into_any();
                        }
                        let my_uid = ctx.session.get_untracked().map(|s| s.user.user_id as i32).unwrap_or(-1);
                        let is_adm = is_admin();
                        p.posts.into_iter().map(|post| {
                            let pid = post.id_post;
                            let can_del = is_adm || post.dari == my_uid;
                            let post_comment = RwSignal::new(String::new());
                            view! {
                                <div class="card" style="margin-bottom:0.85rem;">
                                    <div class="card-header">
                                        <div>
                                            <strong>{post.dari_nama}</strong>
                                            <span class="badge badge-blue" style="margin-left:0.45rem;">{format!("Kepada: {}", post.kepada)}</span>
                                            <div style="font-size:0.74rem; color:var(--muted); font-weight:400;">{post.tanggal}</div>
                                        </div>
                                        {can_del.then(|| view! {
                                            <button class="btn btn-sm btn-danger" on:click=move |_| {
                                                let csrf = ctx.csrf_token();
                                                spawn_local(async move {
                                                    let url = format!("/api/v1/settings/pengumuman/{pid}");
                                                    if let Ok(res) = api_delete::<()>(&url, csrf.as_deref()).await {
                                                        msg.set(Some((res.success, res.message)));
                                                        reload.update(|n| *n += 1);
                                                    }
                                                });
                                            }>"Hapus"</button>
                                        })}
                                    </div>
                                    <div class="card-body">
                                        <p style="white-space:pre-wrap; margin-bottom:0.75rem;">{post.text}</p>
                                        {post.comments.into_iter().map(|c| view! {
                                            <div style="background:#f8fafc; padding:0.5rem 0.7rem; border-radius:6px; margin-bottom:0.4rem; font-size:0.82rem;">
                                                <strong>{c.dari_nama}</strong>": "{c.text}
                                                <div style="font-size:0.72rem; color:var(--muted);">{c.tanggal}</div>
                                            </div>
                                        }).collect_view()}
                                        <div style="display:flex; gap:0.4rem; margin-top:0.5rem;">
                                            <input class="input" placeholder="Tulis komentar..." prop:value=move || post_comment.get() on:input=move |ev| post_comment.set(event_target_value(&ev)) />
                                            <button class="btn btn-sm btn-outline" on:click=move |_| {
                                                let txt = post_comment.get();
                                                if txt.trim().is_empty() { return; }
                                                let csrf = ctx.csrf_token();
                                                let req = CreateCommentRequest { id_post: pid, text: txt };
                                                spawn_local(async move {
                                                    if let Ok(res) = api_post::<_, i32>("/api/v1/settings/pengumuman/comment", &req, csrf.as_deref()).await {
                                                        if res.success {
                                                            post_comment.set(String::new());
                                                            reload.update(|n| *n += 1);
                                                        }
                                                    }
                                                });
                                            }>"Kirim"</button>
                                        </div>
                                    </div>
                                </div>
                            }
                        }).collect_view().into_any()
                    }}
                </div>
            </div>

            <div class="card">
                <div class="card-header purple"><span>"Running Text (Teks Berjalan Dashboard)"</span></div>
                <div class="card-body">
                    <Show when=is_admin>
                        <form
                            style="display:flex; gap:0.5rem; margin-bottom:1rem;"
                            on:submit=move |ev: leptos::ev::SubmitEvent| {
                                ev.prevent_default();
                                let csrf = ctx.csrf_token();
                                let req = SaveRunningTextRequest { id_text: None, text: rt_text.get() };
                                spawn_local(async move {
                                    match api_post::<_, i32>("/api/v1/settings/running-text", &req, csrf.as_deref()).await {
                                        Ok(res) if res.success => {
                                            msg.set(Some((true, res.message)));
                                            rt_text.set(String::new());
                                            reload.update(|n| *n += 1);
                                        }
                                        Ok(res) => msg.set(Some((false, res.message))),
                                        Err(e) => msg.set(Some((false, e))),
                                    }
                                });
                            }
                        >
                            <input class="input" placeholder="Teks berjalan di dashboard..." prop:value=move || rt_text.get() on:input=move |ev| rt_text.set(event_target_value(&ev)) required />
                            <button class="btn btn-primary" type="submit">"+ Tambah"</button>
                        </form>
                    </Show>

                    <div class="table-wrap">
                        <table class="tbl">
                            <thead><tr><th>"Teks Berjalan"</th><th style="width:90px;">"Aksi"</th></tr></thead>
                            <tbody>
                                {move || {
                                    let list = payload.get().map(|p| p.running_texts).unwrap_or_default();
                                    if list.is_empty() {
                                        view! { <tr><td colspan="2" style="text-align:center; color:var(--muted);">"Belum ada running text."</td></tr> }.into_any()
                                    } else {
                                        list.into_iter().map(|rt| {
                                            let rid = rt.id_text;
                                            view! {
                                                <tr>
                                                    <td>{rt.text}</td>
                                                    <td>
                                                        {is_admin().then(|| view! {
                                                            <button class="btn btn-sm btn-danger" on:click=move |_| {
                                                                let csrf = ctx.csrf_token();
                                                                spawn_local(async move {
                                                                    let url = format!("/api/v1/settings/running-text/{rid}");
                                                                    if let Ok(res) = api_delete::<()>(&url, csrf.as_deref()).await {
                                                                        msg.set(Some((res.success, res.message)));
                                                                        reload.update(|n| *n += 1);
                                                                    }
                                                                });
                                                            }>"Hapus"</button>
                                                        })}
                                                    </td>
                                                </tr>
                                            }
                                        }).collect_view().into_any()
                                    }
                                }}
                            </tbody>
                        </table>
                    </div>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn LogsPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let rows = RwSignal::new(Vec::<ActivityLogDetailRow>::new());
    let total = RwSignal::new(0u64);
    let page = RwSignal::new(1u32);
    let search = RwSignal::new(String::new());
    let group_id = RwSignal::new(0i32);
    let err_msg = RwSignal::new(Option::<String>::None);

    Effect::new(move |_| {
        let p = page.get();
        let q = encode_q(&search.get());
        let g = group_id.get();
        spawn_local(async move {
            let url = format!("/api/v1/settings/logs?q={q}&group_id={g}&page={p}&per_page=30");
            match api_get::<PaginatedResponse<ActivityLogDetailRow>>(&url).await {
                Ok(res) if res.success => {
                    err_msg.set(None);
                    if let Some(d) = res.data {
                        total.set(d.total);
                        rows.set(d.items);
                    }
                }
                Ok(res) => err_msg.set(Some(res.message)),
                Err(e) => err_msg.set(Some(e)),
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>{move || format!("Log Aktivitas Sistem ({} entri)", total.get())}</span>
            </div>
            <div class="card-body">
                {move || err_msg.get().map(|m| view! { <div class="alert alert-error">{m}</div> })}
                <div class="toolbar">
                    <input
                        class="input"
                        style="max-width:280px;"
                        placeholder="Cari username / deskripsi / IP..."
                        prop:value=move || search.get()
                        on:input=move |ev| { search.set(event_target_value(&ev)); page.set(1); }
                    />
                    {move || (ctx.session.get().map(|s| s.user.role) == Some(cbt_shared::auth::UserRole::Admin)).then(|| view! {
                        <SearchSelect
                            style="max-width:190px;"
                            options=Signal::derive(|| vec![
                                SelectOption::new("0", "Semua Grup"),
                                SelectOption::new("1", "Admin"),
                                SelectOption::new("2", "Guru"),
                                SelectOption::new("3", "Siswa"),
                            ])
                            value=Signal::derive(move || group_id.get().to_string())
                            on_change=Callback::new(move |v: String| {
                                group_id.set(v.parse().unwrap_or(0));
                                page.set(1);
                            })
                            placeholder="Semua Grup"
                        />
                    })}
                </div>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th>"Waktu"</th>
                                <th>"Pengguna"</th>
                                <th>"Grup"</th>
                                <th>"Aktivitas"</th>
                                <th>"IP Address"</th>
                                <th>"Perangkat"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || rows.get().into_iter().map(|l| view! {
                                <tr>
                                    <td style="white-space:nowrap;">{l.log_time}</td>
                                    <td><strong>{l.nama}</strong><div style="font-size:0.74rem; color:var(--muted);">{l.username}</div></td>
                                    <td><span class="badge badge-blue">{l.name_group}</span></td>
                                    <td>{l.log_desc}</td>
                                    <td>{l.address}</td>
                                    <td style="max-width:220px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap;">{l.agent}</td>
                                </tr>
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>

                <div style="display:flex; gap:0.5rem; margin-top:0.85rem; align-items:center;">
                    <button class="btn btn-sm btn-outline" disabled={move || page.get() <= 1} on:click=move |_| page.update(|p| *p = p.saturating_sub(1).max(1))>"← Sebelumnya"</button>
                    <span style="font-size:0.84rem;">{move || format!("Halaman {}", page.get())}</span>
                    <button class="btn btn-sm btn-outline" disabled={move || (page.get() as u64) * 30 >= total.get()} on:click=move |_| page.update(|p| *p += 1)>"Berikutnya →"</button>
                </div>
            </div>
        </div>
    }
}

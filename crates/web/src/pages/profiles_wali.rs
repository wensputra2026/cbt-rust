use crate::api::{api_delete, api_get, api_post};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::school_extra::{
    GuruProfileDto, SaveGuruProfileRequest, SaveKelasStrukturRequest, SaveWaliCatatanRequest,
    SiswaSelfPayload, WaliPayload,
};
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn GuruProfilePage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let loaded = RwSignal::new(false);
    let msg = RwSignal::new(Option::<(bool, String)>::None);

    let nip = RwSignal::new(String::new());
    let nama = RwSignal::new(String::new());
    let email = RwSignal::new(String::new());
    let no_hp = RwSignal::new(String::new());
    let tmp_lhr = RwSignal::new(String::new());
    let tgl_lhr = RwSignal::new(String::new());
    let agama = RwSignal::new(String::new());
    let alamat = RwSignal::new(String::new());
    let nuptk = RwSignal::new(String::new());

    Effect::new(move |_| {
        spawn_local(async move {
            match api_get::<GuruProfileDto>("/api/v1/profile/guru").await {
                Ok(res) if res.success => {
                    if let Some(g) = res.data {
                        nip.set(g.nip);
                        nama.set(g.nama_guru);
                        email.set(g.email.unwrap_or_default());
                        no_hp.set(g.no_hp.unwrap_or_default());
                        tmp_lhr.set(g.tempat_lahir.unwrap_or_default());
                        tgl_lhr.set(g.tgl_lahir.unwrap_or_default());
                        agama.set(g.agama.unwrap_or_default());
                        alamat.set(g.alamat_jalan.unwrap_or_default());
                        nuptk.set(g.nuptk.unwrap_or_default());
                        loaded.set(true);
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Profil Guru"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}
                <Show when=move || loaded.get() fallback=|| view! { <p>"Memuat profil guru..."</p> }>
                    <form on:submit=move |ev: leptos::ev::SubmitEvent| {
                        ev.prevent_default();
                        let csrf = ctx.csrf_token();
                        let req = SaveGuruProfileRequest {
                            nama_guru: nama.get(),
                            email: Some(email.get()),
                            no_hp: Some(no_hp.get()),
                            tempat_lahir: Some(tmp_lhr.get()),
                            tgl_lahir: Some(tgl_lhr.get()),
                            agama: Some(agama.get()),
                            alamat_jalan: Some(alamat.get()),
                            nuptk: Some(nuptk.get()),
                        };
                        spawn_local(async move {
                            match api_post::<_, ()>("/api/v1/profile/guru", &req, csrf.as_deref()).await {
                                Ok(res) => msg.set(Some((res.success, res.message))),
                                Err(e) => msg.set(Some((false, e))),
                            }
                        });
                    }>
                        <div class="form-grid">
                            <div class="form-group"><label>"NIP"</label><input class="input" disabled prop:value=move || nip.get() /></div>
                            <div class="form-group"><label>"Nama Lengkap"</label><input class="input" prop:value=move || nama.get() on:input=move |ev| nama.set(event_target_value(&ev)) required /></div>
                            <div class="form-group"><label>"NUPTK"</label><input class="input" prop:value=move || nuptk.get() on:input=move |ev| nuptk.set(event_target_value(&ev)) /></div>
                            <div class="form-group"><label>"Email"</label><input class="input" prop:value=move || email.get() on:input=move |ev| email.set(event_target_value(&ev)) /></div>
                            <div class="form-group"><label>"No. HP"</label><input class="input" prop:value=move || no_hp.get() on:input=move |ev| no_hp.set(event_target_value(&ev)) /></div>
                            <div class="form-group"><label>"Tempat Lahir"</label><input class="input" prop:value=move || tmp_lhr.get() on:input=move |ev| tmp_lhr.set(event_target_value(&ev)) /></div>
                            <div class="form-group"><label>"Tanggal Lahir"</label><input class="input" type="date" prop:value=move || tgl_lhr.get() on:input=move |ev| tgl_lhr.set(event_target_value(&ev)) /></div>
                            <div class="form-group"><label>"Agama"</label><input class="input" prop:value=move || agama.get() on:input=move |ev| agama.set(event_target_value(&ev)) /></div>
                            <div class="form-group"><label>"Alamat"</label><input class="input" prop:value=move || alamat.get() on:input=move |ev| alamat.set(event_target_value(&ev)) /></div>
                        </div>
                        <button class="btn btn-primary" type="submit">"Simpan Profil"</button>
                    </form>
                </Show>
            </div>
        </div>
    }
}

#[component]
pub fn SiswaProfilePage() -> impl IntoView {
    let payload = RwSignal::new(Option::<SiswaSelfPayload>::None);
    let msg = RwSignal::new(Option::<String>::None);

    Effect::new(move |_| {
        spawn_local(async move {
            match api_get::<SiswaSelfPayload>("/api/v1/profile/siswa").await {
                Ok(res) if res.success => payload.set(res.data),
                Ok(res) => msg.set(Some(res.message)),
                Err(e) => msg.set(Some(e)),
            }
        });
    });

    view! {
        {move || msg.get().map(|m| view! { <div class="alert alert-error">{m}</div> })}
        {move || {
            let Some(p) = payload.get() else {
                return view! { <div class="card"><div class="card-body">"Memuat profil siswa..."</div></div> }.into_any();
            };
            let d = p.detail;
            view! {
                <div class="grid-2">
                    <div class="card">
                        <div class="card-header blue"><span>"Biodata Saya"</span></div>
                        <div class="card-body">
                            <table class="tbl">
                                <tbody>
                                    <tr><th style="width:160px;">"Nama"</th><td><strong>{d.nama}</strong></td></tr>
                                    <tr><th>"NIS / NISN"</th><td>{format!("{} / {}", d.nis, d.nisn)}</td></tr>
                                    <tr><th>"Kelas"</th><td><span class="badge badge-blue">{d.nama_kelas.unwrap_or_else(|| "-".into())}</span></td></tr>
                                    <tr><th>"Tempat/Tgl Lahir"</th><td>{format!("{}, {}", d.tempat_lahir.unwrap_or_else(|| "-".into()), d.tanggal_lahir.unwrap_or_else(|| "-".into()))}</td></tr>
                                    <tr><th>"Agama"</th><td>{d.agama.unwrap_or_else(|| "-".into())}</td></tr>
                                    <tr><th>"Alamat"</th><td>{d.alamat.unwrap_or_else(|| "-".into())}</td></tr>
                                    <tr><th>"Ayah / Ibu"</th><td>{format!("{} / {}", d.nama_ayah.unwrap_or_else(|| "-".into()), d.nama_ibu.unwrap_or_else(|| "-".into()))}</td></tr>
                                </tbody>
                            </table>
                        </div>
                    </div>

                    <div class="card">
                        <div class="card-header purple"><span>"Catatan Wali Kelas & Pustaka Digital"</span></div>
                        <div class="card-body">
                            <h4 style="font-size:0.86rem; margin-bottom:0.5rem;">"Catatan Wali Kelas"</h4>
                            {if p.catatan.is_empty() {
                                view! { <p style="color:var(--muted); margin-bottom:1rem;">"Belum ada catatan."</p> }.into_any()
                            } else {
                                p.catatan.into_iter().map(|c| view! {
                                    <div class="alert alert-info" style="margin-bottom:0.5rem;">
                                        <strong>{c.tgl}</strong>": "{c.text}
                                    </div>
                                }).collect_view().into_any()
                            }}
                            <h4 style="font-size:0.86rem; margin:0.75rem 0 0.5rem;">"Pustaka Digital Sekolah"</h4>
                            {if p.pustaka.is_empty() {
                                view! { <p style="color:var(--muted);">"Belum ada tautan pustaka."</p> }.into_any()
                            } else {
                                p.pustaka.into_iter().map(|lib| view! {
                                    <div style="margin-bottom:0.4rem;">
                                        <a href=lib.url target="_blank" style="color:var(--primary); font-weight:600;">{lib.title}</a>
                                        <div style="font-size:0.76rem; color:var(--muted);">{lib.description}</div>
                                    </div>
                                }).collect_view().into_any()
                            }}
                        </div>
                    </div>
                </div>
            }.into_any()
        }}
    }
}

#[component]
pub fn WaliSiswaPage() -> impl IntoView {
    let payload = RwSignal::new(Option::<WaliPayload>::None);
    let selected_kls = RwSignal::new(0i32);
    let err_msg = RwSignal::new(Option::<String>::None);

    Effect::new(move |_| {
        let k = selected_kls.get();
        spawn_local(async move {
            let url = format!("/api/v1/wali?id_kelas={k}");
            match api_get::<WaliPayload>(&url).await {
                Ok(res) if res.success => {
                    err_msg.set(None);
                    payload.set(res.data);
                }
                Ok(res) => err_msg.set(Some(res.message)),
                Err(e) => err_msg.set(Some(e)),
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Wali Kelas — Daftar Siswa Binaan"</span></div>
            <div class="card-body">
                {move || err_msg.get().map(|m| view! { <div class="alert alert-error">{m}</div> })}
                <div class="toolbar">
                    <div style="min-width:250px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                payload
                                    .get()
                                    .map(|p| {
                                        p.kelas_list
                                            .into_iter()
                                            .map(|k| SelectOption::new(k.id_kelas.to_string(), k.nama_kelas))
                                            .collect()
                                    })
                                    .unwrap_or_default()
                            })
                            value=Signal::derive(move || {
                                let cur = selected_kls.get();
                                if cur > 0 {
                                    cur.to_string()
                                } else {
                                    payload
                                        .get()
                                        .and_then(|p| p.selected_kelas)
                                        .map(|sk| sk.id_kelas.to_string())
                                        .unwrap_or_default()
                                }
                            })
                            on_change=Callback::new(move |v: String| selected_kls.set(v.parse().unwrap_or(0)))
                            placeholder="-- Pilih Kelas --"
                            search_placeholder="Cari kelas..."
                        />
                    </div>
                </div>
                <div class="table-wrap">
                    <table class="tbl">
                        <thead><tr><th>"No"</th><th>"NIS"</th><th>"NISN"</th><th>"Nama Siswa"</th><th>"L/P"</th></tr></thead>
                        <tbody>
                            {move || payload.get().map(|p| p.siswa_list).unwrap_or_default().into_iter().enumerate().map(|(i, s)| view! {
                                <tr>
                                    <td>{i + 1}</td>
                                    <td>{s.nis}</td>
                                    <td>{s.nisn}</td>
                                    <td><strong>{s.nama}</strong></td>
                                    <td>{s.jenis_kelamin.unwrap_or_else(|| "-".into())}</td>
                                </tr>
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn WaliStrukturPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<WaliPayload>::None);
    let selected_kls = RwSignal::new(0i32);
    let msg = RwSignal::new(Option::<(bool, String)>::None);

    let ketua = RwSignal::new(0i32);
    let wakil = RwSignal::new(0i32);
    let sek1 = RwSignal::new(0i32);
    let sek2 = RwSignal::new(0i32);
    let ben1 = RwSignal::new(0i32);
    let ben2 = RwSignal::new(0i32);
    let keam = RwSignal::new(0i32);
    let keb = RwSignal::new(0i32);

    Effect::new(move |_| {
        let k = selected_kls.get();
        spawn_local(async move {
            let url = format!("/api/v1/wali?id_kelas={k}");
            match api_get::<WaliPayload>(&url).await {
                Ok(res) if res.success => {
                    if let Some(d) = res.data {
                        if let Some(ref st) = d.struktur {
                            ketua.set(st.ketua.unwrap_or(0));
                            wakil.set(st.wakil_ketua.unwrap_or(0));
                            sek1.set(st.sekretaris_1.unwrap_or(0));
                            sek2.set(st.sekretaris_2.unwrap_or(0));
                            ben1.set(st.bendahara_1.unwrap_or(0));
                            ben2.set(st.bendahara_2.unwrap_or(0));
                            keam.set(st.sie_keamanan.unwrap_or(0));
                            keb.set(st.sie_kebersihan.unwrap_or(0));
                        }
                        payload.set(Some(d));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Wali Kelas — Struktur Pengurus Kelas"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <div class="toolbar">
                    <div style="min-width:250px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                payload
                                    .get()
                                    .map(|p| {
                                        p.kelas_list
                                            .into_iter()
                                            .map(|k| SelectOption::new(k.id_kelas.to_string(), k.nama_kelas))
                                            .collect()
                                    })
                                    .unwrap_or_default()
                            })
                            value=Signal::derive(move || {
                                let cur = selected_kls.get();
                                if cur > 0 {
                                    cur.to_string()
                                } else {
                                    payload
                                        .get()
                                        .and_then(|p| p.selected_kelas)
                                        .map(|sk| sk.id_kelas.to_string())
                                        .unwrap_or_default()
                                }
                            })
                            on_change=Callback::new(move |v: String| selected_kls.set(v.parse().unwrap_or(0)))
                            placeholder="-- Pilih Kelas --"
                            search_placeholder="Cari kelas..."
                        />
                    </div>
                </div>

                {move || payload.get().and_then(|p| p.selected_kelas.map(|k| (k, p.siswa_list))).map(|(k, siswa)| {
                    let kid = k.id_kelas;
                    let mut siswa_opts_base = vec![SelectOption::new("0", "-- Pilih Siswa --")];
                    siswa_opts_base.extend(siswa.into_iter().map(|s| {
                        SelectOption::new(s.id_siswa.to_string(), s.nama)
                    }));
                    let make_sel = |label: &'static str, sig: RwSignal<i32>, opts: Vec<SelectOption>| {
                        view! {
                            <div class="form-group">
                                <label>{label}</label>
                                <SearchSelect
                                    options=Signal::derive(move || opts.clone())
                                    value=Signal::derive(move || sig.get().to_string())
                                    on_change=Callback::new(move |v: String| sig.set(v.parse().unwrap_or(0)))
                                    placeholder="-- Pilih Siswa --"
                                    search_placeholder="Cari nama siswa..."
                                />
                            </div>
                        }
                    };
                    view! {
                        <div class="form-grid">
                            {make_sel("Ketua Kelas", ketua, siswa_opts_base.clone())}
                            {make_sel("Wakil Ketua", wakil, siswa_opts_base.clone())}
                            {make_sel("Sekretaris 1", sek1, siswa_opts_base.clone())}
                            {make_sel("Sekretaris 2", sek2, siswa_opts_base.clone())}
                            {make_sel("Bendahara 1", ben1, siswa_opts_base.clone())}
                            {make_sel("Bendahara 2", ben2, siswa_opts_base.clone())}
                            {make_sel("Sie Keamanan", keam, siswa_opts_base.clone())}
                            {make_sel("Sie Kebersihan", keb, siswa_opts_base)}
                        </div>
                        <button class="btn btn-primary" on:click=move |_| {
                            let csrf = ctx.csrf_token();
                            let opt = |v: i32| (v > 0).then_some(v);
                            let req = SaveKelasStrukturRequest {
                                id_kelas: kid,
                                ketua: opt(ketua.get()),
                                wakil_ketua: opt(wakil.get()),
                                sekretaris_1: opt(sek1.get()),
                                sekretaris_2: opt(sek2.get()),
                                bendahara_1: opt(ben1.get()),
                                bendahara_2: opt(ben2.get()),
                                sie_keamanan: opt(keam.get()),
                                sie_kebersihan: opt(keb.get()),
                            };
                            spawn_local(async move {
                                match api_post::<_, ()>("/api/v1/wali/struktur", &req, csrf.as_deref()).await {
                                    Ok(res) => msg.set(Some((res.success, res.message))),
                                    Err(e) => msg.set(Some((false, e))),
                                }
                            });
                        }>"Simpan Struktur Kelas"</button>
                    }
                })}
            </div>
        </div>
    }
}

#[component]
pub fn WaliCatatanPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<WaliPayload>::None);
    let selected_kls = RwSignal::new(0i32);
    let cat_type = RwSignal::new(1i32);
    let cat_level = RwSignal::new("1".to_string());
    let cat_siswa = RwSignal::new(0i32);
    let cat_text = RwSignal::new(String::new());
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload.get();
        let k = selected_kls.get();
        spawn_local(async move {
            let url = format!("/api/v1/wali?id_kelas={k}");
            match api_get::<WaliPayload>(&url).await {
                Ok(res) if res.success => payload.set(res.data),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Wali Kelas — Catatan Kelas & Siswa"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                {move || payload.get().map(|p| {
                    let cur_kls = p.selected_kelas.as_ref().map(|k| k.id_kelas).unwrap_or(0);
                    view! {
                        <div class="toolbar">
                            <div style="min-width:240px;">
                                <SearchSelect
                                    options=Signal::derive(move || {
                                        payload
                                            .get()
                                            .map(|pl| {
                                                pl.kelas_list
                                                    .into_iter()
                                                    .map(|k| SelectOption::new(k.id_kelas.to_string(), k.nama_kelas))
                                                    .collect()
                                            })
                                            .unwrap_or_default()
                                    })
                                    value=Signal::derive(move || cur_kls.to_string())
                                    on_change=Callback::new(move |v: String| selected_kls.set(v.parse().unwrap_or(0)))
                                    placeholder="-- Pilih Kelas --"
                                    search_placeholder="Cari kelas..."
                                />
                            </div>
                            <div style="min-width:170px;">
                                <SearchSelect
                                    options=Signal::derive(|| vec![
                                        SelectOption::new("1", "Catatan Kelas"),
                                        SelectOption::new("2", "Catatan Siswa"),
                                    ])
                                    value=Signal::derive(move || cat_type.get().to_string())
                                    on_change=Callback::new(move |v: String| cat_type.set(v.parse().unwrap_or(1)))
                                    placeholder="Tipe Catatan"
                                    search_placeholder="Cari tipe..."
                                />
                            </div>
                            <Show when=move || cat_type.get() == 2>
                                <div style="min-width:220px;">
                                    <SearchSelect
                                        options=Signal::derive(move || {
                                            let mut opts = vec![SelectOption::new("0", "-- Pilih Siswa --")];
                                            if let Some(pl) = payload.get() {
                                                opts.extend(pl.siswa_list.into_iter().map(|s| {
                                                    SelectOption::new(s.id_siswa.to_string(), s.nama)
                                                }));
                                            }
                                            opts
                                        })
                                        value=Signal::derive(move || cat_siswa.get().to_string())
                                        on_change=Callback::new(move |v: String| cat_siswa.set(v.parse().unwrap_or(0)))
                                        placeholder="-- Pilih Siswa --"
                                        search_placeholder="Cari siswa..."
                                    />
                                </div>
                            </Show>
                            <div style="min-width:170px;">
                                <SearchSelect
                                    options=Signal::derive(|| vec![
                                        SelectOption::new("1", "Positif / Saran"),
                                        SelectOption::new("2", "Peringatan"),
                                    ])
                                    value=Signal::derive(move || cat_level.get())
                                    on_change=Callback::new(move |v: String| cat_level.set(v))
                                    placeholder="Level"
                                    search_placeholder="Cari level..."
                                />
                            </div>
                        </div>

                        <div style="display:flex; gap:0.5rem; margin-bottom:1.15rem;">
                            <input class="input" placeholder="Tulis catatan pembinaan..." prop:value=move || cat_text.get() on:input=move |ev| cat_text.set(event_target_value(&ev)) />
                            <button class="btn btn-primary" on:click=move |_| {
                                let txt = cat_text.get_untracked();
                                if txt.trim().is_empty() {
                                    msg.set(Some((false, "Isi catatan pembinaan tidak boleh kosong.".into())));
                                    return;
                                }
                                if cur_kls <= 0 {
                                    msg.set(Some((false, "Pilih kelas terlebih dahulu.".into())));
                                    return;
                                }
                                let csrf = ctx.csrf_token();
                                let req = SaveWaliCatatanRequest {
                                    id_kelas: cur_kls,
                                    cat_type: cat_type.get(),
                                    level: cat_level.get(),
                                    id_siswa: (cat_type.get() == 2 && cat_siswa.get() > 0).then_some(cat_siswa.get()),
                                    text: txt,
                                };
                                spawn_local(async move {
                                    match api_post::<_, i32>("/api/v1/wali/catatan", &req, csrf.as_deref()).await {
                                        Ok(res) => {
                                            msg.set(Some((res.success, res.message)));
                                            if res.success {
                                                cat_text.set(String::new());
                                                reload.update(|n| *n += 1);
                                            }
                                        }
                                        Err(e) => msg.set(Some((false, e))),
                                    }
                                });
                            }>"+ Tambah Catatan"</button>
                        </div>

                        <div class="table-wrap">
                            <table class="tbl">
                                <thead><tr><th>"Tanggal"</th><th>"Target"</th><th>"Isi Catatan"</th><th style="width:90px;">"Aksi"</th></tr></thead>
                                <tbody>
                                    {p.catatan_list.into_iter().map(|c| {
                                        let cid = c.id_catatan;
                                        view! {
                                            <tr>
                                                <td>{c.tgl}</td>
                                                <td><span class="badge badge-blue">{c.nama_siswa.unwrap_or_else(|| "Semua Kelas".into())}</span></td>
                                                <td>{c.text}</td>
                                                <td>
                                                    <button class="btn btn-sm btn-danger" on:click=move |_| {
                                                        let csrf = ctx.csrf_token();
                                                        spawn_local(async move {
                                                            let url = format!("/api/v1/wali/catatan/{cid}");
                                                            match api_delete::<()>(&url, csrf.as_deref()).await {
                                                                Ok(res) => {
                                                                    msg.set(Some((res.success, res.message)));
                                                                    if res.success { reload.update(|n| *n += 1); }
                                                                }
                                                                Err(e) => msg.set(Some((false, e))),
                                                            }
                                                        });
                                                    }>"Hapus"</button>
                                                </td>
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    }
                })}
            </div>
        </div>
    }
}

use crate::api::{api_delete, api_get, api_post};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::school_extra::{
    ElearningJadwalPayload, ElearningRekapRow, LibraryItem, LogMateriRow, MateriPayload,
    SaveJadwalMapelRequest, SaveLibraryRequest, SaveMateriTugasRequest, SaveNilaiMateriRequest,
};
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn ElearningJadwalPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<ElearningJadwalPayload>::None);
    let filter_kls = RwSignal::new(0i32);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    let f_kls = RwSignal::new(0i32);
    let f_hari = RwSignal::new(1i32);
    let f_jam = RwSignal::new(1i32);
    let f_mapel = RwSignal::new(0i32);
    let f_dari = RwSignal::new("07:15".to_string());
    let f_sampai = RwSignal::new("08:00".to_string());

    Effect::new(move |_| {
        let _ = reload.get();
        let k = filter_kls.get();
        spawn_local(async move {
            let url = format!("/api/v1/elearning/jadwal?id_kelas={k}");
            if let Ok(res) = api_get::<ElearningJadwalPayload>(&url).await {
                payload.set(res.data);
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Jadwal Pelajaran E-Learning / KBM"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                {move || payload.get().map(|p| view! {
                    <form
                        class="form-grid"
                        style="margin-bottom:1.15rem; align-items:end;"
                        on:submit=move |ev: leptos::ev::SubmitEvent| {
                            ev.prevent_default();
                            let csrf = ctx.csrf_token();
                            let req = SaveJadwalMapelRequest {
                                id_jadwal: None,
                                id_kelas: f_kls.get(),
                                id_hari: f_hari.get(),
                                jam_ke: f_jam.get(),
                                id_mapel: f_mapel.get(),
                                dari: f_dari.get(),
                                sampai: f_sampai.get(),
                            };
                            spawn_local(async move {
                                if let Ok(res) = api_post::<_, i32>("/api/v1/elearning/jadwal", &req, csrf.as_deref()).await {
                                    msg.set(Some((res.success, res.message)));
                                    reload.update(|n| *n += 1);
                                }
                            });
                        }
                    >
                        <div class="form-group" style="margin:0;"><label>"Kelas"</label>
                            <SearchSelect
                                options=Signal::derive(move || {
                                    let mut opts = vec![SelectOption::new("0", "-- Pilih Kelas --")];
                                    if let Some(pl) = payload.get() {
                                        opts.extend(pl.kelas_list.into_iter().map(|k| {
                                            SelectOption::new(k.id_kelas.to_string(), k.nama_kelas)
                                        }));
                                    }
                                    opts
                                })
                                value=Signal::derive(move || f_kls.get().to_string())
                                on_change=Callback::new(move |v: String| f_kls.set(v.parse().unwrap_or(0)))
                                placeholder="-- Pilih Kelas --"
                                search_placeholder="Cari kelas..."
                            />
                        </div>
                        <div class="form-group" style="margin:0;"><label>"Hari"</label>
                            <SearchSelect
                                options=Signal::derive(|| vec![
                                    SelectOption::new("1", "Senin"),
                                    SelectOption::new("2", "Selasa"),
                                    SelectOption::new("3", "Rabu"),
                                    SelectOption::new("4", "Kamis"),
                                    SelectOption::new("5", "Jumat"),
                                    SelectOption::new("6", "Sabtu"),
                                ])
                                value=Signal::derive(move || f_hari.get().to_string())
                                on_change=Callback::new(move |v: String| f_hari.set(v.parse().unwrap_or(1)))
                                placeholder="Pilih Hari"
                                search_placeholder="Cari hari..."
                            />
                        </div>
                        <div class="form-group" style="margin:0;"><label>"Mapel"</label>
                            <SearchSelect
                                options=Signal::derive(move || {
                                    let mut opts = vec![SelectOption::new("0", "-- Pilih Mapel --")];
                                    if let Some(pl) = payload.get() {
                                        opts.extend(pl.mapel_list.into_iter().map(|m| {
                                            SelectOption::new(m.id_mapel.to_string(), m.nama_mapel)
                                        }));
                                    }
                                    opts
                                })
                                value=Signal::derive(move || f_mapel.get().to_string())
                                on_change=Callback::new(move |v: String| f_mapel.set(v.parse().unwrap_or(0)))
                                placeholder="-- Pilih Mapel --"
                                search_placeholder="Cari mata pelajaran..."
                            />
                        </div>
                        <div class="form-group" style="margin:0;"><label>"Jam Ke / Waktu"</label>
                            <div style="display:flex; gap:0.35rem;">
                                <input class="input" type="number" style="max-width:70px;" prop:value=move || f_jam.get().to_string() on:input=move |ev| f_jam.set(event_target_value(&ev).parse().unwrap_or(1)) />
                                <input class="input" prop:value=move || f_dari.get() on:input=move |ev| f_dari.set(event_target_value(&ev)) />
                                <input class="input" prop:value=move || f_sampai.get() on:input=move |ev| f_sampai.set(event_target_value(&ev)) />
                            </div>
                        </div>
                        <button class="btn btn-primary" type="submit">"+ Tambah Jadwal"</button>
                    </form>

                    <div class="toolbar">
                        <div style="min-width:220px;">
                            <SearchSelect
                                options=Signal::derive(move || {
                                    let mut opts = vec![SelectOption::new("0", "Filter Semua Kelas")];
                                    if let Some(pl) = payload.get() {
                                        opts.extend(pl.kelas_list.into_iter().map(|k| {
                                            SelectOption::new(k.id_kelas.to_string(), k.nama_kelas)
                                        }));
                                    }
                                    opts
                                })
                                value=Signal::derive(move || filter_kls.get().to_string())
                                on_change=Callback::new(move |v: String| filter_kls.set(v.parse().unwrap_or(0)))
                                placeholder="Filter Semua Kelas"
                                search_placeholder="Cari kelas..."
                            />
                        </div>
                    </div>

                    <div class="table-wrap">
                        <table class="tbl">
                            <thead><tr><th>"Hari"</th><th>"Jam Ke"</th><th>"Waktu"</th><th>"Kelas"</th><th>"Mata Pelajaran"</th><th style="width:90px;">"Aksi"</th></tr></thead>
                            <tbody>
                                {p.rows.into_iter().map(|r| {
                                    let jid = r.id_jadwal;
                                    view! {
                                        <tr>
                                            <td><span class="badge badge-blue">{r.nama_hari}</span></td>
                                            <td>{r.jam_ke}</td>
                                            <td>{format!("{} - {}", r.dari, r.sampai)}</td>
                                            <td>{r.nama_kelas}</td>
                                            <td><strong>{r.nama_mapel}</strong></td>
                                            <td>
                                                <button class="btn btn-sm btn-danger" on:click=move |_| {
                                                    let csrf = ctx.csrf_token();
                                                    spawn_local(async move {
                                                        let url = format!("/api/v1/elearning/jadwal/{jid}");
                                                        if let Ok(res) = api_delete::<()>(&url, csrf.as_deref()).await {
                                                            msg.set(Some((res.success, res.message)));
                                                            reload.update(|n| *n += 1);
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
                })}
            </div>
        </div>
    }
}

#[component]
pub fn ElearningMateriTugasPage(jenis: i32) -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<MateriPayload>::None);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    let edit_id = RwSignal::new(Option::<i32>::None);
    let kode = RwSignal::new(String::new());
    let judul = RwSignal::new(String::new());
    let id_mapel = RwSignal::new(0i32);
    let isi = RwSignal::new(String::new());
    let link = RwSignal::new(String::new());

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            let url = format!("/api/v1/elearning/materi?jenis={jenis}");
            if let Ok(res) = api_get::<MateriPayload>(&url).await {
                payload.set(res.data);
            }
        });
    });

    let title = if jenis == 1 { "Materi Belajar E-Learning" } else { "Tugas Siswa E-Learning" };

    view! {
        <div class="card">
            <div class="card-header blue"><span>{title}</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                {move || payload.get().map(|p| view! {
                    <form
                        style="margin-bottom:1.25rem;"
                        on:submit=move |ev: leptos::ev::SubmitEvent| {
                            ev.prevent_default();
                            let csrf = ctx.csrf_token();
                            let req = SaveMateriTugasRequest {
                                id_materi: edit_id.get(),
                                jenis,
                                kode_materi: kode.get(),
                                id_mapel: id_mapel.get(),
                                judul_materi: judul.get(),
                                isi_materi: isi.get(),
                                link_file: (!link.get().trim().is_empty()).then(|| link.get()),
                                youtube: None,
                                status: 1,
                            };
                            spawn_local(async move {
                                match api_post::<_, i32>("/api/v1/elearning/materi", &req, csrf.as_deref()).await {
                                    Ok(res) => {
                                        msg.set(Some((res.success, res.message)));
                                        if res.success {
                                            edit_id.set(None);
                                            kode.set(String::new());
                                            judul.set(String::new());
                                            isi.set(String::new());
                                            link.set(String::new());
                                            reload.update(|n| *n += 1);
                                        }
                                    }
                                    Err(e) => msg.set(Some((false, e))),
                                }
                            });
                        }
                    >
                        <div class="form-grid">
                            <div class="form-group"><label>"Kode"</label><input class="input" placeholder="MAT-01" prop:value=move || kode.get() on:input=move |ev| kode.set(event_target_value(&ev)) required /></div>
                            <div class="form-group"><label>"Mata Pelajaran"</label>
                                <SearchSelect
                                    options=Signal::derive(move || {
                                        let mut opts = vec![SelectOption::new("0", "-- Pilih Mapel --")];
                                        if let Some(pl) = payload.get() {
                                            opts.extend(pl.mapel_list.into_iter().map(|m| {
                                                SelectOption::new(m.id_mapel.to_string(), m.nama_mapel)
                                            }));
                                        }
                                        opts
                                    })
                                    value=Signal::derive(move || id_mapel.get().to_string())
                                    on_change=Callback::new(move |v: String| id_mapel.set(v.parse().unwrap_or(0)))
                                    placeholder="-- Pilih Mapel --"
                                    search_placeholder="Cari mata pelajaran..."
                                />
                            </div>
                            <div class="form-group"><label>"Judul"</label><input class="input" prop:value=move || judul.get() on:input=move |ev| judul.set(event_target_value(&ev)) required /></div>
                            <div class="form-group"><label>"Tautan File / Materi (Opsional)"</label><input class="input" prop:value=move || link.get() on:input=move |ev| link.set(event_target_value(&ev)) /></div>
                        </div>
                        <div class="form-group"><label>"Isi / Instruksi"</label><textarea class="input" rows="3" prop:value=move || isi.get() on:input=move |ev| isi.set(event_target_value(&ev)) required /></div>
                        <button class="btn btn-primary" type="submit">{move || if edit_id.get().is_some() { "Update" } else { "+ Terbitkan" }}</button>
                    </form>

                    <div class="table-wrap">
                        <table class="tbl">
                            <thead><tr><th>"Kode"</th><th>"Mapel"</th><th>"Judul"</th><th>"Guru"</th><th>"Log"</th><th class="th-aksi" style="width:150px;">"Aksi"</th></tr></thead>
                            <tbody>
                                {p.items.into_iter().map(|m| {
                                    let me = m.clone();
                                    let mid = m.id_materi;
                                    view! {
                                        <tr>
                                            <td><span class="badge badge-blue">{m.kode_materi}</span></td>
                                            <td>{m.nama_mapel}</td>
                                            <td><strong>{m.judul_materi}</strong></td>
                                            <td>{m.nama_guru}</td>
                                            <td>{m.jumlah_log}</td>
                                            <td class="td-aksi">
                                                <div class="aksi-row">
                                                    <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                        edit_id.set(Some(me.id_materi));
                                                        kode.set(me.kode_materi.clone());
                                                        judul.set(me.judul_materi.clone());
                                                        id_mapel.set(me.id_mapel);
                                                        isi.set(me.isi_materi.clone());
                                                        link.set(me.link_file.clone());
                                                    }>"Edit"</button>
                                                    <button class="btn btn-sm btn-danger aksi-btn" on:click=move |_| {
                                                        let csrf = ctx.csrf_token();
                                                        spawn_local(async move {
                                                            let url = format!("/api/v1/elearning/materi/{mid}");
                                                            if let Ok(res) = api_delete::<()>(&url, csrf.as_deref()).await {
                                                                msg.set(Some((res.success, res.message)));
                                                                reload.update(|n| *n += 1);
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
                })}
            </div>
        </div>
    }
}

#[component]
pub fn ElearningPerpusPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let items = RwSignal::new(Vec::<LibraryItem>::new());
    let title = RwSignal::new(String::new());
    let url = RwSignal::new(String::new());
    let desc = RwSignal::new(String::new());
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            if let Ok(res) = api_get::<Vec<LibraryItem>>("/api/v1/elearning/perpustakaan").await {
                items.set(res.data.unwrap_or_default());
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header purple"><span>"Perpustakaan Digital"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}
                <form
                    class="form-grid"
                    style="margin-bottom:1.15rem; align-items:end;"
                    on:submit=move |ev: leptos::ev::SubmitEvent| {
                        ev.prevent_default();
                        let csrf = ctx.csrf_token();
                        let req = SaveLibraryRequest {
                            id: None,
                            url: url.get(),
                            site_name: "Pustaka".into(),
                            title: title.get(),
                            description: desc.get(),
                        };
                        spawn_local(async move {
                            match api_post::<_, i32>("/api/v1/elearning/perpustakaan", &req, csrf.as_deref()).await {
                                Ok(res) => {
                                    msg.set(Some((res.success, res.message)));
                                    if res.success {
                                        title.set(String::new());
                                        url.set(String::new());
                                        desc.set(String::new());
                                        reload.update(|n| *n += 1);
                                    }
                                }
                                Err(e) => msg.set(Some((false, e))),
                            }
                        });
                    }
                >
                    <div class="form-group" style="margin:0;"><label>"Judul Buku / Sumber"</label><input class="input" prop:value=move || title.get() on:input=move |ev| title.set(event_target_value(&ev)) required /></div>
                    <div class="form-group" style="margin:0;"><label>"URL"</label><input class="input" placeholder="https://..." prop:value=move || url.get() on:input=move |ev| url.set(event_target_value(&ev)) required /></div>
                    <div class="form-group" style="margin:0;"><label>"Deskripsi"</label><input class="input" prop:value=move || desc.get() on:input=move |ev| desc.set(event_target_value(&ev)) /></div>
                    <button class="btn btn-primary" type="submit">"+ Tambah Pustaka"</button>
                </form>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead><tr><th>"Judul"</th><th>"URL"</th><th>"Deskripsi"</th><th style="width:90px;">"Aksi"</th></tr></thead>
                        <tbody>
                            {move || items.get().into_iter().map(|it| {
                                let lid = it.id;
                                let href_url = it.url.clone();
                                view! {
                                    <tr>
                                        <td><strong>{it.title}</strong></td>
                                        <td><a href=href_url target="_blank" style="color:var(--primary);">{it.url}</a></td>
                                        <td>{it.description}</td>
                                        <td>
                                            <button class="btn btn-sm btn-danger" on:click=move |_| {
                                                let csrf = ctx.csrf_token();
                                                spawn_local(async move {
                                                    let u = format!("/api/v1/elearning/perpustakaan/{lid}");
                                                    if let Ok(res) = api_delete::<()>(&u, csrf.as_deref()).await {
                                                        msg.set(Some((res.success, res.message)));
                                                        reload.update(|n| *n += 1);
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
            </div>
        </div>
    }
}

#[component]
pub fn ElearningStatusPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let rows = RwSignal::new(Vec::<LogMateriRow>::new());
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            if let Ok(res) = api_get::<Vec<LogMateriRow>>("/api/v1/elearning/logs").await {
                rows.set(res.data.unwrap_or_default());
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Nilai Materi & Tugas E-Learning"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}
                <div class="table-wrap">
                    <table class="tbl">
                        <thead><tr><th>"Waktu"</th><th>"Siswa"</th><th>"Kelas"</th><th>"Materi/Tugas"</th><th>"Nilai"</th><th>"Catatan"</th><th style="width:95px;">"Aksi"</th></tr></thead>
                        <tbody>
                            {move || rows.get().into_iter().enumerate().map(|(idx, r)| {
                                let id_log = r.id_log;
                                view! {
                                    <tr>
                                        <td>{r.log_time}</td>
                                        <td><strong>{r.nama_siswa}</strong></td>
                                        <td>{r.nama_kelas}</td>
                                        <td>{r.judul_materi}</td>
                                        <td><input class="input" style="max-width:75px;" value=r.nilai.clone() on:input=move |ev| {
                                            let v = event_target_value(&ev);
                                            rows.update_untracked(|vec| if let Some(it) = vec.get_mut(idx) { it.nilai = v; });
                                        } /></td>
                                        <td><input class="input" value=r.catatan.clone() on:input=move |ev| {
                                            let v = event_target_value(&ev);
                                            rows.update_untracked(|vec| if let Some(it) = vec.get_mut(idx) { it.catatan = v; });
                                        } /></td>
                                        <td>
                                            <button class="btn btn-sm btn-primary" on:click=move |_| {
                                                let item = rows.get().get(idx).cloned();
                                                if let Some(it) = item {
                                                    let csrf = ctx.csrf_token();
                                                    let req = SaveNilaiMateriRequest { id_log, nilai: it.nilai, catatan: it.catatan };
                                                    spawn_local(async move {
                                                        if let Ok(res) = api_post::<_, ()>("/api/v1/elearning/logs", &req, csrf.as_deref()).await {
                                                            msg.set(Some((res.success, res.message)));
                                                        }
                                                    });
                                                }
                                            }>"Simpan"</button>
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
pub fn ElearningRekapPage(title: &'static str) -> impl IntoView {
    let rows = RwSignal::new(Vec::<ElearningRekapRow>::new());

    Effect::new(move |_| {
        spawn_local(async move {
            if let Ok(res) = api_get::<Vec<ElearningRekapRow>>("/api/v1/elearning/rekap").await {
                rows.set(res.data.unwrap_or_default());
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue"><span>{title}</span></div>
            <div class="card-body">
                <div class="table-wrap">
                    <table class="tbl">
                        <thead><tr><th>"NIS"</th><th>"Nama Siswa"</th><th>"Kelas"</th><th>"Kehadiran / Akses"</th><th>"Tugas Dinilai"</th><th>"Rata-rata Nilai"</th></tr></thead>
                        <tbody>
                            {move || rows.get().into_iter().map(|r| view! {
                                <tr>
                                    <td>{r.nis}</td>
                                    <td><strong>{r.nama}</strong></td>
                                    <td><span class="badge badge-blue">{r.nama_kelas}</span></td>
                                    <td>{r.jumlah_hadir}</td>
                                    <td>{r.jumlah_tugas_selesai}</td>
                                    <td><span class="badge badge-green">{format!("{:.2}", r.rata_nilai)}</span></td>
                                </tr>
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
            </div>
        </div>
    }
}

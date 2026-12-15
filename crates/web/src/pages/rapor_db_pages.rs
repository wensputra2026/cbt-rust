use crate::api::{api_get, api_post, api_post_empty, encode_q};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::school_extra::{
    Base64ConvertResult, BukuIndukRow, DbManagerPayload, RaporAdminSettingDto, RaporPayload,
    SafeClearLogRequest, SaveRaporKkmRequest,
};
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn RaporSettingPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<RaporPayload>::None);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    let kkm = RwSignal::new(75i32);
    let b_ph = RwSignal::new(40i32);
    let b_pts = RwSignal::new(30i32);
    let b_pas = RwSignal::new(30i32);
    let b_abs = RwSignal::new(0i32);
    let tgl_akhir = RwSignal::new(String::new());
    let tgl_pts = RwSignal::new(String::new());

    let kkm_kls = RwSignal::new(0i32);
    let kkm_mapel = RwSignal::new(0i32);
    let kkm_val = RwSignal::new(75i32);

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            if let Ok(res) = api_get::<RaporPayload>("/api/v1/rapor").await {
                if let Some(d) = res.data {
                    if let Some(ref st) = d.setting {
                        kkm.set(st.kkm);
                        b_ph.set(st.bobot_ph);
                        b_pts.set(st.bobot_pts);
                        b_pas.set(st.bobot_pas);
                        b_abs.set(st.bobot_absen);
                        tgl_akhir.set(st.tgl_rapor_akhir.clone());
                        tgl_pts.set(st.tgl_rapor_pts.clone());
                    }
                    payload.set(Some(d));
                }
            }
        });
    });

    view! {
        {move || msg.get().map(|(ok, m)| {
            let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
            view! { <div class=cls>{m}</div> }
        })}

        <div class="grid-2">
            <div class="card">
                <div class="card-header blue"><span>"Pengaturan Rapor Semester Aktif"</span></div>
                <div class="card-body">
                    <div class="form-grid">
                        <div class="form-group"><label>"KKM Default"</label><input class="input" type="number" prop:value=move || kkm.get().to_string() on:input=move |ev| kkm.set(event_target_value(&ev).parse().unwrap_or(75)) /></div>
                        <div class="form-group"><label>"Bobot PH (%)"</label><input class="input" type="number" prop:value=move || b_ph.get().to_string() on:input=move |ev| b_ph.set(event_target_value(&ev).parse().unwrap_or(40)) /></div>
                        <div class="form-group"><label>"Bobot PTS (%)"</label><input class="input" type="number" prop:value=move || b_pts.get().to_string() on:input=move |ev| b_pts.set(event_target_value(&ev).parse().unwrap_or(30)) /></div>
                        <div class="form-group"><label>"Bobot PAS (%)"</label><input class="input" type="number" prop:value=move || b_pas.get().to_string() on:input=move |ev| b_pas.set(event_target_value(&ev).parse().unwrap_or(30)) /></div>
                        <div class="form-group"><label>"Tanggal Rapor PTS"</label><input class="input" prop:value=move || tgl_pts.get() on:input=move |ev| tgl_pts.set(event_target_value(&ev)) /></div>
                        <div class="form-group"><label>"Tanggal Rapor Akhir"</label><input class="input" prop:value=move || tgl_akhir.get() on:input=move |ev| tgl_akhir.set(event_target_value(&ev)) /></div>
                    </div>
                    <button class="btn btn-primary" on:click=move |_| {
                        let csrf = ctx.csrf_token();
                        let req = RaporAdminSettingDto {
                            id_setting: 0,
                            kkm_tunggal: true,
                            kkm: kkm.get(),
                            bobot_ph: b_ph.get(),
                            bobot_pts: b_pts.get(),
                            bobot_pas: b_pas.get(),
                            bobot_absen: b_abs.get(),
                            tgl_rapor_akhir: tgl_akhir.get(),
                            tgl_rapor_pts: tgl_pts.get(),
                        };
                        spawn_local(async move {
                            if let Ok(res) = api_post::<_, ()>("/api/v1/rapor/setting", &req, csrf.as_deref()).await {
                                msg.set(Some((res.success, res.message)));
                                reload.update(|n| *n += 1);
                            }
                        });
                    }>"Simpan Setting Rapor"</button>
                </div>
            </div>

            <div class="card">
                <div class="card-header purple"><span>"Atur KKM per Kelas & Mapel"</span></div>
                <div class="card-body">
                    {move || payload.get().map(|p| view! {
                        <div class="form-grid" style="margin-bottom:1rem; align-items:end;">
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
                                    value=Signal::derive(move || kkm_kls.get().to_string())
                                    on_change=Callback::new(move |v: String| kkm_kls.set(v.parse().unwrap_or(0)))
                                    placeholder="-- Pilih Kelas --"
                                    search_placeholder="Cari kelas..."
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
                                    value=Signal::derive(move || kkm_mapel.get().to_string())
                                    on_change=Callback::new(move |v: String| kkm_mapel.set(v.parse().unwrap_or(0)))
                                    placeholder="-- Pilih Mapel --"
                                    search_placeholder="Cari mata pelajaran..."
                                />
                            </div>
                            <div class="form-group" style="margin:0;"><label>"KKM"</label><input class="input" type="number" prop:value=move || kkm_val.get().to_string() on:input=move |ev| kkm_val.set(event_target_value(&ev).parse().unwrap_or(75)) /></div>
                            <button class="btn btn-primary" on:click=move |_| {
                                let csrf = ctx.csrf_token();
                                let req = SaveRaporKkmRequest {
                                    id_kelas: kkm_kls.get(),
                                    id_mapel: kkm_mapel.get(),
                                    kkm: kkm_val.get(),
                                    bobot_ph: b_ph.get(),
                                    bobot_pts: b_pts.get(),
                                    bobot_pas: b_pas.get(),
                                    bobot_absen: b_abs.get(),
                                };
                                spawn_local(async move {
                                    if let Ok(res) = api_post::<_, ()>("/api/v1/rapor/kkm", &req, csrf.as_deref()).await {
                                        msg.set(Some((res.success, res.message)));
                                        reload.update(|n| *n += 1);
                                    }
                                });
                            }>"Simpan KKM"</button>
                        </div>

                        <div class="table-wrap">
                            <table class="tbl">
                                <thead><tr><th>"Kelas"</th><th>"Mapel"</th><th>"KKM"</th></tr></thead>
                                <tbody>
                                    {p.kkm_list.into_iter().map(|k| view! {
                                        <tr><td>{k.nama_kelas}</td><td>{k.nama_mapel}</td><td><span class="badge badge-blue">{k.kkm}</span></td></tr>
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    })}
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn BukuRaporPage() -> impl IntoView {
    let payload = RwSignal::new(Option::<RaporPayload>::None);
    let filter_kls = RwSignal::new(0i32);
    let filter_mapel = RwSignal::new(0i32);

    Effect::new(move |_| {
        let k = filter_kls.get();
        let m = filter_mapel.get();
        spawn_local(async move {
            let url = format!("/api/v1/rapor?id_kelas={k}&id_mapel={m}");
            if let Ok(res) = api_get::<RaporPayload>(&url).await {
                payload.set(res.data);
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>"Kumpulan Rapor & Legger Nilai"</span>
                <div style="display:flex; gap:0.4rem;">
                    <a
                        href=move || format!("/api/v1/rapor/export-xlsx?id_kelas={}&id_mapel={}", filter_kls.get(), filter_mapel.get())
                        target="_blank"
                        class="btn btn-sm btn-success"
                    >"Export Legger (.xlsx)"</a>
                    <button class="btn btn-sm btn-outline" onclick="window.print()">"Cetak Legger"</button>
                </div>
            </div>
            <div class="card-body">
                {move || payload.get().map(|p| view! {
                    <div class="toolbar">
                        <div style="min-width:220px;">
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
                                value=Signal::derive(move || filter_kls.get().to_string())
                                on_change=Callback::new(move |v: String| filter_kls.set(v.parse().unwrap_or(0)))
                                placeholder="-- Pilih Kelas --"
                                search_placeholder="Cari kelas..."
                            />
                        </div>
                        <div style="min-width:240px;">
                            <SearchSelect
                                options=Signal::derive(move || {
                                    let mut opts = vec![SelectOption::new("0", "Semua Mapel")];
                                    if let Some(pl) = payload.get() {
                                        opts.extend(pl.mapel_list.into_iter().map(|m| {
                                            SelectOption::new(m.id_mapel.to_string(), m.nama_mapel)
                                        }));
                                    }
                                    opts
                                })
                                value=Signal::derive(move || filter_mapel.get().to_string())
                                on_change=Callback::new(move |v: String| filter_mapel.set(v.parse().unwrap_or(0)))
                                placeholder="Semua Mapel"
                                search_placeholder="Cari mata pelajaran..."
                            />
                        </div>
                    </div>
                    <div class="table-wrap">
                        <table class="tbl">
                            <thead><tr><th>"NIS"</th><th>"Nama Siswa"</th><th>"Kelas"</th><th>"Mapel"</th><th>"Nilai"</th><th>"Akhir"</th><th>"Predikat"</th></tr></thead>
                            <tbody>
                                {if p.nilai_list.is_empty() {
                                    view! { <tr><td colspan="7" style="text-align:center; color:var(--muted);">"Pilih kelas/mapel untuk menampilkan kumpulan nilai rapor."</td></tr> }.into_any()
                                } else {
                                    p.nilai_list.into_iter().map(|n| view! {
                                        <tr>
                                            <td>{n.nis}</td>
                                            <td><strong>{n.nama_siswa}</strong></td>
                                            <td>{n.nama_kelas}</td>
                                            <td>{n.nama_mapel}</td>
                                            <td>{n.nilai}</td>
                                            <td><strong>{n.akhir}</strong></td>
                                            <td><span class="badge badge-blue">{n.predikat}</span></td>
                                        </tr>
                                    }).collect_view().into_any()
                                }}
                            </tbody>
                        </table>
                    </div>
                })}
            </div>
        </div>
    }
}

#[component]
pub fn BukuIndukPage() -> impl IntoView {
    let rows = RwSignal::new(Vec::<BukuIndukRow>::new());
    let search = RwSignal::new(String::new());

    Effect::new(move |_| {
        let q = encode_q(&search.get());
        spawn_local(async move {
            let url = format!("/api/v1/bukuinduk?q={q}");
            if let Ok(res) = api_get::<Vec<BukuIndukRow>>(&url).await {
                rows.set(res.data.unwrap_or_default());
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Buku Induk Siswa"</span></div>
            <div class="card-body">
                <div class="toolbar">
                    <input class="input" style="max-width:280px;" placeholder="Cari nama / NIS / NISN..." prop:value=move || search.get() on:input=move |ev| search.set(event_target_value(&ev)) />
                </div>
                <div class="table-wrap">
                    <table class="tbl">
                        <thead><tr><th>"NIS / NISN"</th><th>"Nama Siswa"</th><th>"L/P"</th><th>"Kelas Aktif"</th><th>"Status Induk"</th><th>"Tahun Lulus / No. Ijazah"</th></tr></thead>
                        <tbody>
                            {move || rows.get().into_iter().map(|b| view! {
                                <tr>
                                    <td>{format!("{} / {}", b.nis, b.nisn)}</td>
                                    <td><strong>{b.nama}</strong></td>
                                    <td>{b.jenis_kelamin}</td>
                                    <td><span class="badge badge-blue">{b.nama_kelas}</span></td>
                                    <td>
                                        {match b.status {
                                            1 => view! { <span class="badge badge-green">"Aktif"</span> }.into_any(),
                                            2 => view! { <span class="badge badge-blue">"Lulus"</span> }.into_any(),
                                            _ => view! { <span class="badge badge-gray">"Keluar / Pindah"</span> }.into_any(),
                                        }}
                                    </td>
                                    <td>{format!("{} {}", b.tahun_lulus.map(|t| t.to_string()).unwrap_or_else(|| "-".into()), b.no_ijazah)}</td>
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
pub fn DbManagerPage() -> impl IntoView {
    let payload = RwSignal::new(Option::<DbManagerPayload>::None);

    Effect::new(move |_| {
        spawn_local(async move {
            if let Ok(res) = api_get::<DbManagerPayload>("/api/v1/db/manager").await {
                payload.set(res.data);
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>"Database Manager & Inventaris Backup"</span>
                <div style="display:flex; gap:0.45rem; flex-wrap:wrap;">
                    <a href="/api/v1/db/backup-sql" target="_blank" class="btn btn-sm btn-success">"Unduh Backup SQL (.sql)"</a>
                    <a href="/api/v1/db/inventory-csv" target="_blank" class="btn btn-sm btn-primary">"Unduh Ringkasan CSV"</a>
                </div>
            </div>
            <div class="card-body">
                {move || payload.get().map(|d| view! {
                    <div class="kpi-grid">
                        <div class="stat-card tone-blue"><div><div class="stat-val">{d.database_name}</div><div class="stat-lbl">"Nama Database"</div></div></div>
                        <div class="stat-card tone-indigo"><div><div class="stat-val">{d.total_tables}</div><div class="stat-lbl">"Total Tabel"</div></div></div>
                        <div class="stat-card tone-green"><div><div class="stat-val">{d.total_rows}</div><div class="stat-lbl">"Total Baris"</div></div></div>
                    </div>
                    <div class="table-wrap">
                        <table class="tbl">
                            <thead><tr><th>"No"</th><th>"Nama Tabel"</th><th>"Jumlah Baris"</th><th>"Ukuran (KB)"</th></tr></thead>
                            <tbody>
                                {d.tables.into_iter().enumerate().map(|(i, t)| view! {
                                    <tr><td>{i + 1}</td><td><strong>{t.table_name}</strong></td><td>{t.row_count}</td><td>{format!("{:.1}", t.data_kb)}</td></tr>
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
pub fn DbClearPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let target = RwSignal::new("login_attempts".to_string());
    let phrase = RwSignal::new(String::new());
    let msg = RwSignal::new(Option::<(bool, String)>::None);

    view! {
        <div class="card">
            <div class="card-header purple"><span>"Data Manager (Pembersihan Log Aman Non-Destruktif)"</span></div>
            <div class="card-body">
                <div class="alert alert-info">
                    "Demi perlindungan data ujian sesuai kebijakan migrasi Rust, pembersihan hanya diizinkan pada tabel log sementara (login_attempts atau log > 30 hari). Tabel master, bank soal, dan hasil ujian CBT diproteksi dari penghapusan."
                </div>
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}
                <div class="form-grid" style="max-width:680px; align-items:end;">
                    <div class="form-group" style="margin:0;">
                        <label>"Target Pembersihan"</label>
                        <SearchSelect
                            options=Signal::derive(|| vec![
                                SelectOption::new("login_attempts", "Bersihkan Percobaan Login Gagal (login_attempts)"),
                                SelectOption::new("log_old", "Bersihkan Log Aktivitas > 30 Hari"),
                            ])
                            value=Signal::derive(move || target.get())
                            on_change=Callback::new(move |v: String| target.set(v))
                            placeholder="Pilih Target..."
                            search_placeholder="Cari target..."
                        />
                    </div>
                    <div class="form-group" style="margin:0;">
                        <label>"Ketik Konfirmasi: HAPUS-LOG-LAMA"</label>
                        <input class="input" placeholder="HAPUS-LOG-LAMA" prop:value=move || phrase.get() on:input=move |ev| phrase.set(event_target_value(&ev)) />
                    </div>
                    <button class="btn btn-danger" on:click=move |_| {
                        let csrf = ctx.csrf_token();
                        let req = SafeClearLogRequest { target: target.get(), confirm_phrase: phrase.get() };
                        spawn_local(async move {
                            match api_post::<_, u64>("/api/v1/db/clear-logs", &req, csrf.as_deref()).await {
                                Ok(res) => {
                                    msg.set(Some((res.success, res.message)));
                                    if res.success { phrase.set(String::new()); }
                                }
                                Err(e) => msg.set(Some((false, e))),
                            }
                        });
                    }>"Bersihkan Log Aman"</button>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn DbConvertPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<DbManagerPayload>::None);
    let result = RwSignal::new(Option::<Base64ConvertResult>::None);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let busy = RwSignal::new(false);
    let confirm_open = RwSignal::new(false);
    let reload_tick = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload_tick.get();
        spawn_local(async move {
            if let Ok(res) = api_get::<DbManagerPayload>("/api/v1/db/manager").await {
                payload.set(res.data);
            }
        });
    });

    let run_convert = move || {
        let csrf = ctx.csrf_token();
        busy.set(true);
        confirm_open.set(false);
        spawn_local(async move {
            match api_post_empty::<Base64ConvertResult>("/api/v1/db/convert-base64", csrf.as_deref()).await {
                Ok(res) => {
                    msg.set(Some((res.success, res.message)));
                    if res.success {
                        result.set(res.data);
                        reload_tick.update(|t| *t += 1);
                    }
                }
                Err(e) => msg.set(Some((false, e))),
            }
            busy.set(false);
        });
    };

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>"Image Converter (Base64 Soal ke File Gambar)"</span>
                <button
                    class="btn btn-sm btn-primary"
                    disabled={move || busy.get() || payload.get().map(|d| d.inline_base64_soal_count == 0).unwrap_or(true)}
                    on:click=move |_| confirm_open.set(true)
                >
                    {move || if busy.get() { "Mengonversi..." } else { "Konversi Base64 ke File" }}
                </button>
            </div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}
                {move || payload.get().map(|d| view! {
                    <div class="alert alert-info">
                        {format!("Terdeteksi {} butir soal pada cbt_soal (kolom soal & opsi A–E) yang memuat gambar inline Base64.", d.inline_base64_soal_count)}
                    </div>
                    <p style="font-size:0.86rem; color:var(--muted);">
                        "Konverter mengekstrak setiap gambar data:image/*;base64 menjadi berkas fisik di folder uploads/bank_soal/ dan mengganti tautannya ke /uploads/bank_soal/... sehingga ukuran database lebih ringan dan loading ujian lebih cepat."
                    </p>
                })}
                {move || result.get().map(|r| view! {
                    <div class="kpi-grid" style="margin-top:1rem;">
                        <div class="stat-card tone-blue"><div><div class="stat-val">{r.scanned_soals}</div><div class="stat-lbl">"Soal Dipindai"</div></div></div>
                        <div class="stat-card tone-indigo"><div><div class="stat-val">{r.converted_soals}</div><div class="stat-lbl">"Soal Diperbarui"</div></div></div>
                        <div class="stat-card tone-green"><div><div class="stat-val">{r.converted_images}</div><div class="stat-lbl">"Gambar Diekstrak"</div></div></div>
                    </div>
                })}
            </div>
        </div>

        <Show when=move || confirm_open.get()>
            <div class="modal-overlay" on:click=move |ev| {
                if ev.target() == ev.current_target() {
                    confirm_open.set(false);
                }
            }>
                <div class="modal-box" style="max-width:450px;">
                    <div class="modal-head">
                        <h3>"Konversi Gambar Base64 Soal?"</h3>
                        <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                            ev.stop_propagation();
                            confirm_open.set(false);
                        }>"×"</button>
                    </div>
                    <div class="modal-body" style="display:grid; gap:0.85rem;">
                        <p class="muted">
                            "Gambar inline Base64 pada cbt_soal akan disimpan sebagai berkas gambar di uploads/bank_soal/ (hanya di folder cbt-rust, tanpa mengubah aplikasi lama). Lanjutkan?"
                        </p>
                        <div style="display:flex; justify-content:flex-end; gap:0.5rem;">
                            <button type="button" class="btn btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                confirm_open.set(false);
                            }>"Batal"</button>
                            <button type="button" class="btn btn-primary" on:click=move |ev| {
                                ev.stop_propagation();
                                run_convert();
                            }>"Ya, Konversi Sekarang"</button>
                        </div>
                    </div>
                </div>
            </div>
        </Show>
    }
}

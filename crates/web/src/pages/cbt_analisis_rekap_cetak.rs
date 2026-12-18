use crate::api::{api_delete, api_get, api_post, api_post_empty};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::auth::UserRole;
use cbt_shared::cbt_eval::{
    CbtAnalisisPayload, CbtRekapPayload, CetakPayload, KopAbsensiData, KopBeritaData,
    KopKartuData, RekapSiswaRow,
};
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn CbtAnalisisPage() -> impl IntoView {
    let payload = RwSignal::new(Option::<CbtAnalisisPayload>::None);
    let id_jadwal = RwSignal::new(0i32);
    let msg = RwSignal::new(Option::<String>::None);
    let loading = RwSignal::new(false);
    let req_seq = RwSignal::new(0u64);

    Effect::new(move |_| {
        let j = id_jadwal.get();
        let my_seq = req_seq.get_untracked() + 1;
        req_seq.set(my_seq);
        loading.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/cbt/analisis?id_jadwal={j}");
            let res = api_get::<CbtAnalisisPayload>(&url).await;
            if req_seq.get_untracked() != my_seq {
                return;
            }
            loading.set(false);
            match res {
                Ok(r) if r.success => {
                    msg.set(None);
                    payload.set(r.data);
                }
                Ok(r) => msg.set(Some(r.message)),
                Err(e) => msg.set(Some(e)),
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>"Analisis Butir Soal & Reliabilitas Psikometrik"</span>
                {move || (id_jadwal.get() > 0).then(|| {
                    let href = format!("/api/v1/cbt/analisis/export-xlsx?id_jadwal={}", id_jadwal.get());
                    view! { <a href=href target="_blank" class="btn btn-sm btn-success">"Export Excel (.xlsx)"</a> }
                })}
            </div>
            <div class="card-body">
                {move || msg.get().map(|m| view! { <div class="alert alert-error">{m}</div> })}

                <div class="toolbar">
                    <SearchSelect
                        style="max-width:360px;"
                        options=Signal::derive(move || {
                            let mut opts = vec![SelectOption::new("0", "-- Pilih Jadwal untuk Analisis --")];
                            if let Some(p) = payload.get() {
                                for j in p.jadwal_list {
                                    opts.push(SelectOption::new(
                                        j.id_jadwal.to_string(),
                                        format!("{} ({}) — {}", j.bank_kode, j.kode_jenis, j.nama_mapel),
                                    ));
                                }
                            }
                            opts
                        })
                        value=Signal::derive(move || id_jadwal.get().to_string())
                        on_change=Callback::new(move |v: String| id_jadwal.set(v.parse().unwrap_or(0)))
                        placeholder="-- Pilih Jadwal untuk Analisis --"
                        search_placeholder="Cari jadwal / bank soal..."
                    />
                    {move || loading.get().then(|| view! { <span style="font-size:0.82rem; color:var(--muted);">"Menghitung analisis butir..."</span> })}
                </div>

                {move || payload.get().and_then(|p| p.summary).map(|s| view! {
                    <div class="kpi-grid">
                        <div class="stat-card tone-blue"><div><div class="stat-val">{s.total_peserta}</div><div class="stat-lbl">"Peserta Selesai"</div></div></div>
                        <div class="stat-card tone-indigo"><div><div class="stat-val">{format!("{:.2}", s.rata_rata)}</div><div class="stat-lbl">"Rata-rata Skor PG"</div></div></div>
                        <div class="stat-card tone-green"><div><div class="stat-val">{format!("{:.2}", s.std_deviasi)}</div><div class="stat-lbl">"Std. Deviasi"</div></div></div>
                        <div class="stat-card tone-teal"><div><div class="stat-val">{format!("{:.3}", s.kr20)}</div><div class="stat-lbl">"Reliabilitas KR-20 / Alpha"</div></div></div>
                    </div>

                    <div class="table-wrap">
                        <table class="tbl">
                            <thead>
                                <tr>
                                    <th>"No"</th>
                                    <th>"Kunci"</th>
                                    <th>"Benar / N"</th>
                                    <th>"Tingkat Kesukaran (P)"</th>
                                    <th>"Daya Beda (D)"</th>
                                    <th>"Point-Biserial (r)"</th>
                                    <th>"Distribusi Opsi (A..E)"</th>
                                </tr>
                            </thead>
                            <tbody>
                                {s.items.into_iter().map(|it| {
                                    let dist_str: Vec<String> = it.distribusi.iter().map(|d| format!("{}:{}", d.label, d.count)).collect();
                                    let db_cls = if it.daya_beda >= 0.30 { "badge badge-green" } else if it.daya_beda >= 0.20 { "badge badge-amber" } else { "badge badge-red" };
                                    view! {
                                        <tr>
                                            <td><strong>{it.nomor_soal}</strong></td>
                                            <td><span class="badge badge-blue">{it.kunci}</span></td>
                                            <td>{format!("{} / {}", it.jumlah_benar, it.jumlah_peserta)}</td>
                                            <td>
                                                <strong>{format!("{:.3}", it.tingkat_kesukaran)}</strong>
                                                " "
                                                <span class="badge badge-gray">{it.kategori_kesukaran}</span>
                                            </td>
                                            <td>
                                                <strong>{format!("{:.3}", it.daya_beda)}</strong>
                                                " "
                                                <span class=db_cls>{it.kategori_daya_beda}</span>
                                            </td>
                                            <td>{format!("{:.3}", it.point_biserial)}</td>
                                            <td style="font-size:0.78rem;">{dist_str.join("  |  ")}</td>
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
pub fn CbtRekapPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<CbtRekapPayload>::None);
    let rekap_siswa = RwSignal::new(Vec::<RekapSiswaRow>::new());
    let viewed_jadwal = RwSignal::new(Option::<i32>::None);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            match api_get::<CbtRekapPayload>("/api/v1/cbt/rekap").await {
                Ok(res) if res.success => payload.set(res.data),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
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
                <div class="card-header blue"><span>"Jadwal Belum Direkap"</span></div>
                <div class="card-body">
                    <div class="table-wrap">
                        <table class="tbl">
                            <thead><tr><th>"Bank / Mapel"</th><th>"Peserta"</th><th>"Aksi"</th></tr></thead>
                            <tbody>
                                {move || {
                                    let list = payload.get().map(|p| p.jadwal_belum_rekap).unwrap_or_default();
                                    if list.is_empty() {
                                        view! { <tr><td colspan="3" style="text-align:center; color:var(--muted);">"Semua jadwal sudah direkap."</td></tr> }.into_any()
                                    } else {
                                        list.into_iter().map(|j| {
                                            let jid = j.id_jadwal;
                                            view! {
                                                <tr>
                                                    <td><strong>{j.bank_kode}</strong><div style="font-size:0.75rem; color:var(--muted);">{j.nama_mapel}</div></td>
                                                    <td>{j.jumlah_peserta}</td>
                                                    <td>
                                                        <button class="btn btn-sm btn-primary" on:click=move |_| {
                                                            let csrf = ctx.csrf_token();
                                                            spawn_local(async move {
                                                                let url = format!("/api/v1/cbt/rekap/{jid}/run");
                                                                if let Ok(res) = api_post_empty::<u64>(&url, csrf.as_deref()).await {
                                                                    msg.set(Some((res.success, res.message)));
                                                                    if res.success { reload.update(|n| *n += 1); }
                                                                }
                                                            });
                                                        }>"Rekap Sekarang"</button>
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

            <div class="card">
                <div class="card-header purple">
                    <span>"Arsip Rekap Tersimpan"</span>
                    <a href="/api/v1/cbt/rekap/export-xlsx" target="_blank" class="btn btn-sm btn-success">"Export Semua (.xlsx)"</a>
                </div>
                <div class="card-body">
                    <div class="table-wrap">
                        <table class="tbl">
                            <thead><tr><th>"Kode Bank / Mapel"</th><th>"Jumlah"</th><th class="th-aksi">"Aksi"</th></tr></thead>
                            <tbody>
                                {move || {
                                    let list = payload.get().map(|p| p.rekap_list).unwrap_or_default();
                                    if list.is_empty() {
                                        view! { <tr><td colspan="3" style="text-align:center; color:var(--muted);">"Belum ada arsip rekap."</td></tr> }.into_any()
                                    } else {
                                        list.into_iter().map(|r| {
                                            let jid = r.id_jadwal;
                                            view! {
                                                <tr>
                                                    <td><strong>{r.kode_bank}</strong><div style="font-size:0.75rem; color:var(--muted);">{r.nama_mapel}</div></td>
                                                    <td><span class="badge badge-green">{r.jumlah_rekap_siswa}</span></td>
                                                    <td class="td-aksi">
                                                        <div class="aksi-row">
                                                            <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                                viewed_jadwal.set(Some(jid));
                                                                spawn_local(async move {
                                                                    let url = format!("/api/v1/cbt/rekap/{jid}");
                                                                    match api_get::<Vec<RekapSiswaRow>>(&url).await {
                                                                        Ok(res) if res.success => rekap_siswa.set(res.data.unwrap_or_default()),
                                                                        Ok(res) => msg.set(Some((false, res.message))),
                                                                        Err(e) => msg.set(Some((false, e))),
                                                                    }
                                                                });
                                                            }>"Lihat"</button>
                                                            <a href=format!("/api/v1/cbt/rekap/{jid}/export-xlsx") target="_blank" class="btn btn-sm btn-success aksi-btn">"Excel"</a>
                                                            <button class="btn btn-sm btn-danger aksi-btn" on:click=move |_| {
                                                                let csrf = ctx.csrf_token();
                                                                spawn_local(async move {
                                                                    let url = format!("/api/v1/cbt/rekap/{jid}");
                                                                    match api_delete::<()>(&url, csrf.as_deref()).await {
                                                                        Ok(res) => {
                                                                            msg.set(Some((res.success, res.message)));
                                                                            if res.success {
                                                                                if viewed_jadwal.get_untracked() == Some(jid) {
                                                                                    viewed_jadwal.set(None);
                                                                                    rekap_siswa.set(vec![]);
                                                                                }
                                                                                reload.update(|n| *n += 1);
                                                                            }
                                                                        }
                                                                        Err(e) => msg.set(Some((false, e))),
                                                                    }
                                                                });
                                                            }>"Hapus"</button>
                                                        </div>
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

        {move || viewed_jadwal.get().map(|jid| view! {
            <div class="card">
                <div class="card-header"><span>{format!("Detail Rekap Nilai Jadwal ID {jid}")}</span></div>
                <div class="card-body">
                    <div class="table-wrap">
                        <table class="tbl">
                            <thead><tr><th>"No. Peserta"</th><th>"Nama Siswa"</th><th>"Kelas"</th><th>"PG Benar"</th><th>"Esai"</th><th>"Skor Akhir"</th></tr></thead>
                            <tbody>
                                {rekap_siswa.get().into_iter().map(|s| view! {
                                    <tr>
                                        <td>{s.no_peserta}</td>
                                        <td><strong>{s.nama_siswa}</strong></td>
                                        <td>{s.kelas}</td>
                                        <td>{s.pg_benar}</td>
                                        <td>{format!("{:.2}", s.essai_nilai)}</td>
                                        <td><span class="badge badge-green">{format!("{:.2}", s.skor_total)}</span></td>
                                    </tr>
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                </div>
            </div>
        })}
    }
}

#[component]
pub fn CbtCetakPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<CetakPayload>::None);
    let active_tab = RwSignal::new("kartu");
    let id_kelas = RwSignal::new(0i32);
    let id_ruang = RwSignal::new(0i32);
    let id_sesi = RwSignal::new(0i32);
    let msg = RwSignal::new(Option::<(bool, String)>::None);

    // Kop Kartu edit fields
    let kk_h1 = RwSignal::new(String::new());
    let kk_h2 = RwSignal::new(String::new());
    let kk_h3 = RwSignal::new(String::new());
    let kk_h4 = RwSignal::new(String::new());
    let kk_tgl = RwSignal::new(String::new());

    // Kop Absensi edit fields
    let ka_h1 = RwSignal::new(String::new());
    let ka_h2 = RwSignal::new(String::new());
    let ka_h3 = RwSignal::new(String::new());
    let ka_h4 = RwSignal::new(String::new());

    // Kop Berita edit fields
    let kb_h1 = RwSignal::new(String::new());
    let kb_h2 = RwSignal::new(String::new());
    let kb_h3 = RwSignal::new(String::new());
    let kb_h4 = RwSignal::new(String::new());

    Effect::new(move |_| {
        let k = id_kelas.get();
        let r = id_ruang.get();
        let s = id_sesi.get();
        spawn_local(async move {
            let url = format!("/api/v1/cbt/cetak?id_kelas={k}&id_ruang={r}&id_sesi={s}");
            match api_get::<CetakPayload>(&url).await {
                Ok(res) if res.success => {
                    if let Some(d) = res.data {
                        kk_h1.set(d.kop_kartu.header_1.clone());
                        kk_h2.set(d.kop_kartu.header_2.clone());
                        kk_h3.set(d.kop_kartu.header_3.clone());
                        kk_h4.set(d.kop_kartu.header_4.clone());
                        kk_tgl.set(d.kop_kartu.tanggal.clone());

                        ka_h1.set(d.kop_absensi.header_1.clone());
                        ka_h2.set(d.kop_absensi.header_2.clone());
                        ka_h3.set(d.kop_absensi.header_3.clone());
                        ka_h4.set(d.kop_absensi.header_4.clone());

                        kb_h1.set(d.kop_berita.header_1.clone());
                        kb_h2.set(d.kop_berita.header_2.clone());
                        kb_h3.set(d.kop_berita.header_3.clone());
                        kb_h4.set(d.kop_berita.header_4.clone());

                        payload.set(Some(d));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let is_admin = move || ctx.session.get().map(|s| s.user.role == UserRole::Admin).unwrap_or(false);

    view! {
        <div class="card no-print">
            <div class="card-header blue">
                <span>"Cetak Dokumen Administrasi CBT"</span>
                <button class="btn btn-sm btn-primary" onclick="window.print()">"Cetak / Print PDF"</button>
            </div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <div class="tabs">
                    <button class=move || if active_tab.get() == "kartu" { "tab-btn active" } else { "tab-btn" } on:click=move |_| active_tab.set("kartu")>"Kartu Peserta"</button>
                    <button class=move || if active_tab.get() == "absensi" { "tab-btn active" } else { "tab-btn" } on:click=move |_| active_tab.set("absensi")>"Daftar Hadir"</button>
                    <button class=move || if active_tab.get() == "berita" { "tab-btn active" } else { "tab-btn" } on:click=move |_| active_tab.set("berita")>"Berita Acara"</button>
                </div>

                <div class="toolbar">
                    <SearchSelect
                        style="max-width:220px;"
                        options=Signal::derive(move || {
                            let mut opts = vec![SelectOption::new("0", "Filter per Kelas...")];
                            if let Some(p) = payload.get() {
                                for k in p.kelas_list {
                                    opts.push(SelectOption::new(k.id_kelas.to_string(), k.nama_kelas));
                                }
                            }
                            opts
                        })
                        value=Signal::derive(move || id_kelas.get().to_string())
                        on_change=Callback::new(move |v: String| id_kelas.set(v.parse().unwrap_or(0)))
                        placeholder="Filter per Kelas..."
                        search_placeholder="Cari kelas..."
                    />
                    <SearchSelect
                        style="max-width:210px;"
                        options=Signal::derive(move || {
                            let mut opts = vec![SelectOption::new("0", "Filter per Ruang...")];
                            if let Some(p) = payload.get() {
                                for r in p.ruang_list {
                                    opts.push(SelectOption::new(r.id_ruang.to_string(), r.nama_ruang));
                                }
                            }
                            opts
                        })
                        value=Signal::derive(move || id_ruang.get().to_string())
                        on_change=Callback::new(move |v: String| id_ruang.set(v.parse().unwrap_or(0)))
                        placeholder="Filter per Ruang..."
                        search_placeholder="Cari ruang..."
                    />
                    <SearchSelect
                        style="max-width:200px;"
                        options=Signal::derive(move || {
                            let mut opts = vec![SelectOption::new("0", "Filter per Sesi...")];
                            if let Some(p) = payload.get() {
                                for s in p.sesi_list {
                                    opts.push(SelectOption::new(s.id_sesi.to_string(), s.nama_sesi));
                                }
                            }
                            opts
                        })
                        value=Signal::derive(move || id_sesi.get().to_string())
                        on_change=Callback::new(move |v: String| id_sesi.set(v.parse().unwrap_or(0)))
                        placeholder="Filter per Sesi..."
                        search_placeholder="Cari sesi..."
                    />
                </div>
            </div>
        </div>

        {move || {
            let Some(p) = payload.get() else {
                return view! { <div class="card"><div class="card-body">"Memuat pratinjau cetak..."</div></div> }.into_any();
            };
            match active_tab.get() {
                "kartu" => view! {
                    {is_admin().then(|| view! {
                        <div class="card no-print">
                            <div class="card-header">"Pengaturan Kop Kartu Peserta"</div>
                            <div class="card-body form-grid" style="align-items:end;">
                                <div class="form-group" style="margin:0;"><label>"Header 1"</label><input class="input" prop:value=move || kk_h1.get() on:input=move |ev| kk_h1.set(event_target_value(&ev)) /></div>
                                <div class="form-group" style="margin:0;"><label>"Header 2"</label><input class="input" prop:value=move || kk_h2.get() on:input=move |ev| kk_h2.set(event_target_value(&ev)) /></div>
                                <div class="form-group" style="margin:0;"><label>"Header 3"</label><input class="input" prop:value=move || kk_h3.get() on:input=move |ev| kk_h3.set(event_target_value(&ev)) /></div>
                                <div class="form-group" style="margin:0;"><label>"Header 4 / Judul Ujian"</label><input class="input" prop:value=move || kk_h4.get() on:input=move |ev| kk_h4.set(event_target_value(&ev)) /></div>
                                <div class="form-group" style="margin:0;"><label>"Tanggal Kartu"</label><input class="input" prop:value=move || kk_tgl.get() on:input=move |ev| kk_tgl.set(event_target_value(&ev)) /></div>
                                <button class="btn btn-primary" on:click=move |_| {
                                    let csrf = ctx.csrf_token();
                                    let req = KopKartuData {
                                        header_1: kk_h1.get(),
                                        header_2: kk_h2.get(),
                                        header_3: kk_h3.get(),
                                        header_4: kk_h4.get(),
                                        tanggal: kk_tgl.get(),
                                        nip: p.nip_kepsek.clone(),
                                    };
                                    spawn_local(async move {
                                        if let Ok(res) = api_post::<_, ()>("/api/v1/cbt/cetak/kop-kartu", &req, csrf.as_deref()).await {
                                            msg.set(Some((res.success, res.message)));
                                        }
                                    });
                                }>"Simpan Kop"</button>
                            </div>
                        </div>
                    })}

                    <div class="grid-2">
                        {if p.peserta.is_empty() {
                            view! { <div class="card"><div class="card-body">"Pilih Kelas atau Ruang + Sesi untuk mencetak kartu peserta."</div></div> }.into_any()
                        } else {
                            p.peserta.into_iter().map(|s| view! {
                                <div class="card" style="page-break-inside:avoid;">
                                    <div class="card-body">
                                        <div style="text-align:center; border-bottom:2px solid #0f172a; padding-bottom:0.4rem; margin-bottom:0.55rem;">
                                            <div style="font-size:0.72rem;">{move || kk_h1.get()}</div>
                                            <div style="font-size:0.74rem;">{move || kk_h2.get()}</div>
                                            <div style="font-weight:700; font-size:0.86rem;">{move || kk_h3.get()}</div>
                                            <div style="font-size:0.75rem; font-weight:600;">{move || kk_h4.get()}</div>
                                        </div>
                                        <table style="width:100%; font-size:0.78rem;">
                                            <tr><td style="width:105px;">"Nama"</td><td>": "<strong>{s.nama}</strong></td></tr>
                                            <tr><td>"Kelas"</td><td>": "{s.nama_kelas}</td></tr>
                                            <tr><td>"No. Peserta"</td><td>": "<strong>{s.nomor_peserta}</strong></td></tr>
                                            <tr><td>"Username"</td><td>": "{s.username}</td></tr>
                                            <tr><td>"Ruang / Sesi"</td><td>": "{format!("{} / {} ({})", s.nama_ruang, s.nama_sesi, s.waktu_sesi)}</td></tr>
                                        </table>
                                        <div style="text-align:right; font-size:0.72rem; margin-top:0.6rem;">
                                            <div>{move || kk_tgl.get()}</div>
                                            <div style="margin-top:1.4rem; font-weight:600;">{p.kepsek.clone()}</div>
                                        </div>
                                    </div>
                                </div>
                            }).collect_view().into_any()
                        }}
                    </div>
                }.into_any(),
                "absensi" => view! {
                    {is_admin().then(|| view! {
                        <div class="card no-print">
                            <div class="card-header">"Kop Daftar Hadir"</div>
                            <div class="card-body form-grid" style="align-items:end;">
                                <div class="form-group" style="margin:0;"><label>"Header 1"</label><input class="input" prop:value=move || ka_h1.get() on:input=move |ev| ka_h1.set(event_target_value(&ev)) /></div>
                                <div class="form-group" style="margin:0;"><label>"Header 2"</label><input class="input" prop:value=move || ka_h2.get() on:input=move |ev| ka_h2.set(event_target_value(&ev)) /></div>
                                <div class="form-group" style="margin:0;"><label>"Header 3"</label><input class="input" prop:value=move || ka_h3.get() on:input=move |ev| ka_h3.set(event_target_value(&ev)) /></div>
                                <div class="form-group" style="margin:0;"><label>"Header 4"</label><input class="input" prop:value=move || ka_h4.get() on:input=move |ev| ka_h4.set(event_target_value(&ev)) /></div>
                                <button class="btn btn-primary" on:click=move |_| {
                                    let csrf = ctx.csrf_token();
                                    let req = KopAbsensiData {
                                        header_1: ka_h1.get(),
                                        header_2: ka_h2.get(),
                                        header_3: ka_h3.get(),
                                        header_4: ka_h4.get(),
                                        proktor: String::new(),
                                        pengawas_1: String::new(),
                                        pengawas_2: String::new(),
                                    };
                                    spawn_local(async move {
                                        if let Ok(res) = api_post::<_, ()>("/api/v1/cbt/cetak/kop-absensi", &req, csrf.as_deref()).await {
                                            msg.set(Some((res.success, res.message)));
                                        }
                                    });
                                }>"Simpan Kop"</button>
                            </div>
                        </div>
                    })}
                    <div class="card">
                        <div class="card-body">
                            <div style="text-align:center; margin-bottom:1rem;">
                                <h3>{move || ka_h1.get()}</h3>
                                <div style="font-weight:700;">{move || ka_h2.get()}</div>
                                <div>{move || ka_h3.get()}</div>
                                <div style="font-size:0.85rem;">{move || ka_h4.get()}</div>
                            </div>
                            <table class="tbl">
                                <thead><tr><th style="width:45px;">"No"</th><th>"No. Peserta"</th><th>"Nama Peserta"</th><th>"Kelas"</th><th style="width:160px;">"Tanda Tangan"</th></tr></thead>
                                <tbody>
                                    {p.peserta.into_iter().enumerate().map(|(i, s)| view! {
                                        <tr>
                                            <td>{i + 1}</td>
                                            <td>{s.nomor_peserta}</td>
                                            <td>{s.nama}</td>
                                            <td>{s.nama_kelas}</td>
                                            <td style="height:30px;">{format!("{}.", i + 1)}</td>
                                        </tr>
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    </div>
                }.into_any(),
                _ => view! {
                    {is_admin().then(|| view! {
                        <div class="card no-print">
                            <div class="card-header">"Kop Berita Acara"</div>
                            <div class="card-body form-grid" style="align-items:end;">
                                <div class="form-group" style="margin:0;"><label>"Header 1"</label><input class="input" prop:value=move || kb_h1.get() on:input=move |ev| kb_h1.set(event_target_value(&ev)) /></div>
                                <div class="form-group" style="margin:0;"><label>"Header 2"</label><input class="input" prop:value=move || kb_h2.get() on:input=move |ev| kb_h2.set(event_target_value(&ev)) /></div>
                                <div class="form-group" style="margin:0;"><label>"Header 3"</label><input class="input" prop:value=move || kb_h3.get() on:input=move |ev| kb_h3.set(event_target_value(&ev)) /></div>
                                <div class="form-group" style="margin:0;"><label>"Header 4"</label><input class="input" prop:value=move || kb_h4.get() on:input=move |ev| kb_h4.set(event_target_value(&ev)) /></div>
                                <button class="btn btn-primary" on:click=move |_| {
                                    let csrf = ctx.csrf_token();
                                    let req = KopBeritaData {
                                        header_1: kb_h1.get(),
                                        header_2: kb_h2.get(),
                                        header_3: kb_h3.get(),
                                        header_4: kb_h4.get(),
                                        nip1: String::new(),
                                        nip2: String::new(),
                                    };
                                    spawn_local(async move {
                                        if let Ok(res) = api_post::<_, ()>("/api/v1/cbt/cetak/kop-berita", &req, csrf.as_deref()).await {
                                            msg.set(Some((res.success, res.message)));
                                        }
                                    });
                                }>"Simpan Kop"</button>
                            </div>
                        </div>
                    })}
                    <div class="card">
                        <div class="card-body">
                            <div style="text-align:center; border-bottom:2px solid #0f172a; padding-bottom:0.75rem; margin-bottom:1.25rem;">
                                <h3>{move || kb_h1.get()}</h3>
                                <div style="font-weight:700;">{move || kb_h2.get()}</div>
                                <div>{move || kb_h3.get()}</div>
                                <div style="font-size:0.85rem;">{move || kb_h4.get()}</div>
                            </div>
                            <p style="line-height:1.8;">
                                {format!("Pada hari ini telah diselenggarakan ujian berbasis komputer di {} pada Tahun Pelajaran {} Semester {}. Jumlah peserta terfilter: {} orang.", p.school_name, p.tahun_aktif, p.smt_aktif, p.peserta.len())}
                            </p>
                            <div style="display:grid; grid-template-columns:1fr 1fr; gap:2rem; margin-top:3rem; text-align:center;">
                                <div><div>"Proktor / Pengawas Ruang"</div><div style="margin-top:3.5rem;">"________________________"</div></div>
                                <div><div>"Kepala Sekolah"</div><div style="margin-top:3.5rem; font-weight:700;">{p.kepsek}</div></div>
                            </div>
                        </div>
                    </div>
                }.into_any(),
            }
        }}
    }
}

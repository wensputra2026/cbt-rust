use crate::api::{api_get, api_post};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::auth::UserRole;
use cbt_shared::cbt_eval::{
    AntiCheatMonitorPayload, CbtNilaiPayload, CbtStatusPayload, KoreksiSiswaPayload,
    KoreksiSoalDetail, SaveKoreksiRequest, StatusActionRequest, StatusPesertaRow,
    ToggleAntiCheatRequest,
};
use cbt_shared::kurmer_ai::{
    SaveItemOverrideRequest, TriggerAiGradeRequest, TriggerAiGradeResult,
};
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

fn format_koreksi_text(jenis: i32, raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return "-".into();
    }
    if jenis == 3 {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(t) {
            if let Some(rows) = val.get("jawaban").and_then(|v| v.as_array()) {
                let headers: Vec<String> = rows
                    .first()
                    .and_then(|r| r.as_array())
                    .map(|arr| {
                        arr.iter()
                            .map(|c| c.as_str().unwrap_or("").trim().to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                let mut lines = Vec::new();
                for row in rows.iter().skip(1) {
                    if let Some(cols) = row.as_array() {
                        let label = cols.first().and_then(|c| c.as_str()).unwrap_or("").trim();
                        let picked: Vec<String> = cols
                            .iter()
                            .enumerate()
                            .skip(1)
                            .filter(|(_, v)| v.as_str() == Some("1"))
                            .filter_map(|(ci, _)| headers.get(ci).cloned())
                            .collect();
                        let ans = if picked.is_empty() {
                            "-".to_string()
                        } else {
                            picked.join(", ")
                        };
                        lines.push(format!("{label} → {ans}"));
                    }
                }
                if !lines.is_empty() {
                    return lines.join("\n");
                }
            }
        }
    } else if jenis == 2 {
        if let Ok(arr) = serde_json::from_str::<Vec<String>>(t) {
            return arr
                .into_iter()
                .map(|s| s.trim().to_ascii_uppercase())
                .collect::<Vec<_>>()
                .join(", ");
        }
    }
    t.to_string()
}

#[component]
pub fn CbtStatusPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<CbtStatusPayload>::None);
    let rows = RwSignal::new(Vec::<StatusPesertaRow>::new());
    let selected_ids = RwSignal::new(Vec::<i32>::new());
    let id_jadwal = RwSignal::new(0i32);
    let id_ruang = RwSignal::new(0i32);
    let id_sesi = RwSignal::new(0i32);
    let id_kelas = RwSignal::new(0i32);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload.get();
        let j = id_jadwal.get();
        let r = id_ruang.get();
        let s = id_sesi.get();
        let k = id_kelas.get();
        spawn_local(async move {
            let url = format!("/api/v1/cbt/status?id_jadwal={j}&id_ruang={r}&id_sesi={s}&id_kelas={k}");
            match api_get::<CbtStatusPayload>(&url).await {
                Ok(res) if res.success => {
                    if let Some(d) = res.data {
                        rows.set(d.rows.clone());
                        payload.set(Some(d));
                        selected_ids.set(vec![]);
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let run_action = move |action: &'static str, single_id: Option<i32>| {
        let ids = match single_id {
            Some(id) => vec![id],
            None => selected_ids.get(),
        };
        if ids.is_empty() {
            msg.set(Some((false, "Pilih minimal satu peserta.".into())));
            return;
        }
        let csrf = ctx.csrf_token();
        let req = StatusActionRequest {
            id_jadwal: id_jadwal.get(),
            id_siswa_ids: ids,
            action: action.into(),
        };
        spawn_local(async move {
            match api_post::<_, u64>("/api/v1/cbt/status/action", &req, csrf.as_deref()).await {
                Ok(res) => {
                    msg.set(Some((res.success, res.message)));
                    if res.success { reload.update(|n| *n += 1); }
                }
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>"Status Pelaksanaan & Kontrol Peserta Ujian"</span>
                <button class="btn btn-sm btn-outline" on:click=move |_| reload.update(|n| *n += 1)>"Refresh Live"</button>
            </div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <div class="toolbar">
                    <div style="min-width:270px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                let mut opts = vec![SelectOption::new("0", "-- Pilih Jadwal Ujian --")];
                                if let Some(p) = payload.get() {
                                    opts.extend(p.jadwal_list.into_iter().map(|j| {
                                        SelectOption::new(
                                            j.id_jadwal.to_string(),
                                            format!("{} ({}) — {}", j.bank_kode, j.kode_jenis, j.nama_mapel),
                                        )
                                    }));
                                }
                                opts
                            })
                            value=Signal::derive(move || id_jadwal.get().to_string())
                            on_change=Callback::new(move |v: String| id_jadwal.set(v.parse().unwrap_or(0)))
                            placeholder="-- Pilih Jadwal Ujian --"
                            search_placeholder="Cari jadwal ujian..."
                        />
                    </div>
                    <div style="min-width:170px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                let mut opts = vec![SelectOption::new("0", "Semua Kelas")];
                                if let Some(p) = payload.get() {
                                    opts.extend(p.kelas_list.into_iter().map(|k| {
                                        SelectOption::new(k.id_kelas.to_string(), k.nama_kelas)
                                    }));
                                }
                                opts
                            })
                            value=Signal::derive(move || id_kelas.get().to_string())
                            on_change=Callback::new(move |v: String| id_kelas.set(v.parse().unwrap_or(0)))
                            placeholder="Semua Kelas"
                            search_placeholder="Cari kelas..."
                        />
                    </div>
                    <div style="min-width:170px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                let mut opts = vec![SelectOption::new("0", "Semua Ruang")];
                                if let Some(p) = payload.get() {
                                    opts.extend(p.ruang_list.into_iter().map(|r| {
                                        SelectOption::new(r.id_ruang.to_string(), r.nama_ruang)
                                    }));
                                }
                                opts
                            })
                            value=Signal::derive(move || id_ruang.get().to_string())
                            on_change=Callback::new(move |v: String| id_ruang.set(v.parse().unwrap_or(0)))
                            placeholder="Semua Ruang"
                            search_placeholder="Cari ruang..."
                        />
                    </div>
                    <div style="min-width:160px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                let mut opts = vec![SelectOption::new("0", "Semua Sesi")];
                                if let Some(p) = payload.get() {
                                    opts.extend(p.sesi_list.into_iter().map(|s| {
                                        SelectOption::new(s.id_sesi.to_string(), s.nama_sesi)
                                    }));
                                }
                                opts
                            })
                            value=Signal::derive(move || id_sesi.get().to_string())
                            on_change=Callback::new(move |v: String| id_sesi.set(v.parse().unwrap_or(0)))
                            placeholder="Semua Sesi"
                            search_placeholder="Cari sesi..."
                        />
                    </div>
                </div>

                {move || (!rows.get().is_empty()).then(|| view! {
                    <div class="toolbar" style="background:#f8fafc; padding:0.65rem; border-radius:10px; border:1px solid var(--border);">
                        <strong style="font-size:0.8rem;">{move || format!("Aksi Terpilih ({}):", selected_ids.get().len())}</strong>
                        <button class="btn btn-sm btn-primary" on:click=move |_| run_action("reset_izin", None)>"Reset Izin Login"</button>
                        <button class="btn btn-sm btn-outline" on:click=move |_| run_action("reset_waktu_0", None)>"Reset Waktu (Mulai 0)"</button>
                        <button class="btn btn-sm btn-outline" on:click=move |_| run_action("reset_waktu_resume", None)>"Reset Waktu (Lanjut)"</button>
                        <button class="btn btn-sm btn-success" on:click=move |_| run_action("paksa_selesai", None)>"Paksa Selesai"</button>
                        <button class="btn btn-sm btn-danger" on:click=move |_| run_action("hapus_ujian", None)>"Ulang / Hapus Sesi"</button>
                    </div>
                })}

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th style="width:36px;">
                                    <input type="checkbox" on:change=move |ev| {
                                        if event_target_checked(&ev) {
                                            selected_ids.set(rows.get().into_iter().map(|r| r.id_siswa).collect());
                                        } else {
                                            selected_ids.set(vec![]);
                                        }
                                    } />
                                </th>
                                <th>"Peserta"</th>
                                <th>"Kelas / Ruang"</th>
                                <th>"Mulai / Lama"</th>
                                <th>"Progres"</th>
                                <th>"Status"</th>
                                <th>"Pelanggaran"</th>
                                <th class="th-aksi" style="width:190px;">"Aksi Cepat"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || {
                                let list = rows.get();
                                if list.is_empty() {
                                    view! { <tr><td colspan="8" style="text-align:center; color:var(--muted);">"Pilih Jadwal Ujian untuk memantau status peserta."</td></tr> }.into_any()
                                } else {
                                    list.into_iter().map(|r| {
                                        let sid = r.id_siswa;
                                        let has_cbt = r.id_cbt_siswa.is_some();
                                        let pel_tot = r.pelanggaran_ringan + r.pelanggaran_sedang + r.pelanggaran_berat;
                                        view! {
                                            <tr>
                                                <td>
                                                    <input
                                                        type="checkbox"
                                                        prop:checked=move || selected_ids.get().contains(&sid)
                                                        on:change=move |ev| {
                                                            let chk = event_target_checked(&ev);
                                                            selected_ids.update(|v| {
                                                                if chk { if !v.contains(&sid) { v.push(sid); } }
                                                                else { v.retain(|&x| x != sid); }
                                                            });
                                                        }
                                                    />
                                                </td>
                                                <td>
                                                    <strong>{r.nama}</strong>
                                                    <div style="font-size:0.74rem; color:var(--muted);">{format!("{} • {}", r.nis, r.nomor_peserta)}</div>
                                                </td>
                                                <td>
                                                    <span class="badge badge-blue">{r.nama_kelas}</span>
                                                    <div style="font-size:0.74rem; color:var(--muted);">{format!("{} / {}", r.nama_ruang, r.nama_sesi)}</div>
                                                </td>
                                                <td style="white-space:nowrap;">
                                                    <div>{if r.mulai.is_empty() { "-".to_string() } else { r.mulai }}</div>
                                                    <div style="font-size:0.74rem; color:var(--muted);">{format!("Lama: {}", r.lama_ujian)}</div>
                                                </td>
                                                <td>{if has_cbt { format!("{}/{}", r.terjawab, r.total_soal) } else { "-".into() }}</td>
                                                <td>
                                                    {match r.status {
                                                        2 => view! { <span class="badge badge-green">"Selesai"</span> }.into_any(),
                                                        1 => view! { <span class="badge badge-amber">"Mengerjakan"</span> }.into_any(),
                                                        _ => view! { <span class="badge badge-gray">"Belum Mulai"</span> }.into_any(),
                                                    }}
                                                    {(r.reset_izin == 1).then(|| view! { <span class="badge badge-blue" style="margin-left:4px;">"Izin Reset"</span> })}
                                                </td>
                                                <td>
                                                    {if pel_tot > 0 {
                                                        view! { <span class="badge badge-red">{format!("R:{} S:{} B:{}", r.pelanggaran_ringan, r.pelanggaran_sedang, r.pelanggaran_berat)}</span> }.into_any()
                                                    } else {
                                                        view! { <span style="color:var(--muted);">"0"</span> }.into_any()
                                                    }}
                                                </td>
                                                <td class="td-aksi">
                                                    <div class="aksi-row">
                                                        {has_cbt.then(|| view! {
                                                            <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| run_action("reset_izin", Some(sid))>"Izin"</button>
                                                            <button class="btn btn-sm btn-success aksi-btn" on:click=move |_| run_action("paksa_selesai", Some(sid))>"Selesai"</button>
                                                        })}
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
    }
}

#[component]
pub fn CbtAntiCheatPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<AntiCheatMonitorPayload>::None);
    let scope = RwSignal::new("today".to_string());
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload.get();
        let sc = scope.get();
        spawn_local(async move {
            let url = format!("/api/v1/cbt/anticheat?scope={sc}");
            match api_get::<AntiCheatMonitorPayload>(&url).await {
                Ok(res) if res.success => payload.set(res.data),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let is_admin = move || ctx.session.get().map(|s| s.user.role == UserRole::Admin).unwrap_or(false);

    view! {
        <div class="card">
            <div class="card-header purple">
                <span>"Monitoring Pelanggaran & Anti-Cheat CBT"</span>
                <div style="display:flex; gap:0.5rem; align-items:center;">
                    {move || payload.get().map(|p| {
                        let next = !p.anti_cheat_global;
                        view! {
                            {is_admin().then(|| view! {
                                <button
                                    class=if p.anti_cheat_global { "btn btn-sm btn-success" } else { "btn btn-sm btn-danger" }
                                    on:click=move |_| {
                                        let csrf = ctx.csrf_token();
                                        let req = ToggleAntiCheatRequest { active: next };
                                        spawn_local(async move {
                                            if let Ok(res) = api_post::<_, ()>("/api/v1/cbt/anticheat/toggle", &req, csrf.as_deref()).await {
                                                msg.set(Some((res.success, res.message)));
                                                reload.update(|n| *n += 1);
                                            }
                                        });
                                    }
                                >
                                    {if p.anti_cheat_global { "Global Anti-Cheat: AKTIF" } else { "Global Anti-Cheat: NONAKTIF" }}
                                </button>
                            })}
                        }
                    })}
                    <button class="btn btn-sm btn-outline" on:click=move |_| reload.update(|n| *n += 1)>"Refresh"</button>
                </div>
            </div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <div class="toolbar">
                    <div style="min-width:240px;">
                        <SearchSelect
                            options=Signal::derive(|| vec![
                                SelectOption::new("today", "Jadwal Hari Ini"),
                                SelectOption::new("all", "Seluruh Riwayat Periode Aktif"),
                            ])
                            value=Signal::derive(move || scope.get())
                            on_change=Callback::new(move |v: String| scope.set(v))
                            placeholder="Pilih Cakupan..."
                            search_placeholder="Cari cakupan..."
                        />
                    </div>
                </div>

                {move || {
                    let Some(p) = payload.get() else {
                        return view! { <p>"Memuat data monitoring..."</p> }.into_any();
                    };
                    if p.rows.is_empty() {
                        return view! { <div class="alert alert-ok">"Tidak ada catatan pelanggaran pada cakupan ini."</div> }.into_any();
                    }
                    view! {
                        <div class="table-wrap">
                            <table class="tbl">
                                <thead>
                                    <tr>
                                        <th>"Peserta"</th>
                                        <th>"Ujian"</th>
                                        <th>"Ruang / Sesi"</th>
                                        <th>"Ringan"</th>
                                        <th>"Sedang"</th>
                                        <th>"Berat"</th>
                                        <th>"Catatan Terakhir"</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {p.rows.into_iter().map(|r| view! {
                                        <tr>
                                            <td><strong>{r.nama}</strong><div style="font-size:0.74rem; color:var(--muted);">{format!("{} • {}", r.nis, r.nama_kelas)}</div></td>
                                            <td><strong>{r.nama_mapel}</strong><div style="font-size:0.74rem; color:var(--muted);">{r.bank_kode}</div></td>
                                            <td>{format!("{} / {}", r.nama_ruang, r.nama_sesi)}</td>
                                            <td><span class="badge badge-amber">{r.ringan}</span></td>
                                            <td><span class="badge badge-red">{r.sedang}</span></td>
                                            <td><span class="badge badge-red">{r.berat}</span></td>
                                            <td style="font-size:0.78rem;">{r.last_event}</td>
                                        </tr>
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

#[component]
pub fn CbtNilaiPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<CbtNilaiPayload>::None);
    let koreksi = RwSignal::new(Option::<KoreksiSiswaPayload>::None);
    let id_jadwal = RwSignal::new(0i32);
    let id_kelas = RwSignal::new(0i32);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);
    let loading = RwSignal::new(false);
    let req_seq = RwSignal::new(0u64);

    // Form fields koreksi
    let k_kom = RwSignal::new("0".to_string());
    let k_jod = RwSignal::new("0".to_string());
    let k_isi = RwSignal::new("0".to_string());
    let k_ess = RwSignal::new("0".to_string());
    let k_pot = RwSignal::new("0".to_string());

    // Teacher manual override per butir soal & AI Re-grade
    let override_item = RwSignal::new(Option::<(i32, KoreksiSoalDetail)>::None);
    let ov_skor = RwSignal::new("0".to_string());
    let ov_note = RwSignal::new(String::new());
    let ov_saving = RwSignal::new(false);
    let ai_grading_busy = RwSignal::new(false);

    Effect::new(move |_| {
        let _ = reload.get();
        let j = id_jadwal.get();
        let k = id_kelas.get();
        let my_seq = req_seq.get_untracked() + 1;
        req_seq.set(my_seq);
        loading.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/cbt/nilai?id_jadwal={j}&id_kelas={k}");
            let res = api_get::<CbtNilaiPayload>(&url).await;
            if req_seq.get_untracked() != my_seq {
                return;
            }
            loading.set(false);
            match res {
                Ok(r) if r.success => payload.set(r.data),
                Ok(r) => msg.set(Some((false, r.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let open_koreksi = move |id_cbt_siswa: i32| {
        spawn_local(async move {
            let url = format!("/api/v1/cbt/nilai/koreksi/{id_cbt_siswa}");
            match api_get::<KoreksiSiswaPayload>(&url).await {
                Ok(res) if res.success => {
                    if let Some(d) = res.data {
                        k_kom.set(format!("{:.2}", d.kompleks_nilai));
                        k_jod.set(format!("{:.2}", d.jodohkan_nilai));
                        k_isi.set(format!("{:.2}", d.isian_nilai));
                        k_ess.set(format!("{:.2}", d.essai_nilai));
                        k_pot.set(format!("{:.2}", d.potongan));
                        koreksi.set(Some(d));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>"Hasil Ujian & Koreksi Nilai"</span>
                {move || (id_jadwal.get() > 0).then(|| {
                    let href_xlsx = format!("/api/v1/cbt/nilai/export-xlsx?id_jadwal={}&id_kelas={}", id_jadwal.get(), id_kelas.get());
                    let href_csv = format!("/api/v1/cbt/nilai/export?id_jadwal={}&id_kelas={}", id_jadwal.get(), id_kelas.get());
                    view! {
                        <div style="display:flex; gap:0.4rem;">
                            <a href=href_xlsx target="_blank" class="btn btn-sm btn-success">"Export Excel (.xlsx)"</a>
                            <a href=href_csv target="_blank" class="btn btn-sm btn-outline">"Export CSV"</a>
                        </div>
                    }
                })}
            </div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <div class="toolbar">
                    <div style="min-width:280px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                let mut opts = vec![SelectOption::new("0", "-- Pilih Jadwal Ujian --")];
                                if let Some(p) = payload.get() {
                                    opts.extend(p.jadwal_list.into_iter().map(|j| {
                                        SelectOption::new(
                                            j.id_jadwal.to_string(),
                                            format!("{} ({}) — {}", j.bank_kode, j.kode_jenis, j.nama_mapel),
                                        )
                                    }));
                                }
                                opts
                            })
                            value=Signal::derive(move || id_jadwal.get().to_string())
                            on_change=Callback::new(move |v: String| {
                                koreksi.set(None);
                                id_jadwal.set(v.parse().unwrap_or(0));
                            })
                            placeholder="-- Pilih Jadwal Ujian --"
                            search_placeholder="Cari jadwal ujian..."
                        />
                    </div>
                    <div style="min-width:200px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                let mut opts = vec![SelectOption::new("0", "Semua Kelas")];
                                if let Some(p) = payload.get() {
                                    opts.extend(p.kelas_list.into_iter().map(|k| {
                                        SelectOption::new(k.id_kelas.to_string(), k.nama_kelas)
                                    }));
                                }
                                opts
                            })
                            value=Signal::derive(move || id_kelas.get().to_string())
                            on_change=Callback::new(move |v: String| id_kelas.set(v.parse().unwrap_or(0)))
                            placeholder="Semua Kelas"
                            search_placeholder="Cari kelas..."
                        />
                    </div>
                    {move || loading.get().then(|| view! { <span style="font-size:0.82rem; color:var(--muted);">"Memuat data nilai..."</span> })}
                </div>

                {move || koreksi.get().map(|kd| {
                    let pk = kd.id_cbt_siswa;
                    view! {
                        <div class="card" style="background:#f8fafc;">
                            <div class="card-header purple" style="flex-wrap:wrap; gap:0.5rem;">
                                <span>{format!("Koreksi Jawaban: {} ({})", kd.nama_siswa, kd.nama_kelas)}</span>
                                <div class="aksi-row">
                                    <button
                                        type="button"
                                        class="btn btn-sm btn-success"
                                        disabled=move || ai_grading_busy.get()
                                        on:click=move |_| {
                                            let csrf = ctx.csrf_token();
                                            ai_grading_busy.set(true);
                                            spawn_local(async move {
                                                let url = format!("/api/v1/cbt/nilai/koreksi/{pk}/ai-regrade");
                                                match api_post::<_, TriggerAiGradeResult>(&url, &TriggerAiGradeRequest { id_soal: None }, csrf.as_deref()).await {
                                                    Ok(res) => msg.set(Some((res.success, res.message))),
                                                    Err(e) => msg.set(Some((false, e))),
                                                }
                                                ai_grading_busy.set(false);
                                            });
                                        }
                                    >{move || if ai_grading_busy.get() { "Menjadwalkan AI..." } else { "✨ Koreksi Esai via AI" }}</button>
                                    <button type="button" class="btn btn-sm btn-outline" style="background:#fff; color:#1e293b;" on:click=move |_| open_koreksi(pk)>"⟳ Refresh"</button>
                                    <button type="button" class="btn btn-sm btn-outline" style="background:#fff; color:#1e293b;" on:click=move |_| koreksi.set(None)>"Tutup Koreksi"</button>
                                </div>
                            </div>
                            <div class="card-body">
                                <div class="form-grid" style="margin-bottom:1rem; align-items:end;">
                                    <div class="form-group" style="margin:0;"><label>"PG (Otomatis)"</label><input class="input" disabled prop:value=format!("{:.2}", kd.pg_nilai) /></div>
                                    <div class="form-group" style="margin:0;"><label>"Nilai Kompleks"</label><input class="input" type="number" step="0.01" prop:value=move || k_kom.get() on:input=move |ev| k_kom.set(event_target_value(&ev)) /></div>
                                    <div class="form-group" style="margin:0;"><label>"Nilai Jodohkan"</label><input class="input" type="number" step="0.01" prop:value=move || k_jod.get() on:input=move |ev| k_jod.set(event_target_value(&ev)) /></div>
                                    <div class="form-group" style="margin:0;"><label>"Nilai Isian Singkat"</label><input class="input" type="number" step="0.01" prop:value=move || k_isi.get() on:input=move |ev| k_isi.set(event_target_value(&ev)) /></div>
                                    <div class="form-group" style="margin:0;"><label>"Nilai Esai / Uraian"</label><input class="input" type="number" step="0.01" prop:value=move || k_ess.get() on:input=move |ev| k_ess.set(event_target_value(&ev)) /></div>
                                    <div class="form-group" style="margin:0;"><label>"Potongan / Penalti"</label><input class="input" type="number" step="0.01" prop:value=move || k_pot.get() on:input=move |ev| k_pot.set(event_target_value(&ev)) /></div>
                                    <button class="btn btn-primary" on:click=move |_| {
                                        let csrf = ctx.csrf_token();
                                        let req = SaveKoreksiRequest {
                                            id_cbt_siswa: pk,
                                            kompleks_nilai: Some(k_kom.get().parse().unwrap_or(0.0)),
                                            jodohkan_nilai: Some(k_jod.get().parse().unwrap_or(0.0)),
                                            isian_nilai: k_isi.get().parse().unwrap_or(0.0),
                                            essai_nilai: k_ess.get().parse().unwrap_or(0.0),
                                            potongan: Some(k_pot.get().parse().unwrap_or(0.0)),
                                            tandai_dikoreksi: true,
                                        };
                                        spawn_local(async move {
                                            match api_post::<_, f64>("/api/v1/cbt/nilai/koreksi", &req, csrf.as_deref()).await {
                                                Ok(res) => {
                                                    msg.set(Some((res.success, res.message)));
                                                    if res.success {
                                                        koreksi.set(None);
                                                        reload.update(|n| *n += 1);
                                                    }
                                                }
                                                Err(e) => msg.set(Some((false, e))),
                                            }
                                        });
                                    }>"Simpan Koreksi"</button>
                                </div>

                                <div class="table-wrap" style="max-height:420px; overflow:auto;">
                                    <table class="tbl">
                                        <thead><tr><th>"No / TP"</th><th>"Tipe"</th><th>"Pertanyaan & Rubrik"</th><th>"Kunci"</th><th>"Jawaban Siswa"</th><th>"Skor & Feedback AI"</th><th>"Aksi"</th></tr></thead>
                                        <tbody>
                                            {kd.items.into_iter().map(|it| {
                                                let item_clone = it.clone();
                                                let sid_btn = it.id_soal;
                                                let is_esai = it.jenis == 5;
                                                view! {
                                                    <tr>
                                                        <td>
                                                            <strong>{it.nomor_soal}</strong>
                                                            {it.kode_tp.clone().map(|tp| view! { <div><span class="badge badge-blue" style="font-size:0.68rem;">{tp}</span></div> })}
                                                        </td>
                                                        <td><span class="badge badge-gray">{it.jenis}</span></td>
                                                        <td style="min-width:230px; white-space:normal;">
                                                            <div style="font-size:0.84rem; line-height:1.45;" inner_html=it.soal_html.clone()></div>
                                                            {it.rubrik_penilaian.clone().map(|rub| view! {
                                                                <div style="font-size:0.74rem; color:#92400e; background:#fffbeb; padding:4px 7px; border-radius:4px; margin-top:4px;">
                                                                    <strong>"Rubrik: "</strong>{rub}
                                                                </div>
                                                            })}
                                                        </td>
                                                        <td style="min-width:140px; max-width:220px; white-space:pre-line; word-break:break-word; font-size:0.78rem;">{format_koreksi_text(it.jenis, &it.kunci_text)}</td>
                                                        <td style="min-width:150px; max-width:230px; white-space:pre-line; word-break:break-word; font-size:0.8rem;"><strong>{format_koreksi_text(it.jenis, &it.jawaban_siswa_text)}</strong></td>
                                                        <td style="min-width:190px; font-size:0.78rem;">
                                                            <div style="display:flex; flex-wrap:wrap; gap:3px; align-items:center; margin-bottom:3px;">
                                                                <span class={if it.benar { "badge badge-green" } else { "badge badge-amber" }}>
                                                                    {format!("{:.2} / {:.2}", it.skor_diperoleh, it.point_maks)}
                                                                </span>
                                                                {it.is_ai_graded.then(|| view! {
                                                                    <span class="badge badge-blue">
                                                                        {format!("AI {:.0}%", it.ai_confidence.unwrap_or(0.0) * 100.0)}
                                                                    </span>
                                                                })}
                                                                {it.needs_teacher_review.then(|| view! {
                                                                    <span class="badge badge-red">"Perlu Tinjau Guru"</span>
                                                                })}
                                                                {it.is_manual_override.then(|| view! {
                                                                    <span class="badge badge-green">"Kunci Guru"</span>
                                                                })}
                                                            </div>
                                                            {it.ai_feedback.clone().map(|fb| view! {
                                                                <div style="color:#334155; margin-top:2px;"><strong>"AI: "</strong>{fb}</div>
                                                            })}
                                                            {it.teacher_feedback.clone().map(|tf| view! {
                                                                <div style="color:#0f766e; margin-top:2px;"><strong>"Guru: "</strong>{tf}</div>
                                                            })}
                                                        </td>
                                                        <td class="td-aksi">
                                                            <div class="aksi-row">
                                                                <button type="button" class="btn btn-sm btn-outline" on:click=move |_| {
                                                                    ov_skor.set(format!("{:.2}", item_clone.skor_diperoleh));
                                                                    ov_note.set(item_clone.teacher_feedback.clone().unwrap_or_default());
                                                                    override_item.set(Some((pk, item_clone.clone())));
                                                                }>"Override"</button>
                                                                {is_esai.then(|| view! {
                                                                    <button type="button" class="btn btn-sm btn-primary" on:click=move |_| {
                                                                        let csrf = ctx.csrf_token();
                                                                        spawn_local(async move {
                                                                            let url = format!("/api/v1/cbt/nilai/koreksi/{pk}/ai-regrade");
                                                                            match api_post::<_, TriggerAiGradeResult>(&url, &TriggerAiGradeRequest { id_soal: Some(sid_btn) }, csrf.as_deref()).await {
                                                                                Ok(res) => msg.set(Some((res.success, res.message))),
                                                                                Err(e) => msg.set(Some((false, e))),
                                                                            }
                                                                        });
                                                                    }>"Re-AI"</button>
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
                })}

                <Show when=move || override_item.get().is_some()>
                    {move || {
                        let Some((pk, it)) = override_item.get() else { return view! { <div /> }.into_any(); };
                        let id_soal = it.id_soal;
                        let max_s = it.point_maks;
                        view! {
                            <div
                                class="modal-overlay"
                                on:click=move |ev| {
                                    if ev.target() == ev.current_target() {
                                        override_item.set(None);
                                    }
                                }
                            >
                                <div class="modal-box" style="max-width:560px;">
                                    <div class="modal-head">
                                        <h3>{format!("Teacher Override Skor — Soal No. {}", it.nomor_soal)}</h3>
                                        <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                                            ev.stop_propagation();
                                            override_item.set(None);
                                        }>"×"</button>
                                    </div>
                                    <div class="modal-body" style="display:grid; gap:0.85rem;">
                                        {move || msg.get().and_then(|(ok, m)| (!ok).then(|| view! {
                                            <div class="alert alert-error" style="margin:0; font-size:0.82rem;">{m}</div>
                                        }))}
                                        <div style="font-size:0.82rem; margin-bottom:0.65rem; background:#f8fafc; padding:0.6rem; border-radius:6px;">
                                            <div><strong>"Jawaban Siswa: "</strong>{it.jawaban_siswa_text.clone()}</div>
                                            {it.ai_feedback.clone().map(|fb| view! { <div style="margin-top:4px; color:#1d4ed8;"><strong>"Catatan AI: "</strong>{fb}</div> })}
                                        </div>
                                        <div class="form-group">
                                            <label>{format!("Skor Final Guru (Rentang 0 — {:.2})", max_s)}</label>
                                            <input class="input" type="number" step="0.25" min="0" prop:value=move || ov_skor.get() on:input=move |ev| ov_skor.set(event_target_value(&ev)) />
                                        </div>
                                        <div class="form-group">
                                            <label>"Catatan / Alasan Koreksi Guru (Opsional)"</label>
                                            <textarea class="input" rows="3" prop:value=move || ov_note.get() on:input=move |ev| ov_note.set(event_target_value(&ev)) placeholder="Alasan penyesuaian skor..."></textarea>
                                        </div>
                                    </div>
                                    <div class="modal-foot">
                                        <button type="button" class="btn btn-outline" on:click=move |ev| {
                                            ev.stop_propagation();
                                            override_item.set(None);
                                        }>"Batal"</button>
                                        <button
                                            type="button"
                                            class="btn btn-primary"
                                            disabled=move || ov_saving.get()
                                            on:click=move |ev| {
                                                ev.stop_propagation();
                                                let csrf = ctx.csrf_token();
                                                let req = SaveItemOverrideRequest {
                                                    id_cbt_siswa: pk,
                                                    id_soal,
                                                    skor_final: ov_skor.get_untracked().parse().unwrap_or(0.0),
                                                    teacher_feedback: {
                                                        let n = ov_note.get_untracked();
                                                        if n.trim().is_empty() { None } else { Some(n) }
                                                    },
                                                };
                                                ov_saving.set(true);
                                                spawn_local(async move {
                                                    match api_post::<_, f64>("/api/v1/cbt/nilai/koreksi/item-override", &req, csrf.as_deref()).await {
                                                        Ok(res) => {
                                                            msg.set(Some((res.success, res.message)));
                                                            if res.success {
                                                                override_item.set(None);
                                                                open_koreksi(pk);
                                                                reload.update(|n| *n += 1);
                                                            }
                                                        }
                                                        Err(e) => msg.set(Some((false, e))),
                                                    }
                                                    ov_saving.set(false);
                                                });
                                            }
                                        >{move || if ov_saving.get() { "Menyimpan..." } else { "Simpan & Kunci Skor Guru" }}</button>
                                    </div>
                                </div>
                            </div>
                        }.into_any()
                    }}
                </Show>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th>"No"</th>
                                <th>"Peserta"</th>
                                <th>"Kelas"</th>
                                <th>"PG Benar"</th>
                                <th>"PG"</th>
                                <th>"Komp"</th>
                                <th>"Jdh"</th>
                                <th>"Isian"</th>
                                <th>"Esai"</th>
                                <th>"Pot"</th>
                                <th>"Skor Akhir"</th>
                                <th>"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || {
                                let list = payload.get().map(|p| p.rows).unwrap_or_default();
                                if list.is_empty() {
                                    view! { <tr><td colspan="12" style="text-align:center; color:var(--muted);">"Pilih Jadwal Ujian untuk melihat rekap hasil dan mengoreksi esai/isian."</td></tr> }.into_any()
                                } else {
                                    list.into_iter().enumerate().map(|(i, r)| {
                                        let id_cs = r.id_cbt_siswa;
                                        view! {
                                            <tr>
                                                <td>{i + 1}</td>
                                                <td><strong>{r.nama}</strong><div style="font-size:0.74rem; color:var(--muted);">{r.nis}</div></td>
                                                <td><span class="badge badge-blue">{r.nama_kelas}</span></td>
                                                <td>{r.pg_benar}</td>
                                                <td>{format!("{:.2}", r.pg_nilai)}</td>
                                                <td>{format!("{:.2}", r.kompleks_nilai)}</td>
                                                <td>{format!("{:.2}", r.jodohkan_nilai)}</td>
                                                <td>{format!("{:.2}", r.isian_nilai)}</td>
                                                <td>{format!("{:.2}", r.essai_nilai)}</td>
                                                <td>{format!("{:.2}", r.potongan)}</td>
                                                <td>
                                                    <span class="badge badge-green" style="font-size:0.85rem;">{format!("{:.2}", r.skor_total)}</span>
                                                    {r.dikoreksi.then(|| view! { <span class="badge badge-blue" style="margin-left:3px;">"✓"</span> })}
                                                </td>
                                                <td>
                                                    <button class="btn btn-sm btn-primary" on:click=move |_| open_koreksi(id_cs)>"Koreksi"</button>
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
    }
}

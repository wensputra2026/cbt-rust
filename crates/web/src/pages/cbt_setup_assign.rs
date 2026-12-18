use crate::api::{api_get, api_post};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::cbt_setup::{
    AlokasiEntry, AlokasiJadwalRow, CbtAlokasiPayload, CbtPengawasPayload,
    GenerateNomorPesertaRequest, NomorPesertaEntry, NomorPesertaPayload, NomorPesertaRow,
    PengawasSlotAssignment, PengawasSlotRow, ResetNomorPesertaRequest, SaveAlokasiRequest,
    SaveNomorPesertaRequest, SavePengawasRequest, SaveSesiSiswaRequest, SesiSiswaAssignment,
    SesiSiswaPayload, SesiSiswaRow,
};
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn CbtNomorPesertaPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<NomorPesertaPayload>::None);
    let rows = RwSignal::new(Vec::<NomorPesertaRow>::new());
    let selected_kelas = RwSignal::new(0i32);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    // Generator options
    let prefix = RwSignal::new("".to_string());
    let sep = RwSignal::new("-".to_string());
    let inc_tahun = RwSignal::new(true);
    let inc_level = RwSignal::new(true);
    let inc_nis = RwSignal::new(true);

    Effect::new(move |_| {
        let _ = reload.get();
        let kls = selected_kelas.get();
        spawn_local(async move {
            let url = format!("/api/v1/cbt/nomor-peserta?id_kelas={kls}");
            match api_get::<NomorPesertaPayload>(&url).await {
                Ok(res) if res.success => {
                    if let Some(p) = res.data {
                        rows.set(p.rows.clone());
                        payload.set(Some(p));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Nomor Peserta Ujian"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <div class="toolbar">
                    <div style="min-width:240px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                let mut opts = vec![SelectOption::new("0", "-- Pilih Kelas --")];
                                if let Some(p) = payload.get() {
                                    opts.extend(p.kelas_list.into_iter().map(|k| {
                                        SelectOption::new(
                                            k.id_kelas.to_string(),
                                            format!("{} ({} siswa)", k.nama_kelas, k.jumlah_siswa),
                                        )
                                    }));
                                }
                                opts
                            })
                            value=Signal::derive(move || selected_kelas.get().to_string())
                            on_change=Callback::new(move |v: String| selected_kelas.set(v.parse().unwrap_or(0)))
                            placeholder="-- Pilih Kelas --"
                            search_placeholder="Cari kelas..."
                        />
                    </div>
                    <input class="input" style="max-width:130px;" placeholder="Prefix (opsional)" prop:value=move || prefix.get() on:input=move |ev| prefix.set(event_target_value(&ev)) />
                    <input class="input" style="max-width:85px;" placeholder="Pemisah" prop:value=move || sep.get() on:input=move |ev| sep.set(event_target_value(&ev)) />
                    <label style="display:flex; align-items:center; gap:0.3rem; font-size:0.8rem;">
                        <input type="checkbox" prop:checked=move || inc_tahun.get() on:change=move |ev| inc_tahun.set(event_target_checked(&ev)) />"Tahun"
                    </label>
                    <label style="display:flex; align-items:center; gap:0.3rem; font-size:0.8rem;">
                        <input type="checkbox" prop:checked=move || inc_level.get() on:change=move |ev| inc_level.set(event_target_checked(&ev)) />"Level"
                    </label>
                    <label style="display:flex; align-items:center; gap:0.3rem; font-size:0.8rem;">
                        <input type="checkbox" prop:checked=move || inc_nis.get() on:change=move |ev| inc_nis.set(event_target_checked(&ev)) />"NIS"
                    </label>
                    <button class="btn btn-primary" disabled=move || selected_kelas.get() == 0 on:click=move |_| {
                        let kls = selected_kelas.get();
                        let csrf = ctx.csrf_token();
                        let req = GenerateNomorPesertaRequest {
                            kelas_ids: vec![kls],
                            prefix: prefix.get(),
                            separator: sep.get(),
                            include_tahun: inc_tahun.get(),
                            include_level: inc_level.get(),
                            include_nis: inc_nis.get(),
                        };
                        spawn_local(async move {
                            match api_post::<_, u64>("/api/v1/cbt/nomor-peserta/generate", &req, csrf.as_deref()).await {
                                Ok(res) => {
                                    msg.set(Some((res.success, res.message)));
                                    if res.success { reload.update(|n| *n += 1); }
                                }
                                Err(e) => msg.set(Some((false, e))),
                            }
                        });
                    }>"Generate Otomatis"</button>
                    <button class="btn btn-danger" disabled=move || selected_kelas.get() == 0 on:click=move |_| {
                        let kls = selected_kelas.get();
                        let csrf = ctx.csrf_token();
                        let req = ResetNomorPesertaRequest { kelas_ids: vec![kls] };
                        spawn_local(async move {
                            match api_post::<_, u64>("/api/v1/cbt/nomor-peserta/reset", &req, csrf.as_deref()).await {
                                Ok(res) => {
                                    msg.set(Some((res.success, res.message)));
                                    if res.success { reload.update(|n| *n += 1); }
                                }
                                Err(e) => msg.set(Some((false, e))),
                            }
                        });
                    }>"Reset Kelas"</button>
                    <button class="btn btn-success" disabled=move || rows.get().is_empty() on:click=move |_| {
                        let csrf = ctx.csrf_token();
                        let entries: Vec<NomorPesertaEntry> = rows.get().into_iter().map(|r| NomorPesertaEntry {
                            id_siswa: r.id_siswa,
                            nomor_peserta: r.nomor_peserta,
                        }).collect();
                        let req = SaveNomorPesertaRequest { entries };
                        spawn_local(async move {
                            match api_post::<_, u64>("/api/v1/cbt/nomor-peserta", &req, csrf.as_deref()).await {
                                Ok(res) => msg.set(Some((res.success, res.message))),
                                Err(e) => msg.set(Some((false, e))),
                            }
                        });
                    }>"Simpan Manual"</button>
                </div>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th style="width:50px;">"No"</th>
                                <th>"NIS"</th>
                                <th>"Nama Siswa"</th>
                                <th>"Kelas"</th>
                                <th>"Nomor Peserta"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || {
                                let list = rows.get();
                                if list.is_empty() {
                                    view! { <tr><td colspan="5" style="text-align:center; color:var(--muted);">"Pilih kelas terlebih dahulu untuk melihat / mengisi nomor peserta."</td></tr> }.into_any()
                                } else {
                                    list.into_iter().enumerate().map(|(idx, r)| {
                                        view! {
                                            <tr>
                                                <td>{idx + 1}</td>
                                                <td>{r.nis}</td>
                                                <td><strong>{r.nama}</strong></td>
                                                <td><span class="badge badge-blue">{r.nama_kelas}</span></td>
                                                <td>
                                                    <input
                                                        class="input"
                                                        value=r.nomor_peserta.clone()
                                                        on:input=move |ev| {
                                                            let val = event_target_value(&ev);
                                                            rows.update_untracked(|vec| {
                                                                if let Some(item) = vec.get_mut(idx) {
                                                                    item.nomor_peserta = val;
                                                                }
                                                            });
                                                        }
                                                    />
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
pub fn CbtSesiSiswaPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<SesiSiswaPayload>::None);
    let rows = RwSignal::new(Vec::<SesiSiswaRow>::new());
    let selected_kelas = RwSignal::new(0i32);
    let mass_ruang = RwSignal::new(0i32);
    let mass_sesi = RwSignal::new(0i32);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload.get();
        let kls = selected_kelas.get();
        spawn_local(async move {
            let url = format!("/api/v1/cbt/sesi-siswa?id_kelas={kls}");
            match api_get::<SesiSiswaPayload>(&url).await {
                Ok(res) if res.success => {
                    if let Some(p) = res.data {
                        rows.set(p.siswa_rows.clone());
                        payload.set(Some(p));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Atur Ruang & Sesi Peserta"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <div class="toolbar">
                    <div style="min-width:240px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                let mut opts = vec![SelectOption::new("0", "-- Pilih Kelas --")];
                                if let Some(p) = payload.get() {
                                    opts.extend(p.kelas_list.into_iter().map(|k| {
                                        SelectOption::new(
                                            k.id_kelas.to_string(),
                                            format!("{} ({} siswa)", k.nama_kelas, k.jumlah_siswa),
                                        )
                                    }));
                                }
                                opts
                            })
                            value=Signal::derive(move || selected_kelas.get().to_string())
                            on_change=Callback::new(move |v: String| selected_kelas.set(v.parse().unwrap_or(0)))
                            placeholder="-- Pilih Kelas --"
                            search_placeholder="Cari kelas..."
                        />
                    </div>

                    <div style="min-width:200px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                let mut opts = vec![SelectOption::new("0", "Set Massal Ruang...")];
                                if let Some(p) = payload.get() {
                                    opts.extend(p.ruang_list.into_iter().map(|r| {
                                        SelectOption::new(r.id_ruang.to_string(), r.nama_ruang)
                                    }));
                                }
                                opts
                            })
                            value=Signal::derive(move || mass_ruang.get().to_string())
                            on_change=Callback::new(move |v: String| mass_ruang.set(v.parse().unwrap_or(0)))
                            placeholder="Set Massal Ruang..."
                            search_placeholder="Cari ruang..."
                        />
                    </div>

                    <div style="min-width:190px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                let mut opts = vec![SelectOption::new("0", "Set Massal Sesi...")];
                                if let Some(p) = payload.get() {
                                    opts.extend(p.sesi_list.into_iter().map(|s| {
                                        SelectOption::new(s.id_sesi.to_string(), s.nama_sesi)
                                    }));
                                }
                                opts
                            })
                            value=Signal::derive(move || mass_sesi.get().to_string())
                            on_change=Callback::new(move |v: String| mass_sesi.set(v.parse().unwrap_or(0)))
                            placeholder="Set Massal Sesi..."
                            search_placeholder="Cari sesi..."
                        />
                    </div>

                    <button class="btn btn-outline" disabled=move || rows.get().is_empty() on:click=move |_| {
                        let mr = mass_ruang.get();
                        let ms = mass_sesi.get();
                        rows.update(|vec| {
                            for item in vec.iter_mut() {
                                if mr > 0 { item.ruang_id = Some(mr); }
                                if ms > 0 { item.sesi_id = Some(ms); }
                            }
                        });
                    }>"Terapkan ke Semua Baris"</button>

                    <button class="btn btn-primary" disabled=move || rows.get().is_empty() on:click=move |_| {
                        let csrf = ctx.csrf_token();
                        let assignments: Vec<SesiSiswaAssignment> = rows.get().into_iter().filter_map(|r| {
                            Some(SesiSiswaAssignment {
                                id_siswa: r.id_siswa,
                                id_kelas: r.id_kelas,
                                id_ruang: r.ruang_id.filter(|&x| x > 0)?,
                                id_sesi: r.sesi_id.filter(|&x| x > 0)?,
                            })
                        }).collect();
                        if assignments.is_empty() {
                            msg.set(Some((false, "Pilih ruang & sesi untuk minimal satu siswa.".into())));
                            return;
                        }
                        let req = SaveSesiSiswaRequest { assignments };
                        spawn_local(async move {
                            match api_post::<_, u64>("/api/v1/cbt/sesi-siswa", &req, csrf.as_deref()).await {
                                Ok(res) => {
                                    msg.set(Some((res.success, res.message)));
                                    if res.success { reload.update(|n| *n += 1); }
                                }
                                Err(e) => msg.set(Some((false, e))),
                            }
                        });
                    }>"Simpan Semua"</button>
                </div>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th style="width:50px;">"No"</th>
                                <th>"NIS"</th>
                                <th>"Nama Siswa"</th>
                                <th>"Ruang Ujian"</th>
                                <th>"Sesi Ujian"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || {
                                let list = rows.get();
                                let Some(p) = payload.get() else {
                                    return view! { <tr><td colspan="5" style="text-align:center; color:var(--muted);">"Pilih kelas untuk mengatur ruang dan sesi peserta."</td></tr> }.into_any();
                                };
                                if list.is_empty() {
                                    view! { <tr><td colspan="5" style="text-align:center; color:var(--muted);">"Pilih kelas untuk mengatur ruang dan sesi peserta."</td></tr> }.into_any()
                                } else {
                                    let mut ruang_opts = vec![SelectOption::new("0", "-- Pilih Ruang --")];
                                    ruang_opts.extend(p.ruang_list.into_iter().map(|ru| {
                                        SelectOption::new(ru.id_ruang.to_string(), ru.nama_ruang)
                                    }));
                                    let mut sesi_opts = vec![SelectOption::new("0", "-- Pilih Sesi --")];
                                    sesi_opts.extend(p.sesi_list.into_iter().map(|se| {
                                        SelectOption::new(se.id_sesi.to_string(), se.nama_sesi)
                                    }));
                                    list.into_iter().enumerate().map(|(idx, r)| {
                                        let r_opts = ruang_opts.clone();
                                        let s_opts = sesi_opts.clone();
                                        let cur_r = r.ruang_id.unwrap_or(0).to_string();
                                        let cur_s = r.sesi_id.unwrap_or(0).to_string();
                                        view! {
                                            <tr>
                                                <td>{idx + 1}</td>
                                                <td>{r.nis}</td>
                                                <td><strong>{r.nama}</strong></td>
                                                <td>
                                                    <SearchSelect
                                                        options=Signal::derive(move || r_opts.clone())
                                                        value=Signal::derive(move || cur_r.clone())
                                                        on_change=Callback::new(move |v: String| {
                                                            let val = v.parse::<i32>().unwrap_or(0);
                                                            rows.update(|vec| if let Some(it) = vec.get_mut(idx) { it.ruang_id = (val > 0).then_some(val); });
                                                        })
                                                        placeholder="-- Pilih Ruang --"
                                                        search_placeholder="Cari ruang..."
                                                    />
                                                </td>
                                                <td>
                                                    <SearchSelect
                                                        options=Signal::derive(move || s_opts.clone())
                                                        value=Signal::derive(move || cur_s.clone())
                                                        on_change=Callback::new(move |v: String| {
                                                            let val = v.parse::<i32>().unwrap_or(0);
                                                            rows.update(|vec| if let Some(it) = vec.get_mut(idx) { it.sesi_id = (val > 0).then_some(val); });
                                                        })
                                                        placeholder="-- Pilih Sesi --"
                                                        search_placeholder="Cari sesi..."
                                                    />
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
pub fn CbtAlokasiPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<CbtAlokasiPayload>::None);
    let rows = RwSignal::new(Vec::<AlokasiJadwalRow>::new());
    let filter_jenis = RwSignal::new(0i32);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload.get();
        let j = filter_jenis.get();
        spawn_local(async move {
            let url = format!("/api/v1/cbt/alokasi?id_jenis={j}");
            match api_get::<CbtAlokasiPayload>(&url).await {
                Ok(res) if res.success => {
                    if let Some(p) = res.data {
                        rows.set(p.rows.clone());
                        payload.set(Some(p));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>"Alokasi Waktu & Jam Ke Ujian"</span>
                <button class="btn btn-sm btn-primary" on:click=move |_| {
                    let csrf = ctx.csrf_token();
                    let entries: Vec<AlokasiEntry> = rows.get().into_iter().map(|r| AlokasiEntry {
                        id_jadwal: r.id_jadwal,
                        jam_ke: r.jam_ke,
                        jarak: r.jarak,
                    }).collect();
                    let req = SaveAlokasiRequest { entries };
                    spawn_local(async move {
                        match api_post::<_, u64>("/api/v1/cbt/alokasi", &req, csrf.as_deref()).await {
                            Ok(res) => {
                                msg.set(Some((res.success, res.message)));
                                if res.success { reload.update(|n| *n += 1); }
                            }
                            Err(e) => msg.set(Some((false, e))),
                        }
                    });
                }>"Simpan Alokasi Waktu"</button>
            </div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <div class="toolbar">
                    <div style="min-width:250px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                let mut opts = vec![SelectOption::new("0", "Semua Jenis Ujian")];
                                if let Some(p) = payload.get() {
                                    opts.extend(p.jenis_list.into_iter().map(|jn| {
                                        SelectOption::new(
                                            jn.id_jenis.to_string(),
                                            format!("{} ({})", jn.nama_jenis, jn.kode_jenis),
                                        )
                                    }));
                                }
                                opts
                            })
                            value=Signal::derive(move || filter_jenis.get().to_string())
                            on_change=Callback::new(move |v: String| filter_jenis.set(v.parse().unwrap_or(0)))
                            placeholder="Semua Jenis Ujian"
                            search_placeholder="Cari jenis ujian..."
                        />
                    </div>
                </div>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th>"Tanggal"</th>
                                <th>"Jenis"</th>
                                <th>"Bank Soal"</th>
                                <th>"Mata Pelajaran"</th>
                                <th>"Tingkat"</th>
                                <th>"Durasi"</th>
                                <th style="width:120px;">"Jam Ke"</th>
                                <th style="width:140px;">"Min. Selesai (mnt)"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || rows.get().into_iter().enumerate().map(|(idx, r)| view! {
                                <tr>
                                    <td style="white-space:nowrap;">{r.tgl_mulai}</td>
                                    <td><span class="badge badge-blue">{r.kode_jenis}</span></td>
                                    <td>{r.bank_kode}</td>
                                    <td><strong>{r.nama_mapel}</strong></td>
                                    <td>{r.bank_level}</td>
                                    <td>{format!("{} mnt", r.durasi_ujian)}</td>
                                    <td>
                                        <input
                                            class="input"
                                            type="number"
                                            min="0"
                                            value=r.jam_ke.to_string()
                                            on:input=move |ev| {
                                                let v = event_target_value(&ev).parse::<i32>().unwrap_or(0);
                                                rows.update_untracked(|vec| if let Some(it) = vec.get_mut(idx) { it.jam_ke = v; });
                                            }
                                        />
                                    </td>
                                    <td>
                                        <input
                                            class="input"
                                            type="number"
                                            min="0"
                                            value=r.jarak.to_string()
                                            on:input=move |ev| {
                                                let v = event_target_value(&ev).parse::<i32>().unwrap_or(0);
                                                rows.update_untracked(|vec| if let Some(it) = vec.get_mut(idx) { it.jarak = v; });
                                            }
                                        />
                                    </td>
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
pub fn CbtPengawasPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<CbtPengawasPayload>::None);
    let slots = RwSignal::new(Vec::<PengawasSlotRow>::new());
    let filter_jenis = RwSignal::new(0i32);
    let filter_tgl = RwSignal::new(String::new());
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload.get();
        let j = filter_jenis.get();
        let t = filter_tgl.get();
        spawn_local(async move {
            let url = format!("/api/v1/cbt/pengawas?id_jenis={j}&tanggal={t}");
            match api_get::<CbtPengawasPayload>(&url).await {
                Ok(res) if res.success => {
                    if let Some(p) = res.data {
                        slots.set(p.slots.clone());
                        payload.set(Some(p));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>"Penugasan Pengawas Ujian"</span>
                <button class="btn btn-sm btn-primary" on:click=move |_| {
                    let csrf = ctx.csrf_token();
                    let list: Vec<PengawasSlotAssignment> = slots.get().into_iter().map(|s| PengawasSlotAssignment {
                        id_jadwal: s.id_jadwal,
                        id_ruang: s.id_ruang,
                        id_sesi: s.id_sesi,
                        jam_ke: s.jam_ke,
                        guru_ids: s.guru_ids.into_iter().filter(|&id| id > 0).collect(),
                    }).collect();
                    let req = SavePengawasRequest { slots: list };
                    spawn_local(async move {
                        match api_post::<_, u64>("/api/v1/cbt/pengawas", &req, csrf.as_deref()).await {
                            Ok(res) => {
                                msg.set(Some((res.success, res.message)));
                                if res.success { reload.update(|n| *n += 1); }
                            }
                            Err(e) => msg.set(Some((false, e))),
                        }
                    });
                }>"Simpan Semua Pengawas"</button>
            </div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <div class="toolbar">
                    <div style="min-width:230px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                let mut opts = vec![SelectOption::new("0", "Semua Jenis Ujian")];
                                if let Some(p) = payload.get() {
                                    opts.extend(p.jenis_list.into_iter().map(|jn| {
                                        SelectOption::new(jn.id_jenis.to_string(), jn.nama_jenis)
                                    }));
                                }
                                opts
                            })
                            value=Signal::derive(move || filter_jenis.get().to_string())
                            on_change=Callback::new(move |v: String| filter_jenis.set(v.parse().unwrap_or(0)))
                            placeholder="Semua Jenis Ujian"
                            search_placeholder="Cari jenis ujian..."
                        />
                    </div>
                    <div style="min-width:200px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                let mut opts = vec![SelectOption::new("", "Semua Tanggal")];
                                if let Some(p) = payload.get() {
                                    opts.extend(p.tanggal_list.into_iter().map(|tg| {
                                        SelectOption::new(tg.clone(), tg)
                                    }));
                                }
                                opts
                            })
                            value=Signal::derive(move || filter_tgl.get())
                            on_change=Callback::new(move |v: String| filter_tgl.set(v))
                            placeholder="Semua Tanggal"
                            search_placeholder="Cari tanggal..."
                        />
                    </div>
                </div>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th>"Tanggal / Jam"</th>
                                <th>"Mapel / Bank"</th>
                                <th>"Ruang & Sesi"</th>
                                <th>"Pengawas 1"</th>
                                <th>"Pengawas 2 (Opsional)"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || {
                                let list = slots.get();
                                let gurus = payload.get().map(|p| p.guru_list).unwrap_or_default();
                                if list.is_empty() {
                                    view! { <tr><td colspan="5" style="text-align:center; color:var(--muted);">"Tidak ada slot jadwal pengawas untuk filter ini."</td></tr> }.into_any()
                                } else {
                                    let mut g_opts1_base = vec![SelectOption::new("0", "-- Pilih Pengawas 1 --")];
                                    let mut g_opts2_base = vec![SelectOption::new("0", "-- Opsional --")];
                                    for gu in gurus {
                                        let v = gu.id_guru.to_string();
                                        g_opts1_base.push(SelectOption::new(v.clone(), gu.nama_guru.clone()));
                                        g_opts2_base.push(SelectOption::new(v, gu.nama_guru));
                                    }
                                    list.into_iter().enumerate().map(|(idx, s)| {
                                        let g1 = s.guru_ids.first().copied().unwrap_or(0).to_string();
                                        let g2 = s.guru_ids.get(1).copied().unwrap_or(0).to_string();
                                        let g_opts1 = g_opts1_base.clone();
                                        let g_opts2 = g_opts2_base.clone();
                                        view! {
                                            <tr>
                                                <td style="white-space:nowrap;">
                                                    <strong>{s.tgl_mulai}</strong>
                                                    <div style="font-size:0.75rem; color:var(--muted);">{format!("Jam ke-{}", s.jam_ke)}</div>
                                                </td>
                                                <td>
                                                    <strong>{s.nama_mapel}</strong>
                                                    <div style="font-size:0.75rem; color:var(--muted);">{s.bank_kode}</div>
                                                </td>
                                                <td><span class="badge badge-blue">{format!("{} • {}", s.nama_ruang, s.nama_sesi)}</span></td>
                                                <td>
                                                    <SearchSelect
                                                        options=Signal::derive(move || g_opts1.clone())
                                                        value=Signal::derive(move || g1.clone())
                                                        on_change=Callback::new(move |v: String| {
                                                            let val = v.parse::<i32>().unwrap_or(0);
                                                            slots.update(|vec| if let Some(it) = vec.get_mut(idx) {
                                                                let cur2 = it.guru_ids.get(1).copied().unwrap_or(0);
                                                                let mut next = Vec::new();
                                                                if val > 0 { next.push(val); }
                                                                if cur2 > 0 { next.push(cur2); }
                                                                it.guru_ids = next;
                                                            });
                                                        })
                                                        placeholder="-- Pilih Pengawas 1 --"
                                                        search_placeholder="Cari pengawas..."
                                                    />
                                                </td>
                                                <td>
                                                    <SearchSelect
                                                        options=Signal::derive(move || g_opts2.clone())
                                                        value=Signal::derive(move || g2.clone())
                                                        on_change=Callback::new(move |v: String| {
                                                            let val = v.parse::<i32>().unwrap_or(0);
                                                            slots.update(|vec| if let Some(it) = vec.get_mut(idx) {
                                                                let cur1 = it.guru_ids.first().copied().unwrap_or(0);
                                                                let mut next = Vec::new();
                                                                if cur1 > 0 { next.push(cur1); }
                                                                if val > 0 && val != cur1 { next.push(val); }
                                                                it.guru_ids = next;
                                                            });
                                                        })
                                                        placeholder="-- Opsional --"
                                                        search_placeholder="Cari pengawas..."
                                                    />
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

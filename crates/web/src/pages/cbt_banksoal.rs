use crate::api::{api_get, api_post, api_post_empty};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::cbt::{BankSoalPayload, BankSoalRow, SaveBankSoalRequest};
use cbt_shared::master::BulkIdsRequest;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use std::collections::HashSet;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlInputElement;

#[component]
pub fn CbtBankSoalPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let navigate = use_navigate();

    let payload = RwSignal::new(Option::<BankSoalPayload>::None);
    let active_tab = RwSignal::new("list"); // "list" | "form"
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);
    let loading = RwSignal::new(true);

    // Filter daftar & Arsip TP / Semester (paritas data.php)
    let filter_tp = RwSignal::new(Option::<i32>::None);
    let filter_smt = RwSignal::new(Option::<i32>::None);
    let filter_level = RwSignal::new(String::new());
    let filter_mapel = RwSignal::new(0i32);
    let search = RwSignal::new(String::new());
    let confirm_del_id = RwSignal::new(Option::<i32>::None);
    let copying_id = RwSignal::new(Option::<i32>::None);

    // Form Bank Soal
    let edit_bank_id = RwSignal::new(Option::<i32>::None);
    let bank_kode = RwSignal::new(String::new());
    let bank_nama = RwSignal::new(String::new());
    let bank_level = RwSignal::new("10".to_string());
    let selected_kelas_ids = RwSignal::new(HashSet::<i32>::new());
    let bank_mapel_id = RwSignal::new(0i32);
    let bank_guru_id = RwSignal::new(0i32);
    let opsi = RwSignal::new(5i32);
    let kkm = RwSignal::new(75i32);
    let t_pg = RwSignal::new(20i32);
    let b_pg = RwSignal::new(100i32);
    let t_kom = RwSignal::new(0i32);
    let b_kom = RwSignal::new(0i32);
    let t_jod = RwSignal::new(0i32);
    let b_jod = RwSignal::new(0i32);
    let t_is = RwSignal::new(0i32);
    let b_is = RwSignal::new(0i32);
    let t_es = RwSignal::new(0i32);
    let b_es = RwSignal::new(0i32);
    let bank_status = RwSignal::new(1i32);

    Effect::new(move |_| {
        let _ = reload.get();
        let tp = filter_tp.get();
        let smt = filter_smt.get();
        loading.set(true);
        spawn_local(async move {
            let mut url = "/api/v1/cbt/bank".to_string();
            let mut qs = Vec::new();
            if let Some(t) = tp.filter(|&v| v > 0) {
                qs.push(format!("id_tp={t}"));
            }
            if let Some(s) = smt.filter(|&v| v > 0) {
                qs.push(format!("id_smt={s}"));
            }
            if !qs.is_empty() {
                url.push('?');
                url.push_str(&qs.join("&"));
            }
            match api_get::<BankSoalPayload>(&url).await {
                Ok(res) if res.success => {
                    if let Some(p) = res.data {
                        if filter_tp.get_untracked().is_none() && p.selected_tp_id > 0 {
                            filter_tp.set(Some(p.selected_tp_id));
                        }
                        if filter_smt.get_untracked().is_none() && p.selected_smt_id > 0 {
                            filter_smt.set(Some(p.selected_smt_id));
                        }
                        payload.set(Some(p));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
            loading.set(false);
        });
    });

    // Helper: daftar id_kelas yang diampu guru untuk mapel tertentu (None = tidak dibatasi/Admin)
    let assigned_kelas_for_mapel = move |p: &BankSoalPayload, mid: i32| -> Option<HashSet<i32>> {
        if p.current_guru_id.is_none() || p.guru_assignments.is_empty() {
            return None;
        }
        if let Some(a) = p.guru_assignments.iter().find(|x| x.id_mapel == mid) {
            if !a.kelas_ids.is_empty() {
                return Some(a.kelas_ids.iter().copied().collect());
            }
        }
        // Fallback gabungan seluruh kelas yang diampu guru
        let all: HashSet<i32> = p
            .guru_assignments
            .iter()
            .flat_map(|x| x.kelas_ids.iter().copied())
            .collect();
        if all.is_empty() { None } else { Some(all) }
    };

    // Helper: siapkan form "+ Buat Bank Soal" otomatis sesuai penugasan guru
    let open_create_form = move || {
        edit_bank_id.set(None);
        bank_kode.set(String::new());
        bank_nama.set(String::new());
        opsi.set(5);
        kkm.set(75);
        t_pg.set(20);
        b_pg.set(100);
        t_kom.set(0);
        b_kom.set(0);
        t_jod.set(0);
        b_jod.set(0);
        t_is.set(0);
        b_is.set(0);
        t_es.set(0);
        b_es.set(0);
        bank_status.set(1);

        if let Some(p) = payload.get_untracked() {
            let def_guru = p.current_guru_id.unwrap_or(0);
            bank_guru_id.set(def_guru);

            let def_mapel = if p.current_guru_id.is_some() || p.mapel_list.len() == 1 {
                p.mapel_list.first().map(|m| m.id_mapel).unwrap_or(0)
            } else {
                0
            };
            bank_mapel_id.set(def_mapel);

            let allowed_k = assigned_kelas_for_mapel(&p, def_mapel);
            let matching_kelas: Vec<&cbt_shared::master::KelasItem> = p
                .kelas_list
                .iter()
                .filter(|k| allowed_k.as_ref().map(|s| s.contains(&k.id_kelas)).unwrap_or(true))
                .collect();

            let def_level = matching_kelas
                .first()
                .map(|k| k.level_id.to_string())
                .or_else(|| p.level_list.first().map(|lv| lv.level.clone()))
                .unwrap_or_else(|| "10".to_string());
            bank_level.set(def_level.clone());

            if p.current_guru_id.is_some() {
                let auto_kls: HashSet<i32> = matching_kelas
                    .iter()
                    .filter(|k| k.level_id.to_string() == def_level)
                    .map(|k| k.id_kelas)
                    .collect();
                selected_kelas_ids.set(auto_kls);
            } else {
                selected_kelas_ids.set(HashSet::new());
            }
        } else {
            bank_level.set("10".to_string());
            selected_kelas_ids.set(HashSet::new());
            bank_mapel_id.set(0);
            bank_guru_id.set(0);
        }
        active_tab.set("form");
    };

    let open_edit_form = move |b: BankSoalRow| {
        edit_bank_id.set(Some(b.id_bank));
        bank_kode.set(b.bank_kode);
        bank_nama.set(b.bank_nama);
        bank_level.set(b.bank_level);
        selected_kelas_ids.set(b.bank_kelas_ids.into_iter().collect());
        bank_mapel_id.set(b.bank_mapel_id.unwrap_or(0));
        bank_guru_id.set(b.bank_guru_id.unwrap_or(0));
        opsi.set(b.opsi);
        kkm.set(b.kkm);
        t_pg.set(b.tampil_pg);
        b_pg.set(b.bobot_pg);
        t_kom.set(b.tampil_kompleks);
        b_kom.set(b.bobot_kompleks);
        t_jod.set(b.tampil_jodohkan);
        b_jod.set(b.bobot_jodohkan);
        t_is.set(b.tampil_isian);
        b_is.set(b.bobot_isian);
        t_es.set(b.tampil_esai);
        b_es.set(b.bobot_esai);
        bank_status.set(b.status);
        active_tab.set("form");
    };

    let on_save_bank = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let csrf = ctx.csrf_token();
        let mut kls_ids: Vec<i32> = selected_kelas_ids.get().into_iter().collect();
        kls_ids.sort_unstable();
        let is_create = edit_bank_id.get().is_none();
        let req = SaveBankSoalRequest {
            id_bank: edit_bank_id.get(),
            bank_kode: bank_kode.get(),
            bank_nama: (!bank_nama.get().trim().is_empty()).then(|| bank_nama.get()),
            bank_jenis_id: is_create.then_some(0),
            bank_level: bank_level.get(),
            bank_kelas_ids: kls_ids,
            bank_mapel_id: bank_mapel_id.get(),
            bank_jurusan_id: is_create.then_some(0),
            bank_guru_id: (bank_guru_id.get() > 0).then_some(bank_guru_id.get()),
            opsi: opsi.get(),
            kkm: Some(kkm.get()),
            tampil_pg: t_pg.get(),
            bobot_pg: b_pg.get(),
            tampil_kompleks: t_kom.get(),
            bobot_kompleks: b_kom.get(),
            tampil_jodohkan: t_jod.get(),
            bobot_jodohkan: b_jod.get(),
            tampil_isian: t_is.get(),
            bobot_isian: b_is.get(),
            tampil_esai: t_es.get(),
            bobot_esai: b_es.get(),
            status: bank_status.get(),
            soal_agama: is_create.then(|| "-".into()),
        };
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/cbt/bank", &req, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    msg.set(Some((true, res.message)));
                    edit_bank_id.set(None);
                    active_tab.set("list");
                    reload.update(|n| *n += 1);
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    let on_copy_bank = {
        let nav = navigate.clone();
        move |bid: i32, go_detail: bool| {
            let csrf = ctx.csrf_token();
            let nav_cb = nav.clone();
            copying_id.set(Some(bid));
            spawn_local(async move {
                let url = format!("/api/v1/cbt/bank/{bid}/copy");
                match api_post_empty::<i32>(&url, csrf.as_deref()).await {
                    Ok(res) if res.success => {
                        let new_id = res.data.unwrap_or(0);
                        msg.set(Some((true, format!("{} (ID baru #{new_id})", res.message))));
                        if go_detail && new_id > 0 {
                            nav_cb(&format!("/cbtbanksoal/detail/{new_id}"), Default::default());
                        } else {
                            // Kembali ke TP aktif agar bank hasil copy langsung terlihat
                            if let Some(p) = payload.get_untracked() {
                                filter_tp.set(Some(p.active_tp_id));
                                filter_smt.set(Some(p.active_smt_id));
                            }
                            reload.update(|n| *n += 1);
                        }
                    }
                    Ok(res) => msg.set(Some((false, res.message))),
                    Err(e) => msg.set(Some((false, e))),
                }
                copying_id.set(None);
            });
        }
    };

    view! {
        <div class="card">
            <div class="card-header blue" style="flex-wrap:wrap; gap:0.6rem;">
                <div>
                    <span style="font-weight:700;">"Bank Soal CBT"</span>
                    <div style="font-size:0.78rem; opacity:0.9;">
                        "Kelola bank soal, lihat detail 5 tipe soal, pilih soal tampil, import/export Word (.docx), dan salin arsip antar tahun pelajaran."
                    </div>
                </div>
                <div style="display:flex; gap:0.45rem; flex-wrap:wrap;">
                    <button
                        type="button"
                        class="btn btn-sm btn-outline"
                        style="background:#fff; color:#1e293b;"
                        on:click=move |_| reload.update(|n| *n += 1)
                    >"⟳ Reload"</button>
                    <button
                        type="button"
                        class="btn btn-sm btn-primary"
                        style="background:#10b981; border-color:#10b981; color:#fff;"
                        on:click=move |_| open_create_form()
                    >"+ Buat Bank Soal"</button>
                </div>
            </div>

            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! {
                        <div class=cls style="display:flex; justify-content:space-between; align-items:center;">
                            <span>{m}</span>
                            <button type="button" class="btn btn-sm btn-outline" on:click=move |_| msg.set(None)>"×"</button>
                        </div>
                    }
                })}

                <div class="tabs">
                    <button
                        type="button"
                        class=move || if active_tab.get() == "list" { "tab-btn active" } else { "tab-btn" }
                        on:click=move |_| active_tab.set("list")
                    >"Daftar Bank Soal"</button>
                    <button
                        type="button"
                        class=move || if active_tab.get() == "form" { "tab-btn active" } else { "tab-btn" }
                        on:click=move |_| {
                            if edit_bank_id.get_untracked().is_none() {
                                open_create_form();
                            } else {
                                active_tab.set("form");
                            }
                        }
                    >{move || if edit_bank_id.get().is_some() { "Edit Pengaturan Bank Soal" } else { "+ Tambah Bank Soal" }}</button>
                </div>

                {move || match active_tab.get() {
                    "list" => {
                        let p_opt = payload.get();
                        let is_arsip = p_opt.as_ref().map(|p| p.is_arsip).unwrap_or(false);
                        let tahun_list = p_opt.as_ref().map(|p| p.tahun_list.clone()).unwrap_or_default();
                        let semester_list = p_opt.as_ref().map(|p| p.semester_list.clone()).unwrap_or_default();
                        let level_list = p_opt.as_ref().map(|p| p.level_list.clone()).unwrap_or_default();
                        let mapel_list = p_opt.as_ref().map(|p| p.mapel_list.clone()).unwrap_or_default();
                        let active_tp = p_opt.as_ref().map(|p| p.active_tp_id).unwrap_or(0);
                        let active_smt = p_opt.as_ref().map(|p| p.active_smt_id).unwrap_or(0);
                        let copy_fn = on_copy_bank.clone();

                        view! {
                            // Filter Tahun Pelajaran, Semester, Mapel, Level & Pencarian (paritas data.php)
                            <div class="bank-filter-bar">
                                <div class="form-group" style="margin:0; min-width:170px;">
                                    <label style="font-size:0.75rem;">"Tahun Pelajaran"</label>
                                    <SearchSelect
                                        options=Signal::derive(move || {
                                            tahun_list.iter().map(|t| {
                                                let lbl = if t.active { format!("{} (Aktif)", t.tahun) } else { t.tahun.clone() };
                                                SelectOption::new(t.id_tp.to_string(), lbl)
                                            }).collect()
                                        })
                                        value=Signal::derive(move || filter_tp.get().map(|v| v.to_string()).unwrap_or_default())
                                        on_change=Callback::new(move |v: String| {
                                            if let Ok(n) = v.parse::<i32>() { filter_tp.set(Some(n)); }
                                        })
                                        placeholder="Pilih Tahun"
                                        search_placeholder="Cari tahun..."
                                    />
                                </div>
                                <div class="form-group" style="margin:0; min-width:155px;">
                                    <label style="font-size:0.75rem;">"Semester"</label>
                                    <SearchSelect
                                        options=Signal::derive(move || {
                                            semester_list.iter().map(|s| {
                                                let lbl = if s.active { format!("{} (Aktif)", s.nama_smt) } else { s.nama_smt.clone() };
                                                SelectOption::new(s.id_smt.to_string(), lbl)
                                            }).collect()
                                        })
                                        value=Signal::derive(move || filter_smt.get().map(|v| v.to_string()).unwrap_or_default())
                                        on_change=Callback::new(move |v: String| {
                                            if let Ok(n) = v.parse::<i32>() { filter_smt.set(Some(n)); }
                                        })
                                        placeholder="Pilih Semester"
                                        search_placeholder="Cari semester..."
                                    />
                                </div>
                                <div class="form-group" style="margin:0; min-width:140px;">
                                    <label style="font-size:0.75rem;">"Level"</label>
                                    <SearchSelect
                                        options=Signal::derive(move || {
                                            let mut opts = vec![SelectOption::new("", "Semua Level")];
                                            for lv in &level_list {
                                                opts.push(SelectOption::new(lv.level.clone(), format!("Tingkat {}", lv.level)));
                                            }
                                            opts
                                        })
                                        value=Signal::derive(move || filter_level.get())
                                        on_change=Callback::new(move |v: String| filter_level.set(v))
                                        placeholder="Semua Level"
                                        search_placeholder="Cari level..."
                                    />
                                </div>
                                <div class="form-group" style="margin:0; min-width:190px;">
                                    <label style="font-size:0.75rem;">"Mata Pelajaran"</label>
                                    <SearchSelect
                                        options=Signal::derive(move || {
                                            if mapel_list.len() == 1 {
                                                let m = &mapel_list[0];
                                                return vec![SelectOption::new("0", m.nama_mapel.clone())];
                                            }
                                            let mut opts = vec![SelectOption::new("0", "Semua Mapel")];
                                            for m in &mapel_list {
                                                opts.push(SelectOption::new(m.id_mapel.to_string(), m.nama_mapel.clone()));
                                            }
                                            opts
                                        })
                                        value=Signal::derive(move || filter_mapel.get().to_string())
                                        on_change=Callback::new(move |v: String| filter_mapel.set(v.parse().unwrap_or(0)))
                                        placeholder="Semua Mapel"
                                        search_placeholder="Cari mapel..."
                                    />
                                </div>
                                <div class="form-group" style="margin:0; flex:1; min-width:200px;">
                                    <label style="font-size:0.75rem;">"Cari Kode / Mapel / Guru"</label>
                                    <input
                                        class="input"
                                        placeholder="Ketik kata kunci..."
                                        prop:value=move || search.get()
                                        on:input=move |ev| search.set(event_target_value(&ev))
                                    />
                                </div>
                            </div>

                            // Banner Mode Arsip (paritas data.php)
                            {is_arsip.then(|| view! {
                                <div class="alert alert-info" style="background:#fffbeb; color:#92400e; border-color:#fde68a; display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:0.6rem;">
                                    <div>
                                        <strong>"📂 Mode Arsip Bank Soal: "</strong>
                                        "Anda sedang melihat bank soal periode sebelumnya. Anda tetap bisa membuka Detail, Mengunduh (.docx), atau menyalinnya ke Tahun Pelajaran aktif."
                                    </div>
                                    <button
                                        type="button"
                                        class="btn btn-sm btn-primary"
                                        on:click=move |_| {
                                            filter_tp.set(Some(active_tp));
                                            filter_smt.set(Some(active_smt));
                                        }
                                    >"Kembali ke Periode Aktif"</button>
                                </div>
                            })}

                            // Legenda Warna Pemakaian (paritas data.php)
                            <div class="usage-legend">
                                <span><i class="usage-dot unused"></i>"Belum dijadwalkan"</span>
                                <span><i class="usage-dot scheduled"></i>"Sudah dijadwalkan"</span>
                                <span><i class="usage-dot used"></i>"Sudah dikerjakan siswa"</span>
                            </div>

                            <div class="table-wrap">
                                <table class="tbl">
                                    <thead>
                                        <tr>
                                            <th style="width:42px;">"Pakai"</th>
                                            <th>"Kode Bank"</th>
                                            <th>"Mapel & Pengampu"</th>
                                            <th>"Level & Kelas"</th>
                                            <th>"Soal / Target"</th>
                                            <th>"Status"</th>
                                            <th class="th-aksi" style="width:262px;">"Aksi"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {move || {
                                            if loading.get() && payload.get().is_none() {
                                                return view! { <tr><td colspan="7">"Memuat bank soal..."</td></tr> }.into_any();
                                            }
                                            let Some(p) = payload.get() else {
                                                return view! { <tr><td colspan="7">"Tidak ada data bank soal."</td></tr> }.into_any();
                                            };
                                            let q = search.get().to_ascii_lowercase();
                                            let flv = filter_level.get();
                                            let fmp = filter_mapel.get();
                                            let filtered: Vec<BankSoalRow> = p
                                                .banks
                                                .into_iter()
                                                .filter(|b| {
                                                    (q.is_empty()
                                                        || b.bank_kode.to_ascii_lowercase().contains(&q)
                                                        || b.nama_mapel.to_ascii_lowercase().contains(&q)
                                                        || b.nama_guru.to_ascii_lowercase().contains(&q))
                                                        && (flv.is_empty() || b.bank_level == flv)
                                                        && (fmp == 0 || b.bank_mapel_id == Some(fmp))
                                                })
                                                .collect();
                                            if filtered.is_empty() {
                                                return view! { <tr><td colspan="7" style="text-align:center; color:var(--muted);">"Tidak ada bank soal yang cocok dengan filter."</td></tr> }.into_any();
                                            }
                                            filtered.into_iter().map(|b| {
                                                let bid = b.id_bank;
                                                let b_edit = b.clone();
                                                let copy_row = copy_fn.clone();
                                                let kls_str = if b.kelas_names.is_empty() { "-".to_string() } else { b.kelas_names.join(", ") };
                                                let usage_cls = if b.total_siswa > 0 {
                                                    "usage-dot used"
                                                } else if b.dipakai_jadwal > 0 {
                                                    "usage-dot scheduled"
                                                } else {
                                                    "usage-dot unused"
                                                };
                                                let usage_tip = format!("{} jadwal • {} siswa", b.dipakai_jadwal, b.total_siswa);
                                                let can_del = b.dipakai_jadwal == 0 && b.total_siswa == 0;
                                                let detail_href = format!("/cbtbanksoal/detail/{bid}");
                                                let buat_href = format!("/cbtbanksoal/buatsoal/{bid}?no=1&jns=1");
                                                let export_href = format!("/api/v1/cbt/bank/{bid}/export-docx");

                                                view! {
                                                    <tr>
                                                        <td style="text-align:center;">
                                                            <span class=usage_cls title=usage_tip></span>
                                                        </td>
                                                        <td>
                                                            <A href=detail_href.clone() attr:style="font-weight:700; color:var(--primary); text-decoration:none;">
                                                                {b.bank_kode.clone()}
                                                            </A>
                                                            <div style="font-size:0.74rem; color:var(--muted);">
                                                                {format!("ID #{bid} • {} opsi • KKM {}", b.opsi, b.kkm)}
                                                            </div>
                                                        </td>
                                                        <td>
                                                            <div style="font-weight:600;">{b.nama_mapel.clone()}</div>
                                                            <div style="font-size:0.76rem; color:var(--muted);">{b.nama_guru.clone()}</div>
                                                        </td>
                                                        <td>
                                                            <span class="badge badge-blue">{format!("Lv {}", b.bank_level)}</span>
                                                            <div style="font-size:0.74rem; color:var(--muted); margin-top:2px;">{kls_str}</div>
                                                        </td>
                                                        <td>
                                                            <strong>{format!("{} / {}", b.soal_terisi, b.total_tampil)}</strong>
                                                            <div style="font-size:0.72rem; color:var(--muted);">
                                                                {format!("PG:{} Km:{} Jd:{} Is:{} Es:{}", b.tampil_pg, b.tampil_kompleks, b.tampil_jodohkan, b.tampil_isian, b.tampil_esai)}
                                                            </div>
                                                        </td>
                                                        <td>
                                                            {if b.status_soal == 1 {
                                                                view! { <span class="badge badge-green">"Siap Ujian"</span> }.into_any()
                                                            } else {
                                                                view! { <span class="badge badge-amber">"Belum Lengkap"</span> }.into_any()
                                                            }}
                                                            <div style="font-size:0.71rem; color:var(--muted); margin-top:2px;">
                                                                {format!("{} jdw • {} sis", b.dipakai_jadwal, b.total_siswa)}
                                                            </div>
                                                        </td>
                                                        <td class="td-aksi">
                                                            <div class="aksi-bank-wrap">
                                                                <div class="aksi-bank-top">
                                                                    <A href=detail_href attr:class="btn btn-sm btn-primary">"Detail"</A>
                                                                    <A href=buat_href attr:class="btn btn-sm btn-outline">"Buat Soal"</A>
                                                                </div>
                                                                {move || {
                                                                    if confirm_del_id.get() == Some(bid) {
                                                                        view! {
                                                                            <div class="aksi-bank-confirm">
                                                                                <button
                                                                                    type="button"
                                                                                    class="btn btn-sm btn-danger"
                                                                                    on:click=move |_| {
                                                                                        let csrf = ctx.csrf_token();
                                                                                        confirm_del_id.set(None);
                                                                                        let body = BulkIdsRequest { ids: vec![bid] };
                                                                                        spawn_local(async move {
                                                                                            match api_post::<_, u64>("/api/v1/cbt/bank/bulk-delete", &body, csrf.as_deref()).await {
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
                                                                                    class="btn btn-sm btn-outline"
                                                                                    on:click=move |_| confirm_del_id.set(None)
                                                                                >"Batal"</button>
                                                                            </div>
                                                                        }.into_any()
                                                                    } else {
                                                                        let copy_lbl = if is_arsip { "Salin" } else { "Copy" };
                                                                        let copy_tip = if is_arsip { "Copy bank soal arsip ke periode aktif" } else { "Duplikat bank soal" };
                                                                        let export_h = export_href.clone();
                                                                        let b_ed = b_edit.clone();
                                                                        let cp_row = copy_row.clone();
                                                                        view! {
                                                                            <div class="aksi-bank-sub">
                                                                                <a href=export_h class="btn btn-sm btn-outline" title="Download Word (.docx)">".docx"</a>
                                                                                <button
                                                                                    type="button"
                                                                                    class="btn btn-sm btn-outline"
                                                                                    title=copy_tip
                                                                                    disabled=move || copying_id.get() == Some(bid)
                                                                                    on:click=move |_| cp_row(bid, false)
                                                                                >{move || if copying_id.get() == Some(bid) { "..." } else { copy_lbl }}</button>
                                                                                <button
                                                                                    type="button"
                                                                                    class="btn btn-sm btn-outline"
                                                                                    title="Edit pengaturan bank soal"
                                                                                    on:click=move |_| open_edit_form(b_ed.clone())
                                                                                >"Edit"</button>
                                                                                <button
                                                                                    type="button"
                                                                                    class="btn btn-sm btn-danger"
                                                                                    disabled=!can_del
                                                                                    title={if can_del { "Hapus bank soal" } else { "Terkunci karena masih dipakai jadwal/siswa" }}
                                                                                    on:click=move |_| confirm_del_id.set(Some(bid))
                                                                                >"Hapus"</button>
                                                                            </div>
                                                                        }.into_any()
                                                                    }
                                                                }}
                                                            </div>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view().into_any()
                                        }}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }
                    _ => {
                        let Some(p) = payload.get() else {
                            return view! { <p>"Memuat form bank soal..."</p> }.into_any();
                        };
                        let is_guru = p.current_guru_id.is_some();
                        let p_mapel = p.clone();
                        let p_level = p.clone();
                        let p_on_mapel = p.clone();
                        let p_on_level = p.clone();
                        let p_kelas = p.clone();
                        let p_sel_all = p.clone();
                        let guru_name_locked = p
                            .guru_list
                            .first()
                            .map(|g| g.nama_guru.clone())
                            .unwrap_or_else(|| "Guru Aktif".to_string());
                        let guru_opts = p.guru_list.clone();
                        view! {
                            <form on:submit=on_save_bank>
                                {(is_guru && p.mapel_list.is_empty()).then(|| view! {
                                    <div class="alert alert-error" style="margin-bottom:0.85rem;">
                                        "Akun guru Anda belum memiliki penugasan Mata Pelajaran pada Jabatan Guru semester aktif. Hubungi Admin untuk mengatur Mapel & Kelas Diampu."
                                    </div>
                                })}
                                <div class="form-grid">
                                    <div class="form-group">
                                        <label>"Kode Bank Soal"</label>
                                        <input
                                            class="input"
                                            placeholder="KIMIA_X_SAS"
                                            prop:value=move || bank_kode.get()
                                            on:input=move |ev| bank_kode.set(event_target_value(&ev))
                                            required
                                        />
                                    </div>
                                    <div class="form-group">
                                        <label>"Mata Pelajaran"</label>
                                        <SearchSelect
                                            options=Signal::derive(move || {
                                                let mut opts = Vec::new();
                                                if !is_guru || p_mapel.mapel_list.len() != 1 {
                                                    opts.push(SelectOption::new("0", "-- Pilih Mapel --"));
                                                }
                                                for m in &p_mapel.mapel_list {
                                                    opts.push(SelectOption::new(m.id_mapel.to_string(), m.nama_mapel.clone()));
                                                }
                                                opts
                                            })
                                            value=Signal::derive(move || bank_mapel_id.get().to_string())
                                            on_change=Callback::new(move |v: String| {
                                                let mid = v.parse::<i32>().unwrap_or(0);
                                                bank_mapel_id.set(mid);
                                                if is_guru {
                                                    let allowed_k = assigned_kelas_for_mapel(&p_on_mapel, mid);
                                                    let kls_for_m: Vec<&cbt_shared::master::KelasItem> = p_on_mapel
                                                        .kelas_list
                                                        .iter()
                                                        .filter(|k| allowed_k.as_ref().map(|s| s.contains(&k.id_kelas)).unwrap_or(true))
                                                        .collect();
                                                    let cur_lv = bank_level.get_untracked();
                                                    let lv_valid = kls_for_m.iter().any(|k| k.level_id.to_string() == cur_lv);
                                                    let next_lv = if lv_valid {
                                                        cur_lv
                                                    } else {
                                                        kls_for_m
                                                            .first()
                                                            .map(|k| k.level_id.to_string())
                                                            .unwrap_or_else(|| cur_lv.clone())
                                                    };
                                                    bank_level.set(next_lv.clone());
                                                    let auto_kls: HashSet<i32> = kls_for_m
                                                        .iter()
                                                        .filter(|k| k.level_id.to_string() == next_lv)
                                                        .map(|k| k.id_kelas)
                                                        .collect();
                                                    selected_kelas_ids.set(auto_kls);
                                                }
                                            })
                                            placeholder="-- Pilih Mapel --"
                                            search_placeholder="Cari mapel..."
                                        />
                                    </div>
                                    <div class="form-group">
                                        <label>"Tingkat / Level"</label>
                                        <SearchSelect
                                            options=Signal::derive(move || {
                                                let mid = bank_mapel_id.get();
                                                let allowed_k = assigned_kelas_for_mapel(&p_level, mid);
                                                if let Some(ref kset) = allowed_k {
                                                    let lv_set: HashSet<String> = p_level
                                                        .kelas_list
                                                        .iter()
                                                        .filter(|k| kset.contains(&k.id_kelas))
                                                        .map(|k| k.level_id.to_string())
                                                        .collect();
                                                    let filtered: Vec<SelectOption> = p_level
                                                        .level_list
                                                        .iter()
                                                        .filter(|lv| lv_set.contains(lv.level.trim()))
                                                        .map(|lv| SelectOption::new(lv.level.clone(), format!("Tingkat {}", lv.level)))
                                                        .collect();
                                                    if !filtered.is_empty() {
                                                        return filtered;
                                                    }
                                                }
                                                p_level.level_list.iter().map(|lv| {
                                                    SelectOption::new(lv.level.clone(), format!("Tingkat {}", lv.level))
                                                }).collect()
                                            })
                                            value=Signal::derive(move || bank_level.get())
                                            on_change=Callback::new(move |v: String| {
                                                bank_level.set(v.clone());
                                                if is_guru {
                                                    let mid = bank_mapel_id.get_untracked();
                                                    let allowed_k = assigned_kelas_for_mapel(&p_on_level, mid);
                                                    let auto_kls: HashSet<i32> = p_on_level
                                                        .kelas_list
                                                        .iter()
                                                        .filter(|k| {
                                                            k.level_id.to_string() == v
                                                                && allowed_k.as_ref().map(|s| s.contains(&k.id_kelas)).unwrap_or(true)
                                                        })
                                                        .map(|k| k.id_kelas)
                                                        .collect();
                                                    selected_kelas_ids.set(auto_kls);
                                                }
                                            })
                                            placeholder="Pilih Tingkat"
                                            search_placeholder="Cari tingkat..."
                                        />
                                    </div>
                                    <div class="form-group">
                                        <label>"Guru Pengampu"</label>
                                        {if is_guru {
                                            view! {
                                                <input
                                                    class="input"
                                                    style="background:#f1f5f9; color:#334155; font-weight:600;"
                                                    readonly
                                                    prop:value=guru_name_locked.clone()
                                                />
                                            }.into_any()
                                        } else {
                                            view! {
                                                <SearchSelect
                                                    options=Signal::derive(move || {
                                                        let mut opts = vec![SelectOption::new("0", "-- Pilih Guru / Otomatis --")];
                                                        for g in &guru_opts {
                                                            opts.push(SelectOption::new(g.id_guru.to_string(), g.nama_guru.clone()));
                                                        }
                                                        opts
                                                    })
                                                    value=Signal::derive(move || bank_guru_id.get().to_string())
                                                    on_change=Callback::new(move |v: String| bank_guru_id.set(v.parse().unwrap_or(0)))
                                                    placeholder="-- Pilih Guru / Otomatis --"
                                                    search_placeholder="Cari nama guru..."
                                                />
                                            }.into_any()
                                        }}
                                    </div>
                                    <div class="form-group">
                                        <label>"Jumlah Opsi PG (2–5)"</label>
                                        <input
                                            class="input"
                                            type="number"
                                            min="2"
                                            max="5"
                                            prop:value=move || opsi.get().to_string()
                                            on:input=move |ev| opsi.set(event_target_value(&ev).parse().unwrap_or(5))
                                        />
                                    </div>
                                    <div class="form-group">
                                        <label>"KKM"</label>
                                        <input
                                            class="input"
                                            type="number"
                                            min="0"
                                            max="100"
                                            prop:value=move || kkm.get().to_string()
                                            on:input=move |ev| kkm.set(event_target_value(&ev).parse().unwrap_or(75))
                                        />
                                    </div>
                                </div>

                                // Multi-select Kelas peserta sesuai mapel & tingkat penugasan
                                <div class="form-group" style="margin-top:0.85rem;">
                                    <div style="display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:0.4rem; margin-bottom:0.35rem;">
                                        <label style="margin:0;">
                                            {if is_guru {
                                                "Pilih Kelas Peserta (sesuai penugasan & tingkat)"
                                            } else {
                                                "Pilih Kelas Peserta (sesuai tingkat)"
                                            }}
                                        </label>
                                        <div style="display:flex; gap:0.35rem;">
                                            <button
                                                type="button"
                                                class="btn btn-sm btn-outline"
                                                on:click=move |_| {
                                                    let lv = bank_level.get_untracked();
                                                    let mid = bank_mapel_id.get_untracked();
                                                    let allowed_k = assigned_kelas_for_mapel(&p_sel_all, mid);
                                                    let all_lv: HashSet<i32> = p_sel_all
                                                        .kelas_list
                                                        .iter()
                                                        .filter(|k| {
                                                            (lv.is_empty() || k.level_id.to_string() == lv)
                                                                && allowed_k.as_ref().map(|s| s.contains(&k.id_kelas)).unwrap_or(true)
                                                        })
                                                        .map(|k| k.id_kelas)
                                                        .collect();
                                                    selected_kelas_ids.set(all_lv);
                                                }
                                            >"Pilih Semua"</button>
                                            <button
                                                type="button"
                                                class="btn btn-sm btn-outline"
                                                on:click=move |_| selected_kelas_ids.set(HashSet::new())
                                            >"Kosongkan"</button>
                                        </div>
                                    </div>
                                    <div class="kelas-check-grid">
                                        {move || {
                                            let lv = bank_level.get();
                                            let mid = bank_mapel_id.get();
                                            let cur_sel = selected_kelas_ids.get_untracked();
                                            let allowed_k = assigned_kelas_for_mapel(&p_kelas, mid);
                                            let visible: Vec<cbt_shared::master::KelasItem> = p_kelas
                                                .kelas_list
                                                .iter()
                                                .filter(|k| {
                                                    let in_assign = allowed_k
                                                        .as_ref()
                                                        .map(|s| s.contains(&k.id_kelas))
                                                        .unwrap_or(true);
                                                    let in_level = lv.is_empty() || k.level_id.to_string() == lv;
                                                    (in_assign && in_level) || cur_sel.contains(&k.id_kelas)
                                                })
                                                .cloned()
                                                .collect();
                                            if visible.is_empty() {
                                                return view! {
                                                    <span style="font-size:0.82rem; color:var(--muted);">
                                                        "Tidak ada kelas tersedia untuk mata pelajaran & tingkat ini."
                                                    </span>
                                                }.into_any();
                                            }
                                            visible.into_iter().map(|k| {
                                                let kid = k.id_kelas;
                                                let lbl = format!("{} (Lv {})", k.nama_kelas, k.level_id);
                                                view! {
                                                    <label class="checkbox-pill">
                                                        <input
                                                            type="checkbox"
                                                            prop:checked=move || selected_kelas_ids.get().contains(&kid)
                                                            on:change=move |ev| {
                                                                let ch = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()).map(|i| i.checked()).unwrap_or(false);
                                                                selected_kelas_ids.update(|s| {
                                                                    if ch { s.insert(kid); } else { s.remove(&kid); }
                                                                });
                                                            }
                                                        />
                                                        <span>{lbl}</span>
                                                    </label>
                                                }
                                            }).collect_view().into_any()
                                        }}
                                    </div>
                                </div>

                                <div class="form-grid" style="margin-top:0.9rem;">
                                    <div class="form-group"><label>"Tampil PG / Bobot %"</label><div style="display:flex; gap:0.4rem;"><input class="input" type="number" prop:value=move || t_pg.get().to_string() on:input=move |ev| t_pg.set(event_target_value(&ev).parse().unwrap_or(0)) /><input class="input" type="number" prop:value=move || b_pg.get().to_string() on:input=move |ev| b_pg.set(event_target_value(&ev).parse().unwrap_or(0)) /></div></div>
                                    <div class="form-group"><label>"Tampil Kompleks / Bobot %"</label><div style="display:flex; gap:0.4rem;"><input class="input" type="number" prop:value=move || t_kom.get().to_string() on:input=move |ev| t_kom.set(event_target_value(&ev).parse().unwrap_or(0)) /><input class="input" type="number" prop:value=move || b_kom.get().to_string() on:input=move |ev| b_kom.set(event_target_value(&ev).parse().unwrap_or(0)) /></div></div>
                                    <div class="form-group"><label>"Tampil Jodohkan / Bobot %"</label><div style="display:flex; gap:0.4rem;"><input class="input" type="number" prop:value=move || t_jod.get().to_string() on:input=move |ev| t_jod.set(event_target_value(&ev).parse().unwrap_or(0)) /><input class="input" type="number" prop:value=move || b_jod.get().to_string() on:input=move |ev| b_jod.set(event_target_value(&ev).parse().unwrap_or(0)) /></div></div>
                                    <div class="form-group"><label>"Tampil Isian / Bobot %"</label><div style="display:flex; gap:0.4rem;"><input class="input" type="number" prop:value=move || t_is.get().to_string() on:input=move |ev| t_is.set(event_target_value(&ev).parse().unwrap_or(0)) /><input class="input" type="number" prop:value=move || b_is.get().to_string() on:input=move |ev| b_is.set(event_target_value(&ev).parse().unwrap_or(0)) /></div></div>
                                    <div class="form-group"><label>"Tampil Esai / Bobot %"</label><div style="display:flex; gap:0.4rem;"><input class="input" type="number" prop:value=move || t_es.get().to_string() on:input=move |ev| t_es.set(event_target_value(&ev).parse().unwrap_or(0)) /><input class="input" type="number" prop:value=move || b_es.get().to_string() on:input=move |ev| b_es.set(event_target_value(&ev).parse().unwrap_or(0)) /></div></div>
                                </div>

                                <div style="display:flex; gap:0.5rem; margin-top:1rem;">
                                    <button class="btn btn-primary" type="submit">"Simpan Bank Soal"</button>
                                    <button class="btn btn-outline" type="button" on:click=move |_| active_tab.set("list")>"Batal"</button>
                                </div>
                            </form>
                        }.into_any()
                    }
                }}
            </div>
        </div>
    }
}

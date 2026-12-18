use crate::api::{api_delete, api_get, api_post, api_post_multipart};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::pages::cbt_banksoal_helpers::{
    is_soal_complete, jenis_label, normalize_soal_html, parse_jodohkan, parse_pg_kompleks_jawaban,
    parse_pg_kompleks_opsi,
};
use crate::pages::kurmer_ai_pages::AiGeneratorDraftPanel;
use crate::state::AppContext;
use cbt_shared::cbt::{
    BankDetailPayload, DocxImportCommitResult, DocxImportPreview, ReorderSoalsRequest,
    SaveSelectedSoalsRequest, SoalItem, TambahSoalRequest, TambahSoalResult,
};
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map};
use std::collections::HashSet;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{File, FormData, HtmlInputElement};

#[component]
pub fn CbtBankDetailPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let params = use_params_map();
    let navigate = use_navigate();
    let id_bank = Memo::new(move |_| {
        params
            .get()
            .get("id_bank")
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(0)
    });

    let detail = RwSignal::new(Option::<BankDetailPayload>::None);
    let loading = RwSignal::new(true);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);
    let active_jenis = RwSignal::new(1i32);
    let checked_ids = RwSignal::new(HashSet::<i32>::new());
    let saving_selected = RwSignal::new(false);
    let reordering = RwSignal::new(false);
    let confirm_del_id = RwSignal::new(Option::<i32>::None);

    // Import Word (.docx) & AI Generator inline drawers
    let show_import = RwSignal::new(false);
    let show_ai = RwSignal::new(false);
    let docx_file = StoredValue::new_local(Option::<File>::None);
    let docx_loading = RwSignal::new(false);
    let docx_committing = RwSignal::new(false);
    let docx_mode = RwSignal::new("replace".to_string());
    let docx_preview = RwSignal::new(Option::<DocxImportPreview>::None);

    Effect::new(move |_| {
        let bid = id_bank.get();
        let _ = reload.get();
        if bid <= 0 {
            loading.set(false);
            return;
        }
        loading.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/cbt/bank/{bid}");
            match api_get::<BankDetailPayload>(&url).await {
                Ok(res) if res.success => {
                    if let Some(d) = res.data {
                        let initial_checked: HashSet<i32> = d
                            .soals
                            .iter()
                            .filter(|s| s.tampilkan == 1)
                            .map(|s| s.id_soal)
                            .collect();
                        checked_ids.set(initial_checked);
                        detail.set(Some(d));
                    }
                }
                Ok(res) => {
                    detail.set(None);
                    msg.set(Some((false, res.message)));
                }
                Err(e) => {
                    detail.set(None);
                    msg.set(Some((false, e)));
                }
            }
            loading.set(false);
        });
    });

    let trigger_tambah_soal = move |jenis: i32| {
        let bid = id_bank.get_untracked();
        let csrf = ctx.csrf_token();
        let nav = navigate.clone();
        spawn_local(async move {
            let url = format!("/api/v1/cbt/bank/{bid}/tambah-soal");
            match api_post::<_, TambahSoalResult>(&url, &TambahSoalRequest { jenis }, csrf.as_deref())
                .await
            {
                Ok(res) if res.success => {
                    if let Some(created) = res.data {
                        let dest = format!(
                            "/cbtbanksoal/buatsoal/{bid}?no={}&jns={}",
                            created.nomor_soal, created.jenis
                        );
                        nav(&dest, Default::default());
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    view! {
        <div class="bank-detail-wrap">
            // Header Aksi Utama (paritas detail.php:108-154)
            <div class="card" style="margin-bottom:1rem;">
                <div class="card-header blue" style="flex-wrap:wrap; gap:0.6rem;">
                    <div style="display:flex; align-items:center; gap:0.65rem; flex-wrap:wrap;">
                        <A href="/cbtbanksoal" attr:class="btn btn-sm btn-outline" attr:style="background:#fff; color:#1e293b;">"← Kembali"</A>
                        <div>
                            <div style="font-weight:700; font-size:1.05rem;">
                                {move || detail.get().map(|d| format!("Detail Bank Soal — {}", d.bank.bank_kode)).unwrap_or_else(|| "Detail Bank Soal".into())}
                            </div>
                            <div style="font-size:0.78rem; opacity:0.9;">
                                {move || detail.get().map(|d| format!("{} • Tingkat {} • {}", d.bank.nama_mapel, d.bank.bank_level, d.bank.nama_guru)).unwrap_or_default()}
                            </div>
                        </div>
                    </div>
                    <div style="display:flex; flex-wrap:wrap; gap:0.4rem; align-items:center;">
                        <button
                            type="button"
                            class="btn btn-sm btn-outline"
                            style="background:#fff; color:#1e293b;"
                            on:click=move |_| reload.update(|n| *n += 1)
                        >"⟳ Reload"</button>
                        <a
                            href=move || format!("/api/v1/cbt/bank/{}/export-docx", id_bank.get())
                            class="btn btn-sm btn-outline"
                            style="background:#fff; color:#0f766e;"
                        >"⬇ Download Soal (.docx)"</a>
                        <button
                            type="button"
                            class="btn btn-sm btn-outline"
                            style="background:#fff; color:#4338ca;"
                            on:click=move |_| show_import.update(|v| *v = !*v)
                        >{move || if show_import.get() { "Tutup Import .docx" } else { "⬆ Import Word (.docx)" }}</button>
                        <button
                            type="button"
                            class="btn btn-sm btn-outline"
                            style="background:#fff; color:#7c3aed; border-color:#c4b5fd;"
                            on:click=move |_| show_ai.update(|v| *v = !*v)
                        >{move || if show_ai.get() { "Tutup AI Generator" } else { "✨ AI Generator & Draft" }}</button>
                        <A
                            href=move || format!("/cbtbanksoal/buatsoal/{}?no=1&jns={}", id_bank.get(), active_jenis.get())
                            attr:class="btn btn-sm btn-primary"
                            attr:style="background:#10b981; border-color:#10b981; color:#fff;"
                        >"✎ Tambah / Edit Soal"</A>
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

                    // Panel AI Generator Bank Soal (Wajib Review & Persetujuan Guru)
                    <Show when=move || show_ai.get()>
                        <AiGeneratorDraftPanel
                            id_bank=id_bank
                            on_approved=Callback::new(move |_| reload.update(|n| *n += 1))
                        />
                    </Show>

                    // Panel Import Word (.docx) opsional
                    <Show when=move || show_import.get()>
                        {move || {
                            let Some(d) = detail.get() else { return view! { <div /> }.into_any(); };
                            let bid = d.bank.id_bank;
                            let dl_name = format!("Template_Soal_{}.docx", d.bank.bank_kode.replace(' ', "_"));
                            view! {
                                <div class="card" style="background:#f8fafc; border:1px dashed #6366f1; margin-bottom:1.1rem;">
                                    <div class="card-body">
                                        <div style="display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:0.6rem; margin-bottom:0.8rem;">
                                            <div>
                                                <strong>{format!("Import Soal dari Word (.docx) — {}", d.bank.bank_kode)}</strong>
                                                <div style="font-size:0.78rem; color:var(--muted);">"Mendukung 5 tipe soal AKM sekaligus beserta gambar tersemat."</div>
                                            </div>
                                            <a href="/uploads/import/format/format_soal_akm.docx" download=dl_name class="btn btn-sm btn-outline">"⬇ Download Template .docx"</a>
                                        </div>
                                        <div class="form-grid" style="align-items:end;">
                                            <div class="form-group" style="margin:0;">
                                                <label>"Pilih File .docx"</label>
                                                <input
                                                    class="input"
                                                    type="file"
                                                    accept=".docx,application/vnd.openxmlformats-officedocument.wordprocessingml.document"
                                                    on:change=move |ev| {
                                                        let Some(target) = ev.target() else { return; };
                                                        let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return; };
                                                        let Some(files) = input.files() else { return; };
                                                        let Some(file) = files.get(0) else { return; };
                                                        docx_file.set_value(Some(file.clone()));
                                                        docx_preview.set(None);
                                                        docx_loading.set(true);
                                                        let csrf = ctx.csrf_token();
                                                        spawn_local(async move {
                                                            let Ok(fd) = FormData::new() else { docx_loading.set(false); return; };
                                                            let _ = fd.append_with_blob_and_filename("file", &file, &file.name());
                                                            let url = format!("/api/v1/cbt/bank/{bid}/import-docx/preview");
                                                            match api_post_multipart::<DocxImportPreview>(&url, &fd, csrf.as_deref()).await {
                                                                Ok(res) if res.success => {
                                                                    docx_preview.set(res.data);
                                                                    msg.set(Some((true, res.message)));
                                                                }
                                                                Ok(res) => msg.set(Some((false, res.message))),
                                                                Err(e) => msg.set(Some((false, e))),
                                                            }
                                                            docx_loading.set(false);
                                                        });
                                                    }
                                                />
                                            </div>
                                            <div class="form-group" style="margin:0;">
                                                <label>"Mode Import"</label>
                                                <SearchSelect
                                                    options=Signal::derive(|| vec![
                                                        SelectOption::new("replace", "Timpa soal lama (default CI3)"),
                                                        SelectOption::new("append", "Tambahkan ke soal yang sudah ada"),
                                                    ])
                                                    value=Signal::derive(move || docx_mode.get())
                                                    on_change=Callback::new(move |v| docx_mode.set(v))
                                                    placeholder="Pilih Mode Import"
                                                />
                                            </div>
                                            <div>
                                                <button
                                                    type="button"
                                                    class="btn btn-primary"
                                                    disabled=move || docx_committing.get() || docx_preview.get().map(|p| p.total_valid == 0).unwrap_or(true)
                                                    on:click=move |_| {
                                                        let Some(file) = docx_file.get_value() else { return; };
                                                        let mode_val = docx_mode.get();
                                                        let csrf = ctx.csrf_token();
                                                        docx_committing.set(true);
                                                        spawn_local(async move {
                                                            let Ok(fd) = FormData::new() else { docx_committing.set(false); return; };
                                                            let _ = fd.append_with_blob_and_filename("file", &file, &file.name());
                                                            let _ = fd.append_with_str("mode", &mode_val);
                                                            let url = format!("/api/v1/cbt/bank/{bid}/import-docx/commit");
                                                            match api_post_multipart::<DocxImportCommitResult>(&url, &fd, csrf.as_deref()).await {
                                                                Ok(res) if res.success => {
                                                                    let txt = res.data.map(|r| format!(
                                                                        "Impor selesai: {} soal (PG:{}, Km:{}, Jd:{}, Is:{}, Es:{}, Gambar:{}).",
                                                                        r.inserted, r.count_pg, r.count_kompleks, r.count_jodohkan, r.count_isian, r.count_esai, r.saved_images
                                                                    )).unwrap_or(res.message);
                                                                    msg.set(Some((true, txt)));
                                                                    docx_preview.set(None);
                                                                    docx_file.set_value(None);
                                                                    show_import.set(false);
                                                                    reload.update(|n| *n += 1);
                                                                }
                                                                Ok(res) => msg.set(Some((false, res.message))),
                                                                Err(e) => msg.set(Some((false, e))),
                                                            }
                                                            docx_committing.set(false);
                                                        });
                                                    }
                                                >{move || if docx_committing.get() { "Menyimpan..." } else { "Import ke Database" }}</button>
                                            </div>
                                        </div>
                                        {move || docx_loading.get().then(|| view! {
                                            <p style="margin-top:0.6rem; color:var(--primary); font-size:0.84rem;">"Membaca file Word (.docx) di server Rust..."</p>
                                        })}
                                        {move || docx_preview.get().map(|prev| view! {
                                            <div class="alert alert-ok" style="margin-top:0.75rem; margin-bottom:0;">
                                                <strong>{format!("Siap import {} soal", prev.total_valid)}</strong>
                                                {format!(" — PG:{} • PGK:{} • Jodohkan:{} • Isian:{} • Esai:{} • Gambar:{} • Dilewati:{}",
                                                    prev.count_pg, prev.count_kompleks, prev.count_jodohkan, prev.count_isian, prev.count_esai, prev.embedded_images_count, prev.total_skipped)}
                                            </div>
                                        })}
                                    </div>
                                </div>
                            }.into_any()
                        }}
                    </Show>

                    // Ringkasan 3 Kolom + Kartu Status SELESAI / BELUM SELESAI (paritas detail.php:158-277)
                    {move || {
                        if loading.get() && detail.get().is_none() {
                            return view! { <div class="alert alert-info">"Memuat detail bank soal..."</div> }.into_any();
                        }
                        let Some(d) = detail.get() else {
                            return view! { <div class="alert alert-error">"Data bank soal tidak ditemukan atau akses ditolak."</div> }.into_any();
                        };
                        let b = &d.bank;
                        let total_tampil_db = d.count_pg + d.count_kompleks + d.count_jodohkan + d.count_isian + d.count_esai;
                        let all_ready = b.total_tampil > 0
                            && d.count_pg == b.tampil_pg as i64
                            && d.count_kompleks == b.tampil_kompleks as i64
                            && d.count_jodohkan == b.tampil_jodohkan as i64
                            && d.count_isian == b.tampil_isian as i64
                            && d.count_esai == b.tampil_esai as i64;
                        let is_locked = b.dipakai_jadwal > 0 || d.total_siswa > 0;
                        let kls_str = if b.kelas_names.is_empty() {
                            format!("Tingkat {}", b.bank_level)
                        } else {
                            format!("Lv {} ({})", b.bank_level, b.kelas_names.join(", "))
                        };
                        let total_bobot = b.bobot_pg + b.bobot_kompleks + b.bobot_jodohkan + b.bobot_isian + b.bobot_esai;

                        view! {
                            <div class="detail-summary-grid">
                                <div class="detail-info-card">
                                    <div class="detail-info-title">"Informasi Bank Soal"</div>
                                    <table class="mini-kv">
                                        <tbody>
                                            <tr><td>"Kode Bank"</td><td><strong>{b.bank_kode.clone()}</strong></td></tr>
                                            <tr><td>"Mata Pelajaran"</td><td>{b.nama_mapel.clone()}</td></tr>
                                            <tr><td>"Guru Pengampu"</td><td>{b.nama_guru.clone()}</td></tr>
                                            <tr><td>"Kelas / Level"</td><td>{kls_str}</td></tr>
                                            <tr><td>"Opsi PG / KKM"</td><td>{format!("{} opsi (A–{}) • KKM {}", b.opsi, ((b'A' + (b.opsi.clamp(2, 5) as u8 - 1)) as char), b.kkm)}</td></tr>
                                        </tbody>
                                    </table>
                                </div>

                                <div class="detail-info-card">
                                    <div class="detail-info-title">{format!("Komposisi & Bobot ({total_bobot}%)")}</div>
                                    <table class="mini-kv">
                                        <tbody>
                                            <tr><td>"1. Pilihan Ganda"</td><td><strong>{b.tampil_pg}</strong>{format!(" soal (Bobot {}%)", b.bobot_pg)}</td></tr>
                                            <tr><td>"2. PG Kompleks"</td><td><strong>{b.tampil_kompleks}</strong>{format!(" soal (Bobot {}%)", b.bobot_kompleks)}</td></tr>
                                            <tr><td>"3. Menjodohkan"</td><td><strong>{b.tampil_jodohkan}</strong>{format!(" soal (Bobot {}%)", b.bobot_jodohkan)}</td></tr>
                                            <tr><td>"4. Isian Singkat"</td><td><strong>{b.tampil_isian}</strong>{format!(" soal (Bobot {}%)", b.bobot_isian)}</td></tr>
                                            <tr><td>"5. Essai / Uraian"</td><td><strong>{b.tampil_esai}</strong>{format!(" soal (Bobot {}%)", b.bobot_esai)}</td></tr>
                                        </tbody>
                                    </table>
                                </div>

                                <div class="detail-info-card">
                                    <div class="detail-info-title">"Ringkasan Kelengkapan"</div>
                                    <table class="mini-kv">
                                        <tbody>
                                            <tr><td>"Target Tampil"</td><td><strong>{b.total_tampil}</strong>" soal"</td></tr>
                                            <tr><td>"Total Dibuat"</td><td><strong>{d.soals.len()}</strong>" soal"</td></tr>
                                            <tr><td>"Ditampilkan"</td><td><strong>{total_tampil_db}</strong>" soal"</td></tr>
                                            <tr><td>"Pemakaian"</td><td>{format!("{} jadwal • {} siswa", b.dipakai_jadwal, d.total_siswa)}</td></tr>
                                        </tbody>
                                    </table>
                                </div>

                                <div class={if all_ready { "detail-status-card ready" } else { "detail-status-card pending" }}>
                                    <div class="detail-status-pill">
                                        {if all_ready { "✓ SELESAI" } else { "! BELUM SELESAI" }}
                                    </div>
                                    <div style="font-size:0.8rem; line-height:1.45; margin-top:0.45rem;">
                                        {if all_ready {
                                            "Seluruh butir soal tampil telah memenuhi target tiap jenis dan siap digunakan pada jadwal ujian."
                                        } else {
                                            "Periksa tab bertanda (!). Pastikan jumlah soal yang dicentang sama dengan target, lalu klik Simpan Soal Terpilih."
                                        }}
                                    </div>
                                    {is_locked.then(|| view! {
                                        <div class="detail-lock-note">
                                            {if d.total_siswa > 0 {
                                                format!("🔒 Sudah dikerjakan {} siswa — pemilihan & hapus soal dikunci.", d.total_siswa)
                                            } else {
                                                format!("🔒 Sudah dipakai {} jadwal ujian — pemilihan ulang soal dikunci.", b.dipakai_jadwal)
                                            }}
                                        </div>
                                    })}
                                </div>
                            </div>
                        }.into_any()
                    }}
                </div>
            </div>

            // 5 Tab Jenis Soal + Tabel Metrik + Daftar Butir Soal (paritas detail.php:290-950)
            {move || {
                let Some(d) = detail.get() else {
                    return view! { <div /> }.into_any();
                };
                let bid = d.bank.id_bank;
                let bank_opsi = d.bank.opsi;
                let is_locked = d.bank.dipakai_jadwal > 0 || d.total_siswa > 0;
                let can_delete = d.total_siswa == 0 && d.bank.dipakai_jadwal == 0;
                let targets = [
                    d.bank.tampil_pg,
                    d.bank.tampil_kompleks,
                    d.bank.tampil_jodohkan,
                    d.bank.tampil_isian,
                    d.bank.tampil_esai,
                ];
                let bobots = [
                    d.bank.bobot_pg,
                    d.bank.bobot_kompleks,
                    d.bank.bobot_jodohkan,
                    d.bank.bobot_isian,
                    d.bank.bobot_esai,
                ];
                let tampil_counts = [
                    d.count_pg,
                    d.count_kompleks,
                    d.count_jodohkan,
                    d.count_isian,
                    d.count_esai,
                ];

                let jns = active_jenis.get();
                let target_now = targets[(jns - 1) as usize];
                let bobot_now = bobots[(jns - 1) as usize];
                let tab_soals: Vec<SoalItem> = d
                    .soals
                    .iter()
                    .filter(|s| s.jenis == jns)
                    .cloned()
                    .collect();
                let made_now = tab_soals.len() as i32;
                let checked_set = checked_ids.get();
                let tab_ids: Vec<i32> = tab_soals.iter().map(|s| s.id_soal).collect();
                let checked_now = tab_ids.iter().filter(|id| checked_set.contains(id)).count() as i32;
                let all_checked_now = !tab_ids.is_empty() && checked_now as usize == tab_ids.len();
                let incomplete_count = tab_soals.iter().filter(|s| !is_soal_complete(s, bank_opsi)).count();

                let tab_ids_for_all = tab_ids.clone();
                let tab_ids_for_save = tab_ids.clone();
                let add_btn_cb = trigger_tambah_soal.clone();
                let add_empty_cb = trigger_tambah_soal.clone();

                view! {
                    <div class="card">
                        <div class="card-body">
                            // 5 Pill Tabs dengan indikator ✓ / !
                            <div class="detail-type-tabs">
                                {(1..=5).map(|t| {
                                    let tgt = targets[(t - 1) as usize];
                                    let cur_tampil = tampil_counts[(t - 1) as usize] as i32;
                                    let cur_made = d.soals.iter().filter(|s| s.jenis == t).count() as i32;
                                    let ok = (tgt == 0 && cur_tampil == 0) || (tgt > 0 && cur_tampil == tgt);
                                    let is_act = jns == t;
                                    let cls = if is_act { "detail-type-tab active" } else { "detail-type-tab" };
                                    view! {
                                        <button
                                            type="button"
                                            class=cls
                                            on:click=move |_| active_jenis.set(t)
                                        >
                                            <span>{jenis_label(t)}</span>
                                            <span class="detail-tab-count">{format!("{cur_made}/{tgt}")}</span>
                                            <span class={if ok { "detail-tab-badge ok" } else { "detail-tab-badge warn" }}>
                                                {if ok { "✓" } else { "!" }}
                                            </span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>

                            // Tabel Metrik per Jenis Soal (paritas detail.php)
                            <div class="detail-metrics-bar">
                                <div class="metric-chip">
                                    <span class="metric-lbl">"Target Tampil"</span>
                                    <strong>{target_now}</strong>
                                </div>
                                <div class="metric-chip">
                                    <span class="metric-lbl">"Bobot Nilai"</span>
                                    <strong>{format!("{bobot_now}%")}</strong>
                                </div>
                                <div class="metric-chip">
                                    <span class="metric-lbl">"Total Dibuat"</span>
                                    <strong>{made_now}</strong>
                                </div>
                                <div class="metric-chip">
                                    <span class="metric-lbl">"Dipilih Tampil"</span>
                                    <strong style={if checked_now == target_now { "color:#047857;" } else { "color:#b45309;" }}>
                                        {format!("{checked_now} / {target_now}")}
                                    </strong>
                                </div>
                                <div class="metric-chip">
                                    <span class="metric-lbl">"Status Kelengkapan"</span>
                                    {if incomplete_count > 0 {
                                        view! { <span class="badge badge-red">{format!("{incomplete_count} Belum Lengkap")}</span> }.into_any()
                                    } else if checked_now == target_now {
                                        view! { <span class="badge badge-green">"Sesuai Target"</span> }.into_any()
                                    } else {
                                        view! { <span class="badge badge-amber">"Perlu Penyesuaian"</span> }.into_any()
                                    }}
                                </div>
                            </div>

                            // Peringatan dinamis per tab (paritas detail.php)
                            {if target_now == 0 && made_now == 0 {
                                view! {
                                    <div class="alert alert-info">
                                        {format!("Jenis soal {} memiliki target 0 pada pengaturan bank soal ini.", jenis_label(jns))}
                                    </div>
                                }.into_any()
                            } else if made_now < target_now {
                                view! {
                                    <div class="alert alert-error">
                                        {format!("Jumlah soal {} yang dibuat ({made_now}) masih kurang {} butir dari target ({target_now}). Tambahkan soal melalui tombol '+ Tambah' atau 'Import Word (.docx)'.", jenis_label(jns), target_now - made_now)}
                                    </div>
                                }.into_any()
                            } else if checked_now != target_now {
                                view! {
                                    <div class="alert alert-info" style="background:#fffbeb; color:#92400e; border-color:#fde68a;">
                                        {format!("Jumlah soal {} terpilih saat ini ({checked_now}) belum sama dengan target ({target_now}). Centang tepat {target_now} soal lalu klik 'Simpan Soal Terpilih'.", jenis_label(jns))}
                                    </div>
                                }.into_any()
                            } else {
                                view! { <div /> }.into_any()
                            }}

                            // Toolbar Pilih Semua + Simpan Soal Terpilih + Tambah Slot
                            <div class="detail-action-strip">
                                <div style="display:flex; align-items:center; gap:0.8rem; flex-wrap:wrap;">
                                    <label class="checkbox-pill">
                                        <input
                                            type="checkbox"
                                            prop:checked=all_checked_now
                                            disabled=is_locked || tab_ids.is_empty()
                                            on:change=move |ev| {
                                                let checked = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()).map(|i| i.checked()).unwrap_or(false);
                                                let ids = tab_ids_for_all.clone();
                                                checked_ids.update(|set| {
                                                    if checked {
                                                        for id in ids { set.insert(id); }
                                                    } else {
                                                        for id in ids { set.remove(&id); }
                                                    }
                                                });
                                            }
                                        />
                                        <span>"Pilih Semua"</span>
                                    </label>
                                    <span style="font-size:0.83rem; color:var(--muted);">
                                        {format!("Terpilih: {checked_now} dari target {target_now}")}
                                    </span>
                                    <button
                                        type="button"
                                        class="btn btn-sm btn-primary"
                                        disabled=is_locked || saving_selected.get() || checked_now != target_now
                                        on:click=move |_| {
                                            let csrf = ctx.csrf_token();
                                            let set = checked_ids.get_untracked();
                                            let mut ch = Vec::new();
                                            let mut unch = Vec::new();
                                            for &sid in &tab_ids_for_save {
                                                if set.contains(&sid) {
                                                    ch.push(sid);
                                                } else {
                                                    unch.push(sid);
                                                }
                                            }
                                            saving_selected.set(true);
                                            let req = SaveSelectedSoalsRequest {
                                                jenis: jns,
                                                checked_ids: ch,
                                                unchecked_ids: unch,
                                            };
                                            spawn_local(async move {
                                                let url = format!("/api/v1/cbt/bank/{bid}/save-selected");
                                                match api_post::<_, usize>(&url, &req, csrf.as_deref()).await {
                                                    Ok(res) if res.success => {
                                                        msg.set(Some((true, res.message)));
                                                        reload.update(|n| *n += 1);
                                                    }
                                                    Ok(res) => msg.set(Some((false, res.message))),
                                                    Err(e) => msg.set(Some((false, e))),
                                                }
                                                saving_selected.set(false);
                                            });
                                        }
                                    >{move || if saving_selected.get() { "Menyimpan..." } else { "✓ Simpan Soal Terpilih" }}</button>
                                </div>
                                <div style="display:flex; gap:0.45rem; flex-wrap:wrap;">
                                    <button
                                        type="button"
                                        class="btn btn-sm btn-outline"
                                        on:click=move |_| add_btn_cb(jns)
                                    >{format!("+ Tambah {}", jenis_label(jns))}</button>
                                </div>
                            </div>

                            // Daftar Kartu Soal Rich HTML
                            {if tab_soals.is_empty() {
                                view! {
                                    <div class="empty-soal-box">
                                        <p>{format!("Belum ada butir soal untuk jenis {}.", jenis_label(jns))}</p>
                                        <button
                                            type="button"
                                            class="btn btn-sm btn-primary"
                                            on:click=move |_| add_empty_cb(jns)
                                        >{format!("+ Buat Soal {} Pertama", jenis_label(jns))}</button>
                                    </div>
                                }.into_any()
                            } else {
                                let total_in_tab = tab_soals.len();
                                let ordered_all_ids: Vec<i32> = tab_soals.iter().map(|s| s.id_soal).collect();
                                view! {
                                    <div class="soal-card-list">
                                        {tab_soals.into_iter().enumerate().map(|(idx, s)| {
                                            let sid = s.id_soal;
                                            let no = s.nomor_soal;
                                            let is_checked = checked_set.contains(&sid);
                                            let complete = is_soal_complete(&s, bank_opsi);
                                            let edit_href = format!("/cbtbanksoal/buatsoal/{bid}?no={no}&jns={jns}");
                                            let ids_up = ordered_all_ids.clone();
                                            let ids_dn = ordered_all_ids.clone();
                                            let is_first = idx == 0;
                                            let is_last = idx + 1 >= total_in_tab;

                                            let move_soal = move |mut ids: Vec<i32>, a: usize, b_idx: usize| {
                                                if a >= ids.len() || b_idx >= ids.len() || a == b_idx {
                                                    return;
                                                }
                                                ids.swap(a, b_idx);
                                                let csrf = ctx.csrf_token();
                                                reordering.set(true);
                                                let req = ReorderSoalsRequest { jenis: jns, ordered_ids: ids };
                                                spawn_local(async move {
                                                    let url = format!("/api/v1/cbt/bank/{bid}/reorder-soals");
                                                    match api_post::<_, usize>(&url, &req, csrf.as_deref()).await {
                                                        Ok(res) if res.success => {
                                                            msg.set(Some((true, res.message)));
                                                            reload.update(|n| *n += 1);
                                                        }
                                                        Ok(res) => msg.set(Some((false, res.message))),
                                                        Err(e) => msg.set(Some((false, e))),
                                                    }
                                                    reordering.set(false);
                                                });
                                            };

                                            view! {
                                                <div class={if is_checked { "soal-detail-card selected" } else { "soal-detail-card" }}>
                                                    <div class="soal-detail-head">
                                                        <div style="display:flex; align-items:center; gap:0.6rem; flex-wrap:wrap;">
                                                            <input
                                                                type="checkbox"
                                                                class="soal-select-chk"
                                                                prop:checked=is_checked
                                                                disabled=is_locked
                                                                on:change=move |ev| {
                                                                    let ch = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()).map(|i| i.checked()).unwrap_or(false);
                                                                    checked_ids.update(|set| {
                                                                        if ch { set.insert(sid); } else { set.remove(&sid); }
                                                                    });
                                                                }
                                                            />
                                                            <span class="badge badge-blue" style="font-size:0.8rem;">{format!("Soal No. {no}")}</span>
                                                            {if s.tampilkan == 1 {
                                                                view! { <span class="badge badge-green">"Ditampilkan"</span> }.into_any()
                                                            } else {
                                                                view! { <span class="badge badge-gray">"Cadangan"</span> }.into_any()
                                                            }}
                                                            {if !complete {
                                                                view! { <span class="badge badge-red">"Belum Lengkap"</span> }.into_any()
                                                            } else {
                                                                view! { <span /> }.into_any()
                                                            }}
                                                        </div>
                                                        <div style="display:flex; align-items:center; gap:0.35rem; flex-wrap:wrap;">
                                                            <button
                                                                type="button"
                                                                class="btn btn-sm btn-outline"
                                                                title="Naikkan urutan nomor"
                                                                disabled=is_first || reordering.get()
                                                                on:click=move |_| move_soal(ids_up.clone(), idx, idx.saturating_sub(1))
                                                            >"↑"</button>
                                                            <button
                                                                type="button"
                                                                class="btn btn-sm btn-outline"
                                                                title="Turunkan urutan nomor"
                                                                disabled=is_last || reordering.get()
                                                                on:click=move |_| move_soal(ids_dn.clone(), idx, idx + 1)
                                                            >"↓"</button>
                                                            <A href=edit_href attr:class="btn btn-sm btn-outline">"✎ Edit"</A>
                                                            {move || {
                                                                if confirm_del_id.get() == Some(sid) {
                                                                    view! {
                                                                        <button
                                                                            type="button"
                                                                            class="btn btn-sm btn-danger"
                                                                            on:click=move |_| {
                                                                                let csrf = ctx.csrf_token();
                                                                                confirm_del_id.set(None);
                                                                                spawn_local(async move {
                                                                                    let url = format!("/api/v1/cbt/soal/{sid}");
                                                                                    match api_delete::<()>(&url, csrf.as_deref()).await {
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
                                                                    }.into_any()
                                                                } else {
                                                                    view! {
                                                                        <button
                                                                            type="button"
                                                                            class="btn btn-sm btn-danger"
                                                                            disabled=!can_delete
                                                                            title={if can_delete { "Hapus butir soal" } else { "Terkunci karena bank soal sudah dipakai" }}
                                                                            on:click=move |_| confirm_del_id.set(Some(sid))
                                                                        >"Hapus"</button>
                                                                    }.into_any()
                                                                }
                                                            }}
                                                        </div>
                                                    </div>

                                                    // Isi Pertanyaan Rich HTML
                                                    <div class="soal-detail-body">
                                                        <div class="soal-body" inner_html=normalize_soal_html(&s.soal)></div>
                                                        {render_soal_options_and_key(&s, bank_opsi)}
                                                    </div>
                                                </div>
                                            }
                                        }).collect_view()}
                                    </div>
                                }.into_any()
                            }}
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}

fn render_soal_options_and_key(s: &SoalItem, bank_opsi: i32) -> AnyView {
    match s.jenis {
        1 => {
            let max_o = bank_opsi.clamp(2, 5) as usize;
            let ans = s.jawaban.trim().to_ascii_uppercase();
            let opts = [
                ("A", &s.opsi_a),
                ("B", &s.opsi_b),
                ("C", &s.opsi_c),
                ("D", &s.opsi_d),
                ("E", &s.opsi_e),
            ];
            view! {
                <div class="detail-pg-list">
                    {opts.into_iter().take(max_o).map(|(lbl, raw)| {
                        let is_key = ans == lbl;
                        view! {
                            <div class={if is_key { "detail-pg-item is-key" } else { "detail-pg-item" }}>
                                <span class="detail-pg-letter">{lbl}</span>
                                <div class="soal-body" style="flex:1;" inner_html=normalize_soal_html(raw)></div>
                                {is_key.then(|| view! { <span class="badge badge-green">"✓ Kunci"</span> })}
                            </div>
                        }
                    }).collect_view()}
                </div>
                <div class="detail-key-bar">
                    <strong>"Kunci Jawaban: "</strong>
                    <span class="badge badge-green">{if ans.is_empty() { "-".to_string() } else { ans }}</span>
                </div>
            }
            .into_any()
        }
        2 => {
            let opts = parse_pg_kompleks_opsi(&s.opsi_a);
            let keys = parse_pg_kompleks_jawaban(&s.jawaban);
            let key_labels: Vec<String> = keys.iter().map(|k| k.to_ascii_uppercase()).collect();
            view! {
                <div class="detail-pg-list">
                    {opts.into_iter().map(|(k, html)| {
                        let is_key = keys.contains(&k);
                        let lbl = k.to_ascii_uppercase();
                        view! {
                            <div class={if is_key { "detail-pg-item is-key" } else { "detail-pg-item" }}>
                                <span class="detail-pg-letter">{lbl}</span>
                                <div class="soal-body" style="flex:1;" inner_html=normalize_soal_html(&html)></div>
                                {is_key.then(|| view! { <span class="badge badge-green">"✓ Benar"</span> })}
                            </div>
                        }
                    }).collect_view()}
                </div>
                <div class="detail-key-bar">
                    <strong>"Kunci Jawaban PG Kompleks: "</strong>
                    <span class="badge badge-green">{if key_labels.is_empty() { "-".into() } else { key_labels.join(", ") }}</span>
                </div>
            }
            .into_any()
        }
        3 => {
            let parsed = parse_jodohkan(&s.jawaban);
            let header_cols: Vec<String> = parsed
                .matrix
                .first()
                .map(|r| r.iter().skip(1).cloned().collect())
                .unwrap_or_default();
            let body_rows: Vec<Vec<String>> = parsed.matrix.into_iter().skip(1).collect();
            view! {
                <div class="table-wrap" style="margin-top:0.75rem;">
                    <table class="tbl jodoh-preview-tbl">
                        <thead>
                            <tr>
                                <th>"Pernyataan / Baris"</th>
                                {header_cols.into_iter().map(|ch| view! {
                                    <th><div class="soal-body" inner_html=normalize_soal_html(&ch)></div></th>
                                }).collect_view()}
                            </tr>
                        </thead>
                        <tbody>
                            {body_rows.into_iter().map(|row| {
                                let rlabel = row.first().cloned().unwrap_or_default();
                                let cells: Vec<String> = row.into_iter().skip(1).collect();
                                view! {
                                    <tr>
                                        <td><div class="soal-body" inner_html=normalize_soal_html(&rlabel)></div></td>
                                        {cells.into_iter().map(|c| {
                                            let matched = c.trim() == "1";
                                            view! {
                                                <td style="text-align:center;">
                                                    {if matched {
                                                        view! { <span class="badge badge-green">"✓"</span> }.into_any()
                                                    } else {
                                                        view! { <span style="color:#cbd5e1;">"–"</span> }.into_any()
                                                    }}
                                                </td>
                                            }
                                        }).collect_view()}
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
            }
            .into_any()
        }
        4 => {
            view! {
                <div class="detail-key-bar">
                    <strong>"Kunci Jawaban Singkat: "</strong>
                    <span class="badge badge-green" style="font-size:0.86rem; padding:0.3rem 0.7rem;">
                        {if s.jawaban.trim().is_empty() { "-".to_string() } else { s.jawaban.trim().to_string() }}
                    </span>
                </div>
            }
            .into_any()
        }
        _ => {
            let ans_html = normalize_soal_html(&s.jawaban);
            view! {
                <div class="detail-essai-key">
                    <div class="detail-essai-key-lbl">"Kunci Jawaban / Pedoman Penskoran Essai"</div>
                    {if ans_html.is_empty() {
                        view! { <span style="color:var(--muted);">"Belum ada pedoman jawaban."</span> }.into_any()
                    } else {
                        view! { <div class="soal-body" inner_html=ans_html></div> }.into_any()
                    }}
                </div>
            }
            .into_any()
        }
    }
}

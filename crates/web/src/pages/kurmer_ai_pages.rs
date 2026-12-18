use crate::api::{api_delete, api_get, api_post, api_post_empty, api_put};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::kurmer_ai::{
    AiBankDraftsPayload, AiQuestionDraftItem, AiTpDraftItem, ApproveDraftResult,
    BatchSaveTpRequest, BatchSaveTpResult, GenerateAiQuestionsRequest, GenerateAiTpRequest,
    RekapTpPayload, SaveTpKurmerRequest, SyncPagePayload, SyncRequest, SyncRunResult,
    TpKurmerPayload, TujuanPembelajaranItem, UpdateAiDraftRequest,
};
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

fn jenis_badge_label(jenis: i32, sub_tipe: Option<&str>) -> &'static str {
    match (jenis, sub_tipe) {
        (1, _) => "Pilihan Ganda",
        (2, _) => "PG Kompleks",
        (3, Some("benar_salah")) => "Benar / Salah Majemuk",
        (3, _) => "Menjodohkan",
        (4, _) => "Isian Singkat",
        (5, _) => "Esai / Uraian",
        _ => "Soal",
    }
}

fn unwrap_outer_p(raw: &str) -> String {
    let t = raw.trim();
    if let Some(rest) = t.strip_prefix("<p>") {
        if let Some(inner) = rest.strip_suffix("</p>") {
            if !inner.contains("<p>") {
                return inner.trim().to_string();
            }
        }
    }
    t.to_string()
}

fn strip_leading_opt_prefix(raw: &str) -> String {
    let cleaned = unwrap_outer_p(raw);
    let t = cleaned.trim();
    let b = t.as_bytes();
    if b.len() >= 3
        && b[0].is_ascii_alphabetic()
        && matches!(b[1], b'.' | b')' | b':')
        && b[2].is_ascii_whitespace()
    {
        let letter = (b[0] as char).to_ascii_uppercase();
        if matches!(letter, 'A'..='J') {
            return t[2..].trim_start().to_string();
        }
    }
    cleaned
}

fn format_draft_kunci(jenis: i32, raw: &str) -> String {
    let t = raw.trim();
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
                for (idx, row) in rows.iter().skip(1).enumerate() {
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
                        lines.push(format!("{}. {} → {}", idx + 1, label, ans));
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

// =========================================================================
// 1. MASTER TUJUAN PEMBELAJARAN (TP) KURIKULUM MERDEKA (/kurmertp)
// =========================================================================

#[derive(Clone, Copy)]
struct BatchTpRowSignals {
    uid: usize,
    selected: RwSignal<bool>,
    kode_tp: RwSignal<String>,
    deskripsi_tp: RwSignal<String>,
    kktp_min: RwSignal<String>,
    alasan_singkat: RwSignal<String>,
}

#[component]
pub fn KurmerTpPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<TpKurmerPayload>::None);
    let filter_mapel = RwSignal::new(0i32);
    let filter_level = RwSignal::new(String::new());
    let reload = RwSignal::new(0u32);
    let loading = RwSignal::new(true);
    let msg = RwSignal::new(Option::<(bool, String)>::None);

    // Modal 1: Tambah / Edit 1 TP (+ AI assist inline)
    let show_modal = RwSignal::new(false);
    let edit_id = RwSignal::new(Option::<i32>::None);
    let f_mapel = RwSignal::new(0i32);
    let f_level = RwSignal::new("10".to_string());
    let f_fase = RwSignal::new("E".to_string());
    let f_kode = RwSignal::new(String::new());
    let f_desc = RwSignal::new(String::new());
    let f_kktp = RwSignal::new("75".to_string());
    let f_ai_topic = RwSignal::new(String::new());
    let f_ai_busy = RwSignal::new(false);
    let f_ai_note = RwSignal::new(Option::<(bool, String)>::None);
    let saving = RwSignal::new(false);

    // Modal 2: Generate Paket TP 1 Semester (AI -> Review/Edit Guru -> Simpan Terpilih)
    let show_batch_modal = RwSignal::new(false);
    let b_mapel = RwSignal::new(0i32);
    let b_level = RwSignal::new("10".to_string());
    let b_fase = RwSignal::new("E".to_string());
    let b_count = RwSignal::new("4".to_string());
    let b_cp = RwSignal::new(String::new());
    let b_generating = RwSignal::new(false);
    let b_saving = RwSignal::new(false);
    let b_msg = RwSignal::new(Option::<(bool, String)>::None);
    let b_drafts = RwSignal::new(Vec::<BatchTpRowSignals>::new());
    let b_uid_seq = RwSignal::new(1usize);

    Effect::new(move |_| {
        let _ = reload.get();
        let mf = filter_mapel.get();
        let lf = filter_level.get();
        loading.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/kurmer/tp?id_mapel={mf}&level_kelas={lf}");
            match api_get::<TpKurmerPayload>(&url).await {
                Ok(res) if res.success => payload.set(res.data),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
            loading.set(false);
        });
    });

    let resolve_default_mapel = move || {
        let cur = filter_mapel.get_untracked();
        if cur > 0 {
            cur
        } else {
            payload
                .get_untracked()
                .and_then(|p| (p.mapel_list.len() == 1).then(|| p.mapel_list[0].id_mapel))
                .unwrap_or(0)
        }
    };

    let open_add = move |_| {
        edit_id.set(None);
        f_mapel.set(resolve_default_mapel());
        f_level.set("10".into());
        f_fase.set("E".into());
        f_kode.set(String::new());
        f_desc.set(String::new());
        f_kktp.set("75".into());
        f_ai_topic.set(String::new());
        f_ai_note.set(None);
        show_modal.set(true);
    };

    let open_batch_ai = move |_| {
        b_mapel.set(resolve_default_mapel());
        let lf = filter_level.get_untracked();
        if !lf.is_empty() {
            b_fase.set(if lf == "10" { "E".into() } else { "F".into() });
            b_level.set(lf);
        } else {
            b_level.set("10".into());
            b_fase.set("E".into());
        }
        b_count.set("4".into());
        b_cp.set(String::new());
        b_msg.set(None);
        b_drafts.set(vec![]);
        show_batch_modal.set(true);
    };

    let open_edit = move |item: TujuanPembelajaranItem| {
        edit_id.set(Some(item.id_tp_kurmer));
        f_mapel.set(item.id_mapel);
        f_level.set(item.level_kelas);
        f_fase.set(item.fase);
        f_kode.set(item.kode_tp);
        f_desc.set(item.deskripsi_tp);
        f_kktp.set(format!("{:.0}", item.kktp_min));
        f_ai_topic.set(String::new());
        f_ai_note.set(None);
        show_modal.set(true);
    };

    let on_ai_assist_one = move |_| {
        let mid = f_mapel.get_untracked();
        if mid <= 0 {
            f_ai_note.set(Some((false, "Pilih Mata Pelajaran terlebih dahulu.".into())));
            return;
        }
        let req = GenerateAiTpRequest {
            id_mapel: mid,
            level_kelas: f_level.get_untracked(),
            fase: f_fase.get_untracked(),
            topik_atau_cp: f_ai_topic.get_untracked(),
            jumlah_tp: 1,
        };
        let csrf = ctx.csrf_token();
        f_ai_busy.set(true);
        f_ai_note.set(None);
        spawn_local(async move {
            match api_post::<_, Vec<AiTpDraftItem>>(
                "/api/v1/kurmer/tp/ai-generate",
                &req,
                csrf.as_deref(),
            )
            .await
            {
                Ok(res) if res.success => {
                    if let Some(first) = res.data.and_then(|v| v.into_iter().next()) {
                        if f_kode.get_untracked().trim().is_empty() {
                            f_kode.set(first.kode_tp);
                        }
                        f_desc.set(first.deskripsi_tp);
                        f_kktp.set(format!("{:.0}", first.kktp_min));
                        let note = if first.alasan_singkat.trim().is_empty() {
                            "Draf TP dari AI sudah diisi ke form. Silakan periksa/edit lalu klik Simpan TP.".to_string()
                        } else {
                            format!("Draf AI siap ditinjau ({}). Periksa/edit lalu klik Simpan TP.", first.alasan_singkat)
                        };
                        f_ai_note.set(Some((true, note)));
                    } else {
                        f_ai_note.set(Some((false, "AI tidak mengembalikan draf TP.".into())));
                    }
                }
                Ok(res) => f_ai_note.set(Some((false, res.message))),
                Err(e) => f_ai_note.set(Some((false, e))),
            }
            f_ai_busy.set(false);
        });
    };

    let on_generate_batch_tp = move |_| {
        let mid = b_mapel.get_untracked();
        if mid <= 0 {
            b_msg.set(Some((false, "Pilih Mata Pelajaran terlebih dahulu.".into())));
            return;
        }
        let cnt = b_count.get_untracked().parse::<u8>().unwrap_or(4).clamp(2, 12);
        let req = GenerateAiTpRequest {
            id_mapel: mid,
            level_kelas: b_level.get_untracked(),
            fase: b_fase.get_untracked(),
            topik_atau_cp: b_cp.get_untracked(),
            jumlah_tp: cnt,
        };
        let csrf = ctx.csrf_token();
        b_generating.set(true);
        b_msg.set(None);
        spawn_local(async move {
            match api_post::<_, Vec<AiTpDraftItem>>(
                "/api/v1/kurmer/tp/ai-generate",
                &req,
                csrf.as_deref(),
            )
            .await
            {
                Ok(res) if res.success => {
                    let list = res.data.unwrap_or_default();
                    let mut rows = Vec::with_capacity(list.len());
                    for item in list {
                        let uid = b_uid_seq.get_untracked();
                        b_uid_seq.set(uid + 1);
                        rows.push(BatchTpRowSignals {
                            uid,
                            selected: RwSignal::new(true),
                            kode_tp: RwSignal::new(item.kode_tp),
                            deskripsi_tp: RwSignal::new(item.deskripsi_tp),
                            kktp_min: RwSignal::new(format!("{:.0}", item.kktp_min)),
                            alasan_singkat: RwSignal::new(item.alasan_singkat),
                        });
                    }
                    let n = rows.len();
                    b_drafts.set(rows);
                    b_msg.set(Some((
                        true,
                        format!("{n} draf TP berhasil disusun AI. Periksa, edit, atau batalkan centang sebelum menekan Simpan TP Terpilih."),
                    )));
                }
                Ok(res) => b_msg.set(Some((false, res.message))),
                Err(e) => b_msg.set(Some((false, e))),
            }
            b_generating.set(false);
        });
    };

    let on_save_batch_tp = move |_| {
        let mid = b_mapel.get_untracked();
        let lvl = b_level.get_untracked();
        let fs = b_fase.get_untracked();
        let items: Vec<SaveTpKurmerRequest> = b_drafts
            .get_untracked()
            .into_iter()
            .filter(|r| r.selected.get_untracked())
            .map(|r| SaveTpKurmerRequest {
                id_tp_kurmer: None,
                id_mapel: mid,
                level_kelas: lvl.clone(),
                fase: fs.clone(),
                kode_tp: r.kode_tp.get_untracked(),
                deskripsi_tp: r.deskripsi_tp.get_untracked(),
                kktp_min: Some(r.kktp_min.get_untracked().parse().unwrap_or(75.0)),
                aktif: Some(true),
            })
            .collect();
        if items.is_empty() {
            b_msg.set(Some((false, "Centang minimal 1 draf TP yang ingin disimpan.".into())));
            return;
        }
        let csrf = ctx.csrf_token();
        b_saving.set(true);
        b_msg.set(None);
        spawn_local(async move {
            let req = BatchSaveTpRequest { items };
            match api_post::<_, BatchSaveTpResult>(
                "/api/v1/kurmer/tp/batch",
                &req,
                csrf.as_deref(),
            )
            .await
            {
                Ok(res) => {
                    if res.success {
                        msg.set(Some((true, res.message)));
                        show_batch_modal.set(false);
                        b_drafts.set(vec![]);
                        reload.update(|n| *n += 1);
                    } else {
                        b_msg.set(Some((false, res.message)));
                    }
                }
                Err(e) => b_msg.set(Some((false, e))),
            }
            b_saving.set(false);
        });
    };

    let on_save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let req = SaveTpKurmerRequest {
            id_tp_kurmer: edit_id.get_untracked(),
            id_mapel: f_mapel.get_untracked(),
            level_kelas: f_level.get_untracked(),
            fase: f_fase.get_untracked(),
            kode_tp: f_kode.get_untracked(),
            deskripsi_tp: f_desc.get_untracked(),
            kktp_min: Some(f_kktp.get_untracked().parse().unwrap_or(75.0)),
            aktif: Some(true),
        };
        let csrf = ctx.csrf_token();
        saving.set(true);
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/kurmer/tp", &req, csrf.as_deref()).await {
                Ok(res) => {
                    msg.set(Some((res.success, res.message)));
                    if res.success {
                        show_modal.set(false);
                        reload.update(|n| *n += 1);
                    }
                }
                Err(e) => msg.set(Some((false, e))),
            }
            saving.set(false);
        });
    };

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>"Tujuan Pembelajaran (TP) Kurikulum Merdeka"</span>
                <div class="aksi-row">
                    <button
                        type="button"
                        class="btn btn-sm btn-outline"
                        style="background:#fff; color:#4f46e5; border-color:#c7d2fe;"
                        on:click=open_batch_ai
                    >
                        "✨ Generate Paket TP (AI)"
                    </button>
                    <button type="button" class="btn btn-sm btn-success" on:click=open_add>"+ Tambah TP"</button>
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

                <div class="toolbar">
                    <div style="min-width:240px;">
                        <SearchSelect
                            options=Signal::derive(move || {
                                if let Some(p) = payload.get() {
                                    if p.mapel_list.len() == 1 {
                                        let m = &p.mapel_list[0];
                                        return vec![SelectOption::new(
                                            "0",
                                            format!("{} ({})", m.nama_mapel, m.kode),
                                        )];
                                    }
                                    let mut opts = vec![SelectOption::new("0", "Semua Mata Pelajaran")];
                                    opts.extend(p.mapel_list.into_iter().map(|m| {
                                        SelectOption::new(m.id_mapel.to_string(), format!("{} ({})", m.nama_mapel, m.kode))
                                    }));
                                    return opts;
                                }
                                vec![SelectOption::new("0", "Semua Mata Pelajaran")]
                            })
                            value=Signal::derive(move || filter_mapel.get().to_string())
                            on_change=Callback::new(move |v: String| filter_mapel.set(v.parse().unwrap_or(0)))
                            placeholder="Semua Mata Pelajaran"
                            search_placeholder="Cari mata pelajaran..."
                        />
                    </div>
                    <div style="min-width:160px;">
                        <SearchSelect
                            options=Signal::derive(|| vec![
                                SelectOption::new("", "Semua Tingkat"),
                                SelectOption::new("10", "Kelas 10 (Fase E)"),
                                SelectOption::new("11", "Kelas 11 (Fase F)"),
                                SelectOption::new("12", "Kelas 12 (Fase F)"),
                            ])
                            value=Signal::derive(move || filter_level.get())
                            on_change=Callback::new(move |v: String| filter_level.set(v))
                            placeholder="Semua Tingkat"
                        />
                    </div>
                    {move || loading.get().then(|| view! { <span style="font-size:0.82rem; color:var(--muted);">"Memuat data TP..."</span> })}
                </div>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th>"Kode TP"</th>
                                <th>"Mata Pelajaran"</th>
                                <th>"Tingkat / Fase"</th>
                                <th>"Deskripsi Tujuan Pembelajaran"</th>
                                <th>"KKTP Min"</th>
                                <th>"Soal"</th>
                                <th>"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || {
                                let p_opt = payload.get();
                                let no_mapel = p_opt.as_ref().map(|p| p.mapel_list.is_empty()).unwrap_or(false);
                                let list = p_opt.map(|p| p.tp_list).unwrap_or_default();
                                if list.is_empty() {
                                    let empty_msg = if no_mapel {
                                        "Belum ada mata pelajaran yang ditugaskan kepada akun guru Anda pada Jabatan Guru periode aktif. Hubungi Admin untuk mengatur Mapel Diampu."
                                    } else {
                                        "Belum ada Tujuan Pembelajaran untuk mata pelajaran Anda pada periode ini. Klik '+ Tambah TP' untuk mulai memetakan asesmen Kurikulum Merdeka."
                                    };
                                    return view! {
                                        <tr><td colspan="7" style="text-align:center; color:var(--muted);">
                                            {empty_msg}
                                        </td></tr>
                                    }.into_any();
                                }
                                list.into_iter().map(|item| {
                                    let edit_item = item.clone();
                                    let del_id = item.id_tp_kurmer;
                                    view! {
                                        <tr>
                                            <td><span class="badge badge-blue">{item.kode_tp}</span></td>
                                            <td><strong>{item.nama_mapel}</strong></td>
                                            <td>{format!("Kls {} • Fase {}", item.level_kelas, item.fase)}</td>
                                            <td style="max-width:420px;">{item.deskripsi_tp}</td>
                                            <td>{format!("{:.0}%", item.kktp_min)}</td>
                                            <td><span class="badge badge-gray">{format!("{} soal", item.jumlah_soal)}</span></td>
                                            <td class="td-aksi">
                                                <div class="aksi-row">
                                                    <button type="button" class="btn btn-sm btn-outline" on:click=move |_| open_edit(edit_item.clone())>"Edit"</button>
                                                    <button type="button" class="btn btn-sm btn-danger" on:click=move |_| {
                                                        let csrf = ctx.csrf_token();
                                                        spawn_local(async move {
                                                            match api_delete::<()>(&format!("/api/v1/kurmer/tp/{del_id}"), csrf.as_deref()).await {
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
                                }).collect_view().into_any()
                            }}
                        </tbody>
                    </table>
                </div>
            </div>

            <Show when=move || show_modal.get()>
                <div
                    class="modal-overlay"
                    on:click=move |ev| {
                        if ev.target() == ev.current_target() {
                            show_modal.set(false);
                        }
                    }
                >
                    <div class="modal-box" style="max-width:620px;">
                        <div class="modal-head">
                            <h3>{move || if edit_id.get().is_some() { "Edit Tujuan Pembelajaran" } else { "Tambah Tujuan Pembelajaran" }}</h3>
                            <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                show_modal.set(false);
                            }>"×"</button>
                        </div>
                        <form on:submit=on_save>
                            <div class="modal-body" style="display:grid; gap:0.85rem;">
                                {move || msg.get().and_then(|(ok, m)| (!ok).then(|| view! {
                                    <div class="alert alert-error" style="margin:0; font-size:0.82rem;">{m}</div>
                                }))}
                                <div class="form-group">
                                    <label>"Mata Pelajaran"</label>
                                    <SearchSelect
                                        options=Signal::derive(move || {
                                            let mut opts = vec![SelectOption::new("0", "-- Pilih Mata Pelajaran --")];
                                            if let Some(p) = payload.get() {
                                                opts.extend(p.mapel_list.into_iter().map(|m| {
                                                    SelectOption::new(m.id_mapel.to_string(), format!("{} ({})", m.nama_mapel, m.kode))
                                                }));
                                            }
                                            opts
                                        })
                                        value=Signal::derive(move || f_mapel.get().to_string())
                                        on_change=Callback::new(move |v: String| f_mapel.set(v.parse().unwrap_or(0)))
                                        placeholder="-- Pilih Mata Pelajaran --"
                                        search_placeholder="Cari mapel..."
                                    />
                                </div>
                                <div class="form-grid">
                                    <div class="form-group">
                                        <label>"Tingkat Kelas"</label>
                                        <SearchSelect
                                            options=Signal::derive(|| vec![
                                                SelectOption::new("10", "Kelas 10"),
                                                SelectOption::new("11", "Kelas 11"),
                                                SelectOption::new("12", "Kelas 12"),
                                            ])
                                            value=Signal::derive(move || f_level.get())
                                            on_change=Callback::new(move |v: String| {
                                                if v == "10" { f_fase.set("E".into()); } else { f_fase.set("F".into()); }
                                                f_level.set(v);
                                            })
                                            placeholder="Pilih Tingkat"
                                        />
                                    </div>
                                    <div class="form-group">
                                        <label>"Fase Kurikulum Merdeka"</label>
                                        <SearchSelect
                                            options=Signal::derive(|| vec![
                                                SelectOption::new("E", "Fase E (Kelas X)"),
                                                SelectOption::new("F", "Fase F (Kelas XI–XII)"),
                                                SelectOption::new("D", "Fase D (SMP)"),
                                            ])
                                            value=Signal::derive(move || f_fase.get())
                                            on_change=Callback::new(move |v: String| f_fase.set(v))
                                            placeholder="Pilih Fase"
                                        />
                                    </div>
                                    <div class="form-group">
                                        <label>"Kode TP (mis. BIO.E.1)"</label>
                                        <input class="input" required prop:value=move || f_kode.get() on:input=move |ev| f_kode.set(event_target_value(&ev)) />
                                    </div>
                                    <div class="form-group">
                                        <label>"KKTP Minimum (%)"</label>
                                        <input class="input" type="number" min="0" max="100" step="1" prop:value=move || f_kktp.get() on:input=move |ev| f_kktp.set(event_target_value(&ev)) />
                                    </div>
                                </div>
                                <div style="background:#f5f3ff; border:1px solid #ddd6fe; border-radius:10px; padding:0.75rem; display:grid; gap:0.5rem;">
                                    <div style="font-size:0.8rem; font-weight:600; color:#4338ca;">
                                        "✨ Bantu Susun Kode & Deskripsi TP dengan AI (Format e-Rapor)"
                                    </div>
                                    <div style="display:flex; gap:0.5rem; flex-wrap:wrap; align-items:center;">
                                        <input
                                            class="input"
                                            style="flex:1; min-width:220px; background:#fff;"
                                            placeholder="Topik / materi singkat (mis. Konferensi Asia Afrika — opsional)..."
                                            prop:value=move || f_ai_topic.get()
                                            on:input=move |ev| f_ai_topic.set(event_target_value(&ev))
                                        />
                                        <button
                                            type="button"
                                            class="btn btn-sm btn-primary"
                                            disabled=move || f_ai_busy.get()
                                            on:click=on_ai_assist_one
                                        >
                                            {move || if f_ai_busy.get() { "Menyusun..." } else { "✨ Buat dengan AI" }}
                                        </button>
                                    </div>
                                    {move || f_ai_note.get().map(|(ok, txt)| {
                                        let style = if ok {
                                            "font-size:0.78rem; color:#166534; background:#dcfce7; border-radius:6px; padding:0.4rem 0.6rem;"
                                        } else {
                                            "font-size:0.78rem; color:#991b1b; background:#fee2e2; border-radius:6px; padding:0.4rem 0.6rem;"
                                        };
                                        view! { <div style=style>{txt}</div> }
                                    })}
                                </div>
                                <div class="form-group">
                                    <label>"Deskripsi Tujuan Pembelajaran"</label>
                                    <textarea class="input" rows="4" required placeholder="Contoh: menganalisis dinamika perjuangan diplomasi Indonesia dalam mempertahankan kemerdekaan..." prop:value=move || f_desc.get() on:input=move |ev| f_desc.set(event_target_value(&ev))></textarea>
                                </div>
                            </div>
                            <div class="modal-foot">
                                <button type="button" class="btn btn-outline" on:click=move |ev| {
                                    ev.stop_propagation();
                                    show_modal.set(false);
                                }>"Batal"</button>
                                <button type="submit" class="btn btn-primary" disabled=move || saving.get()>
                                    {move || if saving.get() { "Menyimpan..." } else { "Simpan TP" }}
                                </button>
                            </div>
                        </form>
                    </div>
                </div>
            </Show>

            <Show when=move || show_batch_modal.get()>
                <div
                    class="modal-overlay"
                    on:click=move |ev| {
                        if ev.target() == ev.current_target() {
                            show_batch_modal.set(false);
                        }
                    }
                >
                    <div class="modal-box" style="max-width:860px; max-height:90vh; display:flex; flex-direction:column;">
                        <div class="modal-head">
                            <h3>"✨ Generate Paket Tujuan Pembelajaran 1 Semester (AI)"</h3>
                            <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                show_batch_modal.set(false);
                            }>"×"</button>
                        </div>
                        <div class="modal-body" style="display:grid; gap:0.85rem; overflow-y:auto;">
                            {move || b_msg.get().map(|(ok, m)| {
                                let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                                view! {
                                    <div class=cls style="margin:0; font-size:0.82rem; display:flex; justify-content:space-between; align-items:center;">
                                        <span>{m}</span>
                                        <button type="button" class="btn btn-sm btn-outline" on:click=move |_| b_msg.set(None)>"×"</button>
                                    </div>
                                }
                            })}

                            <div class="form-grid">
                                <div class="form-group">
                                    <label>"Mata Pelajaran"</label>
                                    <SearchSelect
                                        options=Signal::derive(move || {
                                            let mut opts = vec![SelectOption::new("0", "-- Pilih Mata Pelajaran --")];
                                            if let Some(p) = payload.get() {
                                                opts.extend(p.mapel_list.into_iter().map(|m| {
                                                    SelectOption::new(m.id_mapel.to_string(), format!("{} ({})", m.nama_mapel, m.kode))
                                                }));
                                            }
                                            opts
                                        })
                                        value=Signal::derive(move || b_mapel.get().to_string())
                                        on_change=Callback::new(move |v: String| b_mapel.set(v.parse().unwrap_or(0)))
                                        placeholder="-- Pilih Mata Pelajaran --"
                                        search_placeholder="Cari mapel..."
                                    />
                                </div>
                                <div class="form-group">
                                    <label>"Jumlah TP Dihasilkan"</label>
                                    <SearchSelect
                                        options=Signal::derive(|| vec![
                                            SelectOption::new("3", "3 Tujuan Pembelajaran"),
                                            SelectOption::new("4", "4 Tujuan Pembelajaran"),
                                            SelectOption::new("5", "5 Tujuan Pembelajaran"),
                                            SelectOption::new("6", "6 Tujuan Pembelajaran"),
                                            SelectOption::new("8", "8 Tujuan Pembelajaran"),
                                        ])
                                        value=Signal::derive(move || b_count.get())
                                        on_change=Callback::new(move |v: String| b_count.set(v))
                                        placeholder="Pilih Jumlah TP"
                                    />
                                </div>
                                <div class="form-group">
                                    <label>"Tingkat Kelas"</label>
                                    <SearchSelect
                                        options=Signal::derive(|| vec![
                                            SelectOption::new("10", "Kelas 10"),
                                            SelectOption::new("11", "Kelas 11"),
                                            SelectOption::new("12", "Kelas 12"),
                                        ])
                                        value=Signal::derive(move || b_level.get())
                                        on_change=Callback::new(move |v: String| {
                                            if v == "10" { b_fase.set("E".into()); } else { b_fase.set("F".into()); }
                                            b_level.set(v);
                                        })
                                        placeholder="Pilih Tingkat"
                                    />
                                </div>
                                <div class="form-group">
                                    <label>"Fase Kurikulum Merdeka"</label>
                                    <SearchSelect
                                        options=Signal::derive(|| vec![
                                            SelectOption::new("E", "Fase E (Kelas X)"),
                                            SelectOption::new("F", "Fase F (Kelas XI–XII)"),
                                            SelectOption::new("D", "Fase D (SMP)"),
                                        ])
                                        value=Signal::derive(move || b_fase.get())
                                        on_change=Callback::new(move |v: String| b_fase.set(v))
                                        placeholder="Pilih Fase"
                                    />
                                </div>
                            </div>

                            <div class="form-group">
                                <label>"Capaian Pembelajaran (CP) / Daftar Bab & Materi 1 Semester"</label>
                                <textarea
                                    class="input"
                                    rows="3"
                                    placeholder="Tempel teks CP atau daftar materi pokok semester ini (mis. Bab 1 Proklamasi & Pembentukan Negara, Bab 2 Perjuangan Diplomasi, Bab 3 Konferensi Asia Afrika, Bab 4 Demokrasi Liberal & Terpimpin). Boleh dikosongkan agar AI menyusun sesuai kurikulum standar."
                                    prop:value=move || b_cp.get()
                                    on:input=move |ev| b_cp.set(event_target_value(&ev))
                                ></textarea>
                            </div>

                            <div style="display:flex; justify-content:space-between; align-items:center; gap:0.5rem; flex-wrap:wrap;">
                                <span style="font-size:0.78rem; color:var(--muted);">
                                    "Hasil AI bersifat draf — guru wajib meninjau & mengedit sebelum disimpan ke daftar TP aktif."
                                </span>
                                <button
                                    type="button"
                                    class="btn btn-primary"
                                    disabled=move || b_generating.get()
                                    on:click=on_generate_batch_tp
                                >
                                    {move || if b_generating.get() { "AI sedang menyusun paket TP..." } else { "✨ Buat Draf Paket TP dengan AI" }}
                                </button>
                            </div>

                            <Show when=move || !b_drafts.get().is_empty()>
                                <div style="display:grid; gap:0.65rem; border-top:1px solid var(--border); padding-top:0.85rem;">
                                    <div style="font-weight:600; font-size:0.86rem;">
                                        "Pratinjau & Review Draf TP Hasil AI (dapat diedit langsung):"
                                    </div>
                                    <For
                                        each=move || b_drafts.get()
                                        key=|row| row.uid
                                        children=move |row| {
                                            let row_uid = row.uid;
                                            view! {
                                                <div style="border:1px solid #cbd5e1; border-radius:10px; padding:0.75rem; background:#f8fafc; display:grid; gap:0.55rem;">
                                                    <div style="display:flex; gap:0.6rem; align-items:center; flex-wrap:wrap;">
                                                        <label style="display:flex; align-items:center; gap:0.35rem; font-size:0.82rem; font-weight:600; cursor:pointer;">
                                                            <input
                                                                type="checkbox"
                                                                prop:checked=move || row.selected.get()
                                                                on:change=move |ev| row.selected.set(event_target_checked(&ev))
                                                            />
                                                            "Simpan"
                                                        </label>
                                                        <input
                                                            class="input"
                                                            style="width:150px; background:#fff;"
                                                            placeholder="Kode TP"
                                                            prop:value=move || row.kode_tp.get()
                                                            on:input=move |ev| row.kode_tp.set(event_target_value(&ev))
                                                        />
                                                        <div style="display:flex; align-items:center; gap:0.35rem;">
                                                            <span style="font-size:0.78rem; color:var(--muted);">"KKTP:"</span>
                                                            <input
                                                                class="input"
                                                                type="number"
                                                                min="0"
                                                                max="100"
                                                                style="width:76px; background:#fff;"
                                                                prop:value=move || row.kktp_min.get()
                                                                on:input=move |ev| row.kktp_min.set(event_target_value(&ev))
                                                            />
                                                            <span style="font-size:0.78rem; color:var(--muted);">"%"</span>
                                                        </div>
                                                        <button
                                                            type="button"
                                                            class="btn btn-sm btn-danger"
                                                            style="margin-left:auto;"
                                                            on:click=move |_| {
                                                                b_drafts.update(|v| v.retain(|x| x.uid != row_uid));
                                                            }
                                                        >
                                                            "Buang"
                                                        </button>
                                                    </div>
                                                    <textarea
                                                        class="input"
                                                        rows="2"
                                                        style="background:#fff;"
                                                        prop:value=move || row.deskripsi_tp.get()
                                                        on:input=move |ev| row.deskripsi_tp.set(event_target_value(&ev))
                                                    ></textarea>
                                                    {move || {
                                                        let alasan = row.alasan_singkat.get();
                                                        (!alasan.is_empty()).then(|| view! {
                                                            <div style="font-size:0.75rem; color:#475569;">
                                                                {format!("Catatan AI: {alasan}")}
                                                            </div>
                                                        })
                                                    }}
                                                </div>
                                            }
                                        }
                                    />
                                </div>
                            </Show>
                        </div>
                        <div class="modal-foot">
                            <button type="button" class="btn btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                show_batch_modal.set(false);
                            }>"Tutup"</button>
                            <Show when=move || !b_drafts.get().is_empty()>
                                <button
                                    type="button"
                                    class="btn btn-success"
                                    disabled=move || b_saving.get()
                                    on:click=on_save_batch_tp
                                >
                                    {move || {
                                        let sel = b_drafts.get().iter().filter(|r| r.selected.get()).count();
                                        if b_saving.get() {
                                            "Menyimpan...".to_string()
                                        } else {
                                            format!("Simpan TP Terpilih ({sel})")
                                        }
                                    }}
                                </button>
                            </Show>
                        </div>
                    </div>
                </div>
            </Show>
        </div>
    }
}

// =========================================================================
// 2. REKAP CAPAIAN PER TUJUAN PEMBELAJARAN / e-RAPOR (/cbtrekaptp)
// =========================================================================

#[component]
pub fn CbtRekapTpPage() -> impl IntoView {
    let payload = RwSignal::new(Option::<RekapTpPayload>::None);
    let id_jadwal = RwSignal::new(0i32);
    let id_kelas = RwSignal::new(0i32);
    let loading = RwSignal::new(false);
    let msg = RwSignal::new(Option::<String>::None);

    Effect::new(move |_| {
        let j = id_jadwal.get();
        let k = id_kelas.get();
        loading.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/cbt/rekap-tp?id_jadwal={j}&id_kelas={k}");
            match api_get::<RekapTpPayload>(&url).await {
                Ok(res) if res.success => {
                    msg.set(None);
                    payload.set(res.data);
                }
                Ok(res) => msg.set(Some(res.message)),
                Err(e) => msg.set(Some(e)),
            }
            loading.set(false);
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>"Rekap Capaian per Tujuan Pembelajaran (e-Rapor Kurikulum Merdeka)"</span>
                {move || (id_jadwal.get() > 0).then(|| {
                    let href = format!("/api/v1/cbt/rekap-tp/export-xlsx?id_jadwal={}&id_kelas={}", id_jadwal.get(), id_kelas.get());
                    view! {
                        <a href=href target="_blank" class="btn btn-sm btn-success">"⬇ Unduh Excel e-Rapor (.xlsx)"</a>
                    }
                })}
            </div>
            <div class="card-body">
                {move || msg.get().map(|m| view! { <div class="alert alert-error">{m}</div> })}

                <div class="toolbar">
                    <div style="min-width:290px;">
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
                            search_placeholder="Cari jadwal..."
                        />
                    </div>
                    <div style="min-width:210px;">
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
                    {move || loading.get().then(|| view! { <span style="font-size:0.82rem; color:var(--muted);">"Menghitung capaian per TP..."</span> })}
                </div>

                {move || {
                    let Some(p) = payload.get() else { return view! { <div /> }.into_any(); };
                    let unmapped = p.unmapped_soal_count;
                    let tp_cols = p.tp_columns.clone();
                    let rows = p.rows.clone();
                    view! {
                        <div>
                            {(id_jadwal.get() > 0 && unmapped > 0).then(|| view! {
                                <div class="alert alert-error" style="background:#fffbeb; color:#92400e; border-color:#fcd34d;">
                                    {format!("Terdapat {unmapped} butir soal pada bank ujian ini yang belum dipetakan ke Tujuan Pembelajaran (TP). Petakan TP pada halaman Buat/Edit Soal agar seluruh soal masuk rekap e-Rapor.")}
                                </div>
                            })}

                            {(!tp_cols.is_empty()).then(|| view! {
                                <div style="display:grid; grid-template-columns:repeat(auto-fill, minmax(230px, 1fr)); gap:0.75rem; margin-bottom:1rem;">
                                    {tp_cols.iter().map(|c| view! {
                                        <div class="card" style="margin:0; background:#f8fafc; border:1px solid #e2e8f0;">
                                            <div class="card-body" style="padding:0.75rem;">
                                                <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:0.25rem;">
                                                    <span class="badge badge-blue">{c.kode_tp.clone()}</span>
                                                    <strong>{format!("Rata2: {:.1}%", c.rata_rata_kelas)}</strong>
                                                </div>
                                                <div style="font-size:0.78rem; color:#334155; margin-bottom:0.25rem;">{c.deskripsi_tp.clone()}</div>
                                                <div style="font-size:0.72rem; color:var(--muted);">{format!("{} soal • KKTP {:.0}%", c.jumlah_soal, c.kktp_min)}</div>
                                            </div>
                                        </div>
                                    }).collect_view()}
                                </div>
                            })}

                            <div class="table-wrap">
                                <table class="tbl">
                                    <thead>
                                        <tr>
                                            <th>"No"</th>
                                            <th>"Siswa"</th>
                                            <th>"Kelas"</th>
                                            {tp_cols.iter().map(|c| view! { <th>{c.kode_tp.clone()}</th> }).collect_view()}
                                            <th>"Nilai Akhir"</th>
                                            <th>"Draf Deskripsi e-Rapor"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {if rows.is_empty() {
                                            view! {
                                                <tr><td colspan="10" style="text-align:center; color:var(--muted);">
                                                    "Pilih Jadwal Ujian untuk melihat matriks capaian per TP dan draf deskripsi e-Rapor."
                                                </td></tr>
                                            }.into_any()
                                        } else {
                                            rows.into_iter().enumerate().map(|(i, r)| view! {
                                                <tr>
                                                    <td>{i + 1}</td>
                                                    <td>
                                                        <strong>{r.nama}</strong>
                                                        <div style="font-size:0.74rem; color:var(--muted);">{r.nis}</div>
                                                    </td>
                                                    <td><span class="badge badge-blue">{r.nama_kelas}</span></td>
                                                    {r.tp_scores.into_iter().map(|s| {
                                                        let badge_cls = if s.tuntas { "badge badge-green" } else { "badge badge-amber" };
                                                        view! {
                                                            <td>
                                                                <span class=badge_cls>{format!("{:.0}%", s.persentase)}</span>
                                                                <div style="font-size:0.7rem; color:var(--muted);">{format!("{:.1}/{:.1}", s.skor_diperoleh, s.skor_maksimal)}</div>
                                                            </td>
                                                        }
                                                    }).collect_view()}
                                                    <td>
                                                        <strong>{format!("{:.2}", r.skor_total)}</strong>
                                                        {(r.ai_pending_count > 0).then(|| view! {
                                                            <div style="margin-top:2px;"><span class="badge badge-amber">"Esai AI Antre"</span></div>
                                                        })}
                                                        {(r.needs_review_count > 0).then(|| view! {
                                                            <div style="margin-top:2px;"><span class="badge badge-red">{format!("{} Tinjau Guru", r.needs_review_count)}</span></div>
                                                        })}
                                                    </td>
                                                    <td style="font-size:0.78rem; max-width:340px;">{r.deskripsi_erapor}</td>
                                                </tr>
                                            }).collect_view().into_any()
                                        }}
                                    </tbody>
                                </table>
                            </div>
                        </div>
                    }.into_any()
                }}
            </div>
        </div>
    }
}

// =========================================================================
// 3. AI GENERATOR BANK SOAL & STAGING REVIEW PANEL (EMBEDDED IN BANK DETAIL)
// =========================================================================

#[component]
pub fn AiGeneratorDraftPanel(
    id_bank: Memo<i32>,
    on_approved: Callback<()>,
) -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let data = RwSignal::new(Option::<AiBankDraftsPayload>::None);
    let reload = RwSignal::new(0u32);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let generating = RwSignal::new(false);
    let approving_all = RwSignal::new(false);

    // Generator form state
    let sel_tp = RwSignal::new(0i32);
    let level_kog = RwSignal::new("HOTS_C4".to_string());
    let stimulus = RwSignal::new(String::new());
    let jml_pg = RwSignal::new("3".to_string());
    let jml_pgk = RwSignal::new("1".to_string());
    let jml_jod = RwSignal::new("0".to_string());
    let jml_bs = RwSignal::new("1".to_string());
    let jml_isi = RwSignal::new("0".to_string());
    let jml_esa = RwSignal::new("1".to_string());

    // Edit draft modal state
    let editing = RwSignal::new(Option::<AiQuestionDraftItem>::None);
    let e_soal = RwSignal::new(String::new());
    let e_oa = RwSignal::new(String::new());
    let e_ob = RwSignal::new(String::new());
    let e_oc = RwSignal::new(String::new());
    let e_od = RwSignal::new(String::new());
    let e_oe = RwSignal::new(String::new());
    let e_jwb = RwSignal::new(String::new());
    let e_rubrik = RwSignal::new(String::new());
    let e_penj = RwSignal::new(String::new());
    let e_skor = RwSignal::new("2".to_string());
    let e_tp = RwSignal::new(0i32);
    let e_saving = RwSignal::new(false);

    Effect::new(move |_| {
        let bid = id_bank.get();
        let _ = reload.get();
        if bid <= 0 {
            return;
        }
        spawn_local(async move {
            let url = format!("/api/v1/ai/bank/{bid}/drafts");
            match api_get::<AiBankDraftsPayload>(&url).await {
                Ok(res) if res.success => data.set(res.data),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let on_generate = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let bid = id_bank.get_untracked();
        let req = GenerateAiQuestionsRequest {
            id_tp_kurmer: {
                let v = sel_tp.get_untracked();
                if v > 0 { Some(v) } else { None }
            },
            materi_stimulus: stimulus.get_untracked(),
            level_kognitif: level_kog.get_untracked(),
            jml_pg: jml_pg.get_untracked().parse().unwrap_or(0),
            jml_kompleks: jml_pgk.get_untracked().parse().unwrap_or(0),
            jml_jodohkan: jml_jod.get_untracked().parse().unwrap_or(0),
            jml_benar_salah: jml_bs.get_untracked().parse().unwrap_or(0),
            jml_isian: jml_isi.get_untracked().parse().unwrap_or(0),
            jml_esai: jml_esa.get_untracked().parse().unwrap_or(0),
        };
        let csrf = ctx.csrf_token();
        generating.set(true);
        msg.set(None);
        spawn_local(async move {
            let url = format!("/api/v1/ai/bank/{bid}/generate");
            match api_post::<_, Vec<AiQuestionDraftItem>>(&url, &req, csrf.as_deref()).await {
                Ok(res) => {
                    msg.set(Some((res.success, res.message)));
                    if res.success {
                        reload.update(|n| *n += 1);
                    }
                }
                Err(e) => msg.set(Some((false, e))),
            }
            generating.set(false);
        });
    };

    let open_edit_draft = move |d: AiQuestionDraftItem| {
        e_soal.set(d.soal_html.clone());
        e_oa.set(d.opsi_a.clone());
        e_ob.set(d.opsi_b.clone());
        e_oc.set(d.opsi_c.clone());
        e_od.set(d.opsi_d.clone());
        e_oe.set(d.opsi_e.clone());
        e_jwb.set(d.jawaban_json.clone());
        e_rubrik.set(d.rubrik_penilaian.clone().unwrap_or_default());
        e_penj.set(d.penjelasan_kunci.clone().unwrap_or_default());
        e_skor.set(format!("{:.2}", d.saran_skor_maks));
        e_tp.set(d.id_tp_kurmer.unwrap_or(0));
        editing.set(Some(d));
    };

    view! {
        <div class="card" style="background:#f8fafc; border:1px solid #c7d2fe; margin-bottom:1.1rem;">
            <div class="card-header purple" style="flex-wrap:wrap; gap:0.5rem;">
                <div>
                    <strong>"✨ AI Generator Bank Soal (Wajib Review & Persetujuan Guru)"</strong>
                    {move || data.get().map(|d| {
                        let st = d.status;
                        let badge = if st.configured {
                            format!("Provider: {} • Model: {} (Siap)", st.provider.to_uppercase(), st.model_generator)
                        } else {
                            format!("Provider: {} • AI_API_KEY belum diisi di .env", st.provider.to_uppercase())
                        };
                        view! { <div style="font-size:0.76rem; opacity:0.92;">{badge}</div> }
                    })}
                </div>
                <button type="button" class="btn btn-sm btn-outline" style="background:#fff; color:#1e293b;" on:click=move |_| reload.update(|n| *n += 1)>"⟳ Refresh Draft"</button>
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

                <div class="alert alert-ok" style="background:#eff6ff; color:#1e3a8a; border-color:#93c5fd; font-size:0.82rem;">
                    "Keamanan Pedagogis: Seluruh soal yang dihasilkan AI disimpan di ruang tinjau sementara (staging pending_review) dan TIDAK PERNAH langsung masuk ke Bank Soal ujian sebelum Anda memeriksa, mengedit (opsional), dan menekan tombol 'Setujui & Simpan ke Bank Soal'."
                </div>

                <form on:submit=on_generate style="margin-bottom:1.25rem;">
                    <div class="form-grid" style="margin-bottom:0.75rem;">
                        <div class="form-group" style="margin:0;">
                            <label>"Tujuan Pembelajaran (TP Kurikulum Merdeka)"</label>
                            <SearchSelect
                                options=Signal::derive(move || {
                                    let mut opts = vec![SelectOption::new("0", "-- Tanpa TP khusus (opsional) --")];
                                    if let Some(d) = data.get() {
                                        opts.extend(d.tp_options.into_iter().map(|t| {
                                            SelectOption::new(t.id_tp_kurmer.to_string(), format!("{} — {}", t.kode_tp, t.deskripsi_tp))
                                        }));
                                    }
                                    opts
                                })
                                value=Signal::derive(move || sel_tp.get().to_string())
                                on_change=Callback::new(move |v: String| sel_tp.set(v.parse().unwrap_or(0)))
                                placeholder="-- Pilih TP (opsional) --"
                                search_placeholder="Cari kode/deskripsi TP..."
                            />
                        </div>
                        <div class="form-group" style="margin:0;">
                            <label>"Tingkat Kognitif (Taksonomi Bloom)"</label>
                            <SearchSelect
                                options=Signal::derive(|| vec![
                                    SelectOption::new("LOTS_C1", "LOTS C1 — Mengingat"),
                                    SelectOption::new("LOTS_C2", "LOTS C2 — Memahami"),
                                    SelectOption::new("MOTS_C3", "MOTS C3 — Menerapkan"),
                                    SelectOption::new("HOTS_C4", "HOTS C4 — Menganalisis"),
                                    SelectOption::new("HOTS_C5", "HOTS C5 — Mengevaluasi"),
                                    SelectOption::new("HOTS_C6", "HOTS C6 — Mencipta"),
                                ])
                                value=Signal::derive(move || level_kog.get())
                                on_change=Callback::new(move |v: String| level_kog.set(v))
                                placeholder="Pilih Level Kognitif"
                            />
                        </div>
                    </div>

                    <div class="form-group" style="margin-bottom:0.75rem;">
                        <label>"Materi Pokok / Teks Stimulus / Konteks Kasus"</label>
                        <textarea
                            class="input"
                            rows="4"
                            required
                            placeholder="Tempelkan ringkasan materi, teks bacaan stimulus, data tabel/kasus, atau indikator kisi-kisi yang ingin dijadikan soal..."
                            prop:value=move || stimulus.get()
                            on:input=move |ev| stimulus.set(event_target_value(&ev))
                        ></textarea>
                    </div>

                    <div style="display:grid; grid-template-columns:repeat(auto-fit, minmax(120px, 1fr)); gap:0.5rem; align-items:end; margin-bottom:0.75rem;">
                        <div class="form-group" style="margin:0;"><label>"Jml PG"</label><input class="input" type="number" min="0" max="15" prop:value=move || jml_pg.get() on:input=move |ev| jml_pg.set(event_target_value(&ev)) /></div>
                        <div class="form-group" style="margin:0;"><label>"Jml PGK"</label><input class="input" type="number" min="0" max="10" prop:value=move || jml_pgk.get() on:input=move |ev| jml_pgk.set(event_target_value(&ev)) /></div>
                        <div class="form-group" style="margin:0;"><label>"Jml Jodohkan"</label><input class="input" type="number" min="0" max="10" prop:value=move || jml_jod.get() on:input=move |ev| jml_jod.set(event_target_value(&ev)) /></div>
                        <div class="form-group" style="margin:0;"><label>"Jml Benar/Salah"</label><input class="input" type="number" min="0" max="10" prop:value=move || jml_bs.get() on:input=move |ev| jml_bs.set(event_target_value(&ev)) /></div>
                        <div class="form-group" style="margin:0;"><label>"Jml Isian"</label><input class="input" type="number" min="0" max="10" prop:value=move || jml_isi.get() on:input=move |ev| jml_isi.set(event_target_value(&ev)) /></div>
                        <div class="form-group" style="margin:0;"><label>"Jml Esai"</label><input class="input" type="number" min="0" max="10" prop:value=move || jml_esa.get() on:input=move |ev| jml_esa.set(event_target_value(&ev)) /></div>
                        <button type="submit" class="btn btn-primary" disabled=move || generating.get()>
                            {move || if generating.get() { "AI Menyusun Soal..." } else { "✨ Generate Draft AI" }}
                        </button>
                    </div>
                </form>

                // DAFTAR STAGING DRAFT MENUNGGU PERSETUJUAN GURU
                {move || {
                    let drafts = data.get().map(|d| d.drafts).unwrap_or_default();
                    let pending_count = drafts.iter().filter(|d| d.status == "pending_review").count();
                    view! {
                        <div>
                            <div style="display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:0.5rem; margin-bottom:0.65rem; border-top:1px solid #e2e8f0; padding-top:0.85rem;">
                                <strong>{format!("Antrean Review Guru ({pending_count} menunggu persetujuan / {} total)", drafts.len())}</strong>
                                {(pending_count > 0).then(|| view! {
                                    <button
                                        type="button"
                                        class="btn btn-sm btn-success"
                                        disabled=move || approving_all.get()
                                        on:click=move |_| {
                                            let bid = id_bank.get_untracked();
                                            let csrf = ctx.csrf_token();
                                            approving_all.set(true);
                                            spawn_local(async move {
                                                let url = format!("/api/v1/ai/bank/{bid}/drafts/approve-all");
                                                match api_post_empty::<ApproveDraftResult>(&url, csrf.as_deref()).await {
                                                    Ok(res) => {
                                                        msg.set(Some((res.success, res.message)));
                                                        if res.success {
                                                            reload.update(|n| *n += 1);
                                                            on_approved.run(());
                                                        }
                                                    }
                                                    Err(e) => msg.set(Some((false, e))),
                                                }
                                                approving_all.set(false);
                                            });
                                        }
                                    >{move || if approving_all.get() { "Menyetujui..." } else { "✓ Setujui Semua & Simpan ke Bank Soal" }}</button>
                                })}
                            </div>

                            {if drafts.is_empty() {
                                view! { <div style="font-size:0.84rem; color:var(--muted);">"Belum ada draft AI pada bank soal ini."</div> }.into_any()
                            } else {
                                drafts.into_iter().map(|d| {
                                    let is_pending = d.status == "pending_review";
                                    let did = d.id_draft;
                                    let edit_copy = d.clone();
                                    let tipe_lbl = jenis_badge_label(d.jenis, d.sub_tipe.as_deref());
                                    view! {
                                        <div class="card" style="margin-bottom:0.65rem; background:#fff; border:1px solid #e2e8f0;">
                                            <div class="card-body" style="padding:0.85rem;">
                                                <div style="display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:0.4rem; margin-bottom:0.5rem;">
                                                    <div style="display:flex; flex-wrap:wrap; gap:0.35rem; align-items:center;">
                                                        <span class="badge badge-blue">{tipe_lbl}</span>
                                                        <span class="badge badge-gray">{d.level_kognitif.clone()}</span>
                                                        {d.kode_tp.clone().map(|tp| view! { <span class="badge badge-green">{tp}</span> })}
                                                        <span class="badge badge-gray">{format!("Skor Maks: {:.1}", d.saran_skor_maks)}</span>
                                                        {if is_pending {
                                                            view! { <span class="badge badge-amber">"Menunggu Persetujuan Guru"</span> }.into_any()
                                                        } else {
                                                            view! { <span class="badge badge-green">{format!("Disetujui (Soal #{})", d.approved_soal_id.unwrap_or(0))}</span> }.into_any()
                                                        }}
                                                    </div>
                                                    {is_pending.then(|| view! {
                                                        <div class="aksi-row">
                                                            <button type="button" class="btn btn-sm btn-outline" on:click=move |_| open_edit_draft(edit_copy.clone())>"✎ Edit"</button>
                                                            <button type="button" class="btn btn-sm btn-success" on:click=move |_| {
                                                                let csrf = ctx.csrf_token();
                                                                spawn_local(async move {
                                                                    let url = format!("/api/v1/ai/drafts/{did}/approve");
                                                                    match api_post_empty::<ApproveDraftResult>(&url, csrf.as_deref()).await {
                                                                        Ok(res) => {
                                                                            msg.set(Some((res.success, res.message)));
                                                                            if res.success {
                                                                                reload.update(|n| *n += 1);
                                                                                on_approved.run(());
                                                                            }
                                                                        }
                                                                        Err(e) => msg.set(Some((false, e))),
                                                                    }
                                                                });
                                                            }>"✓ Setujui & Simpan"</button>
                                                            <button type="button" class="btn btn-sm btn-danger" on:click=move |_| {
                                                                let csrf = ctx.csrf_token();
                                                                spawn_local(async move {
                                                                    let url = format!("/api/v1/ai/drafts/{did}");
                                                                    match api_delete::<()>(&url, csrf.as_deref()).await {
                                                                        Ok(res) => {
                                                                            msg.set(Some((res.success, res.message)));
                                                                            if res.success { reload.update(|n| *n += 1); }
                                                                        }
                                                                        Err(e) => msg.set(Some((false, e))),
                                                                    }
                                                                });
                                                            }>"Tolak / Hapus"</button>
                                                        </div>
                                                    })}
                                                </div>

                                                <div style="font-size:0.9rem; margin-bottom:0.45rem;" inner_html=d.soal_html.clone()></div>
                                                {(d.jenis == 1).then(|| view! {
                                                    <div style="font-size:0.82rem; display:grid; gap:0.2rem; margin-bottom:0.4rem; padding-left:0.5rem; border-left:3px solid #e2e8f0;">
                                                        {(!d.opsi_a.is_empty()).then(|| view! { <div style="display:flex; gap:0.3rem; align-items:baseline;"><strong>"A."</strong><span inner_html=strip_leading_opt_prefix(&d.opsi_a)></span></div> })}
                                                        {(!d.opsi_b.is_empty()).then(|| view! { <div style="display:flex; gap:0.3rem; align-items:baseline;"><strong>"B."</strong><span inner_html=strip_leading_opt_prefix(&d.opsi_b)></span></div> })}
                                                        {(!d.opsi_c.is_empty()).then(|| view! { <div style="display:flex; gap:0.3rem; align-items:baseline;"><strong>"C."</strong><span inner_html=strip_leading_opt_prefix(&d.opsi_c)></span></div> })}
                                                        {(!d.opsi_d.is_empty()).then(|| view! { <div style="display:flex; gap:0.3rem; align-items:baseline;"><strong>"D."</strong><span inner_html=strip_leading_opt_prefix(&d.opsi_d)></span></div> })}
                                                        {(!d.opsi_e.is_empty()).then(|| view! { <div style="display:flex; gap:0.3rem; align-items:baseline;"><strong>"E."</strong><span inner_html=strip_leading_opt_prefix(&d.opsi_e)></span></div> })}
                                                    </div>
                                                })}
                                                <div style="font-size:0.8rem; color:#0f766e; margin-bottom:0.25rem; white-space:pre-line;">
                                                    <strong>"Kunci: "</strong>
                                                    {if d.jenis == 5 {
                                                        view! { <span inner_html=unwrap_outer_p(&d.jawaban_json)></span> }.into_any()
                                                    } else if d.jenis == 3 {
                                                        let fmt = format_draft_kunci(d.jenis, &d.jawaban_json);
                                                        view! { <div style="margin-top:0.2rem; padding-left:0.5rem; border-left:3px solid #99f6e4;">{fmt}</div> }.into_any()
                                                    } else {
                                                        view! { <span>{format_draft_kunci(d.jenis, &d.jawaban_json)}</span> }.into_any()
                                                    }}
                                                </div>
                                                {d.rubrik_penilaian.clone().map(|rub| view! {
                                                    <div style="font-size:0.8rem; background:#fffbeb; padding:0.45rem 0.6rem; border-radius:6px; margin-bottom:0.25rem;">
                                                        <strong>"Rubrik Penskoran Esai: "</strong><span inner_html=unwrap_outer_p(&rub)></span>
                                                    </div>
                                                })}
                                                {d.penjelasan_kunci.clone().map(|penj| view! {
                                                    <div style="font-size:0.78rem; color:var(--muted);">
                                                        <strong>"Pembahasan: "</strong><span inner_html=unwrap_outer_p(&penj)></span>
                                                    </div>
                                                })}
                                            </div>
                                        </div>
                                    }
                                }).collect_view().into_any()
                            }}
                        </div>
                    }
                }}
            </div>

            // Modal Edit Draft sebelum Disetujui
            <Show when=move || editing.get().is_some()>
                {move || {
                    let Some(ed) = editing.get() else { return view! { <div /> }.into_any(); };
                    let did = ed.id_draft;
                    let jenis = ed.jenis;
                    let lk = ed.level_kognitif.clone();
                    view! {
                        <div
                            class="modal-overlay"
                            on:click=move |ev| {
                                if ev.target() == ev.current_target() {
                                    editing.set(None);
                                }
                            }
                        >
                            <div class="modal-box" style="max-width:740px;">
                                <div class="modal-head">
                                    <h3>{format!("Edit Draft AI #{did} sebelum Disetujui")}</h3>
                                    <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                                        ev.stop_propagation();
                                        editing.set(None);
                                    }>"×"</button>
                                </div>
                                <div class="modal-body" style="max-height:70vh; overflow:auto; display:grid; gap:0.85rem;">
                                    <div class="form-grid">
                                        <div class="form-group">
                                            <label>"Tujuan Pembelajaran (TP)"</label>
                                            <SearchSelect
                                                options=Signal::derive(move || {
                                                    let mut opts = vec![SelectOption::new("0", "-- Tanpa TP --")];
                                                    if let Some(d) = data.get() {
                                                        opts.extend(d.tp_options.into_iter().map(|t| {
                                                            SelectOption::new(t.id_tp_kurmer.to_string(), format!("{} — {}", t.kode_tp, t.deskripsi_tp))
                                                        }));
                                                    }
                                                    opts
                                                })
                                                value=Signal::derive(move || e_tp.get().to_string())
                                                on_change=Callback::new(move |v: String| e_tp.set(v.parse().unwrap_or(0)))
                                                placeholder="-- Pilih TP --"
                                            />
                                        </div>
                                        <div class="form-group">
                                            <label>"Saran Skor Maksimal"</label>
                                            <input class="input" type="number" step="0.5" min="0.5" prop:value=move || e_skor.get() on:input=move |ev| e_skor.set(event_target_value(&ev)) />
                                        </div>
                                    </div>
                                    <div class="form-group">
                                        <label>"Teks Pertanyaan (HTML)"</label>
                                        <textarea class="input" rows="4" prop:value=move || e_soal.get() on:input=move |ev| e_soal.set(event_target_value(&ev))></textarea>
                                    </div>
                                    {(jenis == 1 || jenis == 2).then(|| view! {
                                        <div class="form-grid">
                                            <div class="form-group"><label>{if jenis == 2 { "Opsi PGK (JSON)" } else { "Opsi A" }}</label><input class="input" prop:value=move || e_oa.get() on:input=move |ev| e_oa.set(event_target_value(&ev)) /></div>
                                            {(jenis == 1).then(|| view! {
                                                <>
                                                    <div class="form-group"><label>"Opsi B"</label><input class="input" prop:value=move || e_ob.get() on:input=move |ev| e_ob.set(event_target_value(&ev)) /></div>
                                                    <div class="form-group"><label>"Opsi C"</label><input class="input" prop:value=move || e_oc.get() on:input=move |ev| e_oc.set(event_target_value(&ev)) /></div>
                                                    <div class="form-group"><label>"Opsi D"</label><input class="input" prop:value=move || e_od.get() on:input=move |ev| e_od.set(event_target_value(&ev)) /></div>
                                                    <div class="form-group"><label>"Opsi E"</label><input class="input" prop:value=move || e_oe.get() on:input=move |ev| e_oe.set(event_target_value(&ev)) /></div>
                                                </>
                                            })}
                                        </div>
                                    })}
                                    <div class="form-group">
                                        <label>"Kunci Jawaban (A..E / JSON / Teks)"</label>
                                        <textarea class="input" rows="3" prop:value=move || e_jwb.get() on:input=move |ev| e_jwb.set(event_target_value(&ev))></textarea>
                                    </div>
                                    <div class="form-group">
                                        <label>"Rubrik Penilaian Esai (Digunakan oleh AI Auto-Grading)"</label>
                                        <textarea class="input" rows="3" prop:value=move || e_rubrik.get() on:input=move |ev| e_rubrik.set(event_target_value(&ev))></textarea>
                                    </div>
                                    <div class="form-group">
                                        <label>"Penjelasan Kunci"</label>
                                        <textarea class="input" rows="2" prop:value=move || e_penj.get() on:input=move |ev| e_penj.set(event_target_value(&ev))></textarea>
                                    </div>
                                </div>
                                <div class="modal-foot">
                                    <button type="button" class="btn btn-outline" on:click=move |ev| {
                                        ev.stop_propagation();
                                        editing.set(None);
                                    }>"Batal"</button>
                                    <button
                                        type="button"
                                        class="btn btn-primary"
                                        disabled=move || e_saving.get()
                                        on:click=move |ev| {
                                            ev.stop_propagation();
                                            let csrf = ctx.csrf_token();
                                            let req = UpdateAiDraftRequest {
                                                id_tp_kurmer: {
                                                    let v = e_tp.get_untracked();
                                                    if v > 0 { Some(v) } else { None }
                                                },
                                                level_kognitif: Some(lk.clone()),
                                                soal_html: e_soal.get_untracked(),
                                                opsi_a: e_oa.get_untracked(),
                                                opsi_b: e_ob.get_untracked(),
                                                opsi_c: e_oc.get_untracked(),
                                                opsi_d: e_od.get_untracked(),
                                                opsi_e: e_oe.get_untracked(),
                                                jawaban_json: e_jwb.get_untracked(),
                                                rubrik_penilaian: Some(e_rubrik.get_untracked()),
                                                penjelasan_kunci: Some(e_penj.get_untracked()),
                                                saran_skor_maks: e_skor.get_untracked().parse().unwrap_or(2.0),
                                            };
                                            e_saving.set(true);
                                            spawn_local(async move {
                                                let url = format!("/api/v1/ai/drafts/{did}");
                                                match api_put::<_, ()>(&url, &req, csrf.as_deref()).await {
                                                    Ok(res) => {
                                                        msg.set(Some((res.success, res.message)));
                                                        if res.success {
                                                            editing.set(None);
                                                            reload.update(|n| *n += 1);
                                                        }
                                                    }
                                                    Err(e) => msg.set(Some((false, e))),
                                                }
                                                e_saving.set(false);
                                            });
                                        }
                                    >{move || if e_saving.get() { "Menyimpan..." } else { "Simpan Perubahan Draft" }}</button>
                                </div>
                            </div>
                        </div>
                    }.into_any()
                }}
            </Show>
        </div>
    }
}

// =========================================================================
// 4. SINKRONISASI DATA PUSAT IDEMPOTEN ANTI-DOBEL (/dbsync)
// =========================================================================

#[component]
pub fn DbSyncPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let page_data = RwSignal::new(Option::<SyncPagePayload>::None);
    let reload = RwSignal::new(0u32);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let running = RwSignal::new(false);
    let last_result = RwSignal::new(Option::<SyncRunResult>::None);

    let source_url = RwSignal::new(String::new());
    let mode = RwSignal::new("benlutu_api".to_string());
    let api_token = RwSignal::new(String::new());
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let raw_json = RwSignal::new(String::new());
    let sync_media = RwSignal::new(true);

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            match api_get::<SyncPagePayload>("/api/v1/sync/status").await {
                Ok(res) if res.success => {
                    if let Some(d) = res.data {
                        if source_url.get_untracked().is_empty() {
                            let def = if !d.default_url.trim().is_empty() {
                                d.default_url.clone()
                            } else {
                                "https://server.smanben.sch.id".to_string()
                            };
                            source_url.set(def);
                        }
                        page_data.set(Some(d));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let trigger_sync = move |dry_run: bool| {
        let csrf = ctx.csrf_token();
        let req = SyncRequest {
            source_url: source_url.get_untracked(),
            mode: mode.get_untracked(),
            api_token: {
                let t = api_token.get_untracked();
                if t.trim().is_empty() { None } else { Some(t) }
            },
            username: {
                let u = username.get_untracked();
                if u.trim().is_empty() { None } else { Some(u) }
            },
            password: {
                let p = password.get_untracked();
                if p.is_empty() { None } else { Some(p) }
            },
            entities: vec![], // seluruh entitas dalam urutan topologis FK
            sync_media: sync_media.get_untracked(),
            raw_snapshot_json: {
                let j = raw_json.get_untracked();
                if j.trim().is_empty() { None } else { Some(j) }
            },
        };
        running.set(true);
        msg.set(None);
        spawn_local(async move {
            let endpoint = if dry_run {
                "/api/v1/sync/preview"
            } else {
                "/api/v1/sync/pull"
            };
            match api_post::<_, SyncRunResult>(endpoint, &req, csrf.as_deref()).await {
                Ok(res) => {
                    msg.set(Some((res.success, res.message)));
                    if res.success {
                        last_result.set(res.data);
                        reload.update(|n| *n += 1);
                    }
                }
                Err(e) => msg.set(Some((false, e))),
            }
            running.set(false);
        });
    };

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>"Sinkronisasi Data Pusat (Anti-Dobel & Anti-Error FK)"</span>
                <a href="/api/v1/sync/export" target="_blank" class="btn btn-sm btn-outline" style="background:#fff; color:#0f766e;">
                    "⬇ Ekspor Snapshot Lokal (JSON)"
                </a>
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

                <div class="alert alert-ok" style="background:#f0fdf4; color:#166534; border-color:#86efac; font-size:0.82rem;">
                    "Jaminan Anti-Pendobelan: Setiap data dicocokkan menggunakan tabel peta eksternal (sync_external_map) + kunci alami (NISN/NIS, NIP, kode mapel, bank_kode, (bank, jenis, nomor)) + hash SHA-256. Data identik otomatis dilewati (skip), urutan FK topologis mencegah Error 1062/orphan, dan hasil ujian siswa lokal (cbt_siswa) tidak pernah ditimpa."
                </div>

                <div class="form-grid" style="margin-bottom:0.85rem;">
                    <div class="form-group">
                        <label>"URL Server Pusat"</label>
                        <input class="input" prop:value=move || source_url.get() on:input=move |ev| source_url.set(event_target_value(&ev)) placeholder="https://server.smanben.sch.id" />
                    </div>
                    <div class="form-group">
                        <label>"Mode Penarikan Data"</label>
                        <SearchSelect
                            options=Signal::derive(|| vec![
                                SelectOption::new("benlutu_api", "Benlutu Data Center REST API v1 (Bearer Token — server.smanben.sch.id)"),
                                SelectOption::new("cbt_rust_api", "Antar-Server CBT Rust (X-Sync-Token — /api/v1/sync/export)"),
                                SelectOption::new("legacy_ci3", "Legacy CBT CI3 (Login Admin)"),
                                SelectOption::new("json_snapshot", "Tempel JSON Snapshot (Mode Offline / File)"),
                            ])
                            value=Signal::derive(move || mode.get())
                            on_change=Callback::new(move |v: String| mode.set(v))
                            placeholder="Pilih Mode Sinkronisasi"
                        />
                    </div>
                </div>

                {move || match mode.get().as_str() {
                    "benlutu_api" => view! {
                        <div class="form-group" style="max-width:620px;">
                            <label>"Bearer Token Benlutu Data Center (kosongkan jika memakai SYNC_API_TOKEN dari .env)"</label>
                            <input
                                class="input"
                                type="text"
                                name="benlutu_bearer_token"
                                autocomplete="off"
                                prop:value=move || api_token.get()
                                on:input=move |ev| api_token.set(event_target_value(&ev))
                                placeholder="Tempel Bearer Token dari server.smanben.sch.id/api-management..."
                            />
                            <div style="font-size:0.78rem; color:var(--muted); margin-top:0.3rem;">
                                "Di server.smanben.sch.id/api-management, buat token dengan Preset 'Ringkas (CBT / Lainnya)' (scopes: school:read, academic:read, teachers:read, students:read). Menarik Tahun/Semester, Mapel, Rombel Reguler, Guru Aktif, dan Siswa Aktif tanpa duplikasi."
                            </div>
                        </div>
                    }.into_any(),
                    "cbt_rust_api" => view! {
                        <div class="form-group" style="max-width:540px;">
                            <label>"Token Sinkronisasi Antar-CBT (X-Sync-Token — kosongkan jika memakai SYNC_API_TOKEN dari .env)"</label>
                            <input
                                class="input"
                                type="text"
                                name="cbt_sync_token"
                                autocomplete="off"
                                prop:value=move || api_token.get()
                                on:input=move |ev| api_token.set(event_target_value(&ev))
                                placeholder="Masukkan SYNC_API_TOKEN server CBT pusat..."
                            />
                        </div>
                    }.into_any(),
                    "legacy_ci3" => view! {
                        <div class="form-grid" style="max-width:640px;">
                            <div class="form-group"><label>"Username Admin Server Pusat"</label><input class="input" prop:value=move || username.get() on:input=move |ev| username.set(event_target_value(&ev)) /></div>
                            <div class="form-group"><label>"Password Admin Server Pusat"</label><input class="input" type="password" prop:value=move || password.get() on:input=move |ev| password.set(event_target_value(&ev)) /></div>
                        </div>
                    }.into_any(),
                    _ => view! {
                        <div class="form-group">
                            <label>"Tempel JSON Snapshot (hasil dari /api/v1/sync/export server pusat)"</label>
                            <textarea class="input" rows="6" placeholder="{\"schema_version\":\"1.0\", \"mapel\":[...], ...}" prop:value=move || raw_json.get() on:input=move |ev| raw_json.set(event_target_value(&ev))></textarea>
                        </div>
                    }.into_any(),
                }}

                <div style="display:flex; flex-wrap:wrap; align-items:center; justify-content:space-between; gap:0.75rem; margin:0.85rem 0 1.25rem;">
                    <label style="display:flex; align-items:center; gap:0.45rem; font-size:0.85rem;">
                        <input type="checkbox" prop:checked=move || sync_media.get() on:change=move |ev| sync_media.set(event_target_checked(&ev)) />
                        "Sinkronkan file media gambar/audio soal yang belum ada (/uploads/)"
                    </label>
                    <div class="aksi-row">
                        <button type="button" class="btn btn-outline" disabled=move || running.get() on:click=move |_| trigger_sync(true)>
                            {move || if running.get() { "Memproses..." } else { "🔍 Preview (Dry-Run)" }}
                        </button>
                        <button type="button" class="btn btn-primary" disabled=move || running.get() on:click=move |_| trigger_sync(false)>
                            {move || if running.get() { "Menyinkronkan..." } else { "⬇ Tarik & Sinkronkan Sekarang" }}
                        </button>
                    </div>
                </div>

                // HASIL PREVIEW / COMMIT TERAKHIR
                {move || last_result.get().map(|res| view! {
                    <div class="card" style="background:#f8fafc; border:1px solid #cbd5e1; margin-bottom:1.25rem;">
                        <div class="card-header purple">
                            <span>{if res.is_dry_run { "Hasil Simulasi Dry-Run (Belum Disimpan)" } else { "Hasil Sinkronisasi Tersimpan" }}</span>
                            <span class="badge badge-blue">{format!("+{} Tambah • ~{} Update • ={} Skip • !{} Konflik • {} Media", res.total_inserted, res.total_updated, res.total_skipped, res.total_conflicts, res.media_downloaded)}</span>
                        </div>
                        <div class="card-body">
                            {(!res.warnings.is_empty()).then(|| view! {
                                <div class="alert alert-error" style="background:#fffbeb; color:#92400e; border-color:#fcd34d; font-size:0.8rem;">
                                    {res.warnings.join(" | ")}
                                </div>
                            })}
                            <div class="table-wrap">
                                <table class="tbl">
                                    <thead>
                                        <tr><th>"Entitas"</th><th>"Data Pusat"</th><th>"Tambah"</th><th>"Update"</th><th>"Skip (Identik)"</th><th>"Konflik"</th></tr>
                                    </thead>
                                    <tbody>
                                        {res.entities.into_iter().map(|e| view! {
                                            <tr>
                                                <td><strong>{e.entity}</strong></td>
                                                <td>{e.remote_count}</td>
                                                <td><span class="badge badge-green">{e.inserted}</span></td>
                                                <td><span class="badge badge-blue">{e.updated}</span></td>
                                                <td><span class="badge badge-gray">{e.skipped}</span></td>
                                                <td><span class="badge badge-red">{e.conflicts}</span></td>
                                            </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        </div>
                    </div>
                })}

                // RIWAYAT JOB SINKRONISASI
                <h4 style="margin:0 0 0.5rem;">"Riwayat Sinkronisasi"</h4>
                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr><th>"Waktu"</th><th>"Sumber"</th><th>"Mode"</th><th>"Tipe"</th><th>"Status"</th><th>"Ringkasan"</th></tr>
                        </thead>
                        <tbody>
                            {move || {
                                let logs = page_data.get().map(|d| d.logs).unwrap_or_default();
                                if logs.is_empty() {
                                    return view! { <tr><td colspan="6" style="text-align:center; color:var(--muted);">"Belum ada riwayat sinkronisasi."</td></tr> }.into_any();
                                }
                                logs.into_iter().map(|l| {
                                    let st_cls = match l.status.as_str() {
                                        "done" => "badge badge-green",
                                        "failed" => "badge badge-red",
                                        _ => "badge badge-amber",
                                    };
                                    view! {
                                        <tr>
                                            <td style="font-size:0.8rem;">{l.created_at}</td>
                                            <td style="font-size:0.8rem;">{l.source_url}</td>
                                            <td><span class="badge badge-gray">{l.sync_mode}</span></td>
                                            <td>{if l.is_dry_run { "Dry-Run" } else { "Commit" }}</td>
                                            <td><span class=st_cls>{l.status}</span></td>
                                            <td style="font-size:0.78rem;">
                                                {if let Some(err) = l.error_msg {
                                                    err
                                                } else {
                                                    format!("+{} tambah, ~{} update, ={} skip, {} media", l.inserted_cnt, l.updated_cnt, l.skipped_cnt, l.media_cnt)
                                                }}
                                            </td>
                                        </tr>
                                    }
                                }).collect_view().into_any()
                            }}
                        </tbody>
                    </table>
                </div>
            </div>
        </div>
    }
}

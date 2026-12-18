use crate::api::{api_get, api_post};
use crate::state::AppContext;
use cbt_shared::cbt::{
    ExamConfirmInfo, ExamSessionState, FinishExamRequest, FinishExamResponse,
    LogPelanggaranRequest, LogPelanggaranResponse, QuestionSlotSummary, SaveJawabanRequest,
    SaveJawabanResponse, StartExamRequest, StudentNilaiRow,
};
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_params_map;
use wasm_bindgen_futures::spawn_local;

fn fmt_hms(total: i64) -> String {
    let s = total.max(0);
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

#[component]
pub fn ExamSiswaPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let params = use_params_map();
    let id_jadwal = move || {
        params
            .read()
            .get("id_jadwal")
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(0)
    };

    let confirm_info = RwSignal::new(Option::<ExamConfirmInfo>::None);
    let session_state = RwSignal::new(Option::<ExamSessionState>::None);
    let finish_result = RwSignal::new(Option::<FinishExamResponse>::None);
    let token_input = RwSignal::new(String::new());
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let save_pending = RwSignal::new(false);
    let offline_retry_req = RwSignal::new(Option::<SaveJawabanRequest>::None);
    let confirm_finish_modal = RwSignal::new(false);
    let loading_confirm = RwSignal::new(true);
    let auto_finishing = RwSignal::new(false);
    let pelanggaran_count = RwSignal::new(0i32);
    let last_pelanggaran_ms = RwSignal::new(0.0f64);

    // Local countdown tick updated every 1 second from server-authoritative remaining_seconds
    let remaining_sec = RwSignal::new(0i64);
    let min_finish_sec = RwSignal::new(0i64);
    let text_draft = RwSignal::new(String::new());
    let text_saved_snapshot = RwSignal::new(String::new());
    let kompleks_draft = RwSignal::new(Vec::<String>::new());
    let jodohkan_draft = RwSignal::new(Vec::<Vec<bool>>::new());

    // Load exam confirmation info initially
    Effect::new(move |_| {
        let jid = id_jadwal();
        if jid <= 0 {
            loading_confirm.set(false);
            return;
        }
        loading_confirm.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/exam/confirm/{jid}");
            match api_get::<ExamConfirmInfo>(&url).await {
                Ok(res) if res.success => confirm_info.set(res.data),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
            loading_confirm.set(false);
        });
    });

    // Pelaporan sinyal Anti-Cheat (visibilitychange & window blur) dengan debounce 3 detik.
    // Hanya mencatat & memberi peringatan tenang — TIDAK pernah otomatis menggugurkan peserta!
    let report_anti_cheat = move |detail: &'static str| {
        let Some(st) = session_state.get_untracked() else {
            return;
        };
        if finish_result.get_untracked().is_some() || !(st.anti_cheat_active && st.pelanggaran_enabled) {
            return;
        }
        let now_ms = web_sys::js_sys::Date::now();
        if now_ms - last_pelanggaran_ms.get_untracked() < 3000.0 {
            return;
        }
        last_pelanggaran_ms.set(now_ms);
        let csrf = ctx.csrf_token();
        let req = LogPelanggaranRequest {
            id_jadwal: st.id_jadwal,
            kind: "ringan".to_string(),
            detail: detail.to_string(),
        };
        spawn_local(async move {
            if let Ok(res) = api_post::<_, LogPelanggaranResponse>(
                "/api/v1/exam/pelanggaran",
                &req,
                csrf.as_deref(),
            )
            .await
            {
                if let Some(d) = res.data {
                    pelanggaran_count.set(d.total);
                    msg.set(Some((
                        false,
                        format!(
                            "Peringatan Anti-Cheat: aktivitas perpindahan tab/jendela tercatat ({} kali). Tetap fokus pada layar ujian.",
                            d.total
                        ),
                    )));
                }
            }
        });
    };

    let vis_handle = window_event_listener(leptos::ev::visibilitychange, move |_| {
        if document().hidden() {
            report_anti_cheat("Berpindah tab atau meminimalkan jendela browser");
        }
    });
    let blur_handle = window_event_listener(leptos::ev::blur, move |_| {
        report_anti_cheat("Jendela ujian kehilangan fokus");
    });
    on_cleanup(move || {
        vis_handle.remove();
        blur_handle.remove();
    });

    // Server-authoritative local 1s timer tick when in active exam (+ auto-submit saat 00:00:00)
    if let Ok(timer_handle) = set_interval_with_handle(
        move || {
            if let Some(st) = session_state.get_untracked() {
                if finish_result.get_untracked().is_none() {
                    let mut hit_zero = false;
                    remaining_sec.update(|s| {
                        if *s > 0 {
                            *s -= 1;
                            if *s == 0 {
                                hit_zero = true;
                            }
                        }
                    });
                    min_finish_sec.update(|s| {
                        if *s > 0 {
                            *s -= 1;
                        }
                    });
                    if hit_zero && !auto_finishing.get_untracked() {
                        auto_finishing.set(true);
                        let csrf = ctx.csrf_token();
                        let req = FinishExamRequest {
                            id_jadwal: st.id_jadwal,
                            force_timeout: Some(true),
                        };
                        spawn_local(async move {
                            match api_post::<_, FinishExamResponse>(
                                "/api/v1/exam/finish",
                                &req,
                                csrf.as_deref(),
                            )
                            .await
                            {
                                Ok(res) if res.success => finish_result.set(res.data),
                                Ok(res) => {
                                    msg.set(Some((false, res.message)));
                                    auto_finishing.set(false);
                                }
                                Err(e) => {
                                    msg.set(Some((false, format!("Waktu habis, gagal kumpulkan otomatis: {e}"))));
                                    auto_finishing.set(false);
                                }
                            }
                        });
                    }
                }
            }
        },
        std::time::Duration::from_secs(1),
    ) {
        on_cleanup(move || timer_handle.clear());
    }

    let sync_state_buffers = move |st: &ExamSessionState| {
        remaining_sec.set(st.question.remaining_seconds);
        min_finish_sec.set(st.question.min_finish_remaining_seconds);
        text_draft.set(st.question.jawaban_text.clone());
        text_saved_snapshot.set(st.question.jawaban_text.clone());
        let kom: Vec<String> = st
            .question
            .opsi
            .iter()
            .filter(|o| o.checked)
            .map(|o| o.value.clone())
            .collect();
        kompleks_draft.set(kom);
        let jmat: Vec<Vec<bool>> = st
            .question
            .jodohkan_rows
            .iter()
            .map(|r| r.cells.clone())
            .collect();
        jodohkan_draft.set(jmat);
    };

    let load_question = move |jid: i32, nomor: i32| {
        // Autosave otomatis bila ada perubahan jawaban Isian (4) atau Esai (5) yang belum sempat diklik Simpan
        let pending_text_req = session_state.get_untracked().and_then(|st| {
            let jns = st.question.jenis;
            if jns == 4 || jns == 5 {
                let draft = text_draft.get_untracked();
                if draft != text_saved_snapshot.get_untracked() {
                    text_saved_snapshot.set(draft.clone());
                    return Some(SaveJawabanRequest {
                        id_jadwal: st.id_jadwal,
                        id_soal: st.question.id_soal,
                        jenis: jns,
                        pg_alias: None,
                        kompleks_values: None,
                        jodohkan_cells: None,
                        text_answer: Some(draft),
                    });
                }
            }
            None
        });
        let csrf = ctx.csrf_token();
        spawn_local(async move {
            if let Some(save_req) = pending_text_req {
                let _ = api_post::<_, SaveJawabanResponse>(
                    "/api/v1/exam/save-jawaban",
                    &save_req,
                    csrf.as_deref(),
                )
                .await;
            }
            let url = format!("/api/v1/exam/question/{jid}?nomor={nomor}");
            match api_get::<ExamSessionState>(&url).await {
                Ok(res) if res.success => {
                    if let Some(st) = res.data {
                        sync_state_buffers(&st);
                        session_state.set(Some(st));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    let send_save_jawaban = move |req: SaveJawabanRequest| {
        let csrf = ctx.csrf_token();
        save_pending.set(true);
        offline_retry_req.set(Some(req.clone()));
        let req_clone = req.clone();
        spawn_local(async move {
            match api_post::<_, SaveJawabanResponse>("/api/v1/exam/save-jawaban", &req_clone, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    save_pending.set(false);
                    offline_retry_req.set(None);
                    if let Some(ref txt) = req_clone.text_answer {
                        text_saved_snapshot.set(txt.clone());
                    }
                    if let Some(d) = res.data {
                        remaining_sec.set(d.remaining_seconds);
                        min_finish_sec.set(d.min_finish_remaining_seconds);
                        session_state.update(|st_opt| {
                            if let Some(st) = st_opt {
                                st.question.total_terjawab = d.total_terjawab;
                                // Sinkronkan status opsi PG / Jodohkan secara lokal tanpa race condition load_question
                                if req_clone.jenis == 1 {
                                    if let Some(ref chosen) = req_clone.pg_alias {
                                        for op in &mut st.question.opsi {
                                            op.checked = op.alias.eq_ignore_ascii_case(chosen);
                                        }
                                    }
                                } else if req_clone.jenis == 3 {
                                    if let Some(ref mat) = req_clone.jodohkan_cells {
                                        for (ri, r) in st.question.jodohkan_rows.iter_mut().enumerate() {
                                            if let Some(sel) = mat.get(ri) {
                                                r.cells = sel.clone();
                                            }
                                        }
                                    }
                                }
                                if let Some(slot) = st.slots.iter_mut().find(|s| s.id_soal == req_clone.id_soal) {
                                    slot.answered = d.answered;
                                    slot.badge = d.badge.clone();
                                }
                            }
                        });
                        if d.expired {
                            msg.set(Some((false, "Waktu ujian telah habis! Klik Selesai Ujian untuk mengumpulkan.".into())));
                        }
                    }
                }
                Ok(res) => {
                    save_pending.set(false);
                    msg.set(Some((false, res.message)));
                }
                Err(e) => {
                    save_pending.set(false);
                    msg.set(Some((false, format!("Koneksi autosave terganggu: {e}"))));
                }
            }
        });
    };

    view! {
        {move || msg.get().map(|(ok, m)| {
            let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
            view! { <div class=cls>{m}</div> }
        })}

        {move || offline_retry_req.get().map(|pending_req| view! {
            <div class="alert alert-info" style="display:flex; align-items:center; justify-content:space-between;">
                <span>"Autosave tertunda / gagal terkirim ke server."</span>
                <button class="btn btn-sm btn-primary" on:click=move |_| send_save_jawaban(pending_req.clone())>"Coba Kirim Ulang"</button>
            </div>
        })}

        {move || {
            if let Some(fin) = finish_result.get() {
                return view! {
                    <div class="card">
                        <div class="card-header blue"><span>"Ujian Selesai Dikumpulkan"</span></div>
                        <div class="card-body">
                            <div class="alert alert-ok">
                                <strong>"Terima kasih!"</strong>" Jawaban Anda telah berhasil dikumpulkan pada "{fin.selesai_at}"."
                            </div>
                            {if fin.hasil_tampil {
                                view! {
                                    <div style="margin:1rem 0;">
                                        <h3>{format!("Nilai Sementara: {:.2}", fin.skor_total.unwrap_or(0.0))}</h3>
                                        <p style="color:var(--muted);">
                                            {format!("PG Benar: {} / {}", fin.pg_benar.unwrap_or(0), fin.total_pg.unwrap_or(0))}
                                        </p>
                                    </div>
                                }.into_any()
                            } else {
                                view! {
                                    <p style="color:var(--muted); margin:1rem 0;">"Hasil nilai belum dipublikasikan oleh guru / panitia."</p>
                                }.into_any()
                            }}
                            <A href="/dashboard" attr:class="btn btn-primary">"Kembali ke Beranda"</A>
                        </div>
                    </div>
                }.into_any();
            }

            if let Some(st) = session_state.get() {
                let q = st.question.clone();
                let jid = st.id_jadwal;
                let slots = st.slots.clone();
                let anti_cheat = st.anti_cheat_active && st.pelanggaran_enabled;

                return view! {
                    <div class="card">
                        <div class="card-header" style="flex-wrap:wrap;">
                            <div>
                                <span class="badge badge-blue" style="margin-right:0.5rem;">{st.kode_jenis}</span>
                                <strong>{st.nama_mapel}</strong>
                                <span style="font-size:0.8rem; color:var(--muted); margin-left:0.5rem;">{format!("({})", st.bank_kode)}</span>
                            </div>
                            <div style="display:flex; align-items:center; gap:0.75rem;">
                                {anti_cheat.then(|| view! {
                                    <span class="badge badge-amber" title="Pengawasan Anti-Cheat Aktif">
                                        {move || {
                                            let cnt = pelanggaran_count.get();
                                            if cnt > 0 {
                                                format!("Anti-Cheat Aktif ({cnt} catatan)")
                                            } else {
                                                "Anti-Cheat Aktif".to_string()
                                            }
                                        }}
                                    </span>
                                })}
                                <span class="badge badge-green">{move || format!("Terjawab: {}/{}", q.total_terjawab, q.total_soal)}</span>
                                <span class="badge badge-red" style="font-size:0.9rem; padding:0.3rem 0.75rem;">
                                    {move || format!("Sisa Waktu: {}", fmt_hms(remaining_sec.get()))}
                                </span>
                            </div>
                        </div>
                    </div>

                    <div class="exam-grid">
                        <div class="card">
                            <div class="card-header">
                                <span>{format!("Soal Nomor {} dari {}", q.nomor_tampil, q.total_soal)}</span>
                                <span style="font-size:0.78rem; color:var(--muted);">
                                    {move || if save_pending.get() { "Menyimpan..." } else { "Tersimpan otomatis" }}
                                </span>
                            </div>
                            <div class="card-body">
                                <div class="soal-body" inner_html=q.soal_html.clone()></div>

                                <div style="margin-top:1.25rem;">
                                    {match q.jenis {
                                        1 => {
                                            let id_soal = q.id_soal;
                                            view! {
                                                <div style="display:flex; flex-direction:column; gap:0.6rem;">
                                                    {q.opsi.into_iter().map(|op| {
                                                        let alias = op.alias.clone();
                                                        let checked = op.checked;
                                                        view! {
                                                            <label class=if checked { "opsi-card selected" } else { "opsi-card" } on:click=move |_| {
                                                                send_save_jawaban(SaveJawabanRequest {
                                                                    id_jadwal: jid,
                                                                    id_soal,
                                                                    jenis: 1,
                                                                    pg_alias: Some(alias.clone()),
                                                                    kompleks_values: None,
                                                                    jodohkan_cells: None,
                                                                    text_answer: None,
                                                                });
                                                            }>
                                                                <span class="opsi-badge">{op.alias.clone()}</span>
                                                                <div class="opsi-html" inner_html=op.html></div>
                                                            </label>
                                                        }
                                                    }).collect_view()}
                                                </div>
                                            }.into_any()
                                        }
                                        2 => {
                                            let id_soal = q.id_soal;
                                            let max_pick = q.kompleks_max.max(1);
                                            view! {
                                                <div>
                                                    <p style="font-size:0.8rem; color:var(--muted); margin-bottom:0.65rem;">
                                                        {format!("Pilih maksimal {} jawaban benar:", q.kompleks_max)}
                                                    </p>
                                                    <div style="display:flex; flex-direction:column; gap:0.55rem;">
                                                        {q.opsi.into_iter().map(|op| {
                                                            let val = op.value.clone();
                                                            let val_chk = op.value.clone();
                                                            view! {
                                                                <label class="opsi-card">
                                                                    <input
                                                                        type="checkbox"
                                                                        prop:checked=move || kompleks_draft.get().contains(&val_chk)
                                                                        on:change=move |ev| {
                                                                            let is_chk = event_target_checked(&ev);
                                                                            kompleks_draft.update(|vec| {
                                                                                if is_chk {
                                                                                    if !vec.contains(&val) && vec.len() < max_pick {
                                                                                        vec.push(val.clone());
                                                                                    }
                                                                                } else {
                                                                                    vec.retain(|x| x != &val);
                                                                                }
                                                                            });
                                                                            send_save_jawaban(SaveJawabanRequest {
                                                                                id_jadwal: jid,
                                                                                id_soal,
                                                                                jenis: 2,
                                                                                pg_alias: None,
                                                                                kompleks_values: Some(kompleks_draft.get()),
                                                                                jodohkan_cells: None,
                                                                                text_answer: None,
                                                                            });
                                                                        }
                                                                    />
                                                                    <div class="opsi-html" inner_html=op.html></div>
                                                                </label>
                                                            }
                                                        }).collect_view()}
                                                    </div>
                                                </div>
                                            }.into_any()
                                        }
                                        3 => {
                                            let id_soal = q.id_soal;
                                            let headers = q.jodohkan_headers.clone();
                                            view! {
                                                <div class="table-wrap">
                                                    <table class="tbl">
                                                        <thead>
                                                            <tr>
                                                                <th>"Pernyataan"</th>
                                                                {headers.into_iter().map(|h| view! { <th inner_html=h></th> }).collect_view()}
                                                            </tr>
                                                        </thead>
                                                        <tbody>
                                                            {q.jodohkan_rows.into_iter().enumerate().map(|(ri, row)| {
                                                                view! {
                                                                    <tr>
                                                                        <td inner_html=row.prompt_html></td>
                                                                        {row.cells.into_iter().enumerate().map(|(ci, _init_chk)| {
                                                                            view! {
                                                                                <td style="text-align:center;">
                                                                                    <input
                                                                                        type="checkbox"
                                                                                        prop:checked=move || {
                                                                                            jodohkan_draft
                                                                                                .get()
                                                                                                .get(ri)
                                                                                                .and_then(|r| r.get(ci))
                                                                                                .copied()
                                                                                                .unwrap_or(false)
                                                                                        }
                                                                                        on:change=move |ev| {
                                                                                            let chk = event_target_checked(&ev);
                                                                                            jodohkan_draft.update(|mat| {
                                                                                                if let Some(r) = mat.get_mut(ri) {
                                                                                                    if let Some(c) = r.get_mut(ci) {
                                                                                                        *c = chk;
                                                                                                    }
                                                                                                }
                                                                                            });
                                                                                            send_save_jawaban(SaveJawabanRequest {
                                                                                                id_jadwal: jid,
                                                                                                id_soal,
                                                                                                jenis: 3,
                                                                                                pg_alias: None,
                                                                                                kompleks_values: None,
                                                                                                jodohkan_cells: Some(jodohkan_draft.get()),
                                                                                                text_answer: None,
                                                                                            });
                                                                                        }
                                                                                    />
                                                                                </td>
                                                                            }
                                                                        }).collect_view()}
                                                                    </tr>
                                                                }
                                                            }).collect_view()}
                                                        </tbody>
                                                    </table>
                                                </div>
                                            }.into_any()
                                        }
                                        4 => {
                                            let id_soal = q.id_soal;
                                            view! {
                                                <div style="display:flex; gap:0.5rem; max-width:460px;">
                                                    <input
                                                        class="input"
                                                        placeholder="Ketik jawaban singkat Anda..."
                                                        prop:value=move || text_draft.get()
                                                        on:input=move |ev| text_draft.set(event_target_value(&ev))
                                                    />
                                                    <button class="btn btn-primary" on:click=move |_| {
                                                        send_save_jawaban(SaveJawabanRequest {
                                                            id_jadwal: jid,
                                                            id_soal,
                                                            jenis: 4,
                                                            pg_alias: None,
                                                            kompleks_values: None,
                                                            jodohkan_cells: None,
                                                            text_answer: Some(text_draft.get()),
                                                        });
                                                    }>"Simpan"</button>
                                                </div>
                                            }.into_any()
                                        }
                                        _ => {
                                            let id_soal = q.id_soal;
                                            view! {
                                                <div>
                                                    <textarea
                                                        class="input"
                                                        rows="5"
                                                        placeholder="Tulis jawaban esai / uraian Anda..."
                                                        prop:value=move || text_draft.get()
                                                        on:input=move |ev| text_draft.set(event_target_value(&ev))
                                                    />
                                                    <button class="btn btn-primary" style="margin-top:0.6rem;" on:click=move |_| {
                                                        send_save_jawaban(SaveJawabanRequest {
                                                            id_jadwal: jid,
                                                            id_soal,
                                                            jenis: 5,
                                                            pg_alias: None,
                                                            kompleks_values: None,
                                                            jodohkan_cells: None,
                                                            text_answer: Some(text_draft.get()),
                                                        });
                                                    }>"Simpan Jawaban Esai"</button>
                                                </div>
                                            }.into_any()
                                        }
                                    }}
                                </div>

                                <div style="display:flex; justify-content:space-between; margin-top:1.5rem; padding-top:1rem; border-top:1px solid var(--border); flex-wrap:wrap; gap:0.5rem;">
                                    <button
                                        class="btn btn-outline"
                                        disabled=q.nomor_tampil <= 1
                                        on:click=move |_| load_question(jid, q.nomor_tampil - 1)
                                    >"← Sebelumnya"</button>

                                    <div style="display:flex; gap:0.5rem;">
                                        {(q.nomor_tampil < q.total_soal as i32).then(|| view! {
                                            <button class="btn btn-primary" on:click=move |_| load_question(jid, q.nomor_tampil + 1)>
                                                "Berikutnya →"
                                            </button>
                                        })}
                                        <button
                                            class="btn btn-success"
                                            disabled={move || min_finish_sec.get() > 0 && remaining_sec.get() > 0}
                                            on:click=move |_| confirm_finish_modal.set(true)
                                        >
                                            {move || {
                                                let m = min_finish_sec.get();
                                                if m > 0 && remaining_sec.get() > 0 {
                                                    format!("Selesai (Tunggu {})", fmt_hms(m))
                                                } else {
                                                    "Selesai Ujian".into()
                                                }
                                            }}
                                        </button>
                                    </div>
                                </div>

                                <Show when=move || confirm_finish_modal.get()>
                                    <div class="alert alert-info" style="margin-top:1rem; display:flex; align-items:center; justify-content:space-between; flex-wrap:wrap; gap:0.75rem;">
                                        <span><strong>"Konfirmasi:"</strong>" Yakin ingin menyelesaikan dan mengumpulkan ujian sekarang?"</span>
                                        <div style="display:flex; gap:0.45rem;">
                                            <button class="btn btn-sm btn-outline" on:click=move |_| confirm_finish_modal.set(false)>"Batal"</button>
                                            <button class="btn btn-sm btn-danger" on:click=move |_| {
                                                let csrf = ctx.csrf_token();
                                                let force = remaining_sec.get() <= 0;
                                                let req = FinishExamRequest { id_jadwal: jid, force_timeout: Some(force) };
                                                spawn_local(async move {
                                                    match api_post::<_, FinishExamResponse>("/api/v1/exam/finish", &req, csrf.as_deref()).await {
                                                        Ok(res) if res.success => finish_result.set(res.data),
                                                        Ok(res) => msg.set(Some((false, res.message))),
                                                        Err(e) => msg.set(Some((false, e))),
                                                    }
                                                });
                                            }>"Ya, Kumpulkan Sekarang"</button>
                                        </div>
                                    </div>
                                </Show>
                            </div>
                        </div>

                        <div class="card">
                            <div class="card-header"><span>"Navigasi Soal"</span></div>
                            <div class="card-body">
                                <div class="nav-soal-grid">
                                    {slots.into_iter().map(|s: QuestionSlotSummary| {
                                        let no = s.nomor_tampil;
                                        let is_cur = no == q.nomor_tampil;
                                        let cls = match (is_cur, s.answered) {
                                            (true, _) => "soal-num-btn current",
                                            (false, true) => "soal-num-btn answered",
                                            (false, false) => "soal-num-btn",
                                        };
                                        view! {
                                            <button class=cls on:click=move |_| load_question(jid, no)>
                                                <span>{no}</span>
                                                {(!s.badge.is_empty()).then(|| view! {
                                                    <span class="soal-num-badge">{s.badge}</span>
                                                })}
                                            </button>
                                        }
                                    }).collect_view()}
                                </div>
                            </div>
                        </div>
                    </div>
                }.into_any();
            }

            // Pre-Exam Confirmation Screen
            if let Some(info) = confirm_info.get() {
                let jid = info.id_jadwal;
                let req_tok = info.token_required;
                let pengawas = if info.pengawas_names.is_empty() { "-".to_string() } else { info.pengawas_names.join(", ") };
                return view! {
                    <div class="card">
                        <div class="card-header blue"><span>"Konfirmasi Data Peserta Ujian"</span></div>
                        <div class="card-body">
                            {(!info.boleh_mulai).then(|| view! {
                                <div class="alert alert-error">{info.alasan_ditolak.clone().unwrap_or_default()}</div>
                            })}
                            {info.perlu_reset_izin.then(|| view! {
                                <div class="alert alert-error">"Sesi Anda terkunci karena perbedaan perangkat. Minta Pengawas melakukan Reset Izin terlebih dahulu."</div>
                            })}

                            <div class="table-wrap" style="margin-bottom:1.15rem;">
                                <table class="tbl">
                                    <tbody>
                                        <tr><th style="width:210px;">"Mata Pelajaran"</th><td><strong>{info.nama_mapel}</strong>" ("{info.bank_kode}")"</td></tr>
                                        <tr><th>"Jenis / Guru"</th><td>{format!("{} — {}", info.nama_jenis, info.nama_guru)}</td></tr>
                                        <tr><th>"Kelas / No. Peserta"</th><td>{format!("{} • {}", info.nama_kelas, info.nomor_peserta)}</td></tr>
                                        <tr><th>"Ruang / Sesi"</th><td>{format!("{} / {}", info.nama_ruang, info.nama_sesi)}</td></tr>
                                        <tr><th>"Pengawas"</th><td>{pengawas}</td></tr>
                                        <tr><th>"Durasi / Jumlah Soal"</th><td>{format!("{} menit • {} butir soal", info.durasi_ujian, info.total_soal)}</td></tr>
                                    </tbody>
                                </table>
                            </div>

                            {(req_tok && !info.sudah_mulai && info.boleh_mulai).then(|| view! {
                                <div class="form-group" style="max-width:300px;">
                                    <label>"Token Ujian (minta ke Pengawas)"</label>
                                    <input class="input" placeholder="6 karakter token" prop:value=move || token_input.get() on:input=move |ev| token_input.set(event_target_value(&ev)) />
                                </div>
                            })}

                            <div style="display:flex; gap:0.6rem;">
                                <button
                                    class="btn btn-primary"
                                    disabled=!info.boleh_mulai || info.perlu_reset_izin
                                    on:click=move |_| {
                                        let csrf = ctx.csrf_token();
                                        let req = StartExamRequest {
                                            id_jadwal: jid,
                                            token: (!token_input.get().trim().is_empty()).then(|| token_input.get()),
                                        };
                                        spawn_local(async move {
                                            match api_post::<_, ExamSessionState>("/api/v1/exam/start", &req, csrf.as_deref()).await {
                                                Ok(res) if res.success => {
                                                    if let Some(st) = res.data {
                                                        sync_state_buffers(&st);
                                                        session_state.set(Some(st));
                                                    }
                                                }
                                                Ok(res) => msg.set(Some((false, res.message))),
                                                Err(e) => msg.set(Some((false, e))),
                                            }
                                        });
                                    }
                                >
                                    {if info.sudah_mulai { "Lanjutkan Ujian" } else { "Mulai Kerjakan Ujian" }}
                                </button>
                                <A href="/dashboard" attr:class="btn btn-outline">"Kembali"</A>
                            </div>
                        </div>
                    </div>
                }.into_any();
            }

            if loading_confirm.get() {
                view! { <div class="card"><div class="card-body">"Memuat konfirmasi ujian..."</div></div> }.into_any()
            } else {
                view! {
                    <div class="card">
                        <div class="card-body">
                            <p style="color:var(--muted); margin-bottom:0.85rem;">"Data konfirmasi ujian tidak tersedia."</p>
                            <A href="/dashboard" attr:class="btn btn-outline">"Kembali ke Beranda"</A>
                        </div>
                    </div>
                }.into_any()
            }
        }}
    }
}

#[component]
pub fn StudentNilaiPage() -> impl IntoView {
    let rows = RwSignal::new(Vec::<StudentNilaiRow>::new());
    let msg = RwSignal::new(Option::<String>::None);

    Effect::new(move |_| {
        spawn_local(async move {
            match api_get::<Vec<StudentNilaiRow>>("/api/v1/exam/nilai").await {
                Ok(res) if res.success => rows.set(res.data.unwrap_or_default()),
                Ok(res) => msg.set(Some(res.message)),
                Err(e) => msg.set(Some(e)),
            }
        });
    });

    view! {
        <div class="card">
            <div class="card-header blue"><span>"Nilai Hasil Ujian Saya"</span></div>
            <div class="card-body">
                {move || msg.get().map(|m| view! { <div class="alert alert-error">{m}</div> })}
                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th>"Jenis"</th>
                                <th>"Mata Pelajaran"</th>
                                <th>"Kode Bank"</th>
                                <th>"Selesai"</th>
                                <th>"Durasi"</th>
                                <th>"Nilai"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || {
                                let list = rows.get();
                                if list.is_empty() {
                                    view! { <tr><td colspan="6" style="text-align:center; color:var(--muted);">"Belum ada ujian yang diselesaikan."</td></tr> }.into_any()
                                } else {
                                    list.into_iter().map(|n| view! {
                                        <tr>
                                            <td><span class="badge badge-blue">{n.kode_jenis}</span></td>
                                            <td><strong>{n.nama_mapel}</strong></td>
                                            <td>{n.bank_kode}</td>
                                            <td>{n.selesai}</td>
                                            <td>{n.lama_ujian}</td>
                                            <td>
                                                {if n.hasil_tampil {
                                                    view! { <span class="badge badge-green" style="font-size:0.86rem;">{format!("{:.2}", n.skor_total.unwrap_or(0.0))}</span> }.into_any()
                                                } else {
                                                    view! { <span class="badge badge-gray">"Belum Dipublikasikan"</span> }.into_any()
                                                }}
                                            </td>
                                        </tr>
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

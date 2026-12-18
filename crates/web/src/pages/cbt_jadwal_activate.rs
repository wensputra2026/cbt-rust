use crate::api::{api_get, api_post, api_post_empty};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::cbt::{
    AktivasiPayload, AktivasiPesertaRow, BulkActivateRequest, JadwalPayload, SaveJadwalRequest,
};
use cbt_shared::master::BulkIdsRequest;
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

fn today_ymd() -> String {
    let d = web_sys::js_sys::Date::new_0();
    format!(
        "{:04}-{:02}-{:02}",
        d.get_full_year(),
        d.get_month() + 1,
        d.get_date()
    )
}

#[component]
pub fn CbtJadwalPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<JadwalPayload>::None);
    let show_form = RwSignal::new(false);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);
    let confirm_del_id = RwSignal::new(Option::<i32>::None);

    // Form fields
    let edit_id = RwSignal::new(Option::<i32>::None);
    let id_bank = RwSignal::new(0i32);
    let id_jenis = RwSignal::new(0i32);
    let init_today = today_ymd();
    let tgl_mulai = RwSignal::new(init_today.clone());
    let tgl_selesai = RwSignal::new(init_today);
    let durasi = RwSignal::new(90i32);
    let jam_ke = RwSignal::new(1i32);
    let jarak = RwSignal::new(10i32);
    let acak_soal = RwSignal::new(true);
    let acak_opsi = RwSignal::new(true);
    let token = RwSignal::new(true);
    let hasil_tampil = RwSignal::new(true);
    let reset_login = RwSignal::new(false);
    let pelanggaran = RwSignal::new(true);
    let status = RwSignal::new(true);

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            match api_get::<JadwalPayload>("/api/v1/cbt/jadwal").await {
                Ok(res) if res.success => payload.set(res.data),
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let on_save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let csrf = ctx.csrf_token();
        let req = SaveJadwalRequest {
            id_jadwal: edit_id.get(),
            id_bank: id_bank.get(),
            id_jenis: id_jenis.get(),
            tgl_mulai: tgl_mulai.get(),
            tgl_selesai: tgl_selesai.get(),
            durasi_ujian: durasi.get(),
            jam_ke: Some(jam_ke.get()),
            jarak: Some(jarak.get()),
            acak_soal: acak_soal.get(),
            acak_opsi: acak_opsi.get(),
            hasil_tampil: hasil_tampil.get(),
            token: token.get(),
            status: status.get(),
            ulang: false,
            reset_login: reset_login.get(),
            pelanggaran: pelanggaran.get(),
        };
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/cbt/jadwal", &req, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    msg.set(Some((true, res.message)));
                    edit_id.set(None);
                    show_form.set(false);
                    reload.update(|n| *n += 1);
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    view! {
        <div class="card">
            <div class="card-header blue">
                <span>"Jadwal Ujian CBT"</span>
                <button class="btn btn-sm btn-primary" on:click=move |_| {
                    let will_open = !show_form.get_untracked();
                    if will_open {
                        let td = today_ymd();
                        edit_id.set(None);
                        id_bank.set(0);
                        id_jenis.set(0);
                        tgl_mulai.set(td.clone());
                        tgl_selesai.set(td);
                        durasi.set(90);
                        jam_ke.set(1);
                        jarak.set(10);
                        acak_soal.set(true);
                        acak_opsi.set(true);
                        token.set(true);
                        hasil_tampil.set(true);
                        reset_login.set(false);
                        pelanggaran.set(true);
                        status.set(true);
                    }
                    show_form.set(will_open);
                }>{move || if show_form.get() { "Tutup Form" } else { "+ Tambah Jadwal" }}</button>
            </div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <Show when=move || show_form.get()>
                    {move || payload.get().map(|p| view! {
                        <div class="card" style="background:#f8fafc;">
                            <div class="card-header">{move || if edit_id.get().is_some() { "Edit Jadwal Ujian" } else { "Buat Jadwal Ujian Baru" }}</div>
                            <div class="card-body">
                                <form on:submit=on_save>
                                    <div class="form-grid">
                                        <div class="form-group">
                                            <label>"Bank Soal"</label>
                                            <SearchSelect
                                                options=Signal::derive(move || {
                                                    let mut opts = vec![SelectOption::new("0", "-- Pilih Bank Soal --")];
                                                    for b in &p.bank_options {
                                                        let st = if b.status_soal == 1 { "Siap" } else { "Draft" };
                                                        opts.push(SelectOption::new(
                                                            b.id_bank.to_string(),
                                                            format!("{} ({}) — {} [{}]", b.bank_kode, b.nama_mapel, b.bank_level, st),
                                                        ));
                                                    }
                                                    opts
                                                })
                                                value=Signal::derive(move || id_bank.get().to_string())
                                                on_change=Callback::new(move |v: String| id_bank.set(v.parse().unwrap_or(0)))
                                                placeholder="-- Pilih Bank Soal --"
                                                search_placeholder="Cari kode bank / mapel..."
                                            />
                                        </div>
                                        <div class="form-group">
                                            <label>"Jenis Ujian"</label>
                                            <SearchSelect
                                                options=Signal::derive(move || {
                                                    let mut opts = vec![SelectOption::new("0", "-- Pilih Jenis --")];
                                                    for j in &p.jenis_list {
                                                        opts.push(SelectOption::new(
                                                            j.id_jenis.to_string(),
                                                            format!("{} ({})", j.nama_jenis, j.kode_jenis),
                                                        ));
                                                    }
                                                    opts
                                                })
                                                value=Signal::derive(move || id_jenis.get().to_string())
                                                on_change=Callback::new(move |v: String| id_jenis.set(v.parse().unwrap_or(0)))
                                                placeholder="-- Pilih Jenis --"
                                                search_placeholder="Cari jenis ujian..."
                                            />
                                        </div>
                                        <div class="form-group"><label>"Tanggal Mulai"</label><input class="input" type="date" prop:value=move || tgl_mulai.get() on:input=move |ev| tgl_mulai.set(event_target_value(&ev)) required /></div>
                                        <div class="form-group"><label>"Tanggal Selesai"</label><input class="input" type="date" prop:value=move || tgl_selesai.get() on:input=move |ev| tgl_selesai.set(event_target_value(&ev)) required /></div>
                                        <div class="form-group"><label>"Durasi Ujian (Menit)"</label><input class="input" type="number" prop:value=move || durasi.get().to_string() on:input=move |ev| durasi.set(event_target_value(&ev).parse().unwrap_or(90)) required /></div>
                                        <div class="form-group"><label>"Min. Selesai (Menit)"</label><input class="input" type="number" prop:value=move || jarak.get().to_string() on:input=move |ev| jarak.set(event_target_value(&ev).parse().unwrap_or(0)) /></div>
                                    </div>
                                    <div class="toolbar" style="margin-top:0.4rem;">
                                        <label style="font-size:0.82rem; display:flex; gap:0.3rem; align-items:center;"><input type="checkbox" prop:checked=move || acak_soal.get() on:change=move |ev| acak_soal.set(event_target_checked(&ev)) />"Acak Soal"</label>
                                        <label style="font-size:0.82rem; display:flex; gap:0.3rem; align-items:center;"><input type="checkbox" prop:checked=move || acak_opsi.get() on:change=move |ev| acak_opsi.set(event_target_checked(&ev)) />"Acak Opsi"</label>
                                        <label style="font-size:0.82rem; display:flex; gap:0.3rem; align-items:center;"><input type="checkbox" prop:checked=move || token.get() on:change=move |ev| token.set(event_target_checked(&ev)) />"Wajib Token"</label>
                                        <label style="font-size:0.82rem; display:flex; gap:0.3rem; align-items:center;"><input type="checkbox" prop:checked=move || hasil_tampil.get() on:change=move |ev| hasil_tampil.set(event_target_checked(&ev)) />"Tampilkan Hasil"</label>
                                        <label style="font-size:0.82rem; display:flex; gap:0.3rem; align-items:center;"><input type="checkbox" prop:checked=move || reset_login.get() on:change=move |ev| reset_login.set(event_target_checked(&ev)) />"Kunci Sesi / Reset Izin"</label>
                                        <label style="font-size:0.82rem; display:flex; gap:0.3rem; align-items:center;"><input type="checkbox" prop:checked=move || pelanggaran.get() on:change=move |ev| pelanggaran.set(event_target_checked(&ev)) />"Audit Anti-Cheat"</label>
                                        <label style="font-size:0.82rem; display:flex; gap:0.3rem; align-items:center;"><input type="checkbox" prop:checked=move || status.get() on:change=move |ev| status.set(event_target_checked(&ev)) />"Aktifkan Sekarang"</label>
                                    </div>
                                    <div style="display:flex; gap:0.5rem;">
                                        <button class="btn btn-primary" type="submit">"Simpan Jadwal"</button>
                                        <button class="btn btn-outline" type="button" on:click=move |_| show_form.set(false)>"Batal"</button>
                                    </div>
                                </form>
                            </div>
                        </div>
                    })}
                </Show>

                {move || {
                    let Some(p) = payload.get() else {
                        return view! { <p>"Memuat jadwal ujian..."</p> }.into_any();
                    };
                    view! {
                        <div class="table-wrap">
                            <table class="tbl">
                                <thead>
                                    <tr>
                                        <th>"Bank & Mapel"</th>
                                        <th>"Jenis & Kelas"</th>
                                        <th>"Pelaksanaan"</th>
                                        <th>"Opsi Keamanan"</th>
                                        <th style="width:92px; text-align:center;">"Peserta"</th>
                                        <th style="width:110px; text-align:center;">"Status"</th>
                                        <th class="th-aksi" style="width:170px;">"Aksi"</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {p.jadwals.into_iter().map(|j| {
                                        let j_edit = j.clone();
                                        let jid = j.id_jadwal;
                                        let kls = if j.kelas_names.is_empty() { format!("Lv {}", j.bank_level) } else { j.kelas_names.join(", ") };
                                        view! {
                                            <tr>
                                                <td>
                                                    <strong>{j.bank_kode}</strong>
                                                    <div style="font-size:0.76rem; color:var(--muted);">{j.nama_mapel}</div>
                                                </td>
                                                <td>
                                                    <span class="badge badge-blue">{j.kode_jenis}</span>
                                                    <div style="font-size:0.74rem; color:var(--muted); margin-top:2px;">{kls}</div>
                                                </td>
                                                <td style="white-space:nowrap;">
                                                    <div>{format!("{} s/d {}", j.tgl_mulai, j.tgl_selesai)}</div>
                                                    <div style="font-size:0.74rem; color:var(--muted);">{format!("{} mnt • Jam ke-{}", j.durasi_ujian, j.jam_ke)}</div>
                                                </td>
                                                <td>
                                                    <div class="pill-list">
                                                        {j.token.then(|| view! { <span class="badge badge-amber">"Token"</span> })}
                                                        {j.acak_soal.then(|| view! { <span class="badge badge-gray">"Acak Soal"</span> })}
                                                        {j.reset_login.then(|| view! { <span class="badge badge-red">"Reset Izin"</span> })}
                                                        {j.pelanggaran.then(|| view! { <span class="badge badge-blue">"Anti-Cheat"</span> })}
                                                    </div>
                                                </td>
                                                <td style="text-align:center;"><span class="badge badge-green">{j.jumlah_peserta}</span></td>
                                                <td style="text-align:center;">
                                                    <button
                                                        type="button"
                                                        class=if j.status { "btn aksi-btn btn-success" } else { "btn aksi-btn btn-outline" }
                                                        style="min-width:82px;"
                                                        on:click=move |_| {
                                                            let csrf = ctx.csrf_token();
                                                            spawn_local(async move {
                                                                let url = format!("/api/v1/cbt/jadwal/{jid}/toggle");
                                                                if let Ok(res) = api_post_empty::<bool>(&url, csrf.as_deref()).await {
                                                                    msg.set(Some((res.success, res.message)));
                                                                    reload.update(|n| *n += 1);
                                                                }
                                                            });
                                                        }
                                                    >
                                                        {if j.status { "Aktif" } else { "Nonaktif" }}
                                                    </button>
                                                </td>
                                                <td class="td-aksi">
                                                    <div class="aksi-row">
                                                        {move || {
                                                            if confirm_del_id.get() == Some(jid) {
                                                                view! {
                                                                    <button
                                                                        type="button"
                                                                        class="btn aksi-btn btn-danger"
                                                                        on:click=move |_| {
                                                                            let csrf = ctx.csrf_token();
                                                                            confirm_del_id.set(None);
                                                                            let body = BulkIdsRequest { ids: vec![jid] };
                                                                            spawn_local(async move {
                                                                                match api_post::<_, u64>("/api/v1/cbt/jadwal/bulk-delete", &body, csrf.as_deref()).await {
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
                                                                        class="btn aksi-btn btn-outline"
                                                                        on:click=move |_| confirm_del_id.set(None)
                                                                    >"Batal"</button>
                                                                }.into_any()
                                                            } else {
                                                                let je = j_edit.clone();
                                                                view! {
                                                                    <button
                                                                        type="button"
                                                                        class="btn aksi-btn btn-outline"
                                                                        on:click=move |_| {
                                                                            edit_id.set(Some(je.id_jadwal));
                                                                            id_bank.set(je.id_bank);
                                                                            id_jenis.set(je.id_jenis);
                                                                            tgl_mulai.set(je.tgl_mulai.clone());
                                                                            tgl_selesai.set(je.tgl_selesai.clone());
                                                                            durasi.set(je.durasi_ujian);
                                                                            jam_ke.set(je.jam_ke);
                                                                            jarak.set(je.jarak);
                                                                            acak_soal.set(je.acak_soal);
                                                                            acak_opsi.set(je.acak_opsi);
                                                                            token.set(je.token);
                                                                            hasil_tampil.set(je.hasil_tampil);
                                                                            reset_login.set(je.reset_login);
                                                                            pelanggaran.set(je.pelanggaran);
                                                                            status.set(je.status);
                                                                            show_form.set(true);
                                                                        }
                                                                    >"Edit"</button>
                                                                    <button
                                                                        type="button"
                                                                        class="btn aksi-btn btn-danger"
                                                                        on:click=move |_| confirm_del_id.set(Some(jid))
                                                                    >"Hapus"</button>
                                                                }.into_any()
                                                            }
                                                        }}
                                                    </div>
                                                </td>
                                            </tr>
                                        }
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
pub fn CbtActivatePage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<AktivasiPayload>::None);
    let rows = RwSignal::new(Vec::<AktivasiPesertaRow>::new());
    let id_ruang = RwSignal::new(0i32);
    let id_sesi = RwSignal::new(0i32);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    Effect::new(move |_| {
        let _ = reload.get();
        let r = id_ruang.get();
        let s = id_sesi.get();
        spawn_local(async move {
            let url = format!("/api/v1/cbt/activate?id_ruang={r}&id_sesi={s}");
            match api_get::<AktivasiPayload>(&url).await {
                Ok(res) if res.success => {
                    if let Some(d) = res.data {
                        rows.set(d.siswa_rows.clone());
                        payload.set(Some(d));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let toggle_all = move |active: bool| {
        let uids: Vec<u32> = rows.get().into_iter().map(|r| r.id_user).collect();
        if uids.is_empty() {
            return;
        }
        let csrf = ctx.csrf_token();
        let req = BulkActivateRequest { user_ids: uids, active };
        spawn_local(async move {
            match api_post::<_, u64>("/api/v1/cbt/activate", &req, csrf.as_deref()).await {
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
            <div class="card-header blue"><span>"Aktivasi Akun Peserta Ujian"</span></div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <div class="toolbar">
                    <SearchSelect
                        style="max-width:240px;"
                        options=Signal::derive(move || {
                            let mut opts = vec![SelectOption::new("0", "-- Pilih Ruang --")];
                            if let Some(p) = payload.get() {
                                for r in p.ruang_list {
                                    opts.push(SelectOption::new(r.id_ruang.to_string(), r.nama_ruang));
                                }
                            }
                            opts
                        })
                        value=Signal::derive(move || id_ruang.get().to_string())
                        on_change=Callback::new(move |v: String| id_ruang.set(v.parse().unwrap_or(0)))
                        placeholder="-- Pilih Ruang --"
                        search_placeholder="Cari ruang..."
                    />
                    <SearchSelect
                        style="max-width:220px;"
                        options=Signal::derive(move || {
                            let mut opts = vec![SelectOption::new("0", "-- Pilih Sesi --")];
                            if let Some(p) = payload.get() {
                                for s in p.sesi_list {
                                    opts.push(SelectOption::new(s.id_sesi.to_string(), s.nama_sesi));
                                }
                            }
                            opts
                        })
                        value=Signal::derive(move || id_sesi.get().to_string())
                        on_change=Callback::new(move |v: String| id_sesi.set(v.parse().unwrap_or(0)))
                        placeholder="-- Pilih Sesi --"
                        search_placeholder="Cari sesi..."
                    />
                    <button class="btn btn-success" disabled=move || rows.get().is_empty() on:click=move |_| toggle_all(true)>"Aktifkan Semua di Ruang/Sesi"</button>
                    <button class="btn btn-danger" disabled=move || rows.get().is_empty() on:click=move |_| toggle_all(false)>"Nonaktifkan Semua"</button>
                </div>

                <div class="table-wrap">
                    <table class="tbl">
                        <thead>
                            <tr>
                                <th>"NIS"</th>
                                <th>"Nama Peserta"</th>
                                <th>"Kelas"</th>
                                <th>"Nomor Peserta"</th>
                                <th>"Status Akun"</th>
                                <th style="width:140px;">"Aksi"</th>
                            </tr>
                        </thead>
                        <tbody>
                            {move || {
                                let list = rows.get();
                                if list.is_empty() {
                                    view! { <tr><td colspan="6" style="text-align:center; color:var(--muted);">"Pilih Ruang dan Sesi untuk menampilkan peserta ujian."</td></tr> }.into_any()
                                } else {
                                    list.into_iter().map(|r| {
                                        let uid = r.id_user;
                                        let next_state = !r.active;
                                        view! {
                                            <tr>
                                                <td>{r.nis}</td>
                                                <td><strong>{r.nama}</strong></td>
                                                <td><span class="badge badge-blue">{r.nama_kelas}</span></td>
                                                <td>{r.nomor_peserta}</td>
                                                <td>
                                                    {if r.active {
                                                        view! { <span class="badge badge-green">"Aktif"</span> }.into_any()
                                                    } else {
                                                        view! { <span class="badge badge-gray">"Nonaktif"</span> }.into_any()
                                                    }}
                                                </td>
                                                <td>
                                                    <button class=if r.active { "btn btn-sm btn-danger" } else { "btn btn-sm btn-success" } on:click=move |_| {
                                                        let csrf = ctx.csrf_token();
                                                        let req = BulkActivateRequest { user_ids: vec![uid], active: next_state };
                                                        spawn_local(async move {
                                                            if let Ok(res) = api_post::<_, u64>("/api/v1/cbt/activate", &req, csrf.as_deref()).await {
                                                                msg.set(Some((res.success, res.message)));
                                                                if res.success { reload.update(|n| *n += 1); }
                                                            }
                                                        });
                                                    }>{if r.active { "Nonaktifkan" } else { "Aktifkan" }}</button>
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

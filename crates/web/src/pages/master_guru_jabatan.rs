use crate::api::{api_delete, api_get, api_post, api_post_empty};
use crate::components::search_select::{MultiSearchSelect, SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::master::{
    GuruEkstraKelasEntry, GuruJabatanDetailPayload, GuruMapelKelasEntry, SaveJabatanGuruRequest,
    SaveJabatanLevelRequest,
};
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_params_map;
use std::collections::HashMap;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn MasterGuruEditJabatanPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let params = use_params_map();
    let id_guru = Memo::new(move |_| {
        params
            .get()
            .get("id_guru")
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(0)
    });

    let payload = RwSignal::new(Option::<GuruJabatanDetailPayload>::None);
    let loading = RwSignal::new(true);
    let saving = RwSignal::new(false);
    let copying = RwSignal::new(false);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    // Form state (dipopulasi saat payload dimuat)
    let sel_level = RwSignal::new(String::new());
    let sel_wali_kelas = RwSignal::new(String::new());
    let sel_mapel_ids = RwSignal::new(Vec::<String>::new());
    let sel_ekstra_ids = RwSignal::new(Vec::<String>::new());
    let mapel_kelas_map = RwSignal::new(HashMap::<String, Vec<String>>::new());
    let ekstra_kelas_map = RwSignal::new(HashMap::<String, Vec<String>>::new());

    // Modal "Lihat jabatan sebelumnya"
    let show_before_modal = RwSignal::new(false);

    // Modal "Level Jabatan" (+ Tambah / Edit / Hapus ID > 5)
    let show_level_modal = RwSignal::new(false);
    let edit_lv_id = RwSignal::new(Option::<i32>::None);
    let edit_lv_name = RwSignal::new(String::new());
    let lv_saving = RwSignal::new(false);

    Effect::new(move |_| {
        let gid = id_guru.get();
        let _ = reload.get();
        if gid <= 0 {
            loading.set(false);
            return;
        }
        loading.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/master/guru/{gid}/jabatan");
            match api_get::<GuruJabatanDetailPayload>(&url).await {
                Ok(res) if res.success => {
                    if let Some(d) = res.data {
                        sel_level.set(
                            d.guru
                                .id_jabatan
                                .map(|v| v.to_string())
                                .unwrap_or_else(|| "5".into()),
                        );
                        sel_wali_kelas.set(
                            d.guru
                                .wali_kelas_id
                                .map(|v| v.to_string())
                                .unwrap_or_default(),
                        );

                        let mut mids = Vec::new();
                        let mut mk_map = HashMap::new();
                        for m in &d.guru.mapel_kelas {
                            mids.push(m.id_mapel.clone());
                            mk_map.insert(
                                m.id_mapel.clone(),
                                m.kelas_ids.iter().map(|id| id.to_string()).collect(),
                            );
                        }
                        sel_mapel_ids.set(mids);
                        mapel_kelas_map.set(mk_map);

                        let mut eids = Vec::new();
                        let mut ek_map = HashMap::new();
                        for e in &d.guru.ekstra_kelas {
                            eids.push(e.id_ekstra.clone());
                            ek_map.insert(
                                e.id_ekstra.clone(),
                                e.kelas_ids.iter().map(|id| id.to_string()).collect(),
                            );
                        }
                        sel_ekstra_ids.set(eids);
                        ekstra_kelas_map.set(ek_map);

                        payload.set(Some(d));
                    }
                }
                Ok(res) => {
                    payload.set(None);
                    msg.set(Some((false, res.message)));
                }
                Err(e) => {
                    payload.set(None);
                    msg.set(Some((false, e)));
                }
            }
            loading.set(false);
        });
    });

    let on_save = Callback::new(move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(p) = payload.get_untracked() else { return };
        let gid = p.guru.id_guru;
        let id_jabatan = sel_level.get_untracked().parse::<i32>().unwrap_or(0);
        if id_jabatan <= 0 {
            msg.set(Some((false, "Silakan pilih Jabatan guru terlebih dahulu.".into())));
            return;
        }
        let id_kelas = if id_jabatan == 4 {
            let wk = sel_wali_kelas.get_untracked().parse::<i32>().unwrap_or(0);
            if wk <= 0 {
                msg.set(Some((false, "Untuk jabatan Walikelas, pilih kelas binaan terlebih dahulu.".into())));
                return;
            }
            wk
        } else {
            0
        };

        let mk_map = mapel_kelas_map.get_untracked();
        let mut mapel_entries = Vec::new();
        for mid in sel_mapel_ids.get_untracked() {
            let kids: Vec<i32> = mk_map
                .get(&mid)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter_map(|s| s.parse::<i32>().ok())
                .filter(|&x| x > 0)
                .collect();
            let nama_mapel = p
                .mapel_list
                .iter()
                .find(|m| m.id_mapel.to_string() == mid)
                .map(|m| m.nama_mapel.clone())
                .unwrap_or_default();
            if kids.is_empty() {
                msg.set(Some((
                    false,
                    format!("Tentukan minimal 1 kelas untuk mata pelajaran '{nama_mapel}'."),
                )));
                return;
            }
            mapel_entries.push(GuruMapelKelasEntry {
                id_mapel: mid,
                nama_mapel,
                kelas_ids: kids,
            });
        }

        let ek_map = ekstra_kelas_map.get_untracked();
        let mut ekstra_entries = Vec::new();
        for eid in sel_ekstra_ids.get_untracked() {
            let kids: Vec<i32> = ek_map
                .get(&eid)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter_map(|s| s.parse::<i32>().ok())
                .filter(|&x| x > 0)
                .collect();
            let nama_ekstra = p
                .ekstra_list
                .iter()
                .find(|e| e.id_ekstra.to_string() == eid)
                .map(|e| e.nama_ekstra.clone())
                .unwrap_or_default();
            if kids.is_empty() {
                msg.set(Some((
                    false,
                    format!("Tentukan minimal 1 kelas untuk ekstrakurikuler '{nama_ekstra}'."),
                )));
                return;
            }
            ekstra_entries.push(GuruEkstraKelasEntry {
                id_ekstra: eid,
                nama_ekstra,
                kelas_ids: kids,
            });
        }

        let req = SaveJabatanGuruRequest {
            id_guru: gid,
            id_jabatan,
            id_kelas,
            mapel_kelas: mapel_entries,
            ekstra_kelas: ekstra_entries,
        };
        let csrf = ctx.csrf_token();
        saving.set(true);
        spawn_local(async move {
            match api_post::<_, ()>("/api/v1/master/guru/jabatan", &req, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    msg.set(Some((true, res.message)));
                    reload.update(|n| *n += 1);
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
            saving.set(false);
        });
    });

    let on_copy_before = Callback::new(move |_: ()| {
        let gid = id_guru.get_untracked();
        let csrf = ctx.csrf_token();
        copying.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/master/guru/{gid}/copy-jabatan-before");
            match api_post_empty::<()>(&url, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    msg.set(Some((true, res.message)));
                    show_before_modal.set(false);
                    reload.update(|n| *n += 1);
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
            copying.set(false);
        });
    });

    // Opsi dropdown yang reaktif
    let mapel_opts = Signal::derive(move || {
        payload
            .get()
            .map(|p| {
                p.mapel_list
                    .into_iter()
                    .map(|m| SelectOption::new(m.id_mapel.to_string(), m.nama_mapel))
                    .collect()
            })
            .unwrap_or_default()
    });
    let ekstra_opts = Signal::derive(move || {
        payload
            .get()
            .map(|p| {
                p.ekstra_list
                    .into_iter()
                    .map(|e| SelectOption::new(e.id_ekstra.to_string(), e.nama_ekstra))
                    .collect()
            })
            .unwrap_or_default()
    });
    let level_opts = Signal::derive(move || {
        payload
            .get()
            .map(|p| {
                p.jabatan_levels
                    .into_iter()
                    .map(|lv| SelectOption::new(lv.id_level.to_string(), lv.level))
                    .collect()
            })
            .unwrap_or_default()
    });
    let wali_kelas_opts = Signal::derive(move || {
        let Some(p) = payload.get() else {
            return Vec::new();
        };
        let cur_gid = p.guru.id_guru;
        let mut out = vec![SelectOption::with_disabled("", "Pilih Kelas", true)];
        for k in &p.kelas_list {
            let taken = p
                .wali_terisi
                .iter()
                .find(|w| w.id_kelas == k.id_kelas && w.id_guru != cur_gid);
            if let Some(owner) = taken {
                out.push(SelectOption::with_disabled(
                    k.id_kelas.to_string(),
                    format!("{} -- ( {} )", k.nama_kelas, owner.nama_guru),
                    true,
                ));
            } else {
                out.push(SelectOption::new(
                    k.id_kelas.to_string(),
                    k.nama_kelas.clone(),
                ));
            }
        }
        out
    });

    view! {
        <div>
            // Header Halaman (paritas editmapel.php:2-15)
            <div class="card" style="margin-bottom:1rem;">
                <div class="card-header blue" style="flex-wrap:wrap; gap:0.6rem;">
                    <div>
                        <div style="font-weight:700; font-size:1.05rem;">"Jabatan Guru"</div>
                        <div style="font-size:0.8rem; opacity:0.92;">
                            {move || payload.get().map(|p| format!("Edit Jabatan — {} (NIP: {})", p.guru.nama_guru, p.guru.nip)).unwrap_or_else(|| "Edit Jabatan Guru".into())}
                        </div>
                    </div>
                    <div style="display:flex; gap:0.45rem; flex-wrap:wrap;">
                        <A href="/dataguru" attr:class="btn btn-sm btn-outline" attr:style="background:#fff; color:#1e293b;">"← Kembali"</A>
                        <button
                            type="button"
                            class="btn btn-sm btn-outline"
                            style="background:#fff; color:#1e293b;"
                            on:click=move |_| reload.update(|n| *n += 1)
                        >"⟳ Reload"</button>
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

                    // Banner Info Salin Jabatan Semester Sebelumnya (paritas editmapel.php:22-48)
                    <div class="alert alert-ok" style="display:flex; flex-direction:column; gap:0.55rem;">
                        <div>
                            "Jika ada jabatan guru di semester sebelumnya, jabatan dan mata pelajaran yang diampu bisa dicopy ke semester sekarang, dengan catatan:"
                            <ul style="margin:0.35rem 0 0 1.25rem; font-size:0.81rem; line-height:1.5;">
                                <li><strong>"Aksi ini akan mengganti jabatan dan mapel guru"</strong>" yang sudah diatur di semester sekarang."</li>
                                <li>"Pastikan "<strong>"Kode Kelas sudah dibuat"</strong>" dan sama seperti Kode Kelas sebelumnya."</li>
                                <li>"Aksi ini tidak akan berjalan sempurna "<strong>"jika nama kode kelas di semester sebelumnya berbeda dengan kode kelas di semester sekarang."</strong></li>
                                <li>
                                    "Kode kelas seperti "
                                    <span class="badge badge-blue">"7.A"</span>" "
                                    <span class="badge badge-blue">"7-A"</span>" "
                                    <span class="badge badge-blue">"7 A"</span>" "
                                    <span class="badge badge-blue">"7_A"</span>" atau "
                                    <span class="badge badge-blue">"7A"</span>" akan dianggap sama."
                                </li>
                            </ul>
                        </div>
                        <div style="display:flex; justify-content:flex-end;">
                            <button
                                type="button"
                                class="btn btn-sm btn-primary"
                                style="background:#059669; border-color:#059669;"
                                on:click=move |_| show_before_modal.set(true)
                            >"📋 Lihat jabatan sebelumnya"</button>
                        </div>
                    </div>

                    {move || {
                        if loading.get() && payload.get().is_none() {
                            return view! { <div class="alert alert-info">"Memuat data jabatan guru..."</div> }.into_any();
                        }
                        let Some(p) = payload.get() else {
                            return view! { <div class="alert alert-error">"Data guru tidak ditemukan."</div> }.into_any();
                        };
                        let guru_name = p.guru.nama_guru.clone();

                        view! {
                            <form on:submit=move |ev| on_save.run(ev)>
                                <div class="card" style="background:#f8fafc; margin-bottom:0;">
                                    <div class="card-header" style="display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:0.5rem;">
                                        <strong>{format!("Edit Jabatan {guru_name}")}</strong>
                                        <button type="submit" class="btn btn-sm btn-primary" disabled=move || saving.get()>
                                            {move || if saving.get() { "Menyimpan..." } else { "💾 Simpan" }}
                                        </button>
                                    </div>
                                    <div class="card-body">
                                        <div class="jabatan-grid">
                                            // Kolom Kiri: Mengajar + Tentukan Kelas Mapel
                                            <div style="display:grid; gap:1rem;">
                                                <div class="card" style="margin:0;">
                                                    <div class="card-header"><strong>"Mengajar"</strong></div>
                                                    <div class="card-body" style="display:grid; gap:0.95rem;">
                                                        <div class="form-group" style="margin:0;">
                                                            <label>"Mata Pelajaran:"</label>
                                                            <MultiSearchSelect
                                                                options=mapel_opts
                                                                selected=Signal::derive(move || sel_mapel_ids.get())
                                                                on_change=Callback::new(move |ids: Vec<String>| sel_mapel_ids.set(ids))
                                                                placeholder="Pilih Mapel..."
                                                                search_placeholder="Cari mata pelajaran..."
                                                            />
                                                        </div>
                                                        <div class="form-group" style="margin:0;">
                                                            <label>"Ekstrakurikuler:"</label>
                                                            <MultiSearchSelect
                                                                options=ekstra_opts
                                                                selected=Signal::derive(move || sel_ekstra_ids.get())
                                                                on_change=Callback::new(move |ids: Vec<String>| sel_ekstra_ids.set(ids))
                                                                placeholder="Pilih Ekstrakurikuler..."
                                                                search_placeholder="Cari ekstrakurikuler..."
                                                            />
                                                        </div>
                                                    </div>
                                                </div>

                                                <div class="card" style="margin:0;">
                                                    <div class="card-header"><strong>"Tentukan Kelas Mapel & Ekstrakurikuler"</strong></div>
                                                    <div class="card-body" style="display:grid; gap:0.9rem;">
                                                        {move || {
                                                            let Some(p_cur) = payload.get() else {
                                                                return view! { <div /> }.into_any();
                                                            };
                                                            let cur_gid = p_cur.guru.id_guru;
                                                            let m_ids = sel_mapel_ids.get();
                                                            let e_ids = sel_ekstra_ids.get();
                                                            if m_ids.is_empty() && e_ids.is_empty() {
                                                                return view! {
                                                                    <div style="font-size:0.82rem; color:var(--muted);">
                                                                        "Pilih satu atau lebih Mata Pelajaran / Ekstrakurikuler di atas untuk menentukan kelas yang diampu."
                                                                    </div>
                                                                }.into_any();
                                                            }
                                                            view! {
                                                                {m_ids.into_iter().map(|mid| {
                                                                    let mname = p_cur
                                                                        .mapel_list
                                                                        .iter()
                                                                        .find(|m| m.id_mapel.to_string() == mid)
                                                                        .map(|m| m.nama_mapel.clone())
                                                                        .unwrap_or_else(|| format!("Mapel #{mid}"));
                                                                    let owners = p_cur.mapel_terisi.get(&mid).cloned().unwrap_or_default();
                                                                    let opts: Vec<SelectOption> = p_cur
                                                                        .kelas_list
                                                                        .iter()
                                                                        .map(|k| {
                                                                            let taken = owners.iter().find(|o| o.id_guru != cur_gid && o.kelas_ids.contains(&k.id_kelas));
                                                                            if let Some(t) = taken {
                                                                                SelectOption::with_disabled(
                                                                                    k.id_kelas.to_string(),
                                                                                    format!("{} -- ( {} )", k.nama_kelas, t.nama_guru),
                                                                                    true,
                                                                                )
                                                                            } else {
                                                                                SelectOption::new(k.id_kelas.to_string(), k.nama_kelas.clone())
                                                                            }
                                                                        })
                                                                        .collect();
                                                                    let mid_get = mid.clone();
                                                                    let mid_set = mid.clone();
                                                                    view! {
                                                                        <div class="form-group" style="margin:0;">
                                                                            <label>
                                                                                <span class="badge badge-blue" style="margin-right:0.4rem;">"Mapel"</span>
                                                                                <strong>{mname}</strong>
                                                                            </label>
                                                                            <MultiSearchSelect
                                                                                options=Signal::derive(move || opts.clone())
                                                                                selected=Signal::derive(move || mapel_kelas_map.get().get(&mid_get).cloned().unwrap_or_default())
                                                                                on_change=Callback::new(move |kids: Vec<String>| {
                                                                                    mapel_kelas_map.update(|m| { m.insert(mid_set.clone(), kids); });
                                                                                })
                                                                                placeholder="Pilih kelas untuk mapel ini..."
                                                                                search_placeholder="Cari kelas..."
                                                                            />
                                                                        </div>
                                                                    }
                                                                }).collect_view()}
                                                                {e_ids.into_iter().map(|eid| {
                                                                    let ename = p_cur
                                                                        .ekstra_list
                                                                        .iter()
                                                                        .find(|e| e.id_ekstra.to_string() == eid)
                                                                        .map(|e| e.nama_ekstra.clone())
                                                                        .unwrap_or_else(|| format!("Ekstra #{eid}"));
                                                                    let owners = p_cur.ekstra_terisi.get(&eid).cloned().unwrap_or_default();
                                                                    let opts: Vec<SelectOption> = p_cur
                                                                        .kelas_list
                                                                        .iter()
                                                                        .map(|k| {
                                                                            let taken = owners.iter().find(|o| o.id_guru != cur_gid && o.kelas_ids.contains(&k.id_kelas));
                                                                            if let Some(t) = taken {
                                                                                SelectOption::with_disabled(
                                                                                    k.id_kelas.to_string(),
                                                                                    format!("{} -- ( {} )", k.nama_kelas, t.nama_guru),
                                                                                    true,
                                                                                )
                                                                            } else {
                                                                                SelectOption::new(k.id_kelas.to_string(), k.nama_kelas.clone())
                                                                            }
                                                                        })
                                                                        .collect();
                                                                    let eid_get = eid.clone();
                                                                    let eid_set = eid.clone();
                                                                    view! {
                                                                        <div class="form-group" style="margin:0;">
                                                                            <label>
                                                                                <span class="badge badge-amber" style="margin-right:0.4rem;">"Ekstra"</span>
                                                                                <strong>{ename}</strong>
                                                                            </label>
                                                                            <MultiSearchSelect
                                                                                options=Signal::derive(move || opts.clone())
                                                                                selected=Signal::derive(move || ekstra_kelas_map.get().get(&eid_get).cloned().unwrap_or_default())
                                                                                on_change=Callback::new(move |kids: Vec<String>| {
                                                                                    ekstra_kelas_map.update(|m| { m.insert(eid_set.clone(), kids); });
                                                                                })
                                                                                placeholder="Pilih kelas untuk ekstra ini..."
                                                                                search_placeholder="Cari kelas..."
                                                                            />
                                                                        </div>
                                                                    }
                                                                }).collect_view()}
                                                            }.into_any()
                                                        }}
                                                    </div>
                                                </div>
                                            </div>

                                            // Kolom Kanan: Jabatan + Wali Kelas + Kelola Level Jabatan
                                            <div class="card" style="margin:0;">
                                                <div class="card-header" style="display:flex; justify-content:space-between; align-items:center;">
                                                    <strong>"Jabatan"</strong>
                                                    <button
                                                        type="button"
                                                        class="btn btn-sm btn-outline"
                                                        title="Kelola Daftar Level Jabatan"
                                                        on:click=move |_| {
                                                            edit_lv_id.set(None);
                                                            edit_lv_name.set(String::new());
                                                            show_level_modal.set(true);
                                                        }
                                                    >"+ Level Jabatan"</button>
                                                </div>
                                                <div class="card-body" style="display:grid; gap:0.95rem;">
                                                    <div class="form-group" style="margin:0;">
                                                        <label>"Jabatan"</label>
                                                        <SearchSelect
                                                            options=level_opts
                                                            value=Signal::derive(move || sel_level.get())
                                                            on_change=Callback::new(move |v: String| sel_level.set(v))
                                                            placeholder="-- Pilih Jabatan --"
                                                            search_placeholder="Cari jabatan..."
                                                        />
                                                    </div>
                                                    <Show when=move || sel_level.get() == "4">
                                                        <div class="form-group" style="margin:0;">
                                                            <label>"Kelas (Wali Kelas)"</label>
                                                            <SearchSelect
                                                                options=wali_kelas_opts
                                                                value=Signal::derive(move || sel_wali_kelas.get())
                                                                on_change=Callback::new(move |v: String| sel_wali_kelas.set(v))
                                                                placeholder="Pilih Kelas Wali..."
                                                                search_placeholder="Cari kelas..."
                                                            />
                                                        </div>
                                                    </Show>
                                                </div>
                                            </div>
                                        </div>
                                    </div>
                                </div>
                            </form>
                        }.into_any()
                    }}
                </div>
            </div>

            // Modal 1: Jabatan Sebelumnya + Tombol Copy (paritas editmapel.php:154-303)
            <Show when=move || show_before_modal.get()>
                <div
                    class="modal-overlay"
                    on:click=move |ev| {
                        if ev.target() == ev.current_target() {
                            show_before_modal.set(false);
                        }
                    }
                >
                    <div class="modal-box">
                        <div class="modal-head">
                            <strong>"Jabatan Sebelumnya"</strong>
                            <button
                                type="button"
                                class="btn btn-sm btn-outline"
                                on:click=move |ev| {
                                    ev.stop_propagation();
                                    show_before_modal.set(false);
                                }
                            >"×"</button>
                        </div>
                        <div class="modal-body">
                            {move || {
                                let before_opt = payload.get().and_then(|p| p.before);
                                let Some(b) = before_opt else {
                                    return view! { <div class="alert alert-error">"Tidak ada jabatan sebelumnya."</div> }.into_any();
                                };
                                let has_data = !b.mapel_kelas.is_empty() || !b.ekstra_kelas.is_empty() || b.id_jabatan.is_some();
                                if !has_data {
                                    return view! { <div class="alert alert-error">"Tidak ada jabatan sebelumnya."</div> }.into_any();
                                }
                                let kmap: HashMap<i32, String> = b
                                    .kelas_before
                                    .iter()
                                    .map(|k| (k.id_kelas, k.nama_kelas.clone()))
                                    .collect();
                                let mut rows: Vec<(String, Vec<String>)> = Vec::new();
                                for m in &b.mapel_kelas {
                                    let ks = m.kelas_ids.iter().filter_map(|id| kmap.get(id).cloned()).collect();
                                    rows.push((m.nama_mapel.clone(), ks));
                                }
                                for e in &b.ekstra_kelas {
                                    let ks = e.kelas_ids.iter().filter_map(|id| kmap.get(id).cloned()).collect();
                                    rows.push((format!("{} (Ekstra)", e.nama_ekstra), ks));
                                }
                                view! {
                                    <div style="margin-bottom:0.85rem;">
                                        <div style="font-size:0.78rem; color:var(--muted);">{format!("Periode: {} — Semester {}", b.tahun, b.nama_smt)}</div>
                                        <div style="margin-top:0.35rem;">
                                            <span style="font-size:0.82rem; color:var(--muted);">"Jabatan: "</span>
                                            <strong style="font-size:1.05rem;">{b.nama_jabatan.unwrap_or_else(|| "Guru".into())}</strong>
                                            {b.wali_kelas_nama.map(|wk| view! {
                                                <span class="badge badge-blue" style="margin-left:0.5rem;">{format!("Wali Kelas {wk}")}</span>
                                            })}
                                        </div>
                                    </div>
                                    <div style="font-size:0.82rem; font-weight:600; margin-bottom:0.4rem;">"Pengampu:"</div>
                                    <div class="table-wrap">
                                        <table class="tbl">
                                            <thead>
                                                <tr>
                                                    <th style="width:50px;">"No."</th>
                                                    <th>"Mata Pelajaran / Ekstra"</th>
                                                    <th>"Kelas"</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {if rows.is_empty() {
                                                    view! { <tr><td colspan="3" style="text-align:center; color:var(--muted);">"Tidak ada mapel/ekstra diampu."</td></tr> }.into_any()
                                                } else {
                                                    rows.into_iter().enumerate().map(|(i, (nm, ks))| view! {
                                                        <tr>
                                                            <td>{i + 1}</td>
                                                            <td>{nm}</td>
                                                            <td>
                                                                <div class="pill-list">
                                                                    {ks.into_iter().map(|kn| view! { <span class="badge badge-blue">{kn}</span> }).collect_view()}
                                                                </div>
                                                            </td>
                                                        </tr>
                                                    }).collect_view().into_any()
                                                }}
                                            </tbody>
                                        </table>
                                    </div>
                                }.into_any()
                            }}
                        </div>
                        <div class="modal-foot">
                            <button
                                type="button"
                                class="btn btn-sm btn-outline"
                                on:click=move |ev| {
                                    ev.stop_propagation();
                                    show_before_modal.set(false);
                                }
                            >"Batal"</button>
                            <Show when=move || payload.get().and_then(|p| p.before).is_some()>
                                <button
                                    type="button"
                                    class="btn btn-sm btn-primary"
                                    style="background:#059669; border-color:#059669;"
                                    disabled=move || copying.get()
                                    on:click=move |_| on_copy_before.run(())
                                >{move || if copying.get() { "Menyalin..." } else { "📋 Copy ke Semester Aktif" }}</button>
                            </Show>
                        </div>
                    </div>
                </div>
            </Show>

            // Modal 2: Kelola Level Jabatan (paritas editmapel.php:305-359)
            <Show when=move || show_level_modal.get()>
                <div
                    class="modal-overlay"
                    on:click=move |ev| {
                        if ev.target() == ev.current_target() {
                            show_level_modal.set(false);
                        }
                    }
                >
                    <div class="modal-box">
                        <div class="modal-head">
                            <strong>"Level Jabatan"</strong>
                            <button
                                type="button"
                                class="btn btn-sm btn-outline"
                                on:click=move |ev| {
                                    ev.stop_propagation();
                                    show_level_modal.set(false);
                                }
                            >"×"</button>
                        </div>
                        <div class="modal-body">
                            <div class="alert alert-error" style="background:#fffbeb; color:#92400e; border-color:#fcd34d;">
                                "Nomor 1 sampai 5 "<strong>"jangan diubah dan jangan diganti"</strong>"."
                            </div>

                            <form
                                style="display:flex; gap:0.5rem; margin-bottom:0.85rem; align-items:center;"
                                on:submit=move |ev: leptos::ev::SubmitEvent| {
                                    ev.prevent_default();
                                    let nm = edit_lv_name.get_untracked().trim().to_string();
                                    if nm.len() < 2 {
                                        msg.set(Some((false, "Nama jabatan minimal 2 karakter.".into())));
                                        return;
                                    }
                                    let req = SaveJabatanLevelRequest {
                                        id_level: edit_lv_id.get_untracked(),
                                        level: nm,
                                    };
                                    let csrf = ctx.csrf_token();
                                    lv_saving.set(true);
                                    spawn_local(async move {
                                        match api_post::<_, i32>("/api/v1/master/guru/level", &req, csrf.as_deref()).await {
                                            Ok(res) if res.success => {
                                                msg.set(Some((true, res.message)));
                                                edit_lv_id.set(None);
                                                edit_lv_name.set(String::new());
                                                reload.update(|n| *n += 1);
                                            }
                                            Ok(res) => msg.set(Some((false, res.message))),
                                            Err(e) => msg.set(Some((false, e))),
                                        }
                                        lv_saving.set(false);
                                    });
                                }
                            >
                                <input
                                    class="input"
                                    style="flex:1;"
                                    placeholder={move || match edit_lv_id.get() {
                                        Some(id) => format!("Edit nama jabatan ID #{id}..."),
                                        None => "Nama jabatan baru (mis. Kepala Lab)...".into(),
                                    }}
                                    prop:value=move || edit_lv_name.get()
                                    on:input=move |ev| edit_lv_name.set(event_target_value(&ev))
                                    required
                                />
                                <button type="submit" class="btn btn-sm btn-primary" disabled=move || lv_saving.get()>
                                    {move || if edit_lv_id.get().is_some() { "Simpan Edit" } else { "+ Tambah" }}
                                </button>
                                <Show when=move || edit_lv_id.get().is_some()>
                                    <button type="button" class="btn btn-sm btn-outline" on:click=move |_| {
                                        edit_lv_id.set(None);
                                        edit_lv_name.set(String::new());
                                    }>"Batal"</button>
                                </Show>
                            </form>

                            <div class="table-wrap">
                                <table class="tbl">
                                    <thead>
                                        <tr>
                                            <th style="width:70px;">"No"</th>
                                            <th>"Jabatan"</th>
                                            <th style="width:150px;">"Aksi"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {move || {
                                            let levels = payload.get().map(|p| p.jabatan_levels).unwrap_or_default();
                                            levels.into_iter().map(|lv| {
                                                let lid = lv.id_level;
                                                let lname = lv.level.clone();
                                                let locked = lid <= 5;
                                                view! {
                                                    <tr>
                                                        <td><strong>{lid}</strong></td>
                                                        <td>
                                                            {lv.level}
                                                            {locked.then(|| view! { <span class="badge badge-gray" style="margin-left:0.45rem; font-size:0.7rem;">"Terkunci"</span> })}
                                                        </td>
                                                        <td class="td-aksi">
                                                            <div class="aksi-row">
                                                                <button
                                                                    type="button"
                                                                    class="btn btn-sm btn-outline aksi-btn"
                                                                    disabled=locked
                                                                    on:click=move |_| {
                                                                        edit_lv_id.set(Some(lid));
                                                                        edit_lv_name.set(lname.clone());
                                                                    }
                                                                >"Edit"</button>
                                                                <button
                                                                    type="button"
                                                                    class="btn btn-sm btn-danger aksi-btn"
                                                                    disabled=locked
                                                                    on:click=move |_| {
                                                                        let csrf = ctx.csrf_token();
                                                                        spawn_local(async move {
                                                                            let url = format!("/api/v1/master/guru/level/{lid}");
                                                                            match api_delete::<()>(&url, csrf.as_deref()).await {
                                                                                Ok(res) => {
                                                                                    msg.set(Some((res.success, res.message)));
                                                                                    if res.success { reload.update(|n| *n += 1); }
                                                                                }
                                                                                Err(e) => msg.set(Some((false, e))),
                                                                            }
                                                                        });
                                                                    }
                                                                >"Hapus"</button>
                                                            </div>
                                                        </td>
                                                    </tr>
                                                }
                                            }).collect_view()
                                        }}
                                    </tbody>
                                </table>
                            </div>
                        </div>
                        <div class="modal-foot">
                            <button
                                type="button"
                                class="btn btn-sm btn-outline"
                                on:click=move |ev| {
                                    ev.stop_propagation();
                                    show_level_modal.set(false);
                                }
                            >"Tutup"</button>
                        </div>
                    </div>
                </div>
            </Show>
        </div>
    }
}

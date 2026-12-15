use crate::api::{api_delete, api_get, api_post};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::state::AppContext;
use cbt_shared::master::{
    CopySmt1Request, DataKelasPayload, KelasDetailPayload, KenaikanItemRequest,
    KenaikanKelasRequest, SaveKelasRequest,
};
use leptos::prelude::*;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn MasterKelasPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let payload = RwSignal::new(Option::<DataKelasPayload>::None);
    let detail = RwSignal::new(Option::<KelasDetailPayload>::None);
    let active_tab = RwSignal::new("list"); // "list" | "form" | "detail" | "manage"
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);

    // Form fields
    let edit_id = RwSignal::new(Option::<i32>::None);
    let nama_kelas = RwSignal::new(String::new());
    let kode_kelas = RwSignal::new(String::new());
    let level_id = RwSignal::new(10i32);
    let jurusan_id = RwSignal::new(0i32);
    let guru_id = RwSignal::new(0i32);

    // Kenaikan fields
    let kenaikan_tp = RwSignal::new(0i32);
    let kenaikan_smt = RwSignal::new(1i32);
    let kenaikan_target_kelas = RwSignal::new(0i32);

    Effect::new(move |_| {
        let _ = reload.get();
        spawn_local(async move {
            match api_get::<DataKelasPayload>("/api/v1/master/kelas").await {
                Ok(res) if res.success => {
                    if let Some(p) = res.data {
                        if kenaikan_tp.get_untracked() == 0 {
                            kenaikan_tp.set(p.active_tp_id);
                        }
                        payload.set(Some(p));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    let load_detail = move |id_kelas: i32| {
        spawn_local(async move {
            let url = format!("/api/v1/master/kelas/{id_kelas}");
            match api_get::<KelasDetailPayload>(&url).await {
                Ok(res) if res.success => {
                    detail.set(res.data);
                    active_tab.set("detail");
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    };

    let on_save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let csrf = ctx.csrf_token();
        let req = SaveKelasRequest {
            id_kelas: edit_id.get(),
            nama_kelas: nama_kelas.get(),
            kode_kelas: kode_kelas.get(),
            jurusan_id: (jurusan_id.get() > 0).then_some(jurusan_id.get()),
            level_id: level_id.get(),
            guru_id: (guru_id.get() > 0).then_some(guru_id.get()),
            siswa_id: None,
            siswa_ids: vec![],
            sync_siswa: false,
        };
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/master/kelas", &req, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    msg.set(Some((true, res.message)));
                    edit_id.set(None);
                    nama_kelas.set(String::new());
                    kode_kelas.set(String::new());
                    active_tab.set("list");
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
                <span>"Kelas / Rombel"</span>
                <button class="btn btn-sm btn-outline" on:click=move |_| {
                    edit_id.set(None);
                    nama_kelas.set(String::new());
                    kode_kelas.set(String::new());
                    active_tab.set("form");
                }>"+ Tambah Kelas"</button>
            </div>
            <div class="card-body">
                {move || msg.get().map(|(ok, m)| {
                    let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                    view! { <div class=cls>{m}</div> }
                })}

                <div class="tabs">
                    <button class=move || if active_tab.get() == "list" { "tab-btn active" } else { "tab-btn" } on:click=move |_| active_tab.set("list")>"Daftar Kelas"</button>
                    <button class=move || if active_tab.get() == "form" { "tab-btn active" } else { "tab-btn" } on:click=move |_| active_tab.set("form")>"Tambah / Edit Kelas"</button>
                    <button class=move || if active_tab.get() == "manage" { "tab-btn active" } else { "tab-btn" } on:click=move |_| active_tab.set("manage")>"Salin Semester & Kenaikan"</button>
                    {move || detail.get().is_some().then(|| view! {
                        <button class=move || if active_tab.get() == "detail" { "tab-btn active" } else { "tab-btn" } on:click=move |_| active_tab.set("detail")>"Detail & Anggota"</button>
                    })}
                </div>

                {move || match active_tab.get() {
                    "list" => {
                        let Some(p) = payload.get() else {
                            return view! { <p>"Memuat data kelas..."</p> }.into_any();
                        };
                        view! {
                            <div class="table-wrap">
                                <table class="tbl">
                                    <thead>
                                        <tr>
                                            <th style="width:45px;">"No"</th>
                                            <th>"Nama Kelas"</th>
                                            <th>"Kode"</th>
                                            <th>"Level"</th>
                                            <th>"Jurusan"</th>
                                            <th>"Wali Kelas"</th>
                                            <th>"Siswa"</th>
                                            <th class="th-aksi" style="width:210px;">"Aksi"</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {p.kelas_list.into_iter().enumerate().map(|(i, k)| {
                                            let k_edit = k.clone();
                                            let id_k = k.id_kelas;
                                            view! {
                                                <tr>
                                                    <td>{i + 1}</td>
                                                    <td><strong>{k.nama_kelas.clone()}</strong></td>
                                                    <td><span class="badge badge-blue">{k.kode_kelas.clone()}</span></td>
                                                    <td>{k.level_id}</td>
                                                    <td>{k.nama_jurusan.clone().unwrap_or_else(|| "-".into())}</td>
                                                    <td>{k.wali_kelas.clone().unwrap_or_else(|| "-".into())}</td>
                                                    <td><span class="badge badge-green">{k.jumlah_siswa}</span></td>
                                                    <td class="td-aksi">
                                                        <div class="aksi-row">
                                                            <button class="btn btn-sm btn-primary aksi-btn" on:click=move |_| load_detail(id_k)>"Anggota"</button>
                                                            <button class="btn btn-sm btn-outline aksi-btn" on:click=move |_| {
                                                                edit_id.set(Some(k_edit.id_kelas));
                                                                nama_kelas.set(k_edit.nama_kelas.clone());
                                                                kode_kelas.set(k_edit.kode_kelas.clone());
                                                                level_id.set(k_edit.level_id);
                                                                jurusan_id.set(k_edit.jurusan_id.unwrap_or(0));
                                                                guru_id.set(k_edit.guru_id.unwrap_or(0));
                                                                active_tab.set("form");
                                                            }>"Edit"</button>
                                                            <button class="btn btn-sm btn-danger aksi-btn" on:click=move |_| {
                                                                let csrf = ctx.csrf_token();
                                                                spawn_local(async move {
                                                                    let url = format!("/api/v1/master/kelas/{id_k}");
                                                                    match api_delete::<()>(&url, csrf.as_deref()).await {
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
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        }.into_any()
                    }
                    "form" => {
                        let Some(p) = payload.get() else {
                            return view! { <p>"Memuat..."</p> }.into_any();
                        };
                        view! {
                            <form on:submit=on_save>
                                <div class="form-grid">
                                    <div class="form-group">
                                        <label>"Nama Kelas"</label>
                                        <input class="input" placeholder="X Merdeka 1" prop:value=move || nama_kelas.get() on:input=move |ev| nama_kelas.set(event_target_value(&ev)) required />
                                    </div>
                                    <div class="form-group">
                                        <label>"Kode Kelas"</label>
                                        <input class="input" placeholder="X-M1" prop:value=move || kode_kelas.get() on:input=move |ev| kode_kelas.set(event_target_value(&ev)) required />
                                    </div>
                                    <div class="form-group">
                                        <label>"Level / Tingkat"</label>
                                        <SearchSelect
                                            options=Signal::derive(move || {
                                                p.level_list.iter().map(|lv| {
                                                    SelectOption::new(lv.id_level.to_string(), format!("Tingkat {}", lv.level))
                                                }).collect()
                                            })
                                            value=Signal::derive(move || level_id.get().to_string())
                                            on_change=Callback::new(move |v: String| level_id.set(v.parse().unwrap_or(10)))
                                            placeholder="Pilih Tingkat"
                                            search_placeholder="Cari tingkat..."
                                        />
                                    </div>
                                    <div class="form-group">
                                        <label>"Jurusan"</label>
                                        <SearchSelect
                                            options=Signal::derive(move || {
                                                let mut opts = vec![SelectOption::new("0", "-- Pilih Jurusan --")];
                                                for j in &p.jurusan_list {
                                                    opts.push(SelectOption::new(j.id_jurusan.to_string(), j.nama_jurusan.clone()));
                                                }
                                                opts
                                            })
                                            value=Signal::derive(move || jurusan_id.get().to_string())
                                            on_change=Callback::new(move |v: String| jurusan_id.set(v.parse().unwrap_or(0)))
                                            placeholder="-- Pilih Jurusan --"
                                            search_placeholder="Cari jurusan..."
                                        />
                                    </div>
                                    <div class="form-group">
                                        <label>"Wali Kelas"</label>
                                        <SearchSelect
                                            options=Signal::derive(move || {
                                                let mut opts = vec![SelectOption::new("0", "-- Pilih Guru --")];
                                                for g in &p.guru_list {
                                                    opts.push(SelectOption::new(g.id_guru.to_string(), g.nama_guru.clone()));
                                                }
                                                opts
                                            })
                                            value=Signal::derive(move || guru_id.get().to_string())
                                            on_change=Callback::new(move |v: String| guru_id.set(v.parse().unwrap_or(0)))
                                            placeholder="-- Pilih Guru --"
                                            search_placeholder="Cari nama guru..."
                                        />
                                    </div>
                                </div>
                                <div style="display:flex; gap:0.5rem;">
                                    <button class="btn btn-primary" type="submit">"Simpan Kelas"</button>
                                    <button class="btn btn-outline" type="button" on:click=move |_| active_tab.set("list")>"Kembali"</button>
                                </div>
                            </form>
                        }.into_any()
                    }
                    "detail" => {
                        let Some(d) = detail.get() else {
                            return view! { <p>"Pilih kelas dari daftar."</p> }.into_any();
                        };
                        let kls = d.kelas.clone();
                        let anggota_ids: Vec<i32> = d.anggota.iter().map(|s| s.id_siswa).collect();
                        let kls_for_add = kls.clone();
                        let anggota_for_add = anggota_ids.clone();
                        let kls_for_rem = kls.clone();
                        let anggota_for_rem = anggota_ids.clone();

                        view! {
                            <div class="alert alert-info">
                                <strong>{kls.nama_kelas.clone()}</strong>" — Kode: "{kls.kode_kelas.clone()}" | Wali: "{kls.wali_kelas.clone().unwrap_or_else(|| "-".into())}" | Total Siswa: "{d.anggota.len()}
                            </div>
                            <div class="grid-2">
                                <div class="card">
                                    <div class="card-header">"Anggota Kelas Saat Ini"</div>
                                    <div class="card-body">
                                        <div class="table-wrap">
                                            <table class="tbl">
                                                <thead><tr><th>"NIS"</th><th>"Nama"</th><th>"Aksi"</th></tr></thead>
                                                <tbody>
                                                    {d.anggota.into_iter().map(|s| {
                                                        let sid = s.id_siswa;
                                                        let k2 = kls_for_rem.clone();
                                                        let ids2 = anggota_for_rem.clone();
                                                        view! {
                                                            <tr>
                                                                <td>{s.nis}</td>
                                                                <td>{s.nama}</td>
                                                                <td>
                                                                    <button class="btn btn-sm btn-danger" on:click=move |_| {
                                                                        let csrf = ctx.csrf_token();
                                                                        let new_ids: Vec<i32> = ids2.iter().copied().filter(|&x| x != sid).collect();
                                                                        let req = SaveKelasRequest {
                                                                            id_kelas: Some(k2.id_kelas),
                                                                            nama_kelas: k2.nama_kelas.clone(),
                                                                            kode_kelas: k2.kode_kelas.clone(),
                                                                            jurusan_id: k2.jurusan_id,
                                                                            level_id: k2.level_id,
                                                                            guru_id: k2.guru_id,
                                                                            siswa_id: k2.siswa_id,
                                                                            siswa_ids: new_ids,
                                                                            sync_siswa: true,
                                                                        };
                                                                        let kid = k2.id_kelas;
                                                                        spawn_local(async move {
                                                                            if let Ok(res) = api_post::<_, i32>("/api/v1/master/kelas", &req, csrf.as_deref()).await {
                                                                                msg.set(Some((res.success, res.message)));
                                                                                reload.update(|n| *n += 1);
                                                                                load_detail(kid);
                                                                            }
                                                                        });
                                                                    }>"Keluarkan"</button>
                                                                </td>
                                                            </tr>
                                                        }
                                                    }).collect_view()}
                                                </tbody>
                                            </table>
                                        </div>
                                    </div>
                                </div>
                                <div class="card">
                                    <div class="card-header">"Siswa Aktif Belum Punya Kelas"</div>
                                    <div class="card-body">
                                        <div class="table-wrap">
                                            <table class="tbl">
                                                <thead><tr><th>"NIS"</th><th>"Nama"</th><th>"Aksi"</th></tr></thead>
                                                <tbody>
                                                    {if d.calon_siswa.is_empty() {
                                                        view! { <tr><td colspan="3" style="color:var(--muted); text-align:center;">"Semua siswa aktif sudah memiliki kelas."</td></tr> }.into_any()
                                                    } else {
                                                        d.calon_siswa.into_iter().map(|s| {
                                                            let sid = s.id_siswa;
                                                            let k2 = kls_for_add.clone();
                                                            let ids2 = anggota_for_add.clone();
                                                            view! {
                                                                <tr>
                                                                    <td>{s.nis}</td>
                                                                    <td>{s.nama}</td>
                                                                    <td>
                                                                        <button class="btn btn-sm btn-success" on:click=move |_| {
                                                                            let csrf = ctx.csrf_token();
                                                                            let mut new_ids = ids2.clone();
                                                                            if !new_ids.contains(&sid) { new_ids.push(sid); }
                                                                            let req = SaveKelasRequest {
                                                                                id_kelas: Some(k2.id_kelas),
                                                                                nama_kelas: k2.nama_kelas.clone(),
                                                                                kode_kelas: k2.kode_kelas.clone(),
                                                                                jurusan_id: k2.jurusan_id,
                                                                                level_id: k2.level_id,
                                                                                guru_id: k2.guru_id,
                                                                                siswa_id: k2.siswa_id,
                                                                                siswa_ids: new_ids,
                                                                                sync_siswa: true,
                                                                            };
                                                                            let kid = k2.id_kelas;
                                                                            spawn_local(async move {
                                                                                if let Ok(res) = api_post::<_, i32>("/api/v1/master/kelas", &req, csrf.as_deref()).await {
                                                                                    msg.set(Some((res.success, res.message)));
                                                                                    reload.update(|n| *n += 1);
                                                                                    load_detail(kid);
                                                                                }
                                                                            });
                                                                        }>"+ Masukkan"</button>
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
                            </div>
                        }.into_any()
                    }
                    _ => {
                        let Some(p) = payload.get() else {
                            return view! { <p>"Memuat..."</p> }.into_any();
                        };
                        let smt = p.active_smt_id;
                        view! {
                            <div class="grid-2">
                                <div class="card">
                                    <div class="card-header">"Salin Kelas & Siswa dari Semester 1 → Semester 2"</div>
                                    <div class="card-body">
                                        <p style="font-size:0.86rem; color:var(--muted); margin-bottom:0.85rem;">
                                            "Menyalin seluruh rombel beserta keanggotaan siswa dari Semester 1 (Ganjil) ke Semester 2 (Genap) pada Tahun Pelajaran aktif."
                                        </p>
                                        <button
                                            class="btn btn-primary"
                                            disabled=move || smt != 2
                                            on:click=move |_| {
                                                let csrf = ctx.csrf_token();
                                                let req = CopySmt1Request { kelas_ids: None };
                                                spawn_local(async move {
                                                    match api_post::<_, (u64, u64)>("/api/v1/master/kelas/copy-smt1", &req, csrf.as_deref()).await {
                                                        Ok(res) => {
                                                            msg.set(Some((res.success, res.message)));
                                                            if res.success { reload.update(|n| *n += 1); }
                                                        }
                                                        Err(e) => msg.set(Some((false, e))),
                                                    }
                                                });
                                            }
                                        >
                                            "Salin Semua Kelas dari Smt 1"
                                        </button>
                                        {(smt != 2).then(|| view! {
                                            <p style="font-size:0.78rem; color:var(--warning); margin-top:0.5rem;">
                                                "Aktifkan Semester 2 (Genap) terlebih dahulu di menu Tahun Pelajaran untuk menjalankan penyalinan."
                                            </p>
                                        })}
                                    </div>
                                </div>

                                <div class="card">
                                    <div class="card-header">"Kenaikan Kelas Massal"</div>
                                    <div class="card-body">
                                        <p style="font-size:0.86rem; color:var(--muted); margin-bottom:0.75rem;">
                                            "Pindahkan seluruh anggota kelas terpilih ke Tahun Pelajaran & Kelas Tujuan."
                                        </p>
                                        <div class="form-group">
                                            <label>"Tahun Pelajaran Tujuan"</label>
                                            <SearchSelect
                                                options=Signal::derive(move || {
                                                    p.tahun_list.iter().map(|t| {
                                                        SelectOption::new(t.id_tp.to_string(), t.tahun.clone())
                                                    }).collect()
                                                })
                                                value=Signal::derive(move || kenaikan_tp.get().to_string())
                                                on_change=Callback::new(move |v: String| kenaikan_tp.set(v.parse().unwrap_or(0)))
                                                placeholder="Pilih Tahun Pelajaran"
                                                search_placeholder="Cari tahun..."
                                            />
                                        </div>
                                        <div class="form-group">
                                            <label>"Semester Tujuan"</label>
                                            <SearchSelect
                                                options=Signal::derive(|| vec![
                                                    SelectOption::new("1", "Semester 1 (Ganjil)"),
                                                    SelectOption::new("2", "Semester 2 (Genap)"),
                                                ])
                                                value=Signal::derive(move || kenaikan_smt.get().to_string())
                                                on_change=Callback::new(move |v: String| kenaikan_smt.set(v.parse().unwrap_or(1)))
                                                placeholder="Pilih Semester"
                                            />
                                        </div>
                                        <div class="form-group">
                                            <label>"ID Kelas Tujuan"</label>
                                            <input class="input" type="number" placeholder="Masukkan ID kelas tujuan" on:input=move |ev| kenaikan_target_kelas.set(event_target_value(&ev).parse().unwrap_or(0)) />
                                        </div>
                                        <button class="btn btn-success" on:click=move |_| {
                                            let Some(d) = detail.get() else {
                                                msg.set(Some((false, "Buka tab 'Anggota' pada kelas asal terlebih dahulu untuk memilih daftar siswa yang akan dinaikkan.".into())));
                                                return;
                                            };
                                            let target = kenaikan_target_kelas.get();
                                            let items: Vec<KenaikanItemRequest> = d.anggota.iter().map(|s| KenaikanItemRequest {
                                                id_siswa: s.id_siswa,
                                                id_kelas_tujuan: (target > 0).then_some(target),
                                                lulus: target == 0,
                                                tahun_lulus: None,
                                                kelas_akhir: Some(d.kelas.nama_kelas.clone()),
                                            }).collect();
                                            let req = KenaikanKelasRequest {
                                                id_tp_tujuan: kenaikan_tp.get(),
                                                id_smt_tujuan: kenaikan_smt.get(),
                                                items,
                                            };
                                            let csrf = ctx.csrf_token();
                                            spawn_local(async move {
                                                match api_post::<_, (u64, u64)>("/api/v1/master/kelas/kenaikan", &req, csrf.as_deref()).await {
                                                    Ok(res) => {
                                                        msg.set(Some((res.success, res.message)));
                                                        if res.success { reload.update(|n| *n += 1); }
                                                    }
                                                    Err(e) => msg.set(Some((false, e))),
                                                }
                                            });
                                        }>"Proses Kenaikan Kelas Terpilih"</button>
                                    </div>
                                </div>
                            </div>
                        }.into_any()
                    }
                }}
            </div>
        </div>
    }
}

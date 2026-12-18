use crate::api::api_get;
use crate::components::icons::Icon;
use crate::state::AppContext;
use cbt_shared::auth::UserRole;
use cbt_shared::dashboard::{AdminDashboardData, SiswaDashboardData};
use leptos::prelude::*;
use leptos_router::components::A;
use wasm_bindgen_futures::spawn_local;

#[component]
pub fn DashboardPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let admin_data = RwSignal::new(Option::<AdminDashboardData>::None);
    let siswa_data = RwSignal::new(Option::<SiswaDashboardData>::None);
    let error = RwSignal::new(Option::<String>::None);

    Effect::new(move |_| {
        let Some(sess) = ctx.session.get() else {
            return;
        };
        let role = sess.user.role;
        spawn_local(async move {
            match role {
                UserRole::Admin | UserRole::Guru => {
                    let url = if role == UserRole::Admin {
                        "/api/v1/dashboard/admin"
                    } else {
                        "/api/v1/dashboard/guru"
                    };
                    match api_get::<AdminDashboardData>(url).await {
                        Ok(res) if res.success => admin_data.set(res.data),
                        Ok(res) => error.set(Some(res.message)),
                        Err(e) => error.set(Some(e)),
                    }
                }
                UserRole::Siswa => {
                    match api_get::<SiswaDashboardData>("/api/v1/dashboard/siswa").await {
                        Ok(res) if res.success => siswa_data.set(res.data),
                        Ok(res) => error.set(Some(res.message)),
                        Err(e) => error.set(Some(e)),
                    }
                }
            }
        });
    });

    view! {
        {move || error.get().map(|m| view! { <div class="alert alert-error">{m}</div> })}

        {move || {
            let sess_opt = ctx.session.get();
            let role = sess_opt.as_ref().map(|s| s.user.role);
            let greeting_name = sess_opt
                .as_ref()
                .map(|s| s.user.nama_lengkap.clone())
                .unwrap_or_default();
            let school_title = sess_opt
                .as_ref()
                .map(|s| s.setting.sekolah.clone())
                .unwrap_or_default();

            match role {
                Some(UserRole::Admin | UserRole::Guru) => {
                    let Some(d) = admin_data.get() else {
                        return view! { <div class="card"><div class="card-body">"Memuat data dashboard..."</div></div> }.into_any();
                    };
                    let ticker = if d.running_texts.is_empty() {
                        "Tidak ada pengumuman berjalan saat ini.".to_string()
                    } else {
                        d.running_texts.join("  •  ")
                    };
                    view! {
                        <div class="dash-header">
                            <div>
                                <h2>{format!("Selamat datang, {greeting_name}")}</h2>
                                <p>{format!("Ringkasan operasional CBT & akademik — {school_title}")}</p>
                            </div>
                            <span class="badge badge-green">"Sistem Aktif • Real-Time"</span>
                        </div>

                        <div class="kpi-grid">
                            {d.info_boxes.into_iter().map(|b| {
                                let cls = format!("stat-card tone-{}", b.color);
                                let ico_name: &'static str = match b.icon.as_str() {
                                    "users" => "users",
                                    "school" => "school",
                                    "user-tie" => "user-tie",
                                    "chalkboard" => "chalkboard",
                                    "book" => "book",
                                    "folder" => "folder",
                                    "calendar" => "calendar",
                                    "award" => "award",
                                    "file-text" => "file-text",
                                    _ => "dashboard",
                                };
                                view! {
                                    <A href=b.url attr:class=cls>
                                        <div>
                                            <div class="stat-val">{b.total}</div>
                                            <div class="stat-lbl">{b.title}</div>
                                        </div>
                                        <span class="stat-ico"><Icon name=ico_name size=22 /></span>
                                    </A>
                                }
                            }).collect_view()}
                        </div>

                        <div class="ticker">
                            <span class="ticker-badge">"PENGUMUMAN"</span>
                            <span>{ticker}</span>
                        </div>

                        <div class="bento-exam">
                            <div class="card" style="margin-bottom:0;">
                                <div class="card-header">
                                    <span>"Ringkasan Ujian & Penilaian"</span>
                                </div>
                                <div class="card-body">
                                    <div class="kpi-grid" style="margin-bottom:1.15rem;">
                                        {d.ujian_boxes.into_iter().map(|b| {
                                            let cls = format!("stat-card tone-{}", b.color);
                                            let ico_name: &'static str = match b.icon.as_str() {
                                                "door-closed" => "door-closed",
                                                "clock" => "clock",
                                                "folder" => "folder",
                                                "calendar" => "calendar",
                                                "file-text" => "file-text",
                                                "award" => "award",
                                                "users" => "users",
                                                _ => "clipboard",
                                            };
                                            view! {
                                                <A href=b.url attr:class=cls>
                                                    <div>
                                                        <div class="stat-val">{b.total}</div>
                                                        <div class="stat-lbl">{b.title}</div>
                                                    </div>
                                                    <span class="stat-ico"><Icon name=ico_name size=20 /></span>
                                                </A>
                                            }
                                        }).collect_view()}
                                    </div>

                                    <div style="font-weight:700; font-size:0.86rem; margin-bottom:0.6rem; color:#334155;">
                                        "JADWAL PENILAIAN HARI INI"
                                    </div>
                                    <div class="table-wrap">
                                        <table class="tbl">
                                            <thead>
                                                <tr>
                                                    <th>"Jam Ke"</th>
                                                    <th>"Jenis"</th>
                                                    <th>"Bank Soal"</th>
                                                    <th>"Mata Pelajaran"</th>
                                                    <th>"Durasi"</th>
                                                    <th>"Mulai / Selesai"</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {if d.jadwal_hari_ini.is_empty() {
                                                    view! { <tr><td colspan="6" style="text-align:center; color:var(--muted);">"Tidak ada jadwal penilaian aktif hari ini."</td></tr> }.into_any()
                                                } else {
                                                    d.jadwal_hari_ini.into_iter().map(|j| view! {
                                                        <tr>
                                                            <td>{j.jam_ke}</td>
                                                            <td><span class="badge badge-blue">{j.kode_jenis}</span></td>
                                                            <td>{j.bank_kode}</td>
                                                            <td>{j.nama_mapel}</td>
                                                            <td>{format!("{} menit", j.durasi_ujian)}</td>
                                                            <td>{format!("{} / {}", j.jumlah_mulai, j.jumlah_selesai)}</td>
                                                        </tr>
                                                    }).collect_view().into_any()
                                                }}
                                            </tbody>
                                        </table>
                                    </div>
                                </div>
                            </div>

                            <div class="token-spotlight">
                                <div>
                                    <div class="token-label">"TOKEN UJIAN AKTIF"</div>
                                    <div class="token-code">{d.token.token}</div>
                                    <div class="token-meta">
                                        {if d.token.auto { format!("Auto-rotate tiap {} menit", d.token.jarak_menit) } else { "Mode Manual".to_string() }}
                                    </div>
                                </div>
                                <div style="margin-top:1.25rem; font-size:0.74rem; opacity:0.8;">
                                    {format!("Waktu Server: {}", d.token.server_now)}
                                </div>
                            </div>
                        </div>

                        <div class={if role == Some(UserRole::Admin) { "grid-2" } else { "" }}>
                            <div class="card">
                                <div class="card-header blue">
                                    {if role == Some(UserRole::Admin) { "Log Aktifitas — GURU & ADMIN" } else { "Log Aktifitas Saya" }}
                                </div>
                                <div class="card-body">
                                    <div class="table-wrap">
                                        <table class="tbl">
                                            <thead><tr><th>"Waktu"</th><th>"Pengguna"</th><th>"Aktivitas"</th></tr></thead>
                                            <tbody>
                                                {if d.logs_staff.is_empty() {
                                                    view! { <tr><td colspan="3" style="text-align:center; color:var(--muted);">"Belum ada log aktivitas."</td></tr> }.into_any()
                                                } else {
                                                    d.logs_staff.into_iter().map(|l| view! {
                                                        <tr>
                                                            <td style="white-space:nowrap;">{l.log_time}</td>
                                                            <td>{l.nama}</td>
                                                            <td>{l.log_desc}</td>
                                                        </tr>
                                                    }).collect_view().into_any()
                                                }}
                                            </tbody>
                                        </table>
                                    </div>
                                </div>
                            </div>
                            {(role == Some(UserRole::Admin)).then(|| view! {
                                <div class="card">
                                    <div class="card-header purple">"Log Aktifitas — SISWA"</div>
                                    <div class="card-body">
                                        <div class="table-wrap">
                                            <table class="tbl">
                                                <thead><tr><th>"Waktu"</th><th>"Siswa"</th><th>"Aktivitas"</th></tr></thead>
                                                <tbody>
                                                    {if d.logs_siswa.is_empty() {
                                                        view! { <tr><td colspan="3" style="text-align:center; color:var(--muted);">"Belum ada log aktivitas siswa."</td></tr> }.into_any()
                                                    } else {
                                                        d.logs_siswa.into_iter().map(|l| view! {
                                                            <tr>
                                                                <td style="white-space:nowrap;">{l.log_time}</td>
                                                                <td>{l.nama}</td>
                                                                <td>{l.log_desc}</td>
                                                            </tr>
                                                        }).collect_view().into_any()
                                                    }}
                                                </tbody>
                                            </table>
                                        </div>
                                    </div>
                                </div>
                            })}
                        </div>
                    }.into_any()
                }
                Some(UserRole::Siswa) => {
                    let Some(s) = siswa_data.get() else {
                        return view! { <div class="card"><div class="card-body">"Memuat dashboard siswa..."</div></div> }.into_any();
                    };
                    view! {
                        <div class="dash-header">
                            <div>
                                <h2>{s.nama.clone()}</h2>
                                <p>{format!("NIS: {} • Kelas: {}", s.nis, s.nama_kelas.clone().unwrap_or_else(|| "-".into()))}</p>
                            </div>
                            <span class="badge badge-blue">{format!("No. Peserta: {}", s.nomor_peserta.clone().unwrap_or_else(|| "-".into()))}</span>
                        </div>
                        <div class="grid-2">
                            <div class="card">
                                <div class="card-header blue">"Jadwal Ujian Hari Ini & Aktif"</div>
                                <div class="card-body">
                                    {if s.jadwal_hari_ini.is_empty() && s.jadwal_sebelumnya.is_empty() {
                                        view! { <p style="color:var(--muted);">"Tidak ada jadwal ujian aktif untuk kelas Anda saat ini."</p> }.into_any()
                                    } else {
                                        s.jadwal_hari_ini.into_iter().chain(s.jadwal_sebelumnya).map(|j| {
                                            let exam_href = format!("/cbtsiswa/ujian/{}", j.id_jadwal);
                                            view! {
                                                <div class="card" style="margin-bottom:0.75rem;">
                                                    <div class="card-body" style="display:flex; align-items:center; justify-content:space-between; flex-wrap:wrap; gap:0.75rem;">
                                                        <div>
                                                            <strong>{j.nama_mapel}</strong>" ("{j.kode_jenis}")"
                                                            <div style="font-size:0.8rem; color:var(--muted);">
                                                                {format!("Kode: {} • Durasi: {} mnt • {} s/d {}", j.bank_kode, j.durasi_ujian, j.tgl_mulai, j.tgl_selesai)}
                                                            </div>
                                                        </div>
                                                        {match j.status_pengerjaan {
                                                            2 => view! { <span class="badge badge-green">"Selesai"</span> }.into_any(),
                                                            1 => view! { <A href=exam_href attr:class="btn btn-sm btn-primary">"Lanjutkan Ujian"</A> }.into_any(),
                                                            _ => view! { <A href=exam_href attr:class="btn btn-sm btn-success">"Kerjakan Ujian"</A> }.into_any(),
                                                        }}
                                                    </div>
                                                </div>
                                            }
                                        }).collect_view().into_any()
                                    }}
                                </div>
                            </div>
                            <div class="card">
                                <div class="card-header purple">"Info Peserta CBT"</div>
                                <div class="card-body">
                                    <p><strong>"No. Peserta: "</strong>{s.nomor_peserta.unwrap_or_else(|| "-".into())}</p>
                                    <p><strong>"Ruang: "</strong>{s.nama_ruang.unwrap_or_else(|| "-".into())}</p>
                                    <p><strong>"Sesi: "</strong>{s.nama_sesi.unwrap_or_else(|| "-".into())}</p>
                                    <p><strong>"Waktu Sesi: "</strong>{s.waktu_sesi.unwrap_or_else(|| "-".into())}</p>
                                </div>
                            </div>
                        </div>
                    }.into_any()
                }
                None => view! { <div></div> }.into_any(),
            }
        }}
    }
}

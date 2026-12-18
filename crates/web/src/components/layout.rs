use crate::api::api_post_empty;
use crate::components::icons::Icon;
use crate::state::AppContext;
use cbt_shared::auth::UserRole;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_location, use_navigate};
use wasm_bindgen_futures::spawn_local;

#[component]
fn NavItem(
    href: &'static str,
    label: &'static str,
    icon: &'static str,
    #[prop(default = false)] is_sub: bool,
    #[prop(default = false)] exact: bool,
) -> impl IntoView {
    let location = use_location();
    let cls = move || {
        let p = location.pathname.get();
        let active = if exact || href == "/dashboard" {
            p == href
        } else {
            p == href || p.starts_with(&format!("{href}/"))
        };
        match (is_sub, active) {
            (true, true) => "sidebar-link sub active",
            (true, false) => "sidebar-link sub",
            (false, true) => "sidebar-link active",
            (false, false) => "sidebar-link",
        }
    };
    let ico_size = if is_sub { 14 } else { 16 };
    view! {
        <A href=href attr:class=cls>
            <span class="nav-ico"><Icon name=icon size=ico_size /></span>
            <span class="nav-lbl">{label}</span>
        </A>
    }
}

fn match_prefix(path: &str, prefixes: &[&str]) -> bool {
    prefixes
        .iter()
        .any(|pre| path == *pre || path.starts_with(&format!("{pre}/")))
}

#[component]
fn NavGroup(
    title: &'static str,
    icon: &'static str,
    prefixes: &'static [&'static str],
    open_group: RwSignal<Option<&'static str>>,
    children: ChildrenFn,
) -> impl IntoView {
    let location = use_location();
    let is_route_match = move || match_prefix(&location.pathname.get(), prefixes);
    let is_open = move || open_group.get() == Some(title);

    // Hanya sinkronkan saat rute aktif memang berada di dalam grup ini;
    // jika rute berpindah ke halaman lain (mis. /dashboard), biarkan accordion tertutup.
    Effect::new(move |_| {
        if is_route_match() {
            open_group.set(Some(title));
        }
    });

    let children = StoredValue::new(children);

    view! {
        <div class="nav-group">
            <button
                type="button"
                class=move || if is_open() || is_route_match() { "sidebar-group-btn open" } else { "sidebar-group-btn" }
                on:click=move |_| {
                    open_group.update(|cur| {
                        if *cur == Some(title) {
                            *cur = None;
                        } else {
                            *cur = Some(title);
                        }
                    });
                }
            >
                <span class="nav-group-left">
                    <span class="nav-ico"><Icon name=icon size=16 /></span>
                    <span>{title}</span>
                </span>
                <span class="nav-chevron">
                    {move || if is_open() {
                        view! { <Icon name="chevron-down" size=15 /> }.into_any()
                    } else {
                        view! { <Icon name="chevron-right" size=15 /> }.into_any()
                    }}
                </span>
            </button>
            <Show when=is_open>
                <div class="sidebar-submenu">
                    {children.get_value()()}
                </div>
            </Show>
        </div>
    }
}

fn route_to_group(role: UserRole, path: &str) -> Option<&'static str> {
    if role == UserRole::Siswa {
        return None;
    }
    if role == UserRole::Guru {
        const GURU_GROUPS: &[(&str, &[&str])] = &[
            (
                "Ulangan / Ujian",
                &[
                    "/kurmertp",
                    "/cbtbanksoal",
                    "/cbtjadwal",
                    "/cbtstatus",
                    "/cbtnilai",
                    "/cbtanalisis",
                    "/cbtrekap",
                    "/cbtrekaptp",
                ],
            ),
            ("Wali Kelas", &["/walisiswa", "/walistruktur", "/walicatatan"]),
        ];
        for (name, prefixes) in GURU_GROUPS {
            if match_prefix(path, prefixes) {
                return Some(*name);
            }
        }
        return None;
    }

    const ADMIN_GROUPS: &[(&str, &[&str])] = &[
        (
            "Data Umum",
            &[
                "/datatahun",
                "/datamapel",
                "/datajurusan",
                "/datakelas",
                "/datasiswa",
                "/dataekstra",
                "/dataalumni",
                "/dataguru",
            ],
        ),
        (
            "Data E-Learning",
            &[
                "/elearning/jadwal",
                "/elearning/materi",
                "/elearning/tugas",
                "/elearning/perpustakaan",
            ],
        ),
        (
            "Data Ujian",
            &[
                "/cbtjenis",
                "/cbtsesi",
                "/cbtruang",
                "/cbtnomorpeserta",
                "/cbtsesisiswa",
                "/kurmertp",
                "/cbtbanksoal",
                "/cbtjadwal",
                "/cbtalokasi",
                "/cbtpengawas",
                "/cbttoken",
            ],
        ),
        (
            "Hasil E-Learning",
            &[
                "/elearning/status",
                "/elearning/harian",
                "/elearning/bulanan",
                "/elearning/nilaisemester",
            ],
        ),
        (
            "Pelaksanaan Ujian",
            &[
                "/cbtcetak",
                "/cbtactivate",
                "/cbtstatus",
                "/cbtnilai",
                "/cbtanalisis",
                "/cbtrekap",
                "/cbtrekaptp",
            ],
        ),
        ("User Management", &["/useradmin", "/userguru", "/usersiswa"]),
        ("Database", &["/dbmanager", "/dbclear", "/dbconvert", "/dbsync"]),
    ];

    for (name, prefixes) in ADMIN_GROUPS {
        if match_prefix(path, prefixes) {
            return Some(*name);
        }
    }
    None
}

#[component]
pub fn AppShell(children: ChildrenFn) -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let navigate = use_navigate();
    let location = use_location();
    let sidebar_open = RwSignal::new(true);
    let init_role = ctx
        .session
        .get_untracked()
        .map(|s| s.user.role)
        .unwrap_or(UserRole::Admin);
    let open_group = RwSignal::new(route_to_group(init_role, &location.pathname.get_untracked()));

    // Otomatis tutup semua submenu saat berpindah ke halaman di luar grup (mis. /dashboard)
    Effect::new(move |_| {
        let p = location.pathname.get();
        let role = ctx
            .session
            .get()
            .map(|s| s.user.role)
            .unwrap_or(UserRole::Admin);
        open_group.set(route_to_group(role, &p));
    });

    let on_logout = move |_| {
        let csrf = ctx.csrf_token();
        let nav = navigate.clone();
        spawn_local(async move {
            let _ = api_post_empty::<()>("/api/v1/auth/logout", csrf.as_deref()).await;
            ctx.session.set(None);
            nav("/login", Default::default());
        });
    };

    view! {
        {move || {
            let Some(sess) = ctx.session.get() else {
                return view! { <div class="content">"Memuat sesi..."</div> }.into_any();
            };
            let role = sess.user.role;
            let is_wali = sess.user.is_wali_kelas;
            let school_name = sess.setting.sekolah.clone();
            let app_name = sess.setting.nama_aplikasi.clone();
            let logo_url = sess
                .setting
                .logo_kiri
                .as_ref()
                .filter(|s| !s.is_empty())
                .map(|s| if s.starts_with('/') { s.clone() } else { format!("/{s}") });
            let period_text = sess
                .active_period
                .as_ref()
                .map(|p| format!("TP {} • Smt {}", p.tahun, p.smt))
                .unwrap_or_else(|| "TP/Smt belum diatur".to_string());
            let user_label = format!("{} ({})", sess.user.nama_lengkap, role.as_str());

            view! {
                <div class="app-shell">
                    <aside class=move || if sidebar_open.get() { "sidebar" } else { "sidebar collapsed" }>
                        <div class="sidebar-brand">
                            {logo_url.clone().map(|u| view! {
                                <img src=u alt="Logo" class="brand-logo" />
                            })}
                            <div class="brand-text">
                                <div class="brand-title">{school_name}</div>
                                <div class="brand-sub">{app_name}</div>
                            </div>
                        </div>
                        <nav class="sidebar-nav">
                            {match role {
                                UserRole::Admin => view! {
                                    <div class="sidebar-section">"HOME"</div>
                                    <NavItem href="/dashboard" label="Dashboard" icon="dashboard" />

                                    <NavGroup
                                        title="Data Umum"
                                        icon="database"
                                        prefixes=&["/datatahun", "/datamapel", "/datajurusan", "/datakelas", "/datasiswa", "/dataekstra", "/dataalumni", "/dataguru"]
                                        open_group=open_group
                                    >
                                        <NavItem href="/datatahun" label="Tahun Pelajaran" icon="calendar" is_sub=true />
                                        <NavItem href="/datamapel" label="Mata Pelajaran" icon="book" is_sub=true />
                                        <NavItem href="/datajurusan" label="Jurusan" icon="layers" is_sub=true />
                                        <NavItem href="/datakelas" label="Kelas / Rombel" icon="school" is_sub=true />
                                        <NavItem href="/datasiswa" label="Siswa" icon="users" is_sub=true />
                                        <NavItem href="/dataekstra" label="Ekstrakurikuler" icon="star" is_sub=true />
                                        <NavItem href="/dataalumni" label="Kelulusan / Alumni" icon="award" is_sub=true />
                                        <NavItem href="/dataguru" label="Guru" icon="user-tie" is_sub=true />
                                    </NavGroup>

                                    <Show when=move || !ctx.cbt_mode.get()>
                                        <NavGroup
                                            title="Data E-Learning"
                                            icon="chalkboard"
                                            prefixes=&["/elearning/jadwal", "/elearning/materi", "/elearning/tugas", "/elearning/perpustakaan"]
                                            open_group=open_group
                                        >
                                            <NavItem href="/elearning/jadwal" label="Jadwal Pelajaran" icon="calendar" is_sub=true />
                                            <NavItem href="/elearning/materi" label="Materi" icon="book" is_sub=true />
                                            <NavItem href="/elearning/tugas" label="Tugas" icon="file-text" is_sub=true />
                                            <NavItem href="/elearning/perpustakaan" label="Perpustakaan Digital" icon="folder" is_sub=true />
                                        </NavGroup>
                                    </Show>

                                    <NavGroup
                                        title="Data Ujian"
                                        icon="clipboard"
                                        prefixes=&["/cbtjenis", "/cbtsesi", "/cbtruang", "/cbtnomorpeserta", "/cbtsesisiswa", "/kurmertp", "/cbtbanksoal", "/cbtjadwal", "/cbtalokasi", "/cbtpengawas", "/cbttoken"]
                                        open_group=open_group
                                    >
                                        <NavItem href="/cbtjenis" label="Jenis Ujian" icon="layers" is_sub=true />
                                        <NavItem href="/cbtsesi" label="Sesi" icon="clock" is_sub=true />
                                        <NavItem href="/cbtruang" label="Ruang" icon="door" is_sub=true />
                                        <NavItem href="/cbtnomorpeserta" label="Nomor Peserta" icon="id-card" is_sub=true />
                                        <NavItem href="/cbtsesisiswa" label="Atur Ruang/Sesi" icon="users" is_sub=true />
                                        <NavItem href="/kurmertp" label="Tujuan Pembelajaran (TP)" icon="award" is_sub=true />
                                        <NavItem href="/cbtbanksoal" label="Bank Soal" icon="folder" is_sub=true />
                                        <NavItem href="/cbtjadwal" label="Jadwal" icon="calendar" is_sub=true />
                                        <NavItem href="/cbtalokasi" label="Alokasi Waktu" icon="clock" is_sub=true />
                                        <NavItem href="/cbtpengawas" label="Pengawas" icon="user-tie" is_sub=true />
                                        <NavItem href="/cbttoken" label="Token" icon="key" is_sub=true />
                                    </NavGroup>

                                    <NavItem href="/pengumuman" label="Pengumuman" icon="megaphone" />
                                    <NavItem href="/datalogs" label="Log Aktivitas" icon="history" />

                                    <div class="sidebar-section">"PELAKSANAAN"</div>
                                    <Show when=move || !ctx.cbt_mode.get()>
                                        <NavGroup
                                            title="Hasil E-Learning"
                                            icon="bar-chart"
                                            prefixes=&["/elearning/status", "/elearning/harian", "/elearning/bulanan", "/elearning/nilaisemester"]
                                            open_group=open_group
                                        >
                                            <NavItem href="/elearning/status" label="Nilai Materi/Tugas" icon="file-text" is_sub=true />
                                            <NavItem href="/elearning/harian" label="Kehadiran Harian" icon="calendar" is_sub=true />
                                            <NavItem href="/elearning/bulanan" label="Kehadiran Bulanan" icon="calendar" is_sub=true />
                                            <NavItem href="/elearning/nilaisemester" label="Rekap Nilai" icon="bar-chart" is_sub=true />
                                        </NavGroup>
                                    </Show>

                                    <NavGroup
                                        title="Pelaksanaan Ujian"
                                        icon="shield"
                                        prefixes=&["/cbtcetak", "/cbtactivate", "/cbtstatus", "/cbtnilai", "/cbtanalisis", "/cbtrekap", "/cbtrekaptp"]
                                        open_group=open_group
                                    >
                                        <NavItem href="/cbtcetak" label="Cetak" icon="printer" is_sub=true />
                                        <NavItem href="/cbtactivate" label="Aktivasi Peserta" icon="check-circle" is_sub=true />
                                        <NavItem href="/cbtstatus" label="Status Siswa" icon="users" is_sub=true exact=true />
                                        <NavItem href="/cbtstatus/monitoring" label="Monitoring Anti-Cheat" icon="shield" is_sub=true />
                                        <NavItem href="/cbtnilai" label="Hasil Ujian" icon="file-text" is_sub=true />
                                        <NavItem href="/cbtanalisis" label="Analisis Hasil" icon="bar-chart" is_sub=true />
                                        <NavItem href="/cbtrekap" label="Rekap Nilai" icon="award" is_sub=true />
                                        <NavItem href="/cbtrekaptp" label="Rekap Nilai per TP" icon="bar-chart" is_sub=true />
                                    </NavGroup>

                                    <Show when=move || !ctx.cbt_mode.get()>
                                        <div class="sidebar-section">"RAPOR"</div>
                                        <NavItem href="/rapor" label="Setting Rapor" icon="settings" />
                                        <NavItem href="/bukurapor" label="Kumpulan Rapor" icon="book" />
                                        <NavItem href="/bukuinduk" label="Buku Induk" icon="file-text" />
                                    </Show>

                                    <div class="sidebar-section">"PENGATURAN"</div>
                                    <NavItem href="/sekolah" label="Profile Sekolah" icon="building" />

                                    <NavGroup
                                        title="User Management"
                                        icon="users"
                                        prefixes=&["/useradmin", "/userguru", "/usersiswa"]
                                        open_group=open_group
                                    >
                                        <NavItem href="/useradmin" label="Administrator" icon="shield" is_sub=true />
                                        <NavItem href="/userguru" label="Guru" icon="user-tie" is_sub=true />
                                        <NavItem href="/usersiswa" label="Siswa" icon="users" is_sub=true />
                                    </NavGroup>

                                    <NavGroup
                                        title="Database"
                                        icon="hard-drive"
                                        prefixes=&["/dbmanager", "/dbclear", "/dbconvert", "/dbsync"]
                                        open_group=open_group
                                    >
                                        <NavItem href="/dbmanager" label="Backup" icon="hard-drive" is_sub=true />
                                        <NavItem href="/dbclear" label="Data Manager" icon="database" is_sub=true />
                                        <NavItem href="/dbconvert" label="Image Converter" icon="layers" is_sub=true />
                                        <NavItem href="/dbsync" label="Sinkronisasi Pusat" icon="layers" is_sub=true />
                                    </NavGroup>
                                }.into_any(),
                                UserRole::Guru => view! {
                                    <div class="sidebar-section">"HOME"</div>
                                    <NavItem href="/dashboard" label="Beranda" icon="dashboard" />
                                    <NavItem href="/guru" label="Profile" icon="user-tie" />
                                    <NavItem href="/pengumuman" label="Pengumuman" icon="megaphone" />

                                    <NavGroup
                                        title="Ulangan / Ujian"
                                        icon="clipboard"
                                        prefixes=&["/kurmertp", "/cbtbanksoal", "/cbtjadwal", "/cbtstatus", "/cbtnilai", "/cbtanalisis", "/cbtrekap", "/cbtrekaptp"]
                                        open_group=open_group
                                    >
                                        <NavItem href="/kurmertp" label="Tujuan Pembelajaran (TP)" icon="award" is_sub=true />
                                        <NavItem href="/cbtbanksoal" label="Bank Soal" icon="folder" is_sub=true />
                                        <NavItem href="/cbtjadwal" label="Jadwal" icon="calendar" is_sub=true />
                                        <NavItem href="/cbtstatus" label="Status Siswa" icon="users" is_sub=true />
                                        <NavItem href="/cbtnilai" label="Hasil Ujian" icon="file-text" is_sub=true />
                                        <NavItem href="/cbtanalisis" label="Analisis Hasil" icon="bar-chart" is_sub=true />
                                        <NavItem href="/cbtrekap" label="Rekap Nilai" icon="award" is_sub=true />
                                        <NavItem href="/cbtrekaptp" label="Rekap Nilai per TP" icon="bar-chart" is_sub=true />
                                    </NavGroup>

                                    {is_wali.then(|| view! {
                                        <NavGroup
                                            title="Wali Kelas"
                                            icon="school"
                                            prefixes=&["/walisiswa", "/walistruktur", "/walicatatan"]
                                            open_group=open_group
                                        >
                                            <NavItem href="/walisiswa" label="Siswa" icon="users" is_sub=true />
                                            <NavItem href="/walistruktur" label="Struktur" icon="layers" is_sub=true />
                                            <NavItem href="/walicatatan" label="Catatan" icon="file-text" is_sub=true />
                                        </NavGroup>
                                    })}

                                    <NavItem href="/datalogs" label="Log Aktivitas" icon="history" />
                                }.into_any(),
                                UserRole::Siswa => view! {
                                    <div class="sidebar-section">"MENU SISWA"</div>
                                    <NavItem href="/dashboard" label="Beranda" icon="dashboard" />
                                    <NavItem href="/siswa" label="Profil" icon="user" />
                                    <NavItem href="/cbtsiswa/nilai" label="Nilai Hasil" icon="award" />
                                }.into_any(),
                            }}
                        </nav>
                    </aside>
                    <div class="main-col">
                        <header class="topbar">
                            <div class="topbar-left">
                                <button
                                    type="button"
                                    class="icon-btn"
                                    title="Buka / Tutup Sidebar"
                                    on:click=move |_| sidebar_open.update(|v| *v = !*v)
                                >
                                    <Icon name="menu" size=18 />
                                </button>
                                <span class="period-pill">
                                    <Icon name="calendar" size=14 />
                                    <span>{period_text}</span>
                                </span>
                            </div>
                            <div class="topbar-right">
                                {(role == UserRole::Admin).then(|| view! {
                                    <button
                                        class="btn btn-sm btn-outline"
                                        on:click=move |_| ctx.cbt_mode.update(|m| *m = !*m)
                                    >
                                        {move || if ctx.cbt_mode.get() { "Mode: CBT Only" } else { "Mode: Lengkap" }}
                                    </button>
                                })}
                                <span class="user-chip">
                                    <Icon name="user" size=14 />
                                    <span>{user_label}</span>
                                </span>
                                <button class="btn btn-sm btn-danger" on:click=on_logout.clone()>"Logout"</button>
                            </div>
                        </header>
                        <main class="content">
                            {children()}
                        </main>
                    </div>
                </div>
            }.into_any()
        }}
    }
}

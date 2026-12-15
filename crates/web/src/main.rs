mod api;
mod components;
mod pages;
mod state;

use crate::api::api_get;
use crate::components::layout::AppShell;
use crate::pages::cbt_analisis_rekap_cetak::{CbtAnalisisPage, CbtCetakPage, CbtRekapPage};
use crate::pages::cbt_banksoal::CbtBankSoalPage;
use crate::pages::cbt_banksoal_buatsoal::CbtBuatSoalPage;
use crate::pages::cbt_banksoal_detail::CbtBankDetailPage;
use crate::pages::cbt_jadwal_activate::{CbtActivatePage, CbtJadwalPage};
use crate::pages::cbt_monitor_nilai::{CbtAntiCheatPage, CbtNilaiPage, CbtStatusPage};
use crate::pages::cbt_setup_assign::{
    CbtAlokasiPage, CbtNomorPesertaPage, CbtPengawasPage, CbtSesiSiswaPage,
};
use crate::pages::cbt_setup_master::{CbtJenisPage, CbtRuangPage, CbtSesiPage, CbtTokenPage};
use crate::pages::dashboard::DashboardPage;
use crate::pages::elearning_pages::{
    ElearningJadwalPage, ElearningMateriTugasPage, ElearningPerpusPage, ElearningRekapPage,
    ElearningStatusPage,
};
use crate::pages::exam_siswa::{ExamSiswaPage, StudentNilaiPage};
use crate::pages::kurmer_ai_pages::{CbtRekapTpPage, DbSyncPage, KurmerTpPage};
use crate::pages::login::LoginPage;
use crate::pages::master_guru::MasterGuruPage;
use crate::pages::master_guru_jabatan::MasterGuruEditJabatanPage;
use crate::pages::master_jurusan_ekstra::{MasterEkstraPage, MasterJurusanPage};
use crate::pages::master_kelas::MasterKelasPage;
use crate::pages::master_mapel::MasterMapelPage;
use crate::pages::master_siswa_alumni::{MasterAlumniPage, MasterSiswaPage};
use crate::pages::master_tahun::MasterTahunPage;
use crate::pages::profiles_wali::{
    GuruProfilePage, SiswaProfilePage, WaliCatatanPage, WaliSiswaPage, WaliStrukturPage,
};
use crate::pages::rapor_db_pages::{
    BukuIndukPage, BukuRaporPage, DbClearPage, DbConvertPage, DbManagerPage, RaporSettingPage,
};
use crate::pages::settings_pages::{LogsPage, PengumumanPage, SekolahPage};
use crate::pages::users::{UserAdminPage, UserGuruPage, UserSiswaPage};
use crate::state::AppContext;
use cbt_shared::auth::SessionBootstrap;
use leptos::prelude::*;
use leptos_router::components::{Redirect, Route, Router, Routes};
use leptos_router::path;
use wasm_bindgen_futures::spawn_local;

#[component]
fn Protected(children: ChildrenFn) -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let children = StoredValue::new(children);
    view! {
        {move || {
            if !ctx.auth_loaded.get() {
                view! { <div class="content">"Memeriksa sesi login..."</div> }.into_any()
            } else if ctx.session.get().is_some() {
                let c = children.get_value();
                view! { <AppShell>{c()}</AppShell> }.into_any()
            } else {
                view! { <Redirect path="/login" /> }.into_any()
            }
        }}
    }
}

#[component]
fn App() -> impl IntoView {
    let ctx = AppContext::new();
    provide_context(ctx);

    Effect::new(move |_| {
        spawn_local(async move {
            if let Ok(res) = api_get::<SessionBootstrap>("/api/v1/auth/me").await {
                if res.success {
                    if let Some(boot) = res.data {
                        ctx.cbt_mode.set(boot.default_cbt_mode);
                        ctx.session.set(Some(boot));
                    }
                }
            }
            ctx.auth_loaded.set(true);
        });
    });

    view! {
        <Router>
            <Routes fallback=|| view! { <Redirect path="/dashboard" /> }>
                <Route path=path!("/login") view=LoginPage />
                <Route path=path!("/") view=|| view! { <Redirect path="/dashboard" /> } />
                <Route path=path!("/dashboard") view=|| view! { <Protected><DashboardPage /></Protected> } />

                // Master Data
                <Route path=path!("/datatahun") view=|| view! { <Protected><MasterTahunPage /></Protected> } />
                <Route path=path!("/datamapel") view=|| view! { <Protected><MasterMapelPage /></Protected> } />
                <Route path=path!("/datajurusan") view=|| view! { <Protected><MasterJurusanPage /></Protected> } />
                <Route path=path!("/datakelas") view=|| view! { <Protected><MasterKelasPage /></Protected> } />
                <Route path=path!("/datasiswa") view=|| view! { <Protected><MasterSiswaPage /></Protected> } />
                <Route path=path!("/dataekstra") view=|| view! { <Protected><MasterEkstraPage /></Protected> } />
                <Route path=path!("/dataalumni") view=|| view! { <Protected><MasterAlumniPage /></Protected> } />
                <Route path=path!("/dataalumni/edit") view=|| view! { <Protected><MasterAlumniPage /></Protected> } />
                <Route path=path!("/dataguru") view=|| view! { <Protected><MasterGuruPage /></Protected> } />
                <Route path=path!("/dataguru/editJabatan/:id_guru") view=|| view! { <Protected><MasterGuruEditJabatanPage /></Protected> } />
                <Route path=path!("/dataguru/editjabatan/:id_guru") view=|| view! { <Protected><MasterGuruEditJabatanPage /></Protected> } />

                // User Management
                <Route path=path!("/useradmin") view=|| view! { <Protected><UserAdminPage /></Protected> } />
                <Route path=path!("/userguru") view=|| view! { <Protected><UserGuruPage /></Protected> } />
                <Route path=path!("/usersiswa") view=|| view! { <Protected><UserSiswaPage /></Protected> } />

                // Pengaturan Sekolah, Pengumuman, Log Aktivitas
                <Route path=path!("/pengumuman") view=|| view! { <Protected><PengumumanPage /></Protected> } />
                <Route path=path!("/datalogs") view=|| view! { <Protected><LogsPage /></Protected> } />
                <Route path=path!("/sekolah") view=|| view! { <Protected><SekolahPage /></Protected> } />

                // CBT Setup, Bank Soal, Jadwal, Engine, Monitoring, Nilai, Analisis, Rekap, Cetak
                <Route path=path!("/cbtjenis") view=|| view! { <Protected><CbtJenisPage /></Protected> } />
                <Route path=path!("/cbtsesi") view=|| view! { <Protected><CbtSesiPage /></Protected> } />
                <Route path=path!("/cbtruang") view=|| view! { <Protected><CbtRuangPage /></Protected> } />
                <Route path=path!("/cbtnomorpeserta") view=|| view! { <Protected><CbtNomorPesertaPage /></Protected> } />
                <Route path=path!("/cbtsesisiswa") view=|| view! { <Protected><CbtSesiSiswaPage /></Protected> } />
                <Route path=path!("/cbtalokasi") view=|| view! { <Protected><CbtAlokasiPage /></Protected> } />
                <Route path=path!("/cbtpengawas") view=|| view! { <Protected><CbtPengawasPage /></Protected> } />
                <Route path=path!("/cbttoken") view=|| view! { <Protected><CbtTokenPage /></Protected> } />
                <Route path=path!("/cbtbanksoal") view=|| view! { <Protected><CbtBankSoalPage /></Protected> } />
                <Route path=path!("/cbtbanksoal/detail/:id_bank") view=|| view! { <Protected><CbtBankDetailPage /></Protected> } />
                <Route path=path!("/cbtbanksoal/buatsoal/:id_bank") view=|| view! { <Protected><CbtBuatSoalPage /></Protected> } />
                <Route path=path!("/cbtjadwal") view=|| view! { <Protected><CbtJadwalPage /></Protected> } />
                <Route path=path!("/cbtcetak") view=|| view! { <Protected><CbtCetakPage /></Protected> } />
                <Route path=path!("/cbtactivate") view=|| view! { <Protected><CbtActivatePage /></Protected> } />
                <Route path=path!("/cbtstatus") view=|| view! { <Protected><CbtStatusPage /></Protected> } />
                <Route path=path!("/cbtstatus/monitoring") view=|| view! { <Protected><CbtAntiCheatPage /></Protected> } />
                <Route path=path!("/cbtnilai") view=|| view! { <Protected><CbtNilaiPage /></Protected> } />
                <Route path=path!("/cbtanalisis") view=|| view! { <Protected><CbtAnalisisPage /></Protected> } />
                <Route path=path!("/cbtrekap") view=|| view! { <Protected><CbtRekapPage /></Protected> } />
                <Route path=path!("/kurmertp") view=|| view! { <Protected><KurmerTpPage /></Protected> } />
                <Route path=path!("/cbtrekaptp") view=|| view! { <Protected><CbtRekapTpPage /></Protected> } />

                // Profil, Wali Kelas, Ujian Siswa
                <Route path=path!("/guru") view=|| view! { <Protected><GuruProfilePage /></Protected> } />
                <Route path=path!("/walisiswa") view=|| view! { <Protected><WaliSiswaPage /></Protected> } />
                <Route path=path!("/walistruktur") view=|| view! { <Protected><WaliStrukturPage /></Protected> } />
                <Route path=path!("/walicatatan") view=|| view! { <Protected><WaliCatatanPage /></Protected> } />
                <Route path=path!("/siswa") view=|| view! { <Protected><SiswaProfilePage /></Protected> } />
                <Route path=path!("/cbtsiswa/ujian/:id_jadwal") view=|| view! { <Protected><ExamSiswaPage /></Protected> } />
                <Route path=path!("/cbtsiswa/nilai") view=|| view! { <Protected><StudentNilaiPage /></Protected> } />

                // E-Learning, Rapor, Buku Induk, Database Tools
                <Route path=path!("/elearning/jadwal") view=|| view! { <Protected><ElearningJadwalPage /></Protected> } />
                <Route path=path!("/elearning/materi") view=|| view! { <Protected><ElearningMateriTugasPage jenis=1 /></Protected> } />
                <Route path=path!("/elearning/tugas") view=|| view! { <Protected><ElearningMateriTugasPage jenis=2 /></Protected> } />
                <Route path=path!("/elearning/perpustakaan") view=|| view! { <Protected><ElearningPerpusPage /></Protected> } />
                <Route path=path!("/elearning/status") view=|| view! { <Protected><ElearningStatusPage /></Protected> } />
                <Route path=path!("/elearning/harian") view=|| view! { <Protected><ElearningRekapPage title="Kehadiran Harian E-Learning" /></Protected> } />
                <Route path=path!("/elearning/bulanan") view=|| view! { <Protected><ElearningRekapPage title="Kehadiran Bulanan E-Learning" /></Protected> } />
                <Route path=path!("/elearning/nilaisemester") view=|| view! { <Protected><ElearningRekapPage title="Rekap Nilai Semester E-Learning" /></Protected> } />
                <Route path=path!("/rapor") view=|| view! { <Protected><RaporSettingPage /></Protected> } />
                <Route path=path!("/bukurapor") view=|| view! { <Protected><BukuRaporPage /></Protected> } />
                <Route path=path!("/bukuinduk") view=|| view! { <Protected><BukuIndukPage /></Protected> } />
                <Route path=path!("/dbmanager") view=|| view! { <Protected><DbManagerPage /></Protected> } />
                <Route path=path!("/dbclear") view=|| view! { <Protected><DbClearPage /></Protected> } />
                <Route path=path!("/dbconvert") view=|| view! { <Protected><DbConvertPage /></Protected> } />
                <Route path=path!("/dbsync") view=|| view! { <Protected><DbSyncPage /></Protected> } />
            </Routes>
        </Router>
    }
}

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}

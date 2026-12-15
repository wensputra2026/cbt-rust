// Fase 6 — Staging Load Test Script (k6) untuk CBT Rust
// Skenario bertahap: 10 -> 50 -> 100 -> 250 -> 500 -> 1000 -> 1500 -> 2000 VU
// PERINGATAN: Hanya jalankan pada lingkungan STAGING (mis. http://127.0.0.1:8090),
// JANGAN jalankan pada production atau server CI3 lama tanpa persetujuan pemilik aplikasi.
//
// Contoh eksekusi:
//   k6 run -e BASE_URL=http://127.0.0.1:8090 -e STUDENT_USER=0102911807 -e STUDENT_PASS=... \
//          -e ADMIN_USER=adminCBT -e ADMIN_PASS=... -e TEST_JADWAL_ID=0 loadtest/k6_cbt_staging.js

import http from 'k6/http';
import { check, group, sleep } from 'k6';
import { Trend, Rate } from 'k6/metrics';

const BASE_URL = __ENV.BASE_URL || 'http://127.0.0.1:8090';
const PROFILE = __ENV.PROFILE || 'full'; // 'smoke' | 'staging' | 'full'
const ADMIN_USER = __ENV.ADMIN_USER || '';
const ADMIN_PASS = __ENV.ADMIN_PASS || '';
const ADMIN_COOKIE = __ENV.ADMIN_COOKIE || '';
const STUDENT_USER = __ENV.STUDENT_USER || '';
const STUDENT_PASS = __ENV.STUDENT_PASS || '';
const TEST_JADWAL_ID = __ENV.TEST_JADWAL_ID || '0';
const TEST_TOKEN = __ENV.TEST_TOKEN || '';

const autosaveLatency = new Trend('cbt_autosave_duration', true);
const submitLatency = new Trend('cbt_submit_duration', true);
const questionLatency = new Trend('cbt_question_duration', true);
const dashboardLatency = new Trend('cbt_dashboard_duration', true);
const errorRate = new Rate('cbt_error_rate');

const fullStages = [
  { duration: '20s', target: 10 },
  { duration: '30s', target: 50 },
  { duration: '30s', target: 100 },
  { duration: '45s', target: 250 },
  { duration: '45s', target: 500 },
  { duration: '60s', target: 1000 },
  { duration: '60s', target: 1500 },
  { duration: '60s', target: 2000 },
  { duration: '30s', target: 0 },
];

const fullFastStages = [
  { duration: '6s', target: 10 },
  { duration: '8s', target: 50 },
  { duration: '8s', target: 100 },
  { duration: '10s', target: 250 },
  { duration: '10s', target: 500 },
  { duration: '12s', target: 1000 },
  { duration: '12s', target: 1500 },
  { duration: '12s', target: 2000 },
  { duration: '8s', target: 0 },
];

const stagingStages = [
  { duration: '8s', target: 10 },
  { duration: '10s', target: 50 },
  { duration: '10s', target: 100 },
  { duration: '12s', target: 250 },
  { duration: '12s', target: 500 },
  { duration: '8s', target: 0 },
];

const smokeStages = [
  { duration: '5s', target: 10 },
  { duration: '10s', target: 50 },
  { duration: '5s', target: 0 },
];

export const options = {
  stages:
    PROFILE === 'smoke'
      ? smokeStages
      : PROFILE === 'staging'
        ? stagingStages
        : PROFILE === 'full_fast'
          ? fullFastStages
          : fullStages,
  summaryTrendStats: ['avg', 'min', 'med', 'p(90)', 'p(95)', 'p(99)', 'max'],
  thresholds: {
    http_req_failed: ['rate<0.02'],
    http_req_duration: ['p(95)<1500'],
    cbt_error_rate: ['rate<0.02'],
  },
};

function login(username, password) {
  const res = http.post(
    `${BASE_URL}/api/v1/auth/login`,
    JSON.stringify({ username, password }),
    { headers: { 'Content-Type': 'application/json' } }
  );
  const ok = check(res, { 'login 200': (r) => r.status === 200 });
  errorRate.add(!ok);
  if (!ok) return null;
  try {
    const body = res.json();
    return body?.data?.csrf_token || '';
  } catch (_) {
    return null;
  }
}

export default function () {
  // 1. Health & Public Bootstrap (semua VU)
  group('Public & Static Bootstrap', () => {
    const h = http.get(`${BASE_URL}/api/v1/health`);
    const pub = http.get(`${BASE_URL}/api/v1/auth/public-info`);
    const ok = check(h, { 'health 200': (r) => r.status === 200 }) &&
               check(pub, { 'public-info 200': (r) => r.status === 200 });
    errorRate.add(!ok);
  });

  // 2. Admin Dashboard & Monitoring (via reusable session cookie or 10% login)
  if (ADMIN_COOKIE) {
    group('Authenticated Dashboard & Monitoring', () => {
      const hdrs = { Cookie: `cbt_rust_session=${ADMIN_COOKIE}` };
      const t0 = Date.now();
      const dash = http.get(`${BASE_URL}/api/v1/dashboard/admin`, { headers: hdrs });
      dashboardLatency.add(Date.now() - t0);
      const st = http.get(`${BASE_URL}/api/v1/cbt/status`, { headers: hdrs });
      const tok = http.get(`${BASE_URL}/api/v1/dashboard/token`, { headers: hdrs });
      const ok = check(dash, { 'dash admin 200': (r) => r.status === 200 }) &&
                 check(st, { 'status 200': (r) => r.status === 200 }) &&
                 check(tok, { 'token 200': (r) => r.status === 200 });
      errorRate.add(!ok);
    });
  } else if (ADMIN_USER && ADMIN_PASS && __VU % 10 === 0) {
    group('Admin Dashboard & Monitoring', () => {
      const csrf = login(ADMIN_USER, ADMIN_PASS);
      if (csrf !== null) {
        const t0 = Date.now();
        const dash = http.get(`${BASE_URL}/api/v1/dashboard/admin`);
        dashboardLatency.add(Date.now() - t0);
        const st = http.get(`${BASE_URL}/api/v1/cbt/status`);
        const ac = http.get(`${BASE_URL}/api/v1/cbt/anticheat`);
        const ok = check(dash, { 'dash admin 200': (r) => r.status === 200 }) &&
                   check(st, { 'status 200': (r) => r.status === 200 }) &&
                   check(ac, { 'anticheat 200': (r) => r.status === 200 });
        errorRate.add(!ok);
        http.post(`${BASE_URL}/api/v1/auth/logout`, '{}', {
          headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': csrf },
        });
      }
    });
  }

  // 3. Simulasi Siswa CBT: Dashboard -> Confirm -> Start -> Question -> Autosave -> Finish
  if (STUDENT_USER && STUDENT_PASS && Number(TEST_JADWAL_ID) > 0) {
    group('Student CBT Flow', () => {
      const csrf = login(STUDENT_USER, STUDENT_PASS);
      if (csrf !== null) {
        const hdrs = { 'Content-Type': 'application/json', 'X-CSRF-Token': csrf };
        const t0 = Date.now();
        const dash = http.get(`${BASE_URL}/api/v1/dashboard/siswa`);
        dashboardLatency.add(Date.now() - t0);
        check(dash, { 'dash siswa 200': (r) => r.status === 200 });

        const conf = http.get(`${BASE_URL}/api/v1/exam/confirm/${TEST_JADWAL_ID}`);
        check(conf, { 'confirm 200': (r) => r.status === 200 });

        const startRes = http.post(
          `${BASE_URL}/api/v1/exam/start`,
          JSON.stringify({ id_jadwal: Number(TEST_JADWAL_ID), token: TEST_TOKEN || null }),
          { headers: hdrs }
        );
        if (startRes.status === 200) {
          const tq = Date.now();
          const qres = http.get(`${BASE_URL}/api/v1/exam/question/${TEST_JADWAL_ID}?nomor=1`);
          questionLatency.add(Date.now() - tq);
          if (qres.status === 200) {
            const q = qres.json()?.data?.question;
            if (q) {
              const ta = Date.now();
              const saveRes = http.post(
                `${BASE_URL}/api/v1/exam/save-jawaban`,
                JSON.stringify({
                  id_jadwal: Number(TEST_JADWAL_ID),
                  id_soal: q.id_soal,
                  jenis: q.jenis,
                  pg_alias: q.jenis === 1 ? 'A' : null,
                  text_answer: q.jenis >= 4 ? 'jawaban uji staging' : null,
                }),
                { headers: hdrs }
              );
              autosaveLatency.add(Date.now() - ta);
              check(saveRes, { 'autosave 200': (r) => r.status === 200 });
            }
          }
          const tf = Date.now();
          const fin = http.post(
            `${BASE_URL}/api/v1/exam/finish`,
            JSON.stringify({ id_jadwal: Number(TEST_JADWAL_ID) }),
            { headers: hdrs }
          );
          submitLatency.add(Date.now() - tf);
          check(fin, { 'finish ok or already finished': (r) => r.status === 200 || r.status === 400 });
        }

        http.post(`${BASE_URL}/api/v1/auth/logout`, '{}', { headers: hdrs });
      }
    });
  }

  sleep(0.5);
}

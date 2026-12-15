import http from 'k6/http';
import { check, sleep } from 'k6';
import { Trend, Rate } from 'k6/metrics';

const BASE_URL = __ENV.TARGET_URL || 'http://127.0.0.1:8091';
const JADWAL_ID = Number(__ENV.JADWAL_ID || '182');
const VUS = Number(__ENV.STAGE_VUS || '10');
const RAMP = __ENV.STAGE_RAMP || '5s';
const HOLD = __ENV.STAGE_HOLD || '15s';

const loginMs = new Trend('cbt_login_ms', true);
const dashboardMs = new Trend('cbt_dashboard_ms', true);
const questionMs = new Trend('cbt_question_ms', true);
const autosaveMs = new Trend('cbt_autosave_ms', true);
const submitMs = new Trend('cbt_submit_ms', true);
const monitoringMs = new Trend('cbt_monitoring_ms', true);
const nilaiMs = new Trend('cbt_nilai_ms', true);
const appErrorRate = new Rate('cbt_app_error_rate');

export const options = {
  noCookiesReset: true,
  stages: [
    { duration: RAMP, target: VUS },
    { duration: HOLD, target: VUS },
  ],
  thresholds: {
    http_req_failed: ['rate<0.05'],
  },
  summaryTrendStats: ['avg', 'min', 'med', 'p(90)', 'p(95)', 'p(99)', 'max', 'count'],
};

let state = {
  loggedIn: false,
  sid: '',
  csrf: '',
  role: 'siswa',
  started: false,
  finished: false,
  soalIds: [],
  iterCount: 0,
};

function vuIp() {
  const b = Math.floor((__VU - 1) / 250) + 1;
  const c = ((__VU - 1) % 250) + 1;
  return `10.10.${b}.${c}`;
}

function pad4(n) {
  return String(n).padStart(4, '0');
}

function doLogin(username, password, roleHint) {
  const res = http.post(
    `${BASE_URL}/api/v1/auth/login`,
    JSON.stringify({ username, password }),
    {
      headers: {
        'Content-Type': 'application/json',
        'X-Forwarded-For': vuIp(),
      },
      tags: { op: 'login' },
    }
  );
  loginMs.add(res.timings.duration);
  const ok = check(res, { 'login 200': (r) => r.status === 200 });
  appErrorRate.add(!ok);
  if (!ok) return false;
  try {
    const body = res.json();
    state.csrf = body.data.csrf_token;
    const ck = res.cookies && res.cookies['cbt_rust_session'];
    if (ck && ck.length > 0) {
      state.sid = ck[0].value;
    }
    state.loggedIn = true;
    state.role = roleHint;
    return true;
  } catch (_) {
    return false;
  }
}

export default function () {
  const isMonitor = __VU % 25 === 0;
  const headers = {
    'X-Forwarded-For': vuIp(),
    'Content-Type': 'application/json',
  };

  if (!state.loggedIn) {
    if (isMonitor) {
      doLogin('nenoliuadrian@gmail.com', 'SManben2020-2021', 'guru');
    } else {
      const idx = ((__VU - 1) % 2000) + 1;
      doLogin(`stg_vu_${pad4(idx)}`, '0102911807', 'siswa');
    }
    if (!state.loggedIn) {
      sleep(0.5);
      return;
    }
  }

  headers['X-CSRF-Token'] = state.csrf;
  if (state.sid) {
    headers['Cookie'] = `cbt_rust_session=${state.sid}`;
  }

  if (state.role === 'guru') {
    const dRes = http.get(`${BASE_URL}/api/v1/dashboard/guru`, { headers, tags: { op: 'dashboard' } });
    dashboardMs.add(dRes.timings.duration);
    appErrorRate.add(dRes.status !== 200);

    const stRes = http.get(`${BASE_URL}/api/v1/cbt/status?id_jadwal=${JADWAL_ID}`, {
      headers,
      tags: { op: 'monitoring' },
    });
    monitoringMs.add(stRes.timings.duration);
    appErrorRate.add(stRes.status !== 200);

    const nRes = http.get(`${BASE_URL}/api/v1/cbt/nilai?id_jadwal=${JADWAL_ID}`, {
      headers,
      tags: { op: 'nilai' },
    });
    nilaiMs.add(nRes.timings.duration);
    appErrorRate.add(nRes.status !== 200);

    sleep(0.4);
    return;
  }

  // Siswa CBT workflow
  if (!state.started) {
    const dRes = http.get(`${BASE_URL}/api/v1/dashboard/siswa`, { headers, tags: { op: 'dashboard' } });
    dashboardMs.add(dRes.timings.duration);
    appErrorRate.add(dRes.status !== 200);

    const cRes = http.get(`${BASE_URL}/api/v1/exam/confirm/${JADWAL_ID}`, {
      headers,
      tags: { op: 'confirm' },
    });
    appErrorRate.add(cRes.status !== 200);

    const sRes = http.post(
      `${BASE_URL}/api/v1/exam/start`,
      JSON.stringify({ id_jadwal: JADWAL_ID, token: null }),
      { headers, tags: { op: 'start' } }
    );
    questionMs.add(sRes.timings.duration);
    const sOk = check(sRes, { 'start 200': (r) => r.status === 200 });
    appErrorRate.add(!sOk);
    if (sOk) {
      try {
        const sj = sRes.json();
        state.soalIds = (sj.data.slots || []).map((x) => x.id_soal);
        state.started = true;
      } catch (_) {}
    }
    sleep(0.2);
    return;
  }

  if (!state.finished) {
    state.iterCount += 1;
    const nomor = (state.iterCount % Math.max(state.soalIds.length, 1)) + 1;
    const qRes = http.get(
      `${BASE_URL}/api/v1/exam/question/${JADWAL_ID}?nomor=${nomor}`,
      { headers, tags: { op: 'question' } }
    );
    questionMs.add(qRes.timings.duration);
    appErrorRate.add(qRes.status !== 200);

    let targetSoal = state.soalIds[nomor - 1] || 378;
    try {
      const qj = qRes.json();
      if (qj && qj.data && qj.data.question && qj.data.question.id_soal) {
        targetSoal = qj.data.question.id_soal;
      }
    } catch (_) {}

    const opts = ['A', 'B', 'C', 'D', 'E'];
    const pg = opts[(state.iterCount + __VU) % 5];
    const savRes = http.post(
      `${BASE_URL}/api/v1/exam/save-jawaban`,
      JSON.stringify({
        id_jadwal: JADWAL_ID,
        id_soal: targetSoal,
        jenis: 1,
        pg_alias: pg,
      }),
      { headers, tags: { op: 'autosave' } }
    );
    autosaveMs.add(savRes.timings.duration);
    appErrorRate.add(savRes.status !== 200);

    // Kirim jawaban final (penilaian) pada iterasi ke-10 agar pengambilan soal & autosave dominan
    if (state.iterCount >= 10) {
      const finRes = http.post(
        `${BASE_URL}/api/v1/exam/finish`,
        JSON.stringify({ id_jadwal: JADWAL_ID, force_timeout: false }),
        { headers, tags: { op: 'submit' } }
      );
      submitMs.add(finRes.timings.duration);
      appErrorRate.add(finRes.status !== 200);
      state.finished = true;
    }
    sleep(0.25);
    return;
  }

  // Setelah submit: baca nilai siswa & dashboard (simulasi trafik pasca-kumpul)
  const vRes = http.get(`${BASE_URL}/api/v1/exam/nilai`, { headers, tags: { op: 'nilai' } });
  nilaiMs.add(vRes.timings.duration);
  appErrorRate.add(vRes.status !== 200);
  sleep(0.4);
}

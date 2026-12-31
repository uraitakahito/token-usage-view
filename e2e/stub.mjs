// castlist と、host の負荷の Prometheus の代わり（ブラウザの試験と、公開する写しを撮る時だけが使う。作り物の data）。castlist の答えは、
// 定義（model/castlist/）の restJson1 の形で、token-usage-view が読む操作だけに答える（ほかのパスは 404）:
//   GET /healthz                                           ok
//   GET /api/usage?from=&to=&maxResults=&nextToken=&sessionId=
//                                                          castlist の ListUsage: 作り物のセッション 8 つの行（窓が 3 日まで
//                                                          なら 1 時間ごと、より長ければ 6 時間ごと。sessionId で絞った問い
//                                                          は 1 時間ごと）。ページは maxResults ごと
//   GET /api/sessions/<id>                                 castlist の GetSession: 作り物のセッションの頭と、要約（compacted）の
//                                                          出来事（直近 31 日）。無い id は 404
//   GET /api/v1/query_range?query=&start=&end=&step=       Prometheus の HTTP API: node_load1{job="node"} の作り物の load（昼に高く
//                                                          夜に低い形）。ほかの問いの字は 400（Prometheus の誤りの形）
// 窓は token-usage-view が今の時刻から決めるので、行の時刻は、問いの引数（from・to）から作る。コストは、時刻（時）から決まる数で
// 作るので、同じ時の行は、いつ聞いても同じ（前の期間との差も出る）。
//   STUB_LISTEN  待ち受ける所（既定は 127.0.0.1:0。取れた port を、起きた行 `listen=127.0.0.1:<port>` に出す）
import { createServer } from 'node:http';

const HOUR = 3_600_000;
const iso = (millis) => new Date(millis).toISOString();

/**
 * 作り物のセッション（id・名・役割・プロジェクトの folder の終わりの名・tpm.key・tpm.subject・model・effort・
 * 1 時間のコストの目安（100 万分の 1 ドル））。ラベルは本物の形に寄せる: プロジェクト（tpm.project）は folder の path、
 * 開発者は tpm.subject を持たず tpm.key が課題の Key、
 * Staff は tpm.subject とメンバーの Key（`<課題>.staff`）、tpm・director・devops・auditor は課題をまたぐ Key。
 */
const SESSIONS = [
  ['019a0000-0000-7000-8000-000000000001', 'ai-118-swe.1', 'software-engineer', 'ai', 'AI-118', null, 'claude-opus-5-5', 'high', 420_000],
  ['019a0000-0000-7000-8000-000000000002', 'capture-475-swe.1', 'software-engineer', 'web-capture', 'CAPTURE-475', null, 'claude-opus-5-5', 'high', 320_000],
  ['019a0000-0000-7000-8000-000000000003', 'tpm.1', 'tpm', 'ai', 'tpm/ai', null, 'claude-opus-5-5', 'high', 210_000],
  ['019a0000-0000-7000-8000-000000000004', 'ai-118-staff.1', 'staff-engineer', 'ai', 'AI-118.staff', 'AI-118', 'claude-sonnet-5-6', 'high', 150_000],
  ['019a0000-0000-7000-8000-000000000005', 'director.1', 'director', 'engineering', 'director', null, 'claude-opus-5-5', 'medium', 180_000],
  ['019a0000-0000-7000-8000-000000000006', 'devops.1', 'devops-engineer', 'four-keys', 'devops', null, 'gpt-6.3-astra', 'medium', 90_000],
  ['019a0000-0000-7000-8000-000000000007', 'audit.1', 'auditor', 'ai', 'audit', null, 'claude-haiku-5-5', 'low', 60_000],
  ['019a0000-0000-7000-8000-000000000008', 'fk-12-swe.1', 'software-engineer', 'four-keys', 'FK-12', null, 'claude-sonnet-5-6', 'high', 110_000],
].map(([id, name, role, project, key, subject, model, effort, rate]) => ({ id, name, role, project, key, subject, model, effort, rate }));

/** 自動の圧縮の窓のラベル（ai-118-swe.1 だけが渡す。ほかの Claude Code のセッションは既定の 400,000）。 */
const COMPACT_WINDOW = { '019a0000-0000-7000-8000-000000000001': 200_000 };
/** Claude Code のセッションの、要約の間（時）。会話は、要約から次の要約まで伸び、要約で縮む。 */
const cycle = (s) => (COMPACT_WINDOW[s.id] ? 9 : 14);
const claude = (s) => !s.model.startsWith('gpt');

/** セッション `s` の、時 `hour` の、いちばん大きい total input tokens（要約の後から、窓の少し手前まで伸びる）。 */
function peak(s, hour) {
  if (s.model === 'claude-haiku-5-5') return 112_000;
  const top = (COMPACT_WINDOW[s.id] ?? 400_000) * 0.9;
  const length = claude(s) ? cycle(s) : 20;
  const shift = Number(s.id.slice(-1));
  const grown = ((hour + shift) % length) / (length - 1);
  return Math.round(18_000 + (top - 18_000) * grown);
}

/** セッション `s` の、時 `hour`（UNIX の時の番号）の重み（昼に多く、夜に少ない形と、セッションごと・日ごとのずれ）。 */
function weight(s, hour) {
  const shift = Number(s.id.slice(-1));
  const day = (Math.sin(((hour + shift) / 24) * 2 * Math.PI - Math.PI / 2) + 1) / 2;
  const wave = (Math.sin((hour * 7 + shift * 13) / 5) + 1) / 2;
  // 日（日本の日）ごとの多い少ない（前の期間との差が出るように）。
  const date = Math.floor((hour + 9) / 24);
  const busy = 0.75 + 0.05 * ((date * 37) % 11);
  return (0.15 + 0.6 * day + 0.25 * wave) * busy;
}

/** セッション `s` の、時刻 `at` の行。`hours` は、行にまとめた時間の数。 */
function row(s, at, hours) {
  const hour = Math.floor(at / HOUR);
  const cost = Math.round(s.rate * hours * weight(s, hour));
  const requests = Math.max(1, Math.round(cost / 60_000));
  const input = Math.round(cost / 8);
  const stamp = iso(at);
  const usage = {
    id: `u-${s.id.slice(-4)}-${hour}`, sessionId: s.id, model: s.model, speed: 'standard', serviceTier: 'standard',
    fromAt: stamp, toAt: stamp, apiRequestCount: requests,
    inputTokens: input, outputTokens: Math.round(input * 1.4), cacheReadTokens: input * 22,
    cacheWrite5mTokens: Math.round(input * 0.6), cacheWrite1hTokens: Math.round(input * 1.2),
    webSearchRequests: 0, webFetchRequests: 0, costMicroUsd: cost, peakTotalInputTokens: peak(s, hour),
    buckets: [], sentAt: stamp, receivedAt: stamp, clockSkew: false, effort: s.effort,
  };
  // コストの内訳（和はコストと合う）。偶数の時の行だけに付ける（内訳の無い行も混ぜる）。
  if (hour % 2 === 0) {
    const part = (share) => Math.floor(cost * share);
    usage.inputCostMicroUsd = part(0.12);
    usage.outputCostMicroUsd = part(0.38);
    usage.cacheReadCostMicroUsd = part(0.2);
    usage.cacheWrite5mCostMicroUsd = part(0.1);
    usage.cacheWrite1hCostMicroUsd = cost - part(0.12) - part(0.38) - part(0.2) - part(0.1);
  }
  // haiku は、長い入力の割増の段（段 4 = 100k から上）に、いくつかのリクエストを入れる。
  if (s.model === 'claude-haiku-5-5') {
    usage.apiRequestCount = requests + 5;
    usage.buckets = [
      { bucket: 2, apiRequestCount: requests + 4, costMicroUsd: Math.round(cost * 0.6) },
      { bucket: 4, apiRequestCount: 1, costMicroUsd: Math.round(cost * 0.4) },
    ];
  }
  return usage;
}

/** 窓（from <= toAt < to）の行の全部（時刻の順）。 */
function rows(from, to, sessionId) {
  // セッション 1 つの問い（セッションの画面）は、文脈の伸びの図が時ごとに続くよう、長い窓でも 1 時間ごと。
  const step = sessionId || to - from <= 3 * 24 * HOUR ? HOUR : 6 * HOUR;
  const out = [];
  for (let at = Math.ceil(from / step) * step + 30 * 60_000; at < to; at += step) {
    for (const s of SESSIONS) {
      if (sessionId && s.id !== sessionId) continue;
      // tpm は、夜（日本の 0〜6 時）は動かない。
      const japan = (Math.floor(at / HOUR) + 9) % 24;
      if (s.role === 'tpm' && japan < 6) continue;
      out.push(row(s, at, step / HOUR));
    }
  }
  return out;
}

const listed = (s) => ({ id: s.id, name: s.name, labels: labels(s), cli: s.model.startsWith('gpt') ? 'codex' : 'claude' });
function labels(s) {
  const out = { 'tpm.role': s.role, 'tpm.project': `/work/projects/${s.project}`, 'tpm.key': s.key };
  if (s.subject) out['tpm.subject'] = s.subject;
  return out;
}

/** セッション `s` の、直近 31 日の要約の出来事（要約の間ごと、時の 10 分過ぎ。Codex のセッションには無い）。 */
function compactions(s) {
  if (!claude(s) || s.model === 'claude-haiku-5-5') return [];
  const now = Math.floor(Date.now() / HOUR);
  const shift = Number(s.id.slice(-1));
  const out = [];
  for (let hour = now - 31 * 24; hour <= now; hour++) {
    if ((hour + shift) % cycle(s) !== 0) continue;
    const at = iso(hour * HOUR + 10 * 60_000);
    const detail = { trigger: 'auto', preTokens: peak(s, hour - 1), postTokens: 16_000 };
    out.push({ id: `e-${s.id.slice(-4)}-${hour}`, sessionId: s.id, type: 'compacted', detail, sentAt: at, receivedAt: at, clockSkew: false });
  }
  return out;
}

/** ListUsage の 1 ページ。 */
function usage(url) {
  const time = (name) => Date.parse(url.searchParams.get(name) ?? '');
  const all = rows(time('from'), time('to'), url.searchParams.get('sessionId'));
  const size = Number(url.searchParams.get('maxResults') || 100);
  const start = Number(url.searchParams.get('nextToken') || 0);
  const page = all.slice(start, start + size);
  const ids = [...new Set(page.map((r) => r.sessionId))];
  const body = { asOf: iso(Date.now()), usage: page, sessions: ids.map((id) => listed(SESSIONS.find((s) => s.id === id))) };
  if (start + size < all.length) body.nextToken = String(start + size);
  return body;
}

/** GetSession。 */
function session(s) {
  const at = iso(Date.now() - 3 * 24 * HOUR);
  return {
    id: s.id, name: s.name, kind: 'ai', issuer: 'tpm', sentAt: at, receivedAt: at, clockSkew: false,
    labels: COMPACT_WINDOW[s.id] ? { ...labels(s), 'tpm.compact-window': String(COMPACT_WINDOW[s.id]) } : labels(s),
    bindings: [], currentBindings: [], events: compactions(s), settings: [],
    currentSettings: { sessionId: s.id, model: s.model, effort: s.effort, source: 'requested', sentAt: at, receivedAt: at, clockSkew: false },
    linksIn: [], linksOut: [], state: { presence: 'open', present: true, inferred: false },
    asOf: iso(Date.now()), cli: listed(s).cli,
  };
}

function send(response, status, body, headers = {}) {
  response.writeHead(status, { 'content-type': 'application/json', ...headers });
  response.end(JSON.stringify(body));
}
const error = (response, status, kind, message) => send(response, status, { message }, { 'x-amzn-errortype': kind });

/** Prometheus の答えに読む問い（token-usage-view が決めた字）。 */
const LOAD_QUERY = 'node_load1{job="node"}';

/** 時刻 `t`（秒）の作り物の load（日本の昼に高く、夜に低い。少し揺らす）。 */
function load(t) {
  const hour = ((t / 3600 + 9) % 24 + 24) % 24;
  const day = (Math.sin(((hour - 8) / 24) * 2 * Math.PI) + 1) / 2;
  return Math.round((4 + 38 * day + 6 * Math.sin(t / 1700) + 3 * Math.sin(t / 310)) * 100) / 100;
}

/** Prometheus の query_range。 */
function queryRange(url, response) {
  const number = (name) => Number(url.searchParams.get(name));
  const [start, end, step] = ['start', 'end', 'step'].map(number);
  if (url.searchParams.get('query') !== LOAD_QUERY || !(step > 0) || !(start <= end)) {
    return send(response, 400, { status: 'error', errorType: 'bad_data', error: '作り物の Prometheus が知らない問い' });
  }
  const values = [];
  for (let t = start; t <= end; t += step) values.push([t, String(load(t))]);
  const metric = { __name__: 'node_load1', instance: '127.0.0.1:9100', job: 'node' };
  return send(response, 200, { status: 'success', data: { resultType: 'matrix', result: [{ metric, values }] } });
}

const server = createServer((request, response) => {
  const url = new URL(request.url ?? '/', 'http://127.0.0.1');
  if (request.method !== 'GET') return error(response, 405, 'MethodNotAllowed', 'GET だけ');
  if (url.pathname === '/healthz') {
    return send(response, 200, { status: 'ok', version: '0.0.0', now: new Date().toISOString().replace(/\.\d{3}Z$/, 'Z') });
  }
  if (url.pathname === '/api/usage') return send(response, 200, usage(url));
  if (url.pathname === '/api/v1/query_range') return queryRange(url, response);
  const asked = url.pathname.match(/^\/api\/sessions\/([^/]+)$/);
  if (asked) {
    const s = SESSIONS.find((s) => s.id === decodeURIComponent(asked[1]));
    return s ? send(response, 200, session(s)) : error(response, 404, 'NotFound', '無いセッション');
  }
  return error(response, 404, 'NotFound', '無いパス');
});

const [host, port] = (process.env.STUB_LISTEN || '127.0.0.1:0').split(':');
server.listen(Number(port), host, () => {
  const address = server.address();
  // 起きた行（playwright.config.ts が port を読む）。port の後に空白を置く。
  console.log(`stub listen=${address.address}:${address.port} ready`);
});

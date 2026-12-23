#!/usr/bin/env node
// Solas AI Hub — daemon 24/7 no servidor do usuário (Node 20+, zero dependências).
// Roda agendamentos e tarefas com as assinaturas sincronizadas pelo Solas, mesmo com o PC desligado.
//
// Uso:
//   node hub.js daemon                 loop principal (systemd)
//   node hub.js status [pc]            JSON de status (pc = o Solas do PC está ligado)
//   node hub.js claim <id> <ts>        quem roda este horário da rotina: PC ou servidor
//   node hub.js put-conns   < json     conexões atualizadas do PC
//   node hub.js mcp                    servidor MCP dos agentes (conectores e memória)
//   node hub.js submit      < job.json enfileira tarefa → {id}
//   node hub.js runs <sinceTs>         execuções finalizadas depois de sinceTs (segundos)
//   node hub.js put-schedules < json   recebe agendamentos do PC
//   node hub.js creds-sync  < json     reconcilia credenciais (mais nova vence) → credenciais do hub mais novas
//   node hub.js prune                  remove contas que não estão mais no accounts.json
'use strict';

const fs = require('fs');
const path = require('path');
const os = require('os');
const { spawn, spawnSync } = require('child_process');

const VERSION = '1.1.0';
const H = process.env.SOLAS_HUB_DIR || path.join(os.homedir(), '.solas-hub');
const P = (...a) => path.join(H, ...a);
const MAX_PARALLEL = 2;
const RUN_TIMEOUT_MS = 60 * 60 * 1000;
const KEEP_RUNS = 300;
const PC_AWAY = 240; // sem sinal do PC por este tempo → o servidor assume as rotinas dos agentes

for (const d of ['accounts', 'queue', 'runs', 'work', 'logs']) fs.mkdirSync(P(d), { recursive: true, mode: 0o700 });

const now = () => Math.floor(Date.now() / 1000);
const readJson = (f, def) => { try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch { return def; } };
const writeJson = (f, v) => { const t = `${f}.${process.pid}.tmp`; fs.writeFileSync(t, JSON.stringify(v, null, 2), { mode: 0o600 }); fs.renameSync(t, f); };
const readStdin = () => { try { return JSON.parse(fs.readFileSync(0, 'utf8') || '{}'); } catch { return {}; } };
const out = (v) => process.stdout.write(JSON.stringify(v));
const log = (...a) => { const l = `[${new Date().toISOString()}] ${a.join(' ')}\n`; try { fs.appendFileSync(P('logs', 'hub.log'), l); } catch {} };
const newId = (p) => `${p}_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;

/* ───────────────────────── agenda (porta fiel de scheduler.rs) ───────────────────────── */

function parseHHMM(s) { const [h, m] = String(s || '09:00').split(':').map((x) => parseInt(x, 10)); return [Math.min(23, h || 0), Math.min(59, m || 0)]; }
// "local" = UTC deslocado pelo offset do PC do usuário (mesma lógica do Solas desktop)
function localParts(utc, off) { const d = new Date((utc + off) * 1000); return { y: d.getUTCFullYear(), mo: d.getUTCMonth() + 1, d: d.getUTCDate(), h: d.getUTCHours(), mi: d.getUTCMinutes(), dow: d.getUTCDay() }; }
function fromLocal(y, mo, d, h, mi, off) { return Date.UTC(y, mo - 1, d, h, mi, 0) / 1000 - off; }
const daysInMonth = (y, mo) => new Date(Date.UTC(y, mo, 0)).getUTCDate();

function cronField(expr, min, max) {
  const set = new Set();
  for (const part of String(expr).split(',')) {
    let [range, step] = part.split('/'); step = step ? parseInt(step, 10) : 1;
    let a = min, b = max;
    if (range !== '*') { const [x, y] = range.split('-').map((n) => parseInt(n, 10)); a = x; b = Number.isNaN(y) || y === undefined ? (part.includes('/') ? max : x) : y; }
    for (let v = a; v <= b; v += Math.max(1, step)) set.add(v === 7 && max === 7 ? 0 : v);
  }
  return set;
}
function nextCron(expr, nowUtc, off) {
  const f = String(expr || '').trim().split(/\s+/);
  if (f.length !== 5) return null;
  const [mi, ho, dom, mo, dow] = [cronField(f[0], 0, 59), cronField(f[1], 0, 23), cronField(f[2], 1, 31), cronField(f[3], 1, 12), cronField(f[4], 0, 7)];
  const domStar = f[2] === '*', dowStar = f[4] === '*';
  let t = Math.floor(nowUtc / 60) * 60 + 60;
  for (let i = 0; i < 366 * 24 * 60; i++, t += 60) {
    const p = localParts(t, off);
    if (!mi.has(p.mi) || !ho.has(p.h) || !mo.has(p.mo)) continue;
    const dOk = domStar && dowStar ? true : domStar ? dow.has(p.dow) : dowStar ? dom.has(p.d) : (dom.has(p.d) || dow.has(p.dow));
    if (dOk) return t;
  }
  return null;
}
function computeNextRun(s, nowUtc, off) {
  const kind = s.kind || 'daily';
  if (kind === 'interval') {
    const v = Math.max(1, s.intervalValue || 1);
    const step = s.intervalUnit === 'hours' ? v * 3600 : s.intervalUnit === 'days' ? v * 86400 : v * 60;
    return nowUtc + Math.max(60, step);
  }
  const [h, m] = parseHHMM(s.timeHhmm);
  if (kind === 'daily') { const c = localParts(nowUtc, off); const t = fromLocal(c.y, c.mo, c.d, h, m, off); return t > nowUtc ? t : t + 86400; }
  if (kind === 'weekly') {
    const days = s.daysOfWeek || []; if (!days.length) return null;
    const c = localParts(nowUtc, off); const mid = fromLocal(c.y, c.mo, c.d, 0, 0, off);
    for (let k = 0; k <= 7; k++) { const p = localParts(mid + k * 86400, off); if (days.includes(p.dow)) { const t = fromLocal(p.y, p.mo, p.d, h, m, off); if (t > nowUtc) return t; } }
    return null;
  }
  if (kind === 'monthly') {
    const want = Math.min(31, Math.max(1, s.dayOfMonth || 1)); const c = localParts(nowUtc, off); let y = c.y, mo = c.mo;
    for (let k = 0; k < 14; k++) { const t = fromLocal(y, mo, Math.min(want, daysInMonth(y, mo)), h, m, off); if (t > nowUtc) return t; if (++mo > 12) { mo = 1; y++; } }
    return null;
  }
  if (kind === 'once') return s.onceAt && s.onceAt > nowUtc ? s.onceAt : null;
  if (kind === 'cron') return nextCron(s.cronExpr, nowUtc, off);
  return null;
}

/* ───────────────────────── credenciais ───────────────────────── */

const CRED_FILES = { claude: ['.credentials.json'], codex: ['auth.json'], antigravity: ['token.json'] };
function credStamp(provider, files) {
  try {
    if (provider === 'claude') return Number(JSON.parse(files['.credentials.json']).claudeAiOauth.expiresAt) || 0;
    if (provider === 'codex') { const j = JSON.parse(files['auth.json']); return Date.parse(j.last_refresh) || 0; }
    if (provider === 'antigravity') { const j = JSON.parse(files['token.json']); return Date.parse(j.token?.expiry || j.expiry) || 0; }
  } catch {}
  return 0;
}
function accProvider(id) { try { return fs.readFileSync(P('accounts', id, '.provider'), 'utf8').trim(); } catch { return ''; } }
function readCredFiles(id, provider) {
  const o = {};
  for (const f of CRED_FILES[provider] || []) { try { o[f] = fs.readFileSync(P('accounts', id, f), 'utf8'); } catch {} }
  return o;
}

function credsSync(input) {
  const reply = { accounts: {} };
  for (const [id, a] of Object.entries(input.accounts || {})) {
    const provider = a.provider;
    if (!CRED_FILES[provider]) continue;
    const pcFiles = {};
    for (const [n, b64] of Object.entries(a.files || {})) pcFiles[n] = Buffer.from(b64, 'base64').toString('utf8');
    const dir = P('accounts', id);
    fs.mkdirSync(dir, { recursive: true, mode: 0o700 });
    if (!accProvider(id)) fs.writeFileSync(path.join(dir, '.provider'), provider, { mode: 0o600 });
    const hubFiles = readCredFiles(id, provider);
    const pcT = credStamp(provider, pcFiles), hubT = credStamp(provider, hubFiles);
    if (Object.keys(pcFiles).length && (pcT > hubT || !Object.keys(hubFiles).length)) {
      for (const [n, c] of Object.entries(pcFiles)) { const f = path.join(dir, n); fs.writeFileSync(`${f}.tmp`, c, { mode: 0o600 }); fs.renameSync(`${f}.tmp`, f); }
    } else if (hubT > pcT && Object.keys(hubFiles).length) {
      reply.accounts[id] = { provider, files: Object.fromEntries(Object.entries(hubFiles).map(([n, c]) => [n, Buffer.from(c).toString('base64')])) };
    }
  }
  return reply;
}

/* ───────────────────────── execução de agentes ───────────────────────── */

const HUB_PREFIX = (cwd) => `<solas_instructions>
You are running headless on the user's own Solas AI Hub server (Linux), possibly while their PC is off.
Nobody can answer questions right now: complete the task end-to-end autonomously, then finish with a short, clear report of what you did and the results.
Working directory: ${cwd}. Today is ${new Date().toISOString().slice(0, 10)}.${readJson(P('hub.json'), {}).location ? ` User's location: ${readJson(P('hub.json'), {}).location}.` : ''}
</solas_instructions>

`;

function envFor() {
  const e = { ...process.env, PATH: `${P('npm', 'bin')}:${path.join(os.homedir(), '.local', 'bin')}:/usr/local/bin:/usr/bin:/bin:${process.env.PATH || ''}` };
  for (const k of ['CLAUDE_CONFIG_DIR', 'CODEX_HOME', 'SSH_CONNECTION', 'SSH_CLIENT', 'SSH_TTY']) delete e[k]; // com SSH_* o agy ignora o keyring
  return e;
}

function runProc(cmd, args, opts) {
  return new Promise((resolve) => {
    let so = '', se = '';
    const ch = spawn(cmd, args, { ...opts, stdio: ['ignore', 'pipe', 'pipe'] });
    const to = setTimeout(() => { try { ch.kill('SIGTERM'); } catch {} }, RUN_TIMEOUT_MS);
    ch.stdout.on('data', (d) => { so += d; if (so.length > 4e6) so = so.slice(-2e6); });
    ch.stderr.on('data', (d) => { se += d; if (se.length > 2e5) se = se.slice(-1e5); });
    ch.on('error', (e) => { clearTimeout(to); resolve({ code: -1, so, se: String(e.message || e) }); });
    ch.on('close', (code) => { clearTimeout(to); resolve({ code, so, se }); });
  });
}

async function runAgent(job) {
  const id = job.accountId;
  const provider = accProvider(id);
  if (!provider) throw new Error(`Assinatura ${id || '(nenhuma)'} não sincronizada no servidor`);
  const acc = P('accounts', id);
  const cwd = job.cwd && fs.existsSync(job.cwd) ? job.cwd : P('work', job.scheduleId || job.id);
  fs.mkdirSync(cwd, { recursive: true });
  const sys = job.sys ? `${job.sys}\n\n` : '';
  const prompt = HUB_PREFIX(cwd) + job.prompt;
  const mcp = { command: process.execPath, args: [path.join(H, 'hub.js'), 'mcp'], env: { SOLAS_HUB_DIR: H, SOLAS_JOB: job.id, SOLAS_AGENT: job.agent?.id || '', SOLAS_RO: job.permMode === 'readonly' ? '1' : '' } };
  const env = envFor();
  const ro = job.permMode === 'readonly';

  if (provider === 'claude') {
    const cfg = path.join(os.tmpdir(), `${newId('mcp')}.json`);
    writeJson(cfg, { mcpServers: { solas: mcp } });
    const args = ['-p', prompt, '--output-format', 'json', '--strict-mcp-config', '--mcp-config', cfg];
    if (sys) args.push('--append-system-prompt', sys);
    if (job.model) args.push('--model', job.model);
    if (ro) args.push('--permission-mode', 'plan'); else args.push('--dangerously-skip-permissions');
    const r = await runProc('claude', args, { cwd, env: { ...env, CLAUDE_CONFIG_DIR: acc, IS_SANDBOX: '1' } });
    try { fs.unlinkSync(cfg); } catch {}
    let j = null; try { j = JSON.parse(r.so.trim().split('\n').pop()); } catch {}
    if (!j) throw new Error((r.se || r.so || `claude saiu com código ${r.code}`).trim().slice(-800));
    if (j.is_error) throw new Error(String(j.result || 'erro no Claude').slice(0, 800));
    return { output: String(j.result || ''), tokensIn: j.usage?.input_tokens || 0, tokensOut: j.usage?.output_tokens || 0, provider };
  }

  if (provider === 'codex') {
    const last = path.join(os.tmpdir(), `${newId('codex')}.txt`);
    const args = ['exec', '--skip-git-repo-check', '--output-last-message', last];
    if (ro) args.push('--sandbox', 'read-only'); else args.push('--dangerously-bypass-approvals-and-sandbox');
    if (job.model) args.push('-m', job.model);
    if (['minimal', 'low', 'medium', 'high', 'xhigh'].includes(job.effort)) args.push('-c', `model_reasoning_effort="${job.effort}"`);
    args.push('-c', `mcp_servers.solas.command=${JSON.stringify(mcp.command)}`, '-c', `mcp_servers.solas.args=${JSON.stringify(mcp.args)}`);
    for (const [k, v] of Object.entries(mcp.env)) args.push('-c', `mcp_servers.solas.env.${k}=${JSON.stringify(v)}`);
    args.push(sys + prompt);
    const r = await runProc('codex', args, { cwd, env: { ...env, CODEX_HOME: acc } });
    let text = ''; try { text = fs.readFileSync(last, 'utf8'); fs.unlinkSync(last); } catch {}
    if (!text.trim() && r.code !== 0) throw new Error((r.se || r.so || `codex saiu com código ${r.code}`).trim().slice(-800));
    return { output: text.trim() || r.so.trim().slice(-6000), tokensIn: 0, tokensOut: 0, provider };
  }

  if (provider === 'antigravity') {
    // O agy guarda o OAuth no keyring (Secret Service): sobe um keyring efêmero por execução,
    // injeta o token sincronizado, roda e devolve o token (possivelmente renovado) para token.json.
    const tok = path.join(acc, 'token.json');
    const args = [ro ? '--mode plan' : '--dangerously-skip-permissions'];
    if (job.model) args.push(`--model ${JSON.stringify(job.model)}`);
    const pf = path.join(os.tmpdir(), `${newId('agy')}.txt`);
    fs.writeFileSync(pf, sys + prompt, { mode: 0o600 });
    const mc = path.join(acc, '.gemini', 'config', 'mcp_config.json');
    fs.mkdirSync(path.dirname(mc), { recursive: true });
    const mcfg = readJson(mc, {});
    writeJson(mc, { ...mcfg, mcpServers: { ...(mcfg.mcpServers || {}), solas: { ...mcp, disabled: false } } });
    const script = `set -o pipefail
printf 'solas' | gnome-keyring-daemon --unlock --components=secrets >/dev/null 2>&1 || true
secret-tool store --label='gemini:antigravity' service gemini username antigravity < ${JSON.stringify(tok)}
agy ${args.join(' ')} -p "$(cat ${JSON.stringify(pf)})"; rc=$?
secret-tool lookup service gemini username antigravity > ${JSON.stringify(tok + '.new')} 2>/dev/null && [ -s ${JSON.stringify(tok + '.new')} ] && mv ${JSON.stringify(tok + '.new')} ${JSON.stringify(tok)}; rm -f ${JSON.stringify(tok + '.new')}
exit $rc`;
    const r = await runProc('dbus-run-session', ['--', 'bash', '-c', script], { cwd, env: { ...env, HOME: acc } });
    try { fs.unlinkSync(pf); fs.chmodSync(tok, 0o600); } catch {}
    if (r.code !== 0 && !r.so.trim()) throw new Error((r.se || `agy saiu com código ${r.code}`).trim().slice(-800));
    return { output: r.so.replace(/^GNOME_KEYRING_CONTROL=.*$/gm, '').trim().slice(-20000), tokensIn: 0, tokensOut: 0, provider };
  }
  throw new Error(`Provedor não suportado no Hub: ${provider}`);
}

/* ───────────────────────── daemon ───────────────────────── */

const running = new Map(); // jobId → {name, startedAt, scheduleId}

async function execJob(job) {
  const startedAt = now();
  running.set(job.id, { name: job.name, startedAt, scheduleId: job.scheduleId || '' });
  log('start', job.id, job.name || '');
  const rec = { id: job.id, kind: job.kind || 'job', scheduleId: job.scheduleId || '', name: job.name || 'Tarefa', prompt: job.prompt,
    accountId: job.accountId, model: job.model || '', effort: job.effort || '', startedAt, finishedAt: 0, status: 'ok', output: '', error: null, provider: '', tokensIn: 0, tokensOut: 0 };
  try {
    const r = await runAgent(job);
    Object.assign(rec, r);
  } catch (e) {
    rec.status = 'error'; rec.error = String(e.message || e);
  }
  rec.finishedAt = now();
  if (job.agent) {
    rec.agentId = job.agent.id;
    const mf = P('work', `mem_${job.id}.json`);
    rec.memories = readJson(mf, []);
    try { fs.unlinkSync(mf); } catch {}
  }
  writeJson(P('runs', `${String(rec.finishedAt).padStart(12, '0')}_${job.id}.json`), rec);
  running.delete(job.id);
  log('end', job.id, rec.status, rec.error || '');
  const files = fs.readdirSync(P('runs')).sort();
  for (const f of files.slice(0, Math.max(0, files.length - KEEP_RUNS))) try { fs.unlinkSync(P('runs', f)); } catch {}
}

function enqueue(job) {
  job.id = job.id || newId('job');
  job.queuedAt = now();
  writeJson(P('queue', `${String(job.queuedAt).padStart(12, '0')}_${job.id}.json`), job);
  return job.id;
}

const pcAway = () => now() - (readJson(P('pc_seen.json'), {}).at || 0) > PC_AWAY;
// Um horário de rotina roda uma vez só, no PC ou aqui: leva quem reservar primeiro.
function claim(id, due) {
  const f = P('claims.json'), c = readJson(f, {});
  if ((c[id] || 0) >= due - 30) return false;
  c[id] = now();
  for (const k of Object.keys(c)) if (c[k] < now() - 90 * 86400) delete c[k];
  writeJson(f, c);
  return true;
}

function tickSchedules() {
  const defs = readJson(P('schedules.json'), { tzOffset: 0, schedules: [] });
  const st = readJson(P('sched_state.json'), {});
  const t = now(), off = defs.tzOffset || 0;
  let changed = false;
  const live = new Set();
  for (const s of defs.schedules || []) {
    live.add(s.id);
    const hash = JSON.stringify([s.schedule, s.enabled]);
    let e = st[s.id];
    if (!e || e.hash !== hash) { e = st[s.id] = { hash, nextRunAt: s.nextRunAt || computeNextRun(s.schedule || {}, t, off) }; changed = true; }
    // Rotina de agente: o PC conduz enquanto está ligado; o servidor só assume quando ele some.
    if (s.agent && s.nextRunAt > e.nextRunAt) { e.nextRunAt = s.nextRunAt; changed = true; }
    if (!s.enabled || !e.nextRunAt || e.nextRunAt > t) continue;
    if (s.agent) {
      if (!pcAway()) { if (t - e.nextRunAt > PC_AWAY) { e.nextRunAt = (s.schedule || {}).kind === 'once' ? null : computeNextRun(s.schedule || {}, t, off); changed = true; } continue; }
      if (!claim(s.id, e.nextRunAt)) { e.nextRunAt = (s.schedule || {}).kind === 'once' ? null : computeNextRun(s.schedule || {}, t, off); changed = true; continue; }
    }
    if ([...running.values()].some((r) => r.scheduleId === s.id)) continue;
    e.nextRunAt = (s.schedule || {}).kind === 'once' ? null : computeNextRun(s.schedule || {}, t, off);
    e.lastRunAt = t; changed = true;
    enqueue({ kind: 'schedule', scheduleId: s.id, name: s.name, prompt: s.prompt, accountId: s.accountId, model: s.model, effort: s.effort, permMode: s.permMode, cwd: '', agent: s.agent, sys: s.sys });
  }
  for (const k of Object.keys(st)) if (!live.has(k)) { delete st[k]; changed = true; }
  if (changed) writeJson(P('sched_state.json'), st);
}

function tickQueue() {
  if (running.size >= MAX_PARALLEL) return;
  for (const f of fs.readdirSync(P('queue')).filter((x) => x.endsWith('.json')).sort()) {
    if (running.size >= MAX_PARALLEL) break;
    const job = readJson(P('queue', f), null);
    try { fs.unlinkSync(P('queue', f)); } catch { continue; }
    if (job) execJob(job);
  }
}

function writeStatus(startedAt) {
  const st = readJson(P('sched_state.json'), {});
  const next = Object.values(st).map((e) => e.nextRunAt).filter(Boolean).sort((a, b) => a - b)[0] || null;
  writeJson(P('status.json'), {
    version: VERSION, pid: process.pid, startedAt, beatAt: now(), node: process.version,
    running: [...running.entries()].map(([id, r]) => ({ id, ...r })),
    queued: fs.readdirSync(P('queue')).filter((x) => x.endsWith('.json')).length,
    schedules: (readJson(P('schedules.json'), {}).schedules || []).filter((s) => s.enabled).length,
    nextRunAt: next,
  });
}

function daemon() {
  const startedAt = now();
  log('daemon up', VERSION, process.version);
  const loop = () => {
    try { tickSchedules(); } catch (e) { log('sched err', e.message); }
    try { tickQueue(); } catch (e) { log('queue err', e.message); }
    try { writeStatus(startedAt); } catch {}
  };
  loop();
  setInterval(loop, 15000);
  process.on('SIGTERM', () => { log('daemon down'); process.exit(0); });
}

/* ───────────────────────── MCP dos agentes: conectores e memória com o PC desligado ───────────────────────── */

const READS = /(^|_)(get|list|search|filter|find|read|fetch|query|buscar|listar|ler)(_|$)/i;

function bridge(sub, payload) {
  const r = spawnSync(P('bin', 'avora-bridge'), [sub], { input: JSON.stringify(payload), encoding: 'utf8', maxBuffer: 64e6, timeout: 180000 });
  if (r.error) throw new Error('Conectores nativos indisponíveis no servidor.');
  return JSON.parse(r.stdout || '{}');
}

async function rpc(c, method, params, notify) {
  const headers = { ...c.headers, 'content-type': 'application/json', accept: 'application/json, text/event-stream' };
  if (c.sid) headers['mcp-session-id'] = c.sid;
  if (c.proto) headers['mcp-protocol-version'] = c.proto;
  const res = await fetch(c.url, { method: 'POST', headers, signal: AbortSignal.timeout(90000),
    body: JSON.stringify({ jsonrpc: '2.0', ...(notify ? {} : { id: ++rpc.n }), method, ...(params ? { params } : {}) }) });
  if (res.status === 401 || res.status === 403) throw new Error('o acesso venceu; ele se renova quando o Solas abrir no PC.');
  c.sid = res.headers.get('mcp-session-id') || c.sid;
  const text = await res.text();
  if (notify) return null;
  if (!res.ok) throw new Error(`HTTP ${res.status}: ${text.slice(0, 200)}`);
  const msgs = /^\s*[{[]/.test(text) ? [JSON.parse(text)].flat()
    : text.split(/\r?\n/).filter((l) => l.startsWith('data:')).map((l) => { try { return JSON.parse(l.slice(5)); } catch { return null; } });
  const m = msgs.find((x) => x && (x.result !== undefined || x.error));
  if (!m) throw new Error('resposta vazia');
  if (m.error) throw new Error(m.error.message || 'erro');
  return m.result;
}
rpc.n = 0;

function apps() {
  const all = readJson(P('connections.json'), {});
  return Object.entries(all).filter(([, r]) => r.enabled && r.status === 'ok').map(([kind, r]) => ({ kind, name: r.hub?.name || kind, via: r.hub?.transport || '', rec: r }))
    .filter((a) => (a.via === 'avora' && a.rec.accounts?.length) || (a.via === 'http' && a.rec.hub.url));
}
const sessions = new Map();
async function httpApp(a) {
  if (!sessions.has(a.kind)) {
    const c = { url: a.rec.hub.url, headers: a.rec.hub.headers || {} };
    const r = await rpc(c, 'initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'solas', version: '1.1' } });
    c.proto = r.protocolVersion;
    await rpc(c, 'notifications/initialized', null, true);
    sessions.set(a.kind, c);
  }
  return sessions.get(a.kind);
}
async function toolsOf(a) {
  if (a.via === 'http') return (await rpc(await httpApp(a), 'tools/list', {})).tools || [];
  const info = bridge('info', { env: readJson(P('avora_env.json'), {}) });
  const list = Array.isArray(info) ? info : info.connectors || [];
  return list.find((c) => c.kind === a.kind)?.tools || [];
}
const readOnly = (t) => t.readOnly === true || t.annotations?.readOnlyHint === true || (t.readOnly === undefined && !t.annotations && READS.test(t.name));

async function solasTools({ app, query }) {
  const q = String(query || '').toLowerCase();
  const list = apps();
  if (!app) return `Apps disponíveis no servidor (PC desligado): ${list.map((a) => a.kind).join(', ') || 'nenhum'}. Chame com \`app\` para ver as ferramentas.`;
  const a = list.find((x) => x.kind === String(app).toLowerCase());
  if (!a) throw new Error(`'${app}' só funciona com o PC ligado ou não está conectado.`);
  const tools = (await toolsOf(a)).filter((t) => !q || `${t.name} ${t.description || ''}`.toLowerCase().includes(q)).slice(0, 25);
  return tools.map((t) => `### ${t.name}\n${(t.description || '').slice(0, 400)}\n${JSON.stringify(t.inputSchema || t.schema || {}).slice(0, 1800)}`).join('\n\n') || 'Nenhuma ferramenta encontrada.';
}
async function solasCall({ app, tool, arguments: args }) {
  const a = apps().find((x) => x.kind === String(app || '').toLowerCase());
  if (!a) throw new Error(`'${app}' só funciona com o PC ligado ou não está conectado.`);
  if (process.env.SOLAS_RO) {
    const t = (await toolsOf(a)).find((x) => x.name === tool);
    if (!t || !readOnly(t)) throw new Error('Este agente está em modo leitura.');
  }
  if (a.via === 'http') {
    const r = await rpc(await httpApp(a), 'tools/call', { name: tool, arguments: args || {} });
    const text = (r.content || []).map((c) => c.text || `[${c.type}]`).join('\n');
    if (r.isError) throw new Error(text.slice(0, 1500));
    return text;
  }
  const files = P('work', 'files'); fs.mkdirSync(files, { recursive: true });
  const accs = (r) => (r?.accounts || []).filter((x) => x.status !== 'disconnected').map(({ id, account, cred }) => ({ id, account, cred }));
  const r = bridge('call', { kind: a.kind, tool, args: args || {}, accounts: accs(a.rec), pluggyAccounts: a.kind === 'pix' ? accs(readJson(P('connections.json'), {}).pluggy) : [],
    env: readJson(P('avora_env.json'), {}), filesDir: files, tz: 'America/Sao_Paulo' });
  if (r.ok !== true) throw new Error(r.error || 'falha no conector');
  return typeof r.result === 'string' ? r.result : JSON.stringify(r.result);
}
function saveMemory({ content, category, importance }) {
  if (!String(content || '').trim()) throw new Error('content é obrigatório');
  const f = P('work', `mem_${process.env.SOLAS_JOB}.json`);
  writeJson(f, [...readJson(f, []), { content: String(content).trim(), category: category || 'fact', importance: importance || 3 }].slice(-20));
  return 'Memória anotada. Ela entra na sua memória quando o Solas abrir no PC.';
}

function mcpServer() {
  const S = (props, required) => ({ type: 'object', properties: props, ...(required ? { required } : {}) });
  const str = (description) => ({ type: 'string', description });
  const tools = [
    { name: 'solas_tools', description: "List the user's connected apps available on this server, or the tools of one app (with schemas).", inputSchema: S({ app: str('App id'), query: str('Filter') }), annotations: { readOnlyHint: true }, run: solasTools },
    { name: 'solas_call', description: "Run a tool of a connected app. Never send, publish, buy, pay or delete unless the task explicitly orders it.", inputSchema: S({ app: str('App id'), tool: str('Tool name'), arguments: { type: 'object' } }, ['app', 'tool']), run: solasCall },
    ...(process.env.SOLAS_AGENT ? [{ name: 'agent_memory_save', description: 'Save a durable fact, preference or decision to your long-term memory.', inputSchema: S({ content: str('Memory'), category: str('fact|preference|decision|lesson|person|project'), importance: { type: 'integer' } }, ['content']), run: async (a) => saveMemory(a) }] : []),
  ];
  const reply = (id, x) => process.stdout.write(`${JSON.stringify({ jsonrpc: '2.0', id, ...x })}\n`);
  require('readline').createInterface({ input: process.stdin }).on('line', async (line) => {
    let m; try { m = JSON.parse(line); } catch { return; }
    if (m.id === undefined || m.id === null) return;
    if (m.method === 'initialize') return reply(m.id, { result: { protocolVersion: m.params?.protocolVersion || '2025-06-18', capabilities: { tools: {} }, serverInfo: { name: 'solas', version: VERSION } } });
    if (m.method === 'ping') return reply(m.id, { result: {} });
    if (m.method === 'tools/list') return reply(m.id, { result: { tools: tools.map(({ run, ...t }) => t) } });
    if (m.method !== 'tools/call') return reply(m.id, { error: { code: -32601, message: 'method not found' } });
    let text, isError = false;
    try {
      const t = tools.find((x) => x.name === m.params?.name);
      if (!t) throw new Error('Ferramenta desconhecida');
      text = await t.run(m.params.arguments || {});
      if (text.length > 40000) text = `${text.slice(0, 40000)}\n[cortado]`;
    } catch (e) { text = String(e.message || e); isError = true; }
    reply(m.id, { result: { content: [{ type: 'text', text }], isError } });
  });
}

/* ───────────────────────── CLI ───────────────────────── */

const [cmd, arg] = process.argv.slice(2);
switch (cmd) {
  case 'daemon': daemon(); break;
  case 'mcp': mcpServer(); break;
  case 'claim': out({ ok: claim(arg, parseInt(process.argv[4], 10) || now()) }); break;
  case 'put-conns': { const v = readStdin(); if (v.connections) { writeJson(P('connections.json'), v.connections); writeJson(P('avora_env.json'), v.env || {}); } out({ ok: !!v.connections }); break; }
  case 'status': {
    if (arg === 'pc') writeJson(P('pc_seen.json'), { at: now() });
    const s = readJson(P('status.json'), null);
    out({ ...(s || {}), alive: !!s && now() - (s.beatAt || 0) < 60, version: VERSION });
    break;
  }
  case 'submit': out({ id: enqueue(readStdin()) }); break;
  case 'runs': {
    const since = parseInt(arg || '0', 10) || 0;
    const list = fs.readdirSync(P('runs')).filter((f) => f.endsWith('.json')).sort()
      .map((f) => readJson(P('runs', f), null)).filter((r) => r && r.finishedAt > since).slice(-50);
    out(list);
    break;
  }
  case 'put-schedules': writeJson(P('schedules.json'), readStdin()); out({ ok: true }); break;
  case 'creds-sync': out(credsSync(readStdin())); break;
  case 'prune': {
    const keep = new Set((readJson(P('accounts.json'), []) || []).map((a) => a.id));
    for (const d of fs.readdirSync(P('accounts'))) if (!keep.has(d)) fs.rmSync(P('accounts', d), { recursive: true, force: true });
    out({ ok: true });
    break;
  }
  default: out({ error: 'uso: hub.js daemon|status|submit|runs|put-schedules|creds-sync|prune', version: VERSION });
}

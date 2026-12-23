#!/usr/bin/env node
'use strict';
/*
 * Solas — servidor MCP (stdio) "Rastreio de encomendas".
 *
 * Consulta várias fontes ao mesmo tempo e junta tudo numa linha do tempo só:
 *   - Cainiao (AliExpress/Global): endpoint público, sem chave.
 *   - 17TRACK (2.000+ transportadoras, inclui Correios, Shopee, Jadlog, Loggi, J&T…): precisa de
 *     TRACK17_API_KEY (plano grátis em https://api.17track.net).
 *   - Correios (API oficial CWS): precisa de CORREIOS_USUARIO + CORREIOS_CODIGO_ACESSO
 *     (Meu Correios › Acesso a APIs). Sem isso, os eventos dos Correios ainda chegam via 17TRACK.
 *
 * Nada de resolver CAPTCHA ou raspar o site dos Correios: só APIs que aceitam acesso programático.
 * Encomendas salvas ficam em SOLAS_AI_DIR/files/rastreio/encomendas.json.
 */
const fs = require('fs');
const path = require('path');

const AI_DIR = process.env.SOLAS_AI_DIR || '';
const STORE_DIR = process.env.RASTREIO_DIR || path.join(AI_DIR || '.', 'files', 'rastreio');
const STORE = path.join(STORE_DIR, 'encomendas.json');
const K17 = (process.env.TRACK17_API_KEY || '').trim();
const C_USER = (process.env.CORREIOS_USUARIO || '').trim();
const C_PASS = (process.env.CORREIOS_CODIGO_ACESSO || '').trim();
const UA = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36';

const log = (...a) => process.stderr.write(a.join(' ') + '\n');

// ───────────────────────── utilidades ─────────────────────────

async function http(url, opts = {}, ms = 15000) {
  const ctl = new AbortController();
  const t = setTimeout(() => ctl.abort(), ms);
  try {
    const res = await fetch(url, { ...opts, signal: ctl.signal, headers: { 'user-agent': UA, accept: 'application/json', ...(opts.headers || {}) } });
    const text = await res.text();
    let json = null;
    try { json = JSON.parse(text); } catch { /* não-JSON */ }
    return { status: res.status, json, text };
  } catch (e) {
    throw new Error(e.name === 'AbortError' ? 'tempo esgotado' : (e.cause && e.cause.code) || e.message);
  } finally {
    clearTimeout(t);
  }
}

const norm = (c) => String(c || '').toUpperCase().replace(/[^A-Z0-9]/g, '');
const isUpu = (c) => /^[A-Z]{2}\d{9}[A-Z]{2}$/.test(c);
const isCorreios = (c) => isUpu(c) && c.endsWith('BR');

function toIso(v) {
  if (v === null || v === undefined || v === '') return '';
  if (typeof v === 'number') return new Date(v).toISOString();
  const s = String(v).trim();
  // "2026-01-01 10:00:00" / "2026-01-01T10:00:00-03:00"
  const d = new Date(/^\d{4}-\d{2}-\d{2} \d/.test(s) ? s.replace(' ', 'T') : s);
  return isNaN(d) ? s : d.toISOString();
}

function fmtDate(iso) {
  const d = new Date(iso);
  if (isNaN(d)) return iso || '—';
  return d.toLocaleString('pt-BR', { timeZone: 'America/Sao_Paulo', day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit', minute: '2-digit' });
}

// ───────────────────────── fontes ─────────────────────────

async function cainiao(code) {
  const url = `https://global.cainiao.com/global/detail.json?mailNos=${encodeURIComponent(code)}&lang=pt-BR&language=pt-BR`;
  const r = await http(url, { headers: { referer: 'https://global.cainiao.com/' } });
  const m = r.json && Array.isArray(r.json.module) ? r.json.module[0] : null;
  if (!m) throw new Error(r.status === 200 ? 'sem dados' : `HTTP ${r.status}`);
  const events = (m.detailList || []).map((e) => ({
    time: toIso(e.time || e.timeStr),
    desc: e.standerdDesc || e.desc || '',
    detail: e.desc && e.desc !== e.standerdDesc ? e.desc : '',
    loc: '',
    src: 'Cainiao',
  })).filter((e) => e.desc);
  if (!events.length) throw new Error('nenhum evento');
  return {
    status: m.statusDesc || m.status || '',
    carrier: [m.originCountry, m.destCountry].filter(Boolean).join(' → '),
    events,
  };
}

async function t17(code) {
  if (!K17) throw new Error('sem chave (TRACK17_API_KEY)');
  const base = 'https://api.17track.net/track/v2.2';
  const opts = (body) => ({ method: 'POST', headers: { '17token': K17, 'content-type': 'application/json' }, body: JSON.stringify(body) });
  // register é idempotente: se já está registrado, vem em "rejected" com código -18019901, tudo bem
  await http(`${base}/register`, opts([{ number: code }])).catch(() => null);
  const r = await http(`${base}/gettrackinfo`, opts([{ number: code }]));
  if (r.status === 401) throw new Error('chave inválida');
  const acc = r.json && r.json.data && (r.json.data.accepted || [])[0];
  if (!acc) {
    const rej = r.json && r.json.data && (r.json.data.rejected || [])[0];
    throw new Error((rej && rej.error && rej.error.message) || 'ainda processando (tente de novo em 1–2 min)');
  }
  const info = acc.track_info || {};
  const events = [];
  const provs = (info.tracking && info.tracking.providers) || [];
  for (const p of provs) {
    const pname = (p.provider && p.provider.name) || '';
    for (const e of p.events || []) {
      events.push({
        time: toIso(e.time_iso || e.time_utc),
        desc: e.description || '',
        detail: '',
        loc: e.location || '',
        src: pname ? `17TRACK · ${pname}` : '17TRACK',
      });
    }
  }
  return {
    status: (info.latest_status && [info.latest_status.status, info.latest_status.sub_status].filter(Boolean).join(' / ')) || '',
    carrier: provs.map((p) => p.provider && p.provider.name).filter(Boolean).join(' → '),
    eta: (info.time_metrics && info.time_metrics.estimated_delivery_date && info.time_metrics.estimated_delivery_date.to) || '',
    events: events.filter((e) => e.desc),
  };
}

let cToken = { v: '', exp: 0 };
async function correiosToken() {
  if (cToken.v && Date.now() < cToken.exp - 60000) return cToken.v;
  const r = await http('https://api.correios.com.br/token/v1/autentica', {
    method: 'POST',
    headers: { authorization: 'Basic ' + Buffer.from(`${C_USER}:${C_PASS}`).toString('base64') },
  });
  if (!r.json || !r.json.token) throw new Error(r.status === 401 ? 'usuário/código de acesso inválidos' : `autenticação falhou (HTTP ${r.status})`);
  cToken = { v: r.json.token, exp: r.json.expiraEm ? new Date(r.json.expiraEm).getTime() : Date.now() + 3600e3 };
  return cToken.v;
}

async function correios(code) {
  if (!C_USER || !C_PASS) throw new Error('sem credencial da API (CORREIOS_USUARIO/CORREIOS_CODIGO_ACESSO)');
  const tok = await correiosToken();
  const r = await http(`https://api.correios.com.br/srorastro/v1/objetos/${encodeURIComponent(code)}?resultado=T`, { headers: { authorization: `Bearer ${tok}` } });
  const o = r.json && Array.isArray(r.json.objetos) ? r.json.objetos[0] : null;
  if (!o) throw new Error(`HTTP ${r.status}`);
  if (o.mensagem && !(o.eventos || []).length) throw new Error(o.mensagem);
  const place = (u) => {
    const e = (u && u.endereco) || {};
    return [u && u.nome, [e.cidade, e.uf].filter(Boolean).join('/')].filter(Boolean).join(' · ');
  };
  const events = (o.eventos || []).map((e) => ({
    time: toIso(e.dtHrCriado),
    desc: e.descricao || e.descricaoWeb || '',
    detail: [e.detalhe, e.unidadeDestino ? `para ${place(e.unidadeDestino)}` : ''].filter(Boolean).join(' '),
    loc: place(e.unidade),
    src: 'Correios',
  }));
  return {
    status: events[0] ? events[0].desc : '',
    carrier: `Correios${o.tipoPostal && o.tipoPostal.descricao ? ` · ${o.tipoPostal.descricao}` : ''}`,
    eta: o.dtPrevista || '',
    events,
  };
}

// ───────────────────────── junção ─────────────────────────

function links(code) {
  const l = [`17TRACK: https://t.17track.net/pt#nums=${code}`, `Cainiao: https://global.cainiao.com/newDetail.htm?mailNoList=${code}`];
  if (isCorreios(code) || isUpu(code)) l.unshift('Correios: https://rastreamento.correios.com.br/app/index.php');
  return l;
}

async function track(code) {
  const srcs = [['Cainiao', cainiao]];
  if (K17) srcs.push(['17TRACK', t17]);
  if (isUpu(code) && C_USER && C_PASS) srcs.push(['Correios', correios]);
  const res = await Promise.allSettled(srcs.map(([, fn]) => fn(code)));
  const ok = [];
  const fail = [];
  res.forEach((r, i) => (r.status === 'fulfilled' ? ok.push([srcs[i][0], r.value]) : fail.push(`${srcs[i][0]}: ${r.reason.message}`)));

  // junta e tira duplicatas (mesmo minuto + mesma descrição)
  const seen = new Set();
  const events = [];
  for (const [, v] of ok) {
    for (const e of v.events) {
      const key = `${String(e.time).slice(0, 16)}|${e.desc.toLowerCase().replace(/\s+/g, ' ').slice(0, 40)}`;
      if (seen.has(key)) continue;
      seen.add(key);
      events.push(e);
    }
  }
  events.sort((a, b) => (new Date(b.time) - new Date(a.time)) || 0);
  // status preferido: Correios > 17TRACK > Cainiao
  const pick = (n) => (ok.find(([s]) => s === n) || [])[1];
  const best = pick('Correios') || pick('17TRACK') || pick('Cainiao') || {};
  return {
    code,
    status: best.status || (events[0] && events[0].desc) || '',
    carrier: ok.map(([, v]) => v.carrier).filter(Boolean)[0] || (isCorreios(code) ? 'Correios' : ''),
    eta: best.eta || '',
    events,
    sources: ok.map(([s]) => s),
    errors: fail,
  };
}

function render(t, label, maxEvents = 15) {
  const out = [`## ${label ? `${label} — ` : ''}${t.code}`];
  if (!t.events.length) {
    out.push('Nenhuma movimentação encontrada ainda (código novo pode levar 1–3 dias para aparecer).');
  } else {
    out.push(`**Status:** ${t.status || '—'}`);
    if (t.carrier) out.push(`**Transportadora/rota:** ${t.carrier}`);
    if (t.eta) out.push(`**Previsão:** ${t.eta}`);
    out.push(`**Última atualização:** ${fmtDate(t.events[0].time)}`, '', '| Quando | Evento | Onde | Fonte |', '|---|---|---|---|');
    for (const e of t.events.slice(0, maxEvents)) {
      const ev = [e.desc, e.detail].filter(Boolean).join(' — ').replace(/\|/g, '/');
      out.push(`| ${fmtDate(e.time)} | ${ev} | ${(e.loc || '').replace(/\|/g, '/')} | ${e.src} |`);
    }
    if (t.events.length > maxEvents) out.push(`… e mais ${t.events.length - maxEvents} eventos antigos.`);
  }
  out.push('', `Fontes consultadas: ${t.sources.join(', ') || 'nenhuma respondeu'}`);
  if (t.errors.length) out.push(`Sem dados de: ${t.errors.join('; ')}`);
  out.push(`Ver no site: ${links(t.code).join(' · ')}`);
  return out.join('\n');
}

// ───────────────────────── encomendas salvas ─────────────────────────

function load() {
  try { return JSON.parse(fs.readFileSync(STORE, 'utf8')); } catch { return { items: [] }; }
}
function save(db) {
  fs.mkdirSync(STORE_DIR, { recursive: true });
  fs.writeFileSync(STORE, JSON.stringify(db, null, 2));
}

function codesOf(args) {
  const raw = Array.isArray(args.codigos) ? args.codigos : String(args.codigos || args.codigo || '').split(/[\s,;]+/);
  return [...new Set(raw.map(norm).filter((c) => c.length >= 6))].slice(0, 20);
}

async function rastrear(args) {
  const codes = codesOf(args);
  if (!codes.length) throw new Error('Informe ao menos um código de rastreio.');
  const db = load();
  const ts = await Promise.all(codes.map(track));
  let touched = false;
  for (const t of ts) {
    const it = db.items.find((i) => i.code === t.code);
    if (it && t.events.length) {
      it.status = t.status; it.lastEvent = t.events[0].time; it.checkedAt = new Date().toISOString(); touched = true;
    }
  }
  if (touched) save(db);
  return ts.map((t) => render(t, (db.items.find((i) => i.code === t.code) || {}).name)).join('\n\n---\n\n');
}

async function salvar(args) {
  const codes = codesOf(args);
  if (!codes.length) throw new Error('Informe o código.');
  const db = load();
  const added = [];
  for (const code of codes) {
    let it = db.items.find((i) => i.code === code);
    if (!it) { it = { code, name: '', addedAt: new Date().toISOString(), status: '', lastEvent: '' }; db.items.push(it); }
    if (args.apelido) it.name = String(args.apelido).slice(0, 80);
    const t = await track(code);
    if (t.events.length) { it.status = t.status; it.lastEvent = t.events[0].time; }
    it.checkedAt = new Date().toISOString();
    added.push(`- ${it.name ? `${it.name} — ` : ''}${code}: ${it.status || 'sem movimentação ainda'}`);
  }
  save(db);
  return `Encomenda(s) salva(s) para acompanhar:\n${added.join('\n')}`;
}

function listar() {
  const db = load();
  if (!db.items.length) return 'Nenhuma encomenda salva. Use rastreio_salvar para acompanhar uma.';
  return `Encomendas acompanhadas (${db.items.length}):\n` + db.items.map((i) =>
    `- ${i.name ? `**${i.name}** — ` : ''}${i.code}: ${i.status || 'sem movimentação'}${i.lastEvent ? ` (último evento ${fmtDate(i.lastEvent)})` : ''}`).join('\n');
}

function remover(args) {
  const codes = codesOf(args);
  const db = load();
  const before = db.items.length;
  db.items = db.items.filter((i) => !codes.includes(i.code));
  save(db);
  return `${before - db.items.length} encomenda(s) removida(s) da lista.`;
}

async function atualizar() {
  const db = load();
  if (!db.items.length) return 'Nenhuma encomenda salva.';
  const changed = [];
  const same = [];
  const ts = await Promise.all(db.items.map((i) => track(i.code).catch(() => null)));
  db.items.forEach((it, idx) => {
    const t = ts[idx];
    if (!t || !t.events.length) { same.push(`- ${it.name || it.code}: sem dados novos`); return; }
    const isNew = t.events[0].time !== it.lastEvent;
    if (isNew) changed.push(render(t, it.name, 3));
    else same.push(`- ${it.name || it.code}: ${t.status}`);
    it.status = t.status; it.lastEvent = t.events[0].time; it.checkedAt = new Date().toISOString();
  });
  save(db);
  return [
    changed.length ? `# ${changed.length} encomenda(s) com novidade\n\n${changed.join('\n\n---\n\n')}` : 'Nenhuma novidade desde a última verificação.',
    same.length ? `\nSem mudança:\n${same.join('\n')}` : '',
  ].join('\n');
}

function fontes() {
  return [
    `- Cainiao (AliExpress e internacionais): ativo, sem chave.`,
    `- 17TRACK (2.000+ transportadoras, inclui Correios, Shopee, Jadlog, Loggi, J&T): ${K17 ? 'ativo' : 'inativo — falta TRACK17_API_KEY (grátis em https://api.17track.net)'}.`,
    `- Correios API oficial: ${C_USER && C_PASS ? 'ativo' : 'inativo — falta usuário + código de acesso do Meu Correios (opcional; Correios também chega via 17TRACK)'}.`,
    `Encomendas salvas em: ${STORE}`,
  ].join('\n');
}

// ───────────────────────── MCP stdio ─────────────────────────

const codeProp = { codigos: { description: 'Um ou mais códigos de rastreio (texto separado por vírgula/espaço ou lista). Ex.: AA123456789BR, LP00123456789012.', anyOf: [{ type: 'string' }, { type: 'array', items: { type: 'string' } }] } };
const TOOLS = [
  {
    name: 'rastreio_rastrear',
    title: 'Rastrear encomenda',
    description: 'Rastreia encomendas (Correios, AliExpress/Cainiao, Shopee, Jadlog, Loggi, J&T e 2.000+ transportadoras) consultando todas as fontes ao mesmo tempo e juntando os eventos numa linha do tempo só, do mais recente ao mais antigo. Até 20 códigos por vez.',
    annotations: { readOnlyHint: true },
    inputSchema: { type: 'object', properties: codeProp, required: ['codigos'] },
  },
  {
    name: 'rastreio_salvar',
    title: 'Acompanhar encomenda',
    description: 'Salva código(s) na lista de encomendas acompanhadas, com um apelido opcional (ex.: "Fone da Shopee").',
    inputSchema: { type: 'object', properties: { ...codeProp, apelido: { type: 'string' } }, required: ['codigos'] },
  },
  {
    name: 'rastreio_listar',
    title: 'Encomendas acompanhadas',
    description: 'Lista as encomendas salvas com o último status conhecido (não consulta as fontes).',
    annotations: { readOnlyHint: true },
    inputSchema: { type: 'object', properties: {} },
  },
  {
    name: 'rastreio_atualizar',
    title: 'Atualizar encomendas',
    description: 'Consulta todas as encomendas salvas e mostra só as que tiveram movimentação nova desde a última verificação.',
    inputSchema: { type: 'object', properties: {} },
  },
  {
    name: 'rastreio_remover',
    title: 'Parar de acompanhar',
    description: 'Remove código(s) da lista de encomendas acompanhadas (ex.: depois de entregue).',
    annotations: { destructiveHint: true },
    inputSchema: { type: 'object', properties: codeProp, required: ['codigos'] },
  },
  {
    name: 'rastreio_fontes',
    title: 'Fontes de rastreio',
    description: 'Mostra quais fontes de rastreio estão ativas (Cainiao, 17TRACK, Correios) e onde a lista fica salva.',
    annotations: { readOnlyHint: true },
    inputSchema: { type: 'object', properties: {} },
  },
];

function reply(id, result) { process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id, result }) + '\n'); }
function replyErr(id, code, message) { process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id, error: { code, message } }) + '\n'); }

async function onCall(id, name, args) {
  const run = {
    rastreio_rastrear: rastrear, rastreio_salvar: salvar, rastreio_listar: listar,
    rastreio_atualizar: atualizar, rastreio_remover: remover, rastreio_fontes: fontes,
  }[name];
  if (!run) return replyErr(id, -32602, `Ferramenta desconhecida: ${name}`);
  try {
    const text = await run(args || {});
    reply(id, { content: [{ type: 'text', text: String(text) }] });
  } catch (e) {
    reply(id, { content: [{ type: 'text', text: `Erro: ${e.message}` }], isError: true });
  }
}

let queue = Promise.resolve(); // o arquivo de encomendas é um só: uma escrita por vez

function onMessage(msg) {
  const { id, method, params } = msg;
  if (method === 'initialize') {
    return reply(id, {
      protocolVersion: (params && params.protocolVersion) || '2025-06-18',
      capabilities: { tools: {} },
      serverInfo: { name: 'solas-rastreio', version: '1.0.0' },
    });
  }
  if (method === 'tools/list') return reply(id, { tools: TOOLS });
  if (method === 'tools/call') {
    queue = queue.then(() => onCall(id, params && params.name, params && params.arguments)).catch((e) => log(e));
    return undefined;
  }
  if (method === 'ping') return reply(id, {});
  if (id !== undefined && id !== null) return replyErr(id, -32601, `Método não suportado: ${method}`);
  return undefined;
}

let buf = '';
process.stdin.setEncoding('utf8');
process.stdin.on('data', (d) => {
  buf += d;
  let i;
  while ((i = buf.indexOf('\n')) >= 0) {
    const line = buf.slice(0, i).trim();
    buf = buf.slice(i + 1);
    if (!line) continue;
    try { onMessage(JSON.parse(line)); } catch (e) { log('mensagem inválida:', e.message); }
  }
});
process.stdin.on('end', () => process.exit(0));

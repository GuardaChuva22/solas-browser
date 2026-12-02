#!/usr/bin/env node
'use strict';
/*
 * Solas — servidor MCP (stdio) do Google Flow.
 *
 * O Flow não tem API pública e só aceita geração disparada pela própria interface, num navegador
 * de verdade. Este servidor não abre navegador nenhum: ele dirige a página flow.google.com que o
 * Solas mantém numa WebView2 invisível, com o perfil (e a sessão Google) do próprio Solas, pelo
 * proxy local `/__cdp/flow/<Método>` de src/webfetch.rs. A automação da interface é o runtime de
 * página do ByteLand flow-mcp v2.4.0 (MIT), em flow_runtime.js.
 *
 * Variáveis: SOLAS_AI_DIR (pasta com webfetch.json), FLOW_FILES_DIR (onde salvar as mídias).
 */
const fs = require('fs');
const path = require('path');
const http = require('http');

const AI_DIR = process.env.SOLAS_AI_DIR || '';
const FILES_DIR = process.env.FLOW_FILES_DIR || path.join(AI_DIR || '.', 'files', 'google-flow');
const RUNTIME = fs.readFileSync(path.join(__dirname, 'flow_runtime.js'), 'utf8');
const HOME = 'https://flow.google.com/?hl=en';
const SSO = 'https://accounts.google.com/ServiceLogin?hl=en&passive=1209600&osid=1&continue=https%3A%2F%2Fflow.google.com%2F%3Fhl%3Den&followup=https%3A%2F%2Fflow.google.com%2F%3Fhl%3Den';
const LOGIN_MSG = 'Sem sessão do Google no Solas. Peça ao usuário para abrir https://flow.google.com numa aba do Solas, entrar na conta Google AI Pro e clicar em "Já entrei" no Google Flow em Conexões.';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const log = (...a) => process.stderr.write(a.join(' ') + '\n');

// ───────────────────────── ponte com o Solas ─────────────────────────

function bridge() {
  let cfg;
  try { cfg = JSON.parse(fs.readFileSync(path.join(AI_DIR, 'webfetch.json'), 'utf8')); } catch { cfg = null; }
  if (!cfg || !cfg.port || !cfg.secret) throw new Error('O Solas precisa estar aberto para usar o Google Flow.');
  return cfg;
}

function cdp(method, params = {}) {
  const { port, secret } = bridge();
  const body = Buffer.from(JSON.stringify(params));
  return new Promise((resolve, reject) => {
    const req = http.request({
      host: '127.0.0.1', port, method: 'POST', path: `/${secret}/__cdp/flow/${method}`,
      headers: { 'content-type': 'application/json', 'content-length': body.length },
    }, (res) => {
      const chunks = [];
      res.on('data', (c) => chunks.push(c));
      res.on('end', () => {
        const text = Buffer.concat(chunks).toString('utf8');
        let v = null;
        try { v = JSON.parse(text); } catch { /* corpo não-JSON */ }
        if (res.statusCode !== 200) return reject(new Error((v && v.message) || `Solas respondeu ${res.statusCode}`));
        resolve(v || {});
      });
    });
    req.on('error', () => reject(new Error('O Solas precisa estar aberto para usar o Google Flow.')));
    req.end(body);
  });
}

async function evaluate(expression, awaitPromise = true) {
  const r = await cdp('Runtime.evaluate', { expression, awaitPromise, returnByValue: true });
  if (r.exceptionDetails) {
    const d = r.exceptionDetails;
    throw new Error((d.exception && (d.exception.description || d.exception.value)) || d.text || 'erro na página do Flow');
  }
  return r.result ? r.result.value : undefined;
}

const href = () => evaluate('location.href', false).catch(() => '');

async function callFlow(method, args = [], isAsync = true) {
  const m = JSON.stringify(method);
  const a = JSON.stringify(args);
  const call = isAsync ? `await rt[${m}](...${a})` : `rt[${m}](...${a})`;
  const expr = `(async()=>{const rt=window.__flowMcp;if(!rt||typeof rt[${m}]!=='function')return{__hit:false};return{__hit:true,value:${call}}})()`;
  let r = await evaluate(expr);
  if (!r || !r.__hit) {
    await evaluate(RUNTIME, false);
    r = await evaluate(expr);
  }
  if (!r || !r.__hit) throw new Error(`O runtime do Flow não expôs ${method}.`);
  return r.value;
}

async function mouseMove(x, y) {
  await cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, button: 'none', buttons: 0, pointerType: 'mouse' });
}

async function click(x, y) {
  await mouseMove(x, y);
  await sleep(25);
  await cdp('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1, pointerType: 'mouse' });
  await sleep(35);
  await cdp('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1, pointerType: 'mouse' });
  await sleep(300);
}

async function navigate(url) {
  await cdp('Page.navigate', { url });
  for (let i = 0; i < 60; i++) {
    await sleep(500);
    const ready = await evaluate('document.readyState', false).catch(() => '');
    if (ready === 'complete') break;
  }
  await sleep(600);
}

/** Passa as instâncias de Map da página ao binder do runtime (Runtime.queryObjects). */
async function bindInstances(binder, context) {
  const group = `flow-bind-${Date.now()}-${Math.random().toString(36).slice(2)}`;
  try {
    const proto = await cdp('Runtime.evaluate', { expression: 'Map.prototype', objectGroup: group });
    const pid = proto.result && proto.result.objectId;
    if (!pid) return null;
    const inst = await cdp('Runtime.queryObjects', { prototypeObjectId: pid, objectGroup: group });
    const oid = inst.objects && inst.objects.objectId;
    if (!oid) return null;
    const r = await cdp('Runtime.callFunctionOn', {
      objectId: oid,
      functionDeclaration: 'function (method, context) { return window.__flowMcp?.[method](this, context); }',
      arguments: [{ value: binder }, { value: context }],
      returnByValue: true,
    });
    return r.result ? r.result.value : null;
  } finally {
    await cdp('Runtime.releaseObjectGroup', { objectGroup: group }).catch(() => {});
  }
}

// ───────────────────────── sessão e projeto ─────────────────────────

const projectIdOf = (u) => { const m = /\/project\/([^/?#]+)/.exec(u || ''); return m ? m[1] : null; };
const onFlow = (u) => /^https:\/\/(flow\.google\.com|labs\.google)\//.test(u || '');
const isAbout = (u) => /^https:\/\/(flow\.google\.com|labs\.google)\/(fx\/tools\/flow\/)?about/.test(u || '') || /\/flow\/about/.test(u || '');

async function ensureSignedIn() {
  let url = await href();
  if (!onFlow(url)) { await navigate(HOME); url = await href(); }
  if (isAbout(url)) {
    await navigate(SSO);
    for (let i = 0; i < 20 && !onFlow(url = await href()); i++) await sleep(500);
  }
  if (/accounts\.google\.com/.test(url)) throw new Error(LOGIN_MSG);
  let auth = await callFlow('checkAuth');
  if (auth && auth.token_expired) { await navigate(url); auth = await callFlow('checkAuth'); }
  if (!auth || !auth.signed_in) throw new Error(`${LOGIN_MSG} (Flow: ${(auth && auth.reason) || 'sem resposta'})`);
  return url;
}

async function ensureProject(createNew = false) {
  let url = await ensureSignedIn();
  if (createNew && projectIdOf(url)) { await navigate(HOME); url = await href(); }
  if (!projectIdOf(url)) {
    let r = createNew ? 'none' : await callFlow('projectNav', ['enter_existing']);
    if (r === 'none') {
      let clicked = false;
      for (let i = 0; i < 50 && !clicked; i++) {
        clicked = (await callFlow('projectNav', ['click_new_project'])) === true;
        if (!clicked) await sleep(300);
      }
      if (!clicked) throw new Error('Não consegui criar um projeto no Flow (botão "New project" não apareceu).');
    }
    for (let i = 0; i < 40; i++) {
      await sleep(400);
      url = await href();
      if (/accounts\.google\.com/.test(url)) throw new Error(LOGIN_MSG);
      if (projectIdOf(url) && (await callFlow('projectNav', ['has_workspace']).catch(() => false)) === true) break;
    }
  }
  const pid = projectIdOf(url);
  if (!pid) throw new Error('Nenhum projeto do Flow abriu.');
  // liga o runtime ao store Angular do projeto
  for (let attempt = 0; attempt < 12; attempt++) {
    let st = await callFlow('projectStoreStatus', [pid], false);
    if (st && st.error === 'collection_store_not_bound') st = await bindInstances('bindProjectStore', pid);
    if (st && st.ok) return pid;
    if (st && st.error === 'unsupported_front_end') throw new Error('Esta versão da interface do Flow ainda não é suportada pelo runtime (unsupported_front_end).');
    if (!(st && st.error === 'store_loading')) {
      const d = await callFlow('discoverStore');
      if (d && d.error === 'unsupported_front_end') throw new Error('Esta versão da interface do Flow ainda não é suportada pelo runtime (unsupported_front_end).');
      if (attempt === 2) {
        const p = await callFlow('projectNav', ['first_tile_center']).catch(() => null);
        if (p && typeof p.x === 'number') await mouseMove(p.x, p.y);
      }
    }
    await sleep(350);
  }
  throw new Error('Não consegui ler o projeto do Flow (store não carregou).');
}

async function snapshot() {
  const s = await callFlow('readStoreSnapshot', [], false);
  if (!s || s.ok === false) throw new Error(`Falha ao ler o projeto do Flow: ${(s && s.error) || 'sem resposta'}`);
  return s;
}

// ───────────────────────── arquivos ─────────────────────────

const EXT = { 'image/png': 'png', 'image/jpeg': 'jpg', 'image/webp': 'webp', 'image/gif': 'gif', 'video/mp4': 'mp4', 'video/webm': 'webm', 'audio/mpeg': 'mp3', 'audio/wav': 'wav', 'audio/x-wav': 'wav', 'audio/ogg': 'ogg', 'audio/mp4': 'm4a' };

function slug(s) {
  return String(s || '').normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase()
    .replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 40) || 'flow';
}

async function download(asset, prompt) {
  const kind = asset.kind === 'video' || asset.kind === 'audio' ? asset.kind : 'image';
  const cands = [];
  const mediaId = asset.primary_media_id || asset.id;
  try {
    const r = await callFlow('resolveVideoUrl', [mediaId, 20000, false]);
    if (r && r.ok) for (const u of [r.download_url, r.url, ...(r.candidates || [])]) if (u && !cands.includes(u)) cands.push(u);
  } catch { /* tenta a URL do tile */ }
  if (asset.url && !cands.includes(asset.url)) cands.push(asset.url);
  const errors = [];
  for (const u of cands) {
    try {
      const m = await callFlow('fetchMedia', [u, kind]);
      if (!m || !m.b64) { errors.push('vazio'); continue; }
      const buf = Buffer.from(m.b64, 'base64');
      if (!buf.length) { errors.push('vazio'); continue; }
      const ct = String(m.contentType || '').split(';')[0].trim().toLowerCase();
      const ext = EXT[ct] || (kind === 'video' ? 'mp4' : kind === 'audio' ? 'mp3' : 'png');
      fs.mkdirSync(FILES_DIR, { recursive: true });
      const stamp = new Date().toISOString().replace(/[-:]/g, '').replace('T', '-').slice(0, 15);
      const file = path.join(FILES_DIR, `${stamp}-${slug(asset.prompt || prompt || asset.name)}-${String(asset.id).slice(-6)}.${ext}`);
      fs.writeFileSync(file, buf);
      return { file, bytes: buf.length, kind };
    } catch (e) { errors.push(e.message); }
  }
  throw new Error(`não consegui baixar ${asset.id}: ${errors.join(' | ') || 'sem URL'}`);
}

// ───────────────────────── geração ─────────────────────────

/** Tiles esperados por projeto: {projectId, before:Set, expected, prompt, kind} */
const jobs = new Map();

async function waitAndCollect(job, waitSeconds) {
  const deadline = Date.now() + Math.max(10, waitSeconds) * 1000;
  let graceUntil = 0;
  let pendingInfo = '';
  while (Date.now() < deadline) {
    await sleep(3000);
    let snap;
    try { snap = await snapshot(); } catch (e) { pendingInfo = e.message; continue; }
    const fresh = (snap.assets || []).filter((a) => !job.before.has(a.id) && a.kind !== 'character' && a.kind !== 'scene');
    const failed = fresh.filter((a) => a.media_status === 'failed' || a.media_status === 'canceled');
    const done = [];
    for (const a of fresh) {
      if (['pending', 'scheduled', 'running', 'failed', 'canceled'].includes(a.media_status || '') || a.media_error) continue;
      if (a.url) { done.push(a); continue; }
      // tile sem URL ainda: pronto só se a mídia já resolve (como o flow-mcp faz)
      if (!a.primary_media_id) continue;
      const r = await callFlow('resolveVideoUrl', [a.primary_media_id, 4000, false]).catch(() => null);
      if (r && r.ok && (r.download_url || r.url)) done.push(a);
    }
    pendingInfo = fresh.map((a) => `${a.id}:${a.media_status || '?'}`).join(', ');
    if (fresh.length && failed.length === fresh.length) {
      throw new Error(`O Flow recusou a geração: ${failed[0].media_error || failed[0].media_status}`);
    }
    if (done.length >= job.expected || (done.length && done.length + failed.length >= fresh.length && fresh.length >= job.expected)) {
      return { done, failed };
    }
    if (done.length) {
      graceUntil = graceUntil || Date.now() + 20000;
      if (Date.now() > graceUntil) return { done, failed };
    }
  }
  return { pending: true, info: pendingInfo };
}

async function finish(jobId, job, res) {
  if (res.pending) {
    return `Ainda gerando no Flow (${res.info || 'aguardando a fila'}). Chame flow_collect com {"job":"${jobId}"} para continuar esperando e baixar os arquivos.`;
  }
  jobs.delete(jobId);
  const lines = [];
  for (const a of res.done) {
    try {
      const d = await download(a, job.prompt);
      lines.push(`- ${d.kind}: ${d.file} (${Math.round(d.bytes / 1024)} KB)`);
    } catch (e) { lines.push(`- ${a.id}: ${e.message}`); }
  }
  for (const a of res.failed || []) lines.push(`- ${a.id}: falhou (${a.media_error || a.media_status})`);
  return `Pronto. Arquivos salvos em ${FILES_DIR}:\n${lines.join('\n')}`;
}

async function generate(args) {
  const prompt = String(args.prompt || '').trim();
  if (!prompt) throw new Error('Informe o prompt.');
  const mode = args.mode === 'video' ? 'video' : 'image';
  const count = Math.min(4, Math.max(1, Number(args.count) || 1));
  const pid = await ensureProject(!!args.new_project);
  const before = new Set(((await snapshot()).assets || []).map((a) => a.id));
  const cfg = {
    mode,
    aspect: args.aspect || (mode === 'video' ? '16:9' : '1:1'),
    model: args.model || (mode === 'image' ? 'nano-banana-2' : 'veo-3.1-fast'),
    count,
    prompt,
    asset_ids: null,
    characters: null,
    video_type: null,
    duration: args.duration || null,
    resolution: args.resolution || null,
  };
  const setup = await callFlow('setupGeneration', [cfg]);
  if (!setup || setup.ok !== true) throw new Error(`Não consegui configurar a geração no Flow: ${(setup && setup.error) || 'desconhecido'}`);
  const ing = await callFlow('attachIngredients', [cfg]);
  if (!ing || ing.ok !== true) throw new Error(`Não consegui escrever o prompt no Flow: ${(ing && ing.error) || 'desconhecido'}`);
  const sub = await callFlow('submitGeneration', []);
  if (!sub || sub.ok !== true || typeof sub.x !== 'number') throw new Error(`Não achei o botão de gerar no Flow: ${(sub && (sub.detail || sub.error)) || 'desconhecido'}`);
  await click(sub.x, sub.y);
  const jobId = Math.random().toString(36).slice(2, 10);
  const job = { projectId: pid, before, expected: count, prompt, kind: mode };
  jobs.set(jobId, job);
  const wait = Number(args.wait_seconds) || (mode === 'video' ? 240 : 150);
  return finish(jobId, job, await waitAndCollect(job, wait));
}

async function collect(args) {
  const job = jobs.get(String(args.job || ''));
  if (!job) throw new Error('Job desconhecido (o servidor pode ter reiniciado). Veja os arquivos com flow_files ou gere de novo.');
  await ensureProject(false);
  return finish(String(args.job), job, await waitAndCollect(job, Number(args.wait_seconds) || 240));
}

async function status() {
  const url = await ensureSignedIn().catch((e) => { throw e; });
  let info = { signedIn: true, url };
  if (projectIdOf(url)) {
    try {
      await ensureProject(false);
      const s = await snapshot();
      info = { ...info, project: s.projectTitle || projectIdOf(url), credits: s.credits ?? null, assets: (s.assets || []).length };
    } catch (e) { info.projectError = e.message; }
  }
  info.filesDir = FILES_DIR;
  return JSON.stringify(info);
}

function files() {
  let list = [];
  try {
    list = fs.readdirSync(FILES_DIR).map((n) => {
      const st = fs.statSync(path.join(FILES_DIR, n));
      return { n, t: st.mtimeMs, kb: Math.round(st.size / 1024) };
    }).sort((a, b) => b.t - a.t).slice(0, 30);
  } catch { /* pasta ainda não existe */ }
  if (!list.length) return `Nenhum arquivo ainda em ${FILES_DIR}.`;
  return `${FILES_DIR}\n` + list.map((f) => `- ${path.join(FILES_DIR, f.n)} (${f.kb} KB)`).join('\n');
}

// ───────────────────────── MCP stdio ─────────────────────────

const TOOLS = [
  {
    name: 'flow_generate',
    description: 'Gera imagem (Nano Banana, grátis) ou vídeo (Veo 3.1, gasta créditos do Flow) no Google Flow com a conta do usuário e salva os arquivos no PC. Espera até wait_seconds; se ainda não terminou, devolve um job para flow_collect.',
    inputSchema: {
      type: 'object',
      properties: {
        prompt: { type: 'string', description: 'Descrição do que gerar.' },
        mode: { type: 'string', enum: ['image', 'video'], description: 'Padrão: image.' },
        model: { type: 'string', description: 'Nome do modelo como aparece no Flow, ex.: nano-banana-2, nano-banana-pro, veo-3.1-fast, veo-3.1-quality, veo-3.1-lite.' },
        aspect: { type: 'string', description: '16:9, 9:16, 1:1… (padrão 1:1 imagem, 16:9 vídeo).' },
        count: { type: 'integer', minimum: 1, maximum: 4, description: 'Quantas saídas (padrão 1).' },
        duration: { type: 'string', description: 'Vídeo: duração, ex.: 4s, 6s, 8s.' },
        resolution: { type: 'string', description: 'Vídeo: 720p ou 1080p.' },
        new_project: { type: 'boolean', description: 'Criar um projeto novo no Flow em vez de usar o aberto/mais recente.' },
        wait_seconds: { type: 'integer', description: 'Quanto esperar antes de devolver (padrão 150 imagem, 240 vídeo).' },
      },
      required: ['prompt'],
    },
  },
  {
    name: 'flow_collect',
    description: 'Continua esperando um job do flow_generate e baixa os arquivos prontos.',
    inputSchema: { type: 'object', properties: { job: { type: 'string' }, wait_seconds: { type: 'integer' } }, required: ['job'] },
  },
  {
    name: 'flow_status',
    description: 'Confere se a sessão Google do Solas está ativa no Flow, o projeto aberto e os créditos.',
    inputSchema: { type: 'object', properties: {} },
  },
  {
    name: 'flow_files',
    description: 'Lista os arquivos já gerados e salvos no PC (mais recentes primeiro).',
    inputSchema: { type: 'object', properties: {} },
  },
];

let queue = Promise.resolve(); // a página do Flow é uma só: uma ação por vez

function reply(id, result) { process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id, result }) + '\n'); }
function replyErr(id, code, message) { process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id, error: { code, message } }) + '\n'); }

async function onCall(id, name, args) {
  const run = { flow_generate: generate, flow_collect: collect, flow_status: status, flow_files: files }[name];
  if (!run) return replyErr(id, -32602, `Ferramenta desconhecida: ${name}`);
  try {
    const text = await run(args || {});
    reply(id, { content: [{ type: 'text', text: String(text) }] });
  } catch (e) {
    reply(id, { content: [{ type: 'text', text: `Erro: ${e.message}` }], isError: true });
  }
}

function onMessage(msg) {
  const { id, method, params } = msg;
  if (method === 'initialize') {
    return reply(id, {
      protocolVersion: (params && params.protocolVersion) || '2025-06-18',
      capabilities: { tools: {} },
      serverInfo: { name: 'solas-google-flow', version: '1.0.0' },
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

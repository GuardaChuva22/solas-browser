#!/usr/bin/env node
'use strict';
/*
 * Solas — servidor MCP (stdio) do Google Flow.
 *
 * O Flow não tem API pública e só aceita geração disparada pela própria interface, num navegador
 * de verdade. Este servidor não abre navegador nenhum: ele dirige a página flow.google.com que o
 * Solas mantém numa WebView2 invisível, com o perfil (e a sessão Google) do próprio Solas, pelo
 * proxy local `/__cdp/flow/<Método>` de src/webfetch.rs. A automação da interface é o runtime de
 * página do ByteLand flow-mcp v2.6.0 (MIT), em flow_runtime.js.
 *
 * Variáveis: SOLAS_AI_DIR (pasta com webfetch.json), FLOW_FILES_DIR (onde salvar as mídias).
 */
const fs = require('fs');
const path = require('path');
const http = require('http');

const AI_DIR = process.env.SOLAS_AI_DIR || '';
const FILES_DIR = process.env.FLOW_FILES_DIR || path.join(AI_DIR || '.', 'files', 'google-flow');
const RUNTIME_SRC = fs.readFileSync(path.join(__dirname, 'flow_runtime.js'), 'utf8');
// Revisão do runtime: força reinjeção se a página tiver um runtime antigo carregado.
const RUNTIME_REV = String(RUNTIME_SRC.length);
const RUNTIME = `if(window.__flowMcpRev!==${JSON.stringify(RUNTIME_REV)}){try{delete window.__flowMcp}catch{}window.__flowMcp=undefined}
` + RUNTIME_SRC + `
window.__flowMcpRev=${JSON.stringify(RUNTIME_REV)};`;
const HOME = 'https://flow.google.com/?hl=en';
const SSO = 'https://accounts.google.com/ServiceLogin?hl=en&passive=1209600&osid=1&continue=https%3A%2F%2Fflow.google.com%2F%3Fhl%3Den&followup=https%3A%2F%2Fflow.google.com%2F%3Fhl%3Den';
const LOGIN_MSG = 'Sem sessão do Google no Solas. Peça ao usuário para abrir https://flow.google.com numa aba do Solas, entrar na conta Google AI Pro e clicar em "Já entrei" no Google Flow em Conexões.';

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const log = (...a) => process.stderr.write(a.join(' ') + '\n');

// ───────────────────────── ponte com o Solas ─────────────────────────

function bridge() {
  let cfg;
  try {
    cfg = JSON.parse(fs.readFileSync(path.join(AI_DIR, 'webfetch.json'), 'utf8'));
  } catch (e) {
    if (e.code === 'ENOENT') throw new Error('O Solas precisa estar aberto para usar o Google Flow.');
    throw new Error('Não consegui ler a configuração da ponte do Google Flow no Solas.');
  }
  if (!cfg?.port || !cfg.secret) throw new Error('A configuração da ponte do Google Flow está incompleta.');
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
    req.on('error', (e) => {
      if (e.code === 'ECONNREFUSED') {
        reject(new Error('A ponte local do Google Flow está indisponível (ECONNREFUSED). Saia do Solas e abra-o novamente.'));
        return;
      }
      reject(new Error(`Falha na ponte local do Google Flow durante ${method} (${e.code || 'erro de conexão'}).`));
    });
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
  const expr = `(async()=>{const rt=window.__flowMcpRev===${JSON.stringify(RUNTIME_REV)}&&window.__flowMcp;if(!rt||typeof rt[${m}]!=='function')return{__hit:false};return{__hit:true,value:${call}}})()`;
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
const withEn = (u) => { try { const x = new URL(u); x.searchParams.set('hl', 'en'); return x.toString(); } catch { return u; } };
const projectUrl = (pid) => `https://flow.google.com/project/${pid}?hl=en`;
let storeSession = null;
const isAbout = (u) => /^https:\/\/(flow\.google\.com|labs\.google)\/(fx\/tools\/flow\/)?about/.test(u || '') || /\/flow\/about/.test(u || '');

async function ensureSignedIn() {
  let url = await href();
  if (!onFlow(url)) { await navigate(HOME); url = await href(); }
  if (isAbout(url)) {
    await navigate(SSO);
    for (let i = 0; i < 20 && !onFlow(url = await href()); i++) await sleep(500);
  }
  if (/accounts\.google\.com/.test(url)) throw new Error(LOGIN_MSG);
  // a automação depende dos rótulos em inglês ("Settings trigger", "Aspect ratio"…)
  const lang = await evaluate('document.documentElement.lang || ""', false).catch(() => '');
  if (onFlow(url) && lang && !/^en/i.test(lang)) { await navigate(withEn(url)); url = await href(); }
  let auth = await callFlow('checkAuth');
  if (auth && auth.token_expired) { await navigate(url); auth = await callFlow('checkAuth'); }
  if (!auth || !auth.signed_in) throw new Error(`${LOGIN_MSG} (Flow: ${(auth && auth.reason) || 'sem resposta'})`);
  return url;
}

async function ensureProject(createNew = false, wantPid = null) {
  let url = await ensureSignedIn();
  if (wantPid && projectIdOf(url) !== wantPid) { await navigate(projectUrl(wantPid)); url = await href(); }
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
  let st = null;
  for (let attempt = 0; attempt < 30; attempt++) {
    st = await callFlow('projectStoreStatus', [pid], false);
    // build novo do Flow: bindProjectStore deriva o formato pela estrutura da página
    if (st && (st.error === 'collection_store_not_bound' || st.error === 'unsupported_front_end')) {
      st = (await bindInstances('bindProjectStore', pid).catch(() => null)) || st;
    }
    if (st && st.ok) { if (st.session) storeSession = st.session; return pid; }
    if (st?.error === 'unsupported_front_end' && attempt >= 5) {
      const build = st.build || 'versão não identificada';
      throw new Error(`Interface do Flow incompatível com o runtime (unsupported_front_end: ${build}).`);
    }
    if (!(st && st.error === 'store_loading')) {
      await callFlow('discoverStore');
      if (attempt === 2) {
        const p = await callFlow('projectNav', ['first_tile_center']).catch(() => null);
        if (p && typeof p.x === 'number') await mouseMove(p.x, p.y);
      }
    }
    await sleep(400);
    if (attempt === 15) { await navigate(projectUrl(pid)); await callFlow('projectNav', ['has_workspace']).catch(() => false); }
  }
  throw new Error(`Não consegui ler o projeto do Flow (store não carregou: ${(st && st.error) || 'sem resposta'}).`);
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

/** Largura × altura de PNG, JPEG, WebP ou MP4 (tkhd da faixa de vídeo). */
function mediaSize(buf) {
  try {
    if (buf.length > 24 && buf.readUInt32BE(0) === 0x89504e47) return { w: buf.readUInt32BE(16), h: buf.readUInt32BE(20) };
    if (buf[0] === 0xff && buf[1] === 0xd8) {
      for (let i = 2; i < buf.length - 9;) {
        if (buf[i] !== 0xff) { i++; continue; }
        const m = buf[i + 1];
        if (m >= 0xc0 && m <= 0xcf && m !== 0xc4 && m !== 0xc8 && m !== 0xcc) return { h: buf.readUInt16BE(i + 5), w: buf.readUInt16BE(i + 7) };
        i += 2 + buf.readUInt16BE(i + 2);
      }
    }
    if (buf.toString('ascii', 0, 4) === 'RIFF' && buf.toString('ascii', 8, 12) === 'WEBP') {
      const f = buf.toString('ascii', 12, 16);
      if (f === 'VP8X') return { w: 1 + buf.readUIntLE(24, 3), h: 1 + buf.readUIntLE(27, 3) };
      if (f === 'VP8L') { const b = buf.readUInt32LE(21); return { w: (b & 0x3fff) + 1, h: ((b >> 14) & 0x3fff) + 1 }; }
      if (f === 'VP8 ') return { w: buf.readUInt16LE(26) & 0x3fff, h: buf.readUInt16LE(28) & 0x3fff };
    }
    for (let i = buf.indexOf('tkhd'); i > 0; i = buf.indexOf('tkhd', i + 4)) {
      const size = buf.readUInt32BE(i - 4);
      const w = buf.readUInt32BE(i - 4 + size - 8) / 65536;
      const h = buf.readUInt32BE(i - 4 + size - 4) / 65536;
      if (w > 0 && h > 0) return { w: Math.round(w), h: Math.round(h) };
    }
  } catch { /* formato desconhecido */ }
  return null;
}

const ratioOk = (size, aspect) => {
  const m = /^(\d+):(\d+)$/.exec(aspect || '');
  if (!size || !m) return null;
  return Math.abs(size.w / size.h - Number(m[1]) / Number(m[2])) / (Number(m[1]) / Number(m[2])) < 0.03;
};

function saveFile(buf, ct, kind, asset, prompt) {
  const ext = EXT[String(ct || '').split(';')[0].trim().toLowerCase()] || (kind === 'video' ? 'mp4' : kind === 'audio' ? 'mp3' : 'png');
  fs.mkdirSync(FILES_DIR, { recursive: true });
  const stamp = new Date().toISOString().replace(/[-:]/g, '').replace('T', '-').slice(0, 15);
  const file = path.join(FILES_DIR, `${stamp}-${slug(asset.prompt || prompt || asset.name)}-${String(asset.id).slice(-6)}.${ext}`);
  fs.writeFileSync(file, buf);
  return file;
}

/** URLs candidatas da mídia (resolvidas enquanto a página está no projeto). */
async function mediaCandidates(asset, kind) {
  const cands = [];
  const add = (u) => { if (u && !cands.includes(u)) cands.push(u); };
  if (kind !== 'image') add(asset.url);
  try {
    const r = await callFlow('resolveVideoUrl', [asset.primary_media_id || asset.id, 20000, false]);
    if (r && r.ok) for (const u of [r.url, ...(r.candidates || []), r.download_url]) add(u);
  } catch { /* fica com a URL do tile */ }
  add(asset.url);
  // em vídeo, "=d"/"=dv" devolvem a miniatura/erro 500: só servem as variantes "=mm"
  return kind === 'image' ? cands : cands.filter((u) => !/=d[v]?$/.test(u));
}

/**
 * Vídeo/áudio: a URL /asb/ do Flow redireciona para googlevideo.com sem CORS (fetch na página falha)
 * e a URL final fica presa ao IP da WebView (403 fora dela). Então a WebView navega até a mídia e lê
 * os bytes de lá (mesma origem), em blocos.
 */
async function fetchByNavigation(urls, kind) {
  const errors = [];
  for (const u of urls) {
    try {
      await cdp('Page.navigate', { url: u });
      let h = '';
      for (let i = 0; i < 50; i++) {
        await sleep(300);
        h = await href();
        if (h && !onFlow(h)) break;
      }
      if (!h || onFlow(h)) { errors.push('sem redirecionamento para a mídia'); continue; }
      const info = await evaluate(`(async()=>{const r=await fetch(location.href);const b=new Uint8Array(await r.arrayBuffer());window.__solasDl=b;return {status:r.status,ct:r.headers.get('content-type')||'',n:b.length}})()`);
      if (!info || info.status !== 200 || !info.n) { errors.push(`HTTP ${info && info.status}`); continue; }
      if (kind === 'video' && !/^video\//i.test(info.ct)) { errors.push(`tipo ${info.ct}`); continue; }
      const parts = [];
      const CH = 1 << 21;
      for (let o = 0; o < info.n; o += CH) {
        const b64 = await evaluate(`(()=>{const b=window.__solasDl.subarray(${o},${o + CH});let s='';for(let i=0;i<b.length;i+=32768)s+=String.fromCharCode.apply(null,b.subarray(i,i+32768));return btoa(s)})()`, false);
        parts.push(Buffer.from(b64, 'base64'));
      }
      const buf = Buffer.concat(parts);
      if (buf.length !== info.n) { errors.push('leitura incompleta'); continue; }
      return { buf, ct: info.ct };
    } catch (e) { errors.push(e.message); }
  }
  throw new Error(errors.join(' | ') || 'sem URL');
}

async function fetchInPage(urls, kind) {
  const errors = [];
  for (const u of urls) {
    try {
      const m = await callFlow('fetchMedia', [u, kind]);
      const buf = m && m.b64 ? Buffer.from(m.b64, 'base64') : null;
      if (!buf || !buf.length) { errors.push('vazio'); continue; }
      return { buf, ct: m.contentType };
    } catch (e) { errors.push(e.message); }
  }
  throw new Error(errors.join(' | ') || 'sem URL');
}

/** Baixa vários assets; imagens pela página, vídeos/áudios navegando até a mídia (volta ao projeto no fim). */
async function downloadAll(assets, prompt, projectId) {
  const plans = [];
  for (const a of assets) {
    const kind = a.kind === 'video' || a.kind === 'audio' ? a.kind : 'image';
    plans.push({ a, kind, urls: await mediaCandidates(a, kind) });
  }
  const out = [];
  let left = false;
  try {
    for (const p of plans.filter((x) => x.kind === 'image')) {
      try {
        const r = await fetchInPage(p.urls, 'image');
        out.push({ asset: p.a, kind: p.kind, file: saveFile(r.buf, r.ct, p.kind, p.a, prompt), bytes: r.buf.length, size: mediaSize(r.buf) });
      } catch (e) { out.push({ asset: p.a, error: e.message }); }
    }
    for (const p of plans.filter((x) => x.kind !== 'image')) {
      let r = null;
      try { r = await fetchInPage(p.urls.slice(0, 1), p.kind); } catch { /* bloqueio CORS: navega */ }
      try {
        if (!r) { left = true; r = await fetchByNavigation(p.urls, p.kind); }
        out.push({ asset: p.a, kind: p.kind, file: saveFile(r.buf, r.ct, p.kind, p.a, prompt), bytes: r.buf.length, size: mediaSize(r.buf) });
      } catch (e) { out.push({ asset: p.a, error: `não consegui baixar: ${e.message}` }); }
    }
  } finally {
    if (left && projectId) await ensureProject(false, projectId).catch(() => {});
  }
  return out;
}

async function download(asset, prompt) {
  const [r] = await downloadAll([asset], prompt, projectIdOf(await href()));
  if (r.error) throw new Error(r.error);
  return r;
}

// ───────────────────────── geração ─────────────────────────

/** Tiles esperados por projeto: {projectId, before:Set, expected, prompt, kind, aspect, model} */
const jobs = new Map();

async function scanJob(job) {
  const snap = await snapshot();
  const fresh = (snap.assets || []).filter((a) => !job.before.has(a.id) && a.kind !== 'character' && a.kind !== 'scene');
  const failed = fresh.filter((a) => a.media_status === 'failed' || a.media_status === 'canceled' || a.media_error);
  const done = [];
  for (const a of fresh) {
    if (['pending', 'scheduled', 'running', 'failed', 'canceled'].includes(a.media_status || '') || a.media_error) continue;
    if (a.url) { done.push(a); continue; }
    if (!a.primary_media_id) continue;
    const r = await callFlow('resolveVideoUrl', [a.primary_media_id, 4000, false]).catch(() => null);
    if (r && r.ok && (r.download_url || r.url)) done.push(a);
  }
  return { fresh, failed, done };
}

async function waitAndCollect(job, waitSeconds) {
  const deadline = Date.now() + Math.max(10, waitSeconds) * 1000;
  // sem mudança de status por esse tempo => o store da página pode ter parado: recarrega o projeto
  const stallMs = job.kind === 'video' ? 75000 : 40000;
  let graceUntil = 0;
  let pendingInfo = '';
  let lastSig = null;
  let lastChange = Date.now();
  let reload = false;
  for (;;) {
    const timeUp = Date.now() >= deadline;
    if (reload || timeUp || Date.now() - lastChange > stallMs) {
      await navigate(projectUrl(job.projectId)).catch(() => {});
      await ensureProject(false, job.projectId).catch((e) => { pendingInfo = e.message; });
      lastChange = Date.now();
      reload = false;
    } else {
      await sleep(3000);
    }
    let r;
    try { r = await scanJob(job); } catch (e) {
      pendingInfo = e.message;
      reload = true;
      if (timeUp) break;
      continue;
    }
    const { fresh, failed, done } = r;
    const sig = fresh.map((a) => `${a.id}:${a.media_status}:${a.url ? 1 : 0}`).join(',');
    if (sig !== lastSig) { lastSig = sig; lastChange = Date.now(); }
    pendingInfo = fresh.map((a) => `${a.id}:${a.media_status || '?'}`).join(', ') || 'nenhum tile novo ainda';
    if (fresh.length && failed.length === fresh.length && fresh.length >= job.expected) {
      throw new Error(`O Flow recusou a geração: ${failed[0].media_error || failed[0].media_status}`);
    }
    if (done.length >= job.expected || (done.length && done.length + failed.length >= Math.max(fresh.length, job.expected))) {
      return { done, failed };
    }
    if (done.length) {
      graceUntil = graceUntil || Date.now() + 20000;
      if (Date.now() > graceUntil) return { done, failed };
    }
    if (timeUp) break;
  }
  return { pending: true, info: pendingInfo };
}

async function finish(jobId, job, res) {
  if (res.pending) {
    return `Ainda gerando no Flow (${res.info || 'aguardando a fila'}). Chame flow_collect com {"job":"${jobId}"} para continuar esperando e baixar os arquivos.`;
  }
  // modelo pelos metadados do tile (antes de sair da página do projeto)
  const models = new Map();
  for (const a of res.done) {
    const m = await callFlow('tileModel', [a.id], false).catch(() => null);
    if (m && m.ok) {
      const parts = [];
      if (m.models.length || (m.codes || []).length) parts.push(`modelo nos metadados: ${[...m.models, ...(m.codes || [])].join(' / ')}`);
      if (typeof m.aspect_ratio === 'number') parts.push(`proporção nos metadados ${m.aspect_ratio.toFixed(3)}`);
      if (job.refs) parts.push(`referências usadas: ${m.references}/${job.refs}`);
      models.set(a.id, { text: parts.join(', '), refs: m.references });
    }
  }
  const got = await downloadAll(res.done, job.prompt, job.projectId);
  if (got.every((g) => !g.error)) jobs.delete(jobId);
  const lines = [];
  const warn = [];
  for (const g of got) {
    if (g.error) { lines.push(`- ${g.asset.id}: ${g.error}`); continue; }
    const dims = g.size ? `${g.size.w}×${g.size.h}` : 'dimensões ?';
    const ok = ratioOk(g.size, job.aspect);
    const model = models.get(g.asset.id);
    lines.push(`- ${g.kind}: ${g.file} (${Math.round(g.bytes / 1024)} KB, ${dims}${job.aspect ? `, ${job.aspect} ${ok === true ? 'ok' : ok === false ? 'DIVERGENTE' : '?'}` : ''}${model && model.text ? `, ${model.text}` : ''})`);
    if (ok === false) warn.push(`${path.basename(g.file)} saiu ${dims}, não ${job.aspect}`);
    if (job.refs && model && model.refs < job.refs) warn.push(`${path.basename(g.file)} usou ${model.refs} de ${job.refs} referências`);
  }
  for (const a of res.failed || []) lines.push(`- ${a.id}: falhou (${a.media_error || a.media_status})`);
  const head = job.modelUsed ? `Modelo no compositor: ${job.modelUsed}. ` : '';
  const retry = got.some((g) => g.error) ? `\nAlguns downloads falharam; chame flow_collect com {"job":"${jobId}"} para tentar de novo.` : '';
  return `${head}Pronto. Arquivos salvos em ${FILES_DIR}:\n${lines.join('\n')}${warn.length ? `\nATENÇÃO: ${warn.join('; ')}.` : ''}${retry}`;
}

const MIME = { '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.webp': 'image/webp', '.gif': 'image/gif' };

/** Referências: caminhos locais de imagem são enviados ao projeto; o resto é tratado como id de asset do Flow. */
async function resolveRefs(pid, refs) {
  const local = [];
  const ids = [];
  for (const r of refs) {
    if (fs.existsSync(r) && fs.statSync(r).isFile()) {
      const ext = path.extname(r).toLowerCase();
      if (!MIME[ext]) throw new Error(`Referência não suportada (use PNG/JPG/WebP): ${r}`);
      local.push({ name: path.basename(r), type: MIME[ext], b64: fs.readFileSync(r).toString('base64') });
    } else if (/^[\w-]{8,}$/.test(r)) ids.push(r);
    else throw new Error(`Referência não encontrada: ${r}`);
  }
  if (ids.length) {
    const have = new Set(((await snapshot()).assets || []).map((a) => a.id));
    const miss = ids.filter((i) => !have.has(i));
    if (miss.length) throw new Error(`Assets não existem no projeto ${pid}: ${miss.join(', ')}`);
  }
  if (!local.length) return ids;
  // a API interna de upload muda a cada build; vai pela interface: "+" do compositor > "Upload media",
  // capturando o <input type=file> (sem abrir diálogo) e entregando os arquivos a ele
  const before = new Set(((await snapshot()).assets || []).map((a) => a.id));
  const J = JSON.stringify;
  await evaluate('window.__solasUp=[]', false);
  for (const [i, f] of local.entries()) {
    await evaluate(`window.__solasUp[${i}]={name:${J(f.name)},type:${J(f.type)},parts:[]}`, false);
    for (let o = 0; o < f.b64.length; o += 1 << 20) await evaluate(`window.__solasUp[${i}].parts.push(${J(f.b64.slice(o, o + (1 << 20)))})`, false);
  }
  const up = await evaluate(`(async()=>{const d=ms=>new Promise(r=>setTimeout(r,ms));
const files=window.__solasUp.map(f=>{const bin=atob(f.parts.join(''));const u=new Uint8Array(bin.length);for(let i=0;i<bin.length;i++)u[i]=bin.charCodeAt(i);return new File([u],f.name,{type:f.type})});window.__solasUp=null;
let cap=null;const P=HTMLInputElement.prototype,oc=P.click,osp=P.showPicker;
P.click=function(){if(this.type==='file'){cap=this;return}return oc.call(this)};P.showPicker=function(){if(this.type==='file'){cap=this;return}return osp&&osp.call(this)};
const findBtn=()=>[...document.querySelectorAll('.cdk-overlay-pane button')].find(b=>/upload media/i.test(b.innerText));
try{if(!findBtn()){const add=document.querySelector('button[aria-label="Add ingredients to the prompt box"]');if(!add)return 'sem botão de adicionar no compositor';add.click();for(let i=0;i<15&&!findBtn();i++)await d(100)}
const ub=findBtn();if(!ub)return 'sem opção Upload media';ub.click();for(let i=0;i<30&&!cap;i++)await d(100);
if(!cap)return 'o Flow não abriu o seletor de arquivo';
const dt=new DataTransfer();files.forEach(f=>dt.items.add(f));cap.files=dt.files;cap.dispatchEvent(new Event('input',{bubbles:true}));cap.dispatchEvent(new Event('change',{bubbles:true}));return 'ok'}
finally{P.click=oc;P.showPicker=osp}})()`);
  if (up !== 'ok') throw new Error(`Falha ao enviar as referências ao Flow: ${up}`);
  let fresh = [];
  for (let i = 0; i < 60 && fresh.length < local.length; i++) {
    await sleep(1000);
    fresh = ((await snapshot().catch(() => ({ assets: [] }))).assets || []).filter((a) => !before.has(a.id) && a.kind === 'image');
    const failed = fresh.find((a) => a.media_status === 'failed' || a.media_error);
    if (failed) throw new Error(`O Flow recusou a referência: ${failed.media_error || failed.media_status}`);
  }
  await evaluate(`(async()=>{for(let i=0;i<3;i++){const bd=[...document.querySelectorAll('.cdk-overlay-backdrop')].pop();if(!bd)break;bd.click();await new Promise(r=>setTimeout(r,200))}})()`).catch(() => {});
  if (fresh.length < local.length) throw new Error(`O upload das referências não terminou (${fresh.length}/${local.length}).`);
  return [...fresh.map((a) => a.id), ...ids];
}

const normName = (s) => String(s || '').normalize('NFKD').toLowerCase().replace(/[^a-z0-9.]+/g, ' ').trim();

async function generate(args) {
  const prompt = String(args.prompt || '').trim();
  if (!prompt) throw new Error('Informe o prompt.');
  const mode = args.mode === 'video' ? 'video' : 'image';
  const count = Math.min(4, Math.max(1, Number(args.count) || 1));
  const pid = await ensureProject(!!args.new_project);
  const refs = (Array.isArray(args.references) ? args.references : args.references ? [args.references] : []).map((r) => String(r).trim()).filter(Boolean);
  const assetIds = refs.length ? await resolveRefs(pid, refs) : null;
  const before = new Set(((await snapshot()).assets || []).map((a) => a.id));
  const cfg = {
    mode,
    aspect: args.aspect || (mode === 'video' ? '16:9' : '1:1'),
    model: args.model || null,
    count,
    prompt,
    asset_ids: assetIds,
    characters: null,
    video_type: args.video_type || (mode === 'video' && assetIds ? 'ingredients' : null),
    duration: args.duration || null,
    resolution: args.resolution || null,
  };
  // setupGeneration só prepara o compositor manual e o modo; o resto é feito e conferido por configureComposer
  const setup = await callFlow('setupGeneration', [{ mode, video_type: cfg.video_type, prompt }]);
  if (!setup || setup.ok !== true) throw new Error(`Não consegui preparar o compositor do Flow: ${(setup && setup.error) || 'desconhecido'}`);
  const conf = await callFlow('configureComposer', [cfg]);
  if (!conf || conf.ok !== true) {
    const av = (conf && conf.available) || {};
    throw new Error(`Configuração do Flow não confere; nada foi enviado. Pedido: ${JSON.stringify((conf && conf.requested) || cfg)}. Encontrado no compositor: ${JSON.stringify(conf && conf.found)}. Divergências: ${((conf && conf.mismatch) || []).join(', ') || (conf && conf.error) || '?'}.${av.models ? ` Modelos disponíveis (${mode}): ${av.models.join(', ')}.` : ''}${av.aspects ? ` Proporções: ${av.aspects.join(', ')}.` : ''}`);
  }
  const ing = await callFlow('attachIngredients', [cfg]);
  if (!ing || ing.ok !== true) throw new Error(`Não consegui escrever o prompt/anexar referências no Flow: ${(ing && ing.error) || 'desconhecido'}`);
  if (assetIds && assetIds.length) {
    const chips = await evaluate('document.querySelectorAll("flow-prompt-box flow-image-ingredient-chip").length', false).catch(() => -1);
    if (chips >= 0 && chips < assetIds.length) throw new Error(`Só ${chips} de ${assetIds.length} referências ficaram anexadas no compositor; nada foi enviado.`);
  }
  // última leitura, logo antes de enviar: o resumo do botão de configurações
  const sum = String((await callFlow('composerSummary', [], false)) || '');
  const crop = /crop_(\d+)_(\d+)/.exec(sum);
  if (crop && `${crop[1]}:${crop[2]}` !== cfg.aspect) throw new Error(`O compositor mudou para ${crop[1]}:${crop[2]} antes do envio (pedido ${cfg.aspect}); nada foi enviado.`);
  if (mode === 'image' && conf.found.model && sum && !normName(sum).includes(normName(conf.found.model))) {
    throw new Error(`O compositor mostra "${sum}", não o modelo ${conf.found.model}; nada foi enviado.`);
  }
  const sub = await callFlow('submitGeneration', []);
  if (!sub || sub.ok !== true || typeof sub.x !== 'number') throw new Error(`Não achei o botão de gerar no Flow: ${(sub && (sub.detail || sub.error)) || 'desconhecido'}`);
  await click(sub.x, sub.y);
  const jobId = Math.random().toString(36).slice(2, 10);
  const job = { projectId: pid, before, expected: count, prompt, kind: mode, aspect: cfg.aspect, modelUsed: conf.found.model, refs: assetIds ? assetIds.length : 0 };
  jobs.set(jobId, job);
  const wait = Number(args.wait_seconds) || (mode === 'video' ? 300 : 150);
  return finish(jobId, job, await waitAndCollect(job, wait));
}

async function collect(args) {
  const job = jobs.get(String(args.job || ''));
  if (!job) throw new Error('Job desconhecido (o servidor pode ter reiniciado). Veja os arquivos com flow_files, ou baixe os prontos de um projeto com flow_download.');
  await ensureProject(false, job.projectId);
  return finish(String(args.job), job, await waitAndCollect(job, Number(args.wait_seconds) || 240));
}

/** Baixa assets já prontos de um projeto (sem job): os N mais recentes ou ids específicos. */
async function downloadExisting(args) {
  const pid = await ensureProject(false, args.project || null);
  const assets = ((await snapshot()).assets || []).filter((a) => a.url && !['pending', 'scheduled', 'running', 'failed', 'canceled'].includes(a.media_status || '') && (args.kind ? a.kind === args.kind : ['image', 'video', 'audio'].includes(a.kind)));
  let pick;
  if (Array.isArray(args.ids) && args.ids.length) pick = assets.filter((a) => args.ids.includes(a.id));
  else pick = assets.sort((x, y) => String(y.created_at || '').localeCompare(String(x.created_at || ''))).slice(0, Math.min(20, Number(args.latest) || 1));
  if (!pick.length) return `Nada pronto para baixar no projeto ${pid}.`;
  const got = await downloadAll(pick, '', pid);
  return `Projeto ${pid}. Arquivos em ${FILES_DIR}:\n` + got.map((g) => (g.error ? `- ${g.asset.id}: ${g.error}` : `- ${g.kind}: ${g.file} (${Math.round(g.bytes / 1024)} KB${g.size ? `, ${g.size.w}×${g.size.h}` : ''})`)).join('\n');
}

/** Modelos e proporções que o compositor oferece agora. */
async function options(args) {
  await ensureProject(false);
  const out = {};
  for (const mode of args.mode ? [args.mode === 'video' ? 'video' : 'image'] : ['image', 'video']) {
    await callFlow('setupGeneration', [{ mode, prompt: '' }]);
    const r = await callFlow('configureComposer', [{ mode, list: true }]);
    out[mode] = { current: r && r.found, models: r && r.available && r.available.models, aspects: r && r.available && r.available.aspects };
  }
  return JSON.stringify(out);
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
    description: 'Gera imagem (Nano Banana, grátis) ou vídeo (Veo/Omni, gasta créditos do Flow) no Google Flow com a conta do usuário e salva os arquivos no PC. Antes de enviar, configura e LÊ DE VOLTA modelo/proporção/quantidade no compositor; se algo divergir, aborta sem gerar e devolve o pedido, o encontrado e as opções disponíveis. Depois confere dimensões do arquivo e o modelo nos metadados. Espera até wait_seconds; se não terminou, devolve um job para flow_collect.',
    inputSchema: {
      type: 'object',
      properties: {
        prompt: { type: 'string', description: 'Descrição do que gerar.' },
        mode: { type: 'string', enum: ['image', 'video'], description: 'Padrão: image.' },
        model: { type: 'string', description: 'Nome do modelo como aparece no seletor do Flow (os nomes mudam; veja flow_options), ex.: "Nano Banana 3", "Nano Banana 2.1", "Veo 3.1 - Lite", "Omni 1.2 Flash". Omitido = mantém o atual (informado na resposta).' },
        references: { type: 'array', items: { type: 'string' }, description: 'Imagens de referência: caminhos locais (PNG/JPG/WebP, enviados ao projeto) ou ids de assets já existentes no projeto. Em vídeo, usa o modo Ingredients.' },
        video_type: { type: 'string', enum: ['frames', 'ingredients'], description: 'Vídeo: Frames ou Ingredients.' },
        aspect: { type: 'string', description: '16:9, 9:16, 1:1… (padrão 1:1 imagem, 16:9 vídeo).' },
        count: { type: 'integer', minimum: 1, maximum: 4, description: 'Quantas saídas (padrão 1).' },
        duration: { type: 'string', description: 'Vídeo: duração, ex.: 4s, 6s, 8s.' },
        resolution: { type: 'string', description: 'Vídeo: 720p ou 1080p.' },
        new_project: { type: 'boolean', description: 'Criar um projeto novo no Flow em vez de usar o aberto/mais recente.' },
        wait_seconds: { type: 'integer', description: 'Quanto esperar antes de devolver (padrão 150 imagem, 300 vídeo).' },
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
    name: 'flow_download',
    description: 'Baixa mídias já prontas de um projeto do Flow (sem job): as N mais recentes ou ids específicos. Útil quando a geração terminou fora do conector.',
    inputSchema: { type: 'object', properties: { project: { type: 'string', description: 'id do projeto (padrão: o aberto).' }, latest: { type: 'integer', description: 'Quantas das mais recentes (padrão 1, máx. 20).' }, ids: { type: 'array', items: { type: 'string' } }, kind: { type: 'string', enum: ['image', 'video', 'audio'] } } },
  },
  {
    name: 'flow_options',
    description: 'Lista os modelos e proporções que o compositor do Flow oferece agora (imagem e vídeo) e a configuração atual.',
    inputSchema: { type: 'object', properties: { mode: { type: 'string', enum: ['image', 'video'] } } },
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
  const run = { flow_generate: generate, flow_collect: collect, flow_download: downloadExisting, flow_options: options, flow_status: status, flow_files: files }[name];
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

if (require.main !== module) {
  module.exports = { cdp, evaluate, callFlow, ensureProject, snapshot, download, downloadExisting, options, generate, collect, status, files };
  return;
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

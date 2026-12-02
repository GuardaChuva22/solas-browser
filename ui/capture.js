'use strict';
/* ═══════════════════════════ Solas — captura de tela ═══════════════════════════
 * A tela inteira chega congelada (RGBA cru via solas://localhost/__cap/frame).
 * Modos: quick (PrtSc: recorta e copia) · edit (Shift+PrtSc: editor) · color (Win+C: conta-gotas).
 * Fases do recorte: pick (mira) → edit (área escolhida, anotações).
 * Coordenadas em px CSS da janela; K() converte para pixels reais da imagem.
 */

const settings = { sounds: true, volume: 0.55 };

const CI = {
  select: ICONS.mousePointer,
  pen: ICONS.penLine,
  line: ICONS.slash,
  arrow: ICONS.arrowUpRight,
  rect: ICONS.square,
  marker: ICONS.highlighter,
  text: ICONS.type,
  blur: ICONS.grid,
  undo: ICONS.undo,
  redo: ICONS.redo,
  save: ICONS.download,
  copy: ICONS.copy,
  x: ICONS.x,
};
const TOOLS = [
  ['select', 'Selecionar e mover', 'V'], ['pen', 'Caneta', 'P'], ['line', 'Linha', 'L'], ['arrow', 'Seta', 'A'],
  ['rect', 'Retângulo', 'R'], ['marker', 'Marca-texto', 'M'], ['text', 'Texto', 'T'], ['blur', 'Desfocar', 'B'],
];
const COLORS = [['#ff4d4f', 'Vermelho'], ['#ffb020', 'Âmbar'], ['#2fd27a', 'Verde'], ['#3b82f6', 'Azul'], ['#ffffff', 'Branco'], ['#161616', 'Preto']];
const STROKE = [2, 4, 7];
const FONT = [16, 22, 32];

const shot = $('#shot'), sctx = shot.getContext('2d');
const ink = $('#ink'), ictx = ink.getContext('2d');
const selEl = $('#sel'), sizeEl = $('#size'), bar = $('#bar'), hint = $('#hint');
const crossX = $('#cross-x'), crossY = $('#cross-y');
const tedit = $('#tedit'), ctoast = $('#ctoast');

let S = null; // sessão atual (null = escondido)
const K = () => (S ? S.W / innerWidth : 1);

/* ───────────────────────────── ciclo ───────────────────────────── */

async function start(m) {
  if (m.cfg) Object.assign(settings, { sounds: m.cfg.sounds !== false, volume: m.cfg.volume ?? 0.55 });
  let buf;
  try { buf = await (await fetch('__cap/frame')).arrayBuffer(); } catch { buf = null; }
  if (!buf || buf.byteLength !== m.w * m.h * 4) { send({ t: 'cancel' }); return; }
  shot.width = m.w; shot.height = m.h;
  sctx.putImageData(new ImageData(new Uint8ClampedArray(buf), m.w, m.h), 0, 0);
  ink.width = m.w; ink.height = m.h;
  S = {
    seq: m.seq, W: m.w, H: m.h, save: m.save !== false, mode: m.mode || 'edit', quick: m.mode === 'quick', px: new Uint8Array(buf), fmt: m.fmt || 'hex',
    phase: 'pick', sel: null, items: [], redo: [], tool: 'select', color: 0, size: 1,
    drag: null, mouse: { x: innerWidth / 2, y: innerHeight / 2 }, busy: false,
  };
  body.className = S.mode === 'color' ? 'dark color' : 'dark pick aim';
  dimHole(null);
  if (S.mode === 'color') Drop.init(m);
  drawBar(); drawHint(); paintInk();
  await raf(); await raf();
  send({ t: 'shown', seq: m.seq });
  // a janela aparece com a tela intacta e escurece suavemente
  setTimeout(() => S && S.seq === m.seq && body.classList.add('lit'), 30);
  Sound.init();
}

function reset() {
  S = null;
  shot.width = shot.height = 0; ink.width = ink.height = 0; // devolve a memória do quadro
  tedit.classList.remove('on'); tedit.textContent = '';
  body.className = 'dark idle';
}

function cancel() { if (S) { send({ t: 'cancel' }); reset(); } }

/* ───────────────────────────── geometria ───────────────────────────── */

const norm = (x0, y0, x1, y1) => ({ x: Math.min(x0, x1), y: Math.min(y0, y1), w: Math.abs(x1 - x0), h: Math.abs(y1 - y0) });
const inside = (r, x, y) => r && x >= r.x && y >= r.y && x <= r.x + r.w && y <= r.y + r.h;
function clampSel(r) {
  const x = clamp(r.x, 0, innerWidth - 1), y = clamp(r.y, 0, innerHeight - 1);
  return { x, y, w: clamp(r.w, 1, innerWidth - x), h: clamp(r.h, 1, innerHeight - y) };
}
/* ───────────────────────────── desenho da UI ───────────────────────────── */

/* o buraco claro: quatro faixas escuras em volta de r (sem r, tudo escuro) */
const dimBands = $$('#dim i');
function dimHole(r) {
  const W = innerWidth, H = innerHeight;
  const set = (el, x, y, w, h) => { el.style.cssText = `left:${x}px;top:${y}px;width:${Math.max(0, w)}px;height:${Math.max(0, h)}px`; };
  const [t, b, l, rt] = dimBands;
  if (!r) { set(t, 0, 0, W, H); set(b, 0, 0, 0, 0); set(l, 0, 0, 0, 0); set(rt, 0, 0, 0, 0); return; }
  set(t, 0, 0, W, r.y);
  set(b, 0, r.y + r.h, W, H - r.y - r.h);
  set(l, 0, r.y, r.x, r.h);
  set(rt, r.x + r.w, r.y, W - r.x - r.w, r.h);
}

function showSel(r) {
  body.classList.toggle('has-sel', !!r);
  dimHole(r);
  if (!r) return;
  Object.assign(selEl.style, { left: r.x + 'px', top: r.y + 'px', width: r.w + 'px', height: r.h + 'px' });
  const k = K();
  sizeEl.textContent = `${Math.round(r.w * k)} × ${Math.round(r.h * k)}`;
  sizeEl.classList.toggle('inside', r.y < 30);
}

function placeBar() {
  if (!S || !S.sel) return;
  const r = S.sel, bw = bar.offsetWidth || 560, bh = bar.offsetHeight || 42, m = 10;
  let y = r.y + r.h + m;
  if (y + bh > innerHeight - 8) y = r.y - bh - m;
  if (y < 8) y = r.y + r.h - bh - m;
  const x = clamp(r.x + r.w - bw, 8, innerWidth - bw - 8);
  bar.style.transform = `translate(${Math.round(x)}px, ${Math.round(Math.max(8, y))}px)`;
}

function aim(x, y) {
  crossX.style.transform = `translateY(${y}px)`;
  crossY.style.transform = `translateX(${x}px)`;
  hint.classList.toggle('away', y < 90 && Math.abs(x - innerWidth / 2) < 320);
}

function quick(msg) {
  ctoast.replaceChildren(msg);
  ctoast.classList.add('on');
  clearTimeout(quick._t); quick._t = setTimeout(() => ctoast.classList.remove('on'), 1400);
}

function drawHint() {
  if (S && S.mode === 'color') {
    hint.replaceChildren(
      h('span', null, h('b', null, 'Clique'), ' copia'),
      h('span', null, h('b', null, 'Botão direito'), ' abre o painel'),
      h('span', null, UI.kbd('Roda'), 'zoom'),
      h('span', null, UI.kbd('Setas'), 'ajuste fino'),
      h('span', null, UI.kbd('Esc'), 'sai'));
    return;
  }
  if (S && S.quick) {
    hint.replaceChildren(
      h('span', null, h('b', null, 'Print rápido'), ' · arraste para recortar: copia na hora'),
      h('span', null, UI.kbd('E'), 'editar'),
      h('span', null, UI.kbd('Esc'), 'sai'));
    return;
  }
  hint.replaceChildren(
    h('span', null, h('b', null, 'Arraste'), ' para recortar'),
    h('span', null, UI.kbd('Ctrl+A'), 'tela toda'),
    h('span', null, UI.kbd('Esc'), 'sai'));
}

function drawBar() {
  if (!S) return;
  const tools = TOOLS.map(([id, label, key]) => UI.iconButton(CI[id], { label: `${label} (${key})`, active: S.tool === id, onClick: () => setTool(id) }));
  const colors = COLORS.map(([c, label], i) => UI.swatch(c, { on: S.color === i, label: `${label} (${i + 1})`, onClick: () => { S.color = i; drawBar(); } }));
  const d = [5, 8, 12][S.size];
  const size = UI.iconButton('', { label: 'Espessura ([ e ])', onClick: () => { S.size = (S.size + 1) % 3; drawBar(); } });
  size.classList.add('sz');
  size.replaceChildren(h('span', { style: `width:${d}px;height:${d}px;color:${COLORS[S.color][0]}` }));
  const undo = UI.iconButton(CI.undo, { label: 'Desfazer (Ctrl+Z)', onClick: undoIt });
  const redo = UI.iconButton(CI.redo, { label: 'Refazer (Ctrl+Y)', onClick: redoIt });
  undo.disabled = !S.items.length; redo.disabled = !S.redo.length;
  bar.replaceChildren(
    ...tools, h('span.sep'), ...colors, size, h('span.sep'), undo, redo, h('span.sep'),
    UI.iconButton(CI.save, { label: 'Salvar em Imagens › Solas (Ctrl+S)', onClick: () => finish(false, true) }),
    UI.button('Copiar', { variant: 'primary', icon: CI.copy, title: 'Copiar (Enter ou Ctrl+C)', onClick: () => finish(true, S.save) }),
    UI.iconButton(CI.x, { label: 'Fechar (Esc)', onClick: cancel }));
  placeBar();
}

function setTool(id) {
  commitText();
  S.tool = id; drawBar(); cursorFor(S.mouse.x, S.mouse.y);
}

function cursorFor(x, y) {
  if (!S) return;
  let c = 'crosshair';
  if (S.phase === 'edit') {
    if (S.tool === 'select') c = inside(S.sel, x, y) ? 'move' : 'crosshair';
    else if (S.tool === 'text') c = inside(S.sel, x, y) ? 'text' : 'default';
    else c = inside(S.sel, x, y) ? 'crosshair' : 'default';
  }
  document.documentElement.style.cursor = c;
  body.style.cursor = c;
}

/* ───────────────────────────── anotações ───────────────────────────── */

function drawItems(ctx, k, ox, oy) {
  ctx.setTransform(k, 0, 0, k, -ox * k, -oy * k);
  ctx.lineCap = 'round'; ctx.lineJoin = 'round';
  for (const it of S.items.concat(S.drag && S.drag.item ? [S.drag.item] : [])) drawItem(ctx, it, k);
  ctx.setTransform(1, 0, 0, 1, 0, 0);
}

function drawItem(ctx, it, k) {
  ctx.save();
  ctx.strokeStyle = ctx.fillStyle = it.c;
  ctx.lineWidth = it.w;
  switch (it.t) {
    case 'pen': case 'marker': {
      if (it.t === 'marker') ctx.globalAlpha = 0.38;
      const p = it.pts;
      ctx.beginPath(); ctx.moveTo(p[0], p[1]);
      if (p.length === 2) ctx.lineTo(p[0] + 0.01, p[1]);
      for (let i = 2; i < p.length - 2; i += 2) ctx.quadraticCurveTo(p[i], p[i + 1], (p[i] + p[i + 2]) / 2, (p[i + 1] + p[i + 3]) / 2);
      if (p.length > 2) ctx.lineTo(p[p.length - 2], p[p.length - 1]);
      ctx.stroke(); break;
    }
    case 'line': ctx.beginPath(); ctx.moveTo(it.x1, it.y1); ctx.lineTo(it.x2, it.y2); ctx.stroke(); break;
    case 'arrow': {
      const a = Math.atan2(it.y2 - it.y1, it.x2 - it.x1), len = Math.hypot(it.x2 - it.x1, it.y2 - it.y1);
      const hl = Math.min(len * 0.6, 10 + it.w * 3.2), hw = hl * 0.62;
      const bx = it.x2 - Math.cos(a) * hl * 0.8, by = it.y2 - Math.sin(a) * hl * 0.8;
      ctx.beginPath(); ctx.moveTo(it.x1, it.y1); ctx.lineTo(bx, by); ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(it.x2, it.y2);
      ctx.lineTo(it.x2 - Math.cos(a) * hl + Math.sin(a) * hw, it.y2 - Math.sin(a) * hl - Math.cos(a) * hw);
      ctx.lineTo(it.x2 - Math.cos(a) * hl - Math.sin(a) * hw, it.y2 - Math.sin(a) * hl + Math.cos(a) * hw);
      ctx.closePath(); ctx.fill(); break;
    }
    case 'rect': { const r = norm(it.x1, it.y1, it.x2, it.y2); ctx.beginPath(); ctx.roundRect(r.x, r.y, r.w, r.h, Math.min(4, r.w / 2, r.h / 2)); ctx.stroke(); break; }
    case 'blur': {
      // pixelado: a imagem original reduzida e ampliada sem suavização
      const r = norm(it.x1, it.y1, it.x2, it.y2);
      if (r.w < 2 || r.h < 2) break;
      const block = Math.max(6, Math.round(Math.min(r.w, r.h) * k / 14));
      const tw = Math.max(1, Math.round(r.w * k / block)), th = Math.max(1, Math.round(r.h * k / block));
      const tc = drawItem.tmp || (drawItem.tmp = document.createElement('canvas'));
      tc.width = tw; tc.height = th;
      const tx = tc.getContext('2d');
      tx.imageSmoothingEnabled = true;
      tx.drawImage(shot, r.x * k, r.y * k, r.w * k, r.h * k, 0, 0, tw, th);
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(tc, 0, 0, tw, th, r.x, r.y, r.w, r.h);
      break;
    }
    case 'text': {
      ctx.font = `600 ${it.s}px "Segoe UI Variable Text", "Segoe UI", sans-serif`;
      ctx.textBaseline = 'top';
      ctx.shadowColor = 'rgba(0,0,0,.35)'; ctx.shadowBlur = 2; ctx.shadowOffsetY = 1;
      it.text.split('\n').forEach((ln, i) => ctx.fillText(ln, it.x, it.y + i * it.s * 1.2));
      break;
    }
  }
  ctx.restore();
}

let inkQueued = false;
function paintInk() {
  if (inkQueued) return;
  inkQueued = true;
  requestAnimationFrame(() => {
    inkQueued = false;
    if (!S) return;
    ictx.setTransform(1, 0, 0, 1, 0, 0);
    ictx.clearRect(0, 0, ink.width, ink.height);
    if (!S.sel || (!S.items.length && !(S.drag && S.drag.item))) return;
    const k = K(), r = S.sel;
    ictx.save();
    ictx.beginPath(); ictx.rect(r.x * k, r.y * k, r.w * k, r.h * k); ictx.clip();
    drawItems(ictx, k, 0, 0);
    ictx.restore();
  });
}

function pushItem(it) { S.items.push(it); S.redo = []; drawBar(); paintInk(); }
function undoIt() { commitText(); if (S.items.length) { S.redo.push(S.items.pop()); Sound.play('tick'); drawBar(); paintInk(); } }
function redoIt() { if (S.redo.length) { S.items.push(S.redo.pop()); Sound.play('tick'); drawBar(); paintInk(); } }

/* ── texto ── */
function openText(x, y) {
  const s = FONT[S.size];
  S.text = { x, y, s, c: COLORS[S.color][0] };
  Object.assign(tedit.style, { left: x + 'px', top: y + 'px', fontSize: s + 'px', color: S.text.c });
  tedit.textContent = '';
  tedit.classList.add('on');
  setTimeout(() => tedit.focus(), 0);
}
function commitText() {
  if (!S || !S.text) return;
  const text = tedit.innerText.replace(/\n+$/, '');
  if (text.trim()) pushItem({ t: 'text', x: S.text.x, y: S.text.y, s: S.text.s, c: S.text.c, text });
  S.text = null;
  tedit.classList.remove('on'); tedit.textContent = '';
}
tedit.addEventListener('blur', () => setTimeout(commitText, 0));

/* ───────────────────────────── finalizar ───────────────────────────── */

async function finish(copy, save) {
  if (!S || !S.sel || S.busy) return;
  commitText();
  S.busy = true; body.classList.add('busy');
  const k = K(), r = S.sel;
  const sx = Math.round(r.x * k), sy = Math.round(r.y * k);
  const sw = Math.max(1, Math.min(S.W - sx, Math.round(r.w * k))), sh = Math.max(1, Math.min(S.H - sy, Math.round(r.h * k)));
  const out = document.createElement('canvas');
  out.width = sw; out.height = sh;
  const x = out.getContext('2d');
  x.drawImage(shot, sx, sy, sw, sh, 0, 0, sw, sh);
  x.save(); x.beginPath(); x.rect(0, 0, sw, sh); x.clip();
  drawItems(x, k, sx / k, sy / k);
  x.restore();
  const blob = await new Promise((res) => out.toBlob(res, 'image/png'));
  const png = await new Promise((res) => { const fr = new FileReader(); fr.onload = () => res(String(fr.result).split(',')[1] || ''); fr.readAsDataURL(blob); });
  send({ t: 'done', copy, save, png });
  reset();
}

/* ───────────────────────────── conta-gotas (Win+C) ─────────────────────────────
 * A tela congelada, sem escurecer. A lente acompanha o cursor com a cor exata do pixel.
 * Esquerdo copia no formato padrão; direito abre o painel de cores.
 */
const tip = $('#ptip'), tcv = $('canvas', tip), tctx = tcv.getContext('2d');
const Drop = {
  CELLS: [7, 11, 15, 21, 31],
  zoom: 2,
  queued: false,
  init(m) {
    const k = K();
    S.mouse = { x: (m.cx ?? S.W / 2) / k, y: (m.cy ?? S.H / 2) / k };
    this.draw();
  },
  pt() {
    const k = K();
    return { px: clamp(Math.floor(S.mouse.x * k), 0, S.W - 1), py: clamp(Math.floor(S.mouse.y * k), 0, S.H - 1) };
  },
  rgb() {
    const { px, py } = this.pt(), i = (py * S.W + px) * 4, p = S.px;
    return { r: p[i], g: p[i + 1], b: p[i + 2] };
  },
  draw() {
    if (this.queued) return;
    this.queued = true;
    requestAnimationFrame(() => { this.queued = false; if (S && S.mode === 'color') this.paint(); });
  },
  paint() {
    const { px, py } = this.pt(), n = this.CELLS[this.zoom], half = n >> 1;
    const L = Math.round(136 * devicePixelRatio);
    if (tcv.width !== L) tcv.width = tcv.height = L;
    tctx.imageSmoothingEnabled = false;
    tctx.fillStyle = '#000'; tctx.fillRect(0, 0, L, L);
    tctx.drawImage(shot, px - half, py - half, n, n, 0, 0, L, L);
    const c = L / n;
    if (c >= 7) {
      tctx.strokeStyle = 'rgba(255,255,255,.07)'; tctx.lineWidth = 1;
      tctx.beginPath();
      for (let i = 1; i < n; i++) { const q = Math.round(i * c) + 0.5; tctx.moveTo(q, 0); tctx.lineTo(q, L); tctx.moveTo(0, q); tctx.lineTo(L, q); }
      tctx.stroke();
    }
    // o pixel escolhido: contorno duplo (lê em fundo claro e escuro)
    const o = half * c, lw = Math.max(1, devicePixelRatio);
    tctx.lineWidth = lw * 2; tctx.strokeStyle = 'rgba(0,0,0,.55)'; tctx.strokeRect(o - lw, o - lw, c + lw * 2, c + lw * 2);
    tctx.lineWidth = lw * 1.5; tctx.strokeStyle = '#fff'; tctx.strokeRect(o, o, c, c);

    const rgb = this.rgb(), hex = Color.rgbToHex(rgb);
    tip.style.setProperty('--pc', hex);
    $('.pt-hex', tip).textContent = Color.format(rgb, S.fmt === 'hex' ? 'hex' : S.fmt);
    $('.pt-name', tip).textContent = Color.name(rgb);
    $('.pt-xy', tip).textContent = `${px}, ${py}`;
    // posição: abaixo e à direita do cursor, virando perto das bordas
    const tw = tip.offsetWidth || 168, th = tip.offsetHeight || 200, x = S.mouse.x, y = S.mouse.y;
    let lx = x + 22, ly = y + 24;
    if (lx + tw > innerWidth - 8) lx = x - tw - 22;
    if (ly + th > innerHeight - 8) ly = y - th - 24;
    tip.style.transform = `translate(${Math.round(lx)}px, ${Math.round(ly)}px)`;
    hint.classList.toggle('away', y < 90 && Math.abs(x - innerWidth / 2) < 360);
  },
  move(x, y) { S.mouse = { x, y }; this.draw(); },
  nudge(dx, dy) {
    const k = K();
    S.mouse = { x: clamp(S.mouse.x + dx / k, 0, innerWidth - 1 / k), y: clamp(S.mouse.y + dy / k, 0, innerHeight - 1 / k) };
    this.draw();
  },
  setZoom(d) { const z = clamp(this.zoom + d, 0, this.CELLS.length - 1); if (z !== this.zoom) { this.zoom = z; Sound.play('tick'); this.draw(); } },
  pick(open) {
    if (!S || S.busy) return;
    S.busy = true;
    const rgb = this.rgb(), hex = Color.rgbToHex(rgb);
    send({ t: 'colorPick', hex, text: Color.format(rgb, S.fmt), open });
    reset();
  },
  key(e) {
    const k = e.key;
    const st = e.shiftKey ? 10 : 1;
    if (k === 'Escape') cancel();
    else if (k === 'Enter' || k === ' ') this.pick(e.shiftKey);
    else if (k === 'ArrowLeft') this.nudge(-st, 0);
    else if (k === 'ArrowRight') this.nudge(st, 0);
    else if (k === 'ArrowUp') this.nudge(0, -st);
    else if (k === 'ArrowDown') this.nudge(0, st);
    else if (k === '+' || k === '=') this.setZoom(-1);
    else if (k === '-') this.setZoom(1);
    else return;
    e.preventDefault();
  },
};

/* ───────────────────────────── ponteiro ───────────────────────────── */

// Área escolhida: no print rápido copia e fecha na hora; no editor abre as ferramentas.
function choose(r) {
  Sound.play('tick');
  if (S.quick) {
    S.sel = clampSel(r);
    body.classList.remove('aim', 'dragging');
    showSel(S.sel);
    finish(true, S.save);
    return;
  }
  enterEdit(r);
}

function enterEdit(r) {
  S.sel = clampSel(r);
  S.phase = 'edit';
  body.classList.remove('pick', 'aim', 'dragging');
  body.classList.add('edit');
  showSel(S.sel);
  drawBar(); paintInk(); cursorFor(S.mouse.x, S.mouse.y);
}

addEventListener('pointerdown', (e) => {
  if (!S || S.busy) return;
  if (S.mode === 'color') { if (e.button === 0 || e.button === 2) Drop.pick(e.button === 2); return; }
  if (e.button === 2) return; // o menu de contexto cancela
  if (bar.contains(e.target) || e.target === tedit) return;
  if (e.button !== 0) return;
  const x = e.clientX, y = e.clientY;
  document.documentElement.setPointerCapture?.(e.pointerId);
  if (S.text) { commitText(); if (S.tool === 'text') return; }

  const hd = e.target.closest && e.target.closest('.hd');
  if (S.phase === 'edit' && hd) {
    S.drag = { mode: 'resize', h: hd.dataset.h, o: { ...S.sel } };
    body.classList.add('dragging');
    return;
  }
  if (S.phase === 'edit' && S.tool !== 'select') {
    if (!inside(S.sel, x, y)) return;
    const c = COLORS[S.color][0];
    if (S.tool === 'text') { openText(x, y); return; }
    const w = S.tool === 'marker' ? STROKE[S.size] * 4 + 6 : STROKE[S.size];
    const item = (S.tool === 'pen' || S.tool === 'marker') ? { t: S.tool, c, w, pts: [x, y] } : { t: S.tool, c, w, x1: x, y1: y, x2: x, y2: y };
    S.drag = { mode: 'draw', item };
    body.classList.add('drawing');
    paintInk();
    return;
  }
  if (S.phase === 'edit' && inside(S.sel, x, y)) {
    S.drag = { mode: 'move', x0: x, y0: y, o: { ...S.sel } };
    body.classList.add('dragging');
    return;
  }
  // nova área (no começo ou fora da área atual com a ferramenta de seleção)
  S.drag = { mode: 'new', x0: x, y0: y, moved: false };
});

addEventListener('pointermove', (e) => {
  if (!S || S.busy) return;
  if (S.mode === 'color') { Drop.move(e.clientX, e.clientY); return; }
  const x = e.clientX, y = e.clientY;
  S.mouse = { x, y };
  const d = S.drag;
  if (S.phase === 'pick' || (d && (d.mode === 'new' || d.mode === 'resize'))) aim(x, y);

  if (!d) {
    if (S.phase !== 'pick') cursorFor(x, y);
    return;
  }
  switch (d.mode) {
    case 'new': {
      if (!d.moved && Math.hypot(x - d.x0, y - d.y0) < 4) return;
      if (!d.moved) {
        d.moved = true;
        S.phase = 'pick'; S.sel = null;
        body.classList.remove('edit'); body.classList.add('pick', 'aim', 'dragging');
      }
      showSel(norm(d.x0, d.y0, x, y));
      break;
    }
    case 'move': {
      const o = d.o;
      S.sel = { ...o, x: clamp(o.x + x - d.x0, 0, innerWidth - o.w), y: clamp(o.y + y - d.y0, 0, innerHeight - o.h) };
      showSel(S.sel); paintInk();
      break;
    }
    case 'resize': {
      const o = d.o; let x0 = o.x, y0 = o.y, x1 = o.x + o.w, y1 = o.y + o.h;
      if (d.h.includes('w')) x0 = x; if (d.h.includes('e')) x1 = x;
      if (d.h.includes('n')) y0 = y; if (d.h.includes('s')) y1 = y;
      S.sel = clampSel(norm(x0, y0, x1, y1));
      showSel(S.sel); paintInk();
      break;
    }
    case 'draw': {
      const it = d.item;
      if (it.pts) {
        const n = it.pts.length;
        if (Math.hypot(x - it.pts[n - 2], y - it.pts[n - 1]) > 1.2) it.pts.push(x, y);
      } else {
        let x2 = x, y2 = y;
        if (e.shiftKey) {
          const dx = x - it.x1, dy = y - it.y1;
          if (it.t === 'rect' || it.t === 'blur') { const s = Math.max(Math.abs(dx), Math.abs(dy)); x2 = it.x1 + Math.sign(dx || 1) * s; y2 = it.y1 + Math.sign(dy || 1) * s; }
          else { const a = Math.round(Math.atan2(dy, dx) / (Math.PI / 4)) * (Math.PI / 4), l = Math.hypot(dx, dy); x2 = it.x1 + Math.cos(a) * l; y2 = it.y1 + Math.sin(a) * l; }
        }
        it.x2 = x2; it.y2 = y2;
      }
      paintInk();
      break;
    }
  }
});

addEventListener('pointerup', (e) => {
  if (!S || S.busy || S.mode === 'color') return;
  const d = S.drag; S.drag = null;
  body.classList.remove('dragging', 'drawing');
  if (!d) return;
  const x = e.clientX, y = e.clientY;
  switch (d.mode) {
    case 'new':
      if (d.moved) {
        const r = norm(d.x0, d.y0, x, y);
        if (r.w >= 3 && r.h >= 3) choose(r);
        else { body.classList.remove('edit'); showSel(null); }
      }
      break;
    case 'draw': {
      const it = d.item;
      const tiny = it.pts ? false : Math.hypot(it.x2 - it.x1, it.y2 - it.y1) < 3;
      if (!tiny) pushItem(it); else paintInk();
      break;
    }
    case 'move': case 'resize':
      placeBar(); paintInk();
      break;
  }
  cursorFor(x, y);
});

addEventListener('dblclick', (e) => {
  if (S && S.phase === 'edit' && S.tool === 'select' && inside(S.sel, e.clientX, e.clientY)) finish(true, S.save);
});
addEventListener('contextmenu', (e) => { e.preventDefault(); if (S && S.mode !== 'color') cancel(); });
addEventListener('wheel', (e) => {
  if (S && S.mode === 'color') { Drop.setZoom(e.deltaY < 0 ? 1 : -1); return; }
  if (!S || S.phase !== 'edit' || S.tool === 'select') return;
  S.size = clamp(S.size + (e.deltaY < 0 ? 1 : -1), 0, 2); drawBar();
}, { passive: true });

/* ───────────────────────────── teclado ───────────────────────────── */

addEventListener('keydown', (e) => {
  if (!S || S.busy) return;
  if (S.mode === 'color') { Drop.key(e); return; }
  if (S.text) {
    if (e.key === 'Escape' || (e.key === 'Enter' && !e.shiftKey)) { e.preventDefault(); commitText(); }
    return;
  }
  const k = e.key.toLowerCase(), ctrl = e.ctrlKey || e.metaKey;
  const edit = S.phase === 'edit';
  let done = true;
  if (k === 'escape') cancel();
  else if (ctrl && k === 'c' && edit) finish(true, S.save);
  else if (k === 'enter' && edit) finish(true, S.save);
  else if (ctrl && k === 's' && edit) finish(false, true);
  else if (ctrl && k === 'z' && !e.shiftKey) undoIt();
  else if (ctrl && (k === 'y' || (k === 'z' && e.shiftKey))) redoIt();
  else if (ctrl && k === 'a') choose({ x: 0, y: 0, w: innerWidth, h: innerHeight });
  else if (!ctrl && k === 'e' && !edit && S.quick) { S.quick = false; drawHint(); Sound.play('switch'); quick('Modo edição: escolha a área e anote'); }
  else if (edit && !ctrl && TOOLS.some(([, , key]) => key.toLowerCase() === k)) setTool(TOOLS.find(([, , key]) => key.toLowerCase() === k)[0]);
  else if (edit && !ctrl && k >= '1' && k <= '6') { S.color = +k - 1; drawBar(); }
  else if (edit && k === '[') { S.size = clamp(S.size - 1, 0, 2); drawBar(); }
  else if (edit && k === ']') { S.size = clamp(S.size + 1, 0, 2); drawBar(); }
  else if (edit && S.tool === 'select' && k.startsWith('arrow')) {
    const st = e.shiftKey ? 10 : 1, r = S.sel;
    const dx = k === 'arrowleft' ? -st : k === 'arrowright' ? st : 0, dy = k === 'arrowup' ? -st : k === 'arrowdown' ? st : 0;
    S.sel = { ...r, x: clamp(r.x + dx, 0, innerWidth - r.w), y: clamp(r.y + dy, 0, innerHeight - r.h) };
    showSel(S.sel); placeBar(); paintInk();
  }
  else done = false;
  if (done) e.preventDefault();
});

/* ───────────────────────────── ponte ───────────────────────────── */

window.sub = {
  recv(m) { if (m.t === 'start') start(m); },
  reset,
};
send({ t: 'hello' });

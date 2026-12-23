'use strict';
/* ═══════════════════════════ Solas — núcleo comum ═══════════════════════════
 * Compartilhado por todas as páginas do Solas (moldura, captura, cards):
 * atalhos de DOM, h()/svg(), ponte com o Rust e o kit de sons.
 * Cada página define `settings` (sounds, volume) antes de tocar sons.
 */

const BOOT = window.__SOLAS_BOOT || {};
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const body = document.body;
const send = (o) => { try { window.ipc.postMessage(JSON.stringify(o)); } catch (e) { console.warn(e); } };
const raf = () => new Promise((r) => requestAnimationFrame(() => r()));
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));

function h(tag, props, ...kids) {
  const [t0, ...cls] = tag.split('.');
  let t = t0, id = null;
  if (cls.length && cls[cls.length - 1].includes('#')) { const [c, i] = cls.pop().split('#'); cls.push(c); id = i; }
  else if (t.includes('#')) [t, id] = t.split('#');
  const el = document.createElement(t || 'div');
  if (id) el.id = id;
  if (cls.length) el.className = cls.join(' ');
  if (props) for (const [k, v] of Object.entries(props)) {
    if (v == null || v === false) continue;
    if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else if (k === 'html') el.innerHTML = v;
    else if (k === 'style') el.style.cssText = v;
    else if (k === 'dataset') Object.assign(el.dataset, v);
    else el.setAttribute(k, v === true ? '' : v);
  }
  for (const k of kids.flat()) if (k != null && k !== false) el.append(k.nodeType ? k : document.createTextNode(k));
  return el;
}
const svg = (d, vb = '0 0 24 24') => {
  const s = document.createElement('span');
  const raw = (typeof d === 'string' && typeof ICONS !== 'undefined' && ICONS[d]) ? ICONS[d] : (d || '');
  s.innerHTML = raw.trim().startsWith('<svg') ? raw : `<svg class="ico" viewBox="${vb}" aria-hidden="true">${raw}</svg>`;
  return s.firstElementChild;
};

/* ───────────────────────────── sons ───────────────────────────── */

// Os níveis já são ajustados em tools/render_sounds.py.
const Sound = {
  ctx: null, master: null, bufs: {}, loading: null, last: {}, pending: null,
  GAP: { tick: 95, click: 55, toggle: 65, switch: 65, pop: 75, close: 75,
    open: 100, shut: 100, whoosh: 150, star: 220, unstar: 165, error: 320,
    send: 120, recv: 170, think: 900 },
  init() {
    if (this.ctx) return this.ctx;
    try {
      this.ctx = new AudioContext({ latencyHint: 'interactive' });
      this.master = this.ctx.createGain();
      this.master.connect(this.ctx.destination);
      this.load();
    } catch { this.ctx = null; }
    return this.ctx;
  },
  load() {
    if (this.loading) return this.loading;
    this.loading = Promise.all(Object.keys(this.GAP).map(async (n) => {
      try {
        const r = await fetch(`sounds/${n}.webm`);
        this.bufs[n] = await this.ctx.decodeAudioData(await r.arrayBuffer());
      } catch {}
    }));
    return this.loading;
  },
  play(name) {
    if (!settings.sounds || !settings.volume || !Object.hasOwn(this.GAP, name)) return;
    const c = this.init(); if (!c) return;
    if (c.state === 'suspended') c.resume().catch(() => {});
    const now = performance.now();
    if (now - (this.last[name] ?? -Infinity) < this.GAP[name]) return;

    // Um botão pode também fechar um menu e executar uma ação no mesmo gesto.
    const priority = { tick: 0, think: 0, click: 1, shut: 2, star: 4, error: 5 }[name] ?? 3;
    if (this.pending && this.pending.priority > priority) return;
    if (this.pending) clearTimeout(this.pending.timer);
    const cue = { priority };
    this.pending = cue;
    cue.timer = setTimeout(async () => {
      if (!this.bufs[name]) await this.loading;
      if (this.pending !== cue) return;
      this.pending = null;
      const buffer = this.bufs[name];
      if (!buffer || !settings.sounds || !settings.volume || performance.now() - now > 100) return;
      this.last[name] = now;
      this.master.gain.value = settings.volume;
      const source = c.createBufferSource();
      source.buffer = buffer;
      if (priority < 2) source.playbackRate.value = .98 + Math.random() * .04;
      source.connect(this.master);
      source.start();
    }, priority <= 2 ? 14 : 0);
  },
};

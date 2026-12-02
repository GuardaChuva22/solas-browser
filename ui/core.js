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

// Kit de sons gerado com earshot (ui/sounds/*.webm). Decodificado uma vez, tocado via buffers.
const Sound = {
  ctx: null, master: null, bufs: {}, loading: null, last: {},
  // ganho por som (equaliza a loudness do kit) e intervalo mínimo entre repetições (ms)
  GAIN: { pop: 1.1, close: 1.3, tick: 0.55, click: 1.2, open: 0.8, shut: 0.9, switch: 0.9, star: 0.75, unstar: 1.1, toggle: 1.2, error: 0.65, whoosh: 0.95 },
  GAP: { tick: 45, click: 30 },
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
    this.loading = Promise.all(Object.keys(this.GAIN).map(async (n) => {
      try {
        const r = await fetch(`sounds/${n}.webm`);
        this.bufs[n] = await this.ctx.decodeAudioData(await r.arrayBuffer());
      } catch {}
    }));
    return this.loading;
  },
  play(name) {
    if (!settings.sounds) return;
    const c = this.init(); if (!c) return;
    if (c.state === 'suspended') c.resume();
    const now = performance.now();
    if (now - (this.last[name] || 0) < (this.GAP[name] || 0)) return;
    this.last[name] = now;
    const b = this.bufs[name];
    if (!b) { this.load(); return; }
    this.master.gain.value = settings.volume;
    const s = c.createBufferSource(), g = c.createGain();
    s.buffer = b;
    s.playbackRate.value = 1 + (Math.random() - 0.5) * 0.04; // leve variação: soa vivo, não repetitivo
    g.gain.value = this.GAIN[name] ?? 1;
    s.connect(g).connect(this.master);
    s.start();
  },
};


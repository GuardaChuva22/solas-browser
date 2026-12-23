'use strict';
/* ═══════════════════════════ Solas — painel de cores ═══════════════════════════
 * Abre com a cor do conta-gotas (Win+C, botão direito). Roda HSV, trilhos de matiz,
 * saturação e brilho, variações, contraste, todos os formatos e as cores recentes.
 * O estado vive em HSV (a matiz não se perde no cinza); o resto deriva dele.
 */

const settings = { sounds: true, volume: 0.55 };

const PI_ = {
  drop: ICONS.pipette,
  x: ICONS.x,
  copy: ICONS.copy,
  star: ICONS.star,
  hash: ICONS.hash,
  trash: ICONS.trash,
};

const P = {
  hsv: { h: 0, s: 0, v: 0.5 },
  was: '#808080',
  fmt: 'hex',
  history: [],
  el: {},
};
const rgbNow = () => Color.hsvToRgb(P.hsv);
const hexNow = () => Color.rgbToHex(rgbNow());

/* ───────────────────────────── roda HSV ───────────────────────────── */

const Wheel = {
  size: 196, D: 0, hue: null, sat: null, img: null, v: -1, queued: false,
  build(el) {
    this.cv = h('canvas'); this.ctx = this.cv.getContext('2d');
    this.knob = h('span.wk');
    el.append(this.cv, this.knob);
    el.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      el.setPointerCapture(e.pointerId); el.classList.add('drag'); this.from(e);
      const mv = (ev) => this.from(ev);
      const up = () => { el.classList.remove('drag'); el.removeEventListener('pointermove', mv); el.removeEventListener('pointerup', up); Sound.play('tick'); };
      el.addEventListener('pointermove', mv); el.addEventListener('pointerup', up);
    });
    this.el = el;
  },
  // matiz e saturação de cada pixel calculadas uma vez; o brilho só multiplica
  prep() {
    const D = Math.round(this.size * devicePixelRatio);
    if (D === this.D) return;
    this.D = D; this.cv.width = this.cv.height = D;
    this.hue = new Float32Array(D * D); this.sat = new Float32Array(D * D); this.alpha = new Uint8ClampedArray(D * D);
    const r = D / 2;
    for (let y = 0; y < D; y++) for (let x = 0; x < D; x++) {
      const dx = x + 0.5 - r, dy = y + 0.5 - r, d = Math.hypot(dx, dy), i = y * D + x;
      this.hue[i] = (Math.atan2(dy, dx) * 180 / Math.PI + 360) % 360;
      this.sat[i] = Math.min(1, d / (r - 1));
      this.alpha[i] = clamp((r - d) * 255, 0, 255); // borda suave
    }
    this.img = this.ctx.createImageData(D, D);
    this.v = -1;
  },
  paint() {
    if (this.queued) return;
    this.queued = true;
    requestAnimationFrame(() => {
      this.queued = false;
      this.prep();
      const v = P.hsv.v;
      if (Math.abs(v - this.v) > 1e-4) {
        this.v = v;
        const d = this.img.data, n = this.D * this.D;
        for (let i = 0; i < n; i++) {
          const H = this.hue[i] / 60, S = this.sat[i], o = i * 4;
          const f = (k0) => { const k = (k0 + H) % 6; return (v - v * S * Math.max(0, Math.min(k, 4 - k, 1))) * 255; };
          d[o] = f(5); d[o + 1] = f(3); d[o + 2] = f(1); d[o + 3] = this.alpha[i];
        }
        this.ctx.putImageData(this.img, 0, 0);
      }
      const r = this.size / 2, a = P.hsv.h * Math.PI / 180;
      this.knob.style.transform = `translate(${r + Math.cos(a) * P.hsv.s * (r - 1)}px, ${r + Math.sin(a) * P.hsv.s * (r - 1)}px)`;
    });
  },
  from(e) {
    const b = this.el.getBoundingClientRect(), r = b.width / 2;
    const dx = e.clientX - b.left - r, dy = e.clientY - b.top - r;
    P.hsv.h = (Math.atan2(dy, dx) * 180 / Math.PI + 360) % 360;
    P.hsv.s = Math.min(1, Math.hypot(dx, dy) / (r - 1));
    if (P.hsv.v < 0.04) P.hsv.v = 1; // no preto a roda não mostraria nada
    update();
  },
};

/* ───────────────────────────── montagem ───────────────────────────── */

function build() {
  const E = P.el;
  const head = h('header.pk-h', null,
    h('div.ttl', null, svg(PI_.drop), 'Seletor de cor'),
    h('span.sp'),
    UI.button('Escolher', { icon: PI_.drop, title: 'Pegar uma cor da tela (Win+C)', onClick: () => send({ t: 'pick' }) }),
    UI.iconButton(PI_.x, { label: 'Fechar (Esc)', onClick: close }));
  head.addEventListener('pointerdown', (e) => { if (e.button === 0 && !e.target.closest('button')) send({ t: 'drag' }); });

  E.hist = h('div.hist');

  const wheel = h('div.wheel');
  Wheel.build(wheel);
  E.was = h('button.was', { type: 'button', title: 'Voltar para a cor original', onclick: () => { setHex(P.was); Sound.play('tick'); } }, h('span', null, 'ANTES'));
  E.now = h('button.now', { type: 'button', tabindex: -1 }, h('span', null, 'AGORA'));
  E.name = h('div.cname');
  E.hex = UI.field({ icon: PI_.hash, onEnter: (v) => { if (setHex(v)) Sound.play('tick'); else Sound.play('error'); } });
  E.hex.input.addEventListener('input', () => { const rgb = Color.hexToRgb(E.hex.input.value); if (rgb && E.hex.input.value.replace('#', '').length === 6) setHex(E.hex.input.value, true); });
  E.hex.input.addEventListener('blur', () => { E.hex.input.value = hexNow().slice(1); });
  E.ctrW = h('div'); E.ctrB = h('div');
  const hero = h('div.hero', null, wheel,
    h('div.sum', null, h('div.cmp', null, E.was, E.now), E.name, E.hex, h('div.ctr', null, E.ctrW, E.ctrB)));

  const lab = (txt, val) => h('div.lbl', null, h('span', null, txt), val);
  E.hv = h('span'); E.sv = h('span'); E.vv = h('span');
  E.hue = UI.track({ label: 'Matiz', gradient: 'linear-gradient(90deg,#f00,#ff0 16.6%,#0f0 33.3%,#0ff 50%,#00f 66.6%,#f0f 83.3%,#f00)', onInput: (v) => { P.hsv.h = v * 359.9; update(); } });
  E.sat = UI.track({ label: 'Saturação', onInput: (v) => { P.hsv.s = v; update(); } });
  E.val = UI.track({ label: 'Brilho', onInput: (v) => { P.hsv.v = v; update(); } });
  const tracks = h('div.tracks', null,
    h('div', null, lab('Matiz', E.hv), E.hue),
    h('div', null, lab('Saturação', E.sv), E.sat),
    h('div', null, lab('Brilho', E.vv), E.val));

  E.shades = h('div.shades');
  E.fmts = h('div.fmts');

  $('#pk').replaceChildren(head, h('div.pk-b', null,
    h('div', null, lab('Recentes', h('span')), E.hist),
    hero, tracks,
    h('div', null, lab('Variações', h('span', null, 'clique para usar')), E.shades),
    h('div', null, lab('Copiar como', h('span', null, '★ = formato do clique no Win+C')), E.fmts)));
}

/* ───────────────────────────── atualização ───────────────────────────── */

let lastShadeKey = '';
function update() {
  const E = P.el, rgb = rgbNow(), hex = Color.rgbToHex(rgb), ink = Color.ink(rgb);
  const pk = $('#pk');
  pk.style.setProperty('--pc', hex);
  pk.style.setProperty('--pc-ink', ink);
  Wheel.paint();

  E.now.style.background = hex; E.now.style.color = ink;
  const wr = Color.hexToRgb(P.was) || rgb;
  E.was.style.background = P.was; E.was.style.color = Color.ink(wr);
  E.name.textContent = Color.name(rgb);
  if (document.activeElement !== E.hex.input) { E.hex.input.value = hex.slice(1); E.hex.classList.add('filled'); }

  // contraste com texto branco e preto
  const rate = (c) => c >= 7 ? ['AAA', ''] : c >= 4.5 ? ['AA', ''] : c >= 3 ? ['AA+', ''] : ['Falha', 'bad'];
  for (const [el, txt, col] of [[E.ctrW, '#fff', { r: 255, g: 255, b: 255 }], [E.ctrB, '#111', { r: 17, g: 17, b: 17 }]]) {
    const c = Color.contrast(rgb, col), [r, cls] = rate(c);
    el.style.color = txt;
    el.replaceChildren(h('b', null, 'Aa'), `${c.toFixed(2)}:1`, h('em' + (cls ? '.' + cls : ''), { title: 'WCAG 2 · AA+ = só texto grande' }, r));
  }

  const { h: H, s: S, v: V } = P.hsv;
  const at = (hh, ss, vv) => Color.rgbToHex(Color.hsvToRgb({ h: hh, s: ss, v: vv }));
  E.hue.set(H / 360); E.hue.setKnob(at(H, 1, 1));
  E.sat.set(S); E.sat.setGradient(`linear-gradient(90deg, ${at(H, 0, V)}, ${at(H, 1, V)})`); E.sat.setKnob(hex);
  E.val.set(V); E.val.setGradient(`linear-gradient(90deg, #000, ${at(H, S, 1)})`); E.val.setKnob(hex);
  E.hv.textContent = `${Math.round(H)}°`; E.sv.textContent = `${Math.round(S * 100)}%`; E.vv.textContent = `${Math.round(V * 100)}%`;

  // variações: mesma matiz e saturação (HSL), da mais clara à mais escura
  const hsl = Color.rgbToHsl(rgb);
  const key = `${Math.round(hsl.h)}-${Math.round(hsl.s * 100)}`;
  if (key !== lastShadeKey) {
    lastShadeKey = key;
    E.shades.replaceChildren(...[0.95, 0.88, 0.78, 0.68, 0.58, 0.5, 0.42, 0.34, 0.26, 0.18, 0.1].map((l) => {
      const c = Color.rgbToHex(Color.hslToRgb({ h: hsl.h, s: hsl.s, l }));
      return h('button', { type: 'button', title: c, style: `background:${c}`, 'data-c': c, onclick: () => { setHex(c); Sound.play('tick'); } });
    }));
  }
  $$('button', E.shades).forEach((b) => b.classList.toggle('cur', b.dataset.c === hex));

  drawFormats(rgb);
  $$('.sw-k', E.hist).forEach((b) => b.classList.toggle('on', b.dataset.c === hex));
}

function drawFormats(rgb) {
  const E = P.el;
  if (!E.fmtRows) {
    E.fmtRows = {};
    for (const [id, label] of Color.FORMATS) {
      const v = h('span.v');
      const star = UI.iconButton(PI_.star, { label: 'Usar no clique do Win+C', onClick: (e) => { e.stopPropagation(); setFmt(id); } });
      const copy = UI.iconButton(PI_.copy, { label: `Copiar ${label}`, onClick: (e) => { e.stopPropagation(); copyFmt(id); } });
      const row = h('div.fmt', { title: 'Clique para copiar', onclick: (e) => { if (!e.target.closest('button') && !getSelection().toString()) copyFmt(id); } }, h('span.k', null, label), v, star, copy);
      E.fmtRows[id] = { row, v, star };
      E.fmts.append(row);
    }
  }
  for (const [id] of Color.FORMATS) {
    const r = E.fmtRows[id];
    r.v.textContent = Color.format(rgb, id);
    r.row.classList.toggle('def', P.fmt === id);
    r.star.classList.toggle('on', P.fmt === id);
  }
}

function drawHistory() {
  const E = P.el;
  const items = P.history.map((c) => { const b = UI.swatch(c, { label: c, onClick: () => setHex(c) }); b.dataset.c = c; return b; });
  E.hist.replaceChildren(...[
    ...(items.length ? items : [h('span.none', null, 'As cores que você pegar aparecem aqui.')]),
    h('span.sp'),
    items.length ? UI.iconButton(PI_.trash, { label: 'Limpar recentes', onClick: () => { P.history = []; send({ t: 'clearHistory' }); drawHistory(); } }) : null,
  ].filter(Boolean));
  const hex = hexNow();
  $$('.sw-k', E.hist).forEach((b) => b.classList.toggle('on', b.dataset.c === hex));
}

/* ───────────────────────────── ações ───────────────────────────── */

function setHex(hex, typing = false) {
  const rgb = Color.hexToRgb(hex);
  if (!rgb) return false;
  const hsv = Color.rgbToHsv(rgb);
  // cinza não tem matiz: mantém a atual para a roda não pular
  P.hsv = { h: hsv.s < 1e-3 ? P.hsv.h : hsv.h, s: hsv.s, v: hsv.v };
  update();
  if (!typing) P.el.hex.input.value = Color.rgbToHex(rgb).slice(1);
  return true;
}

function setFmt(id) {
  P.fmt = id;
  send({ t: 'fmt', v: id });
  Sound.play('toggle');
  drawFormats(rgbNow());
}

function copyFmt(id) {
  const rgb = rgbNow(), text = Color.format(rgb, id), r = P.el.fmtRows[id];
  send({ t: 'copy', text, hex: Color.rgbToHex(rgb) });
  Sound.play('pop');
  r.row.classList.add('copied');
  clearTimeout(r.t); r.t = setTimeout(() => r.row.classList.remove('copied'), 1100);
}

function close() { Sound.play('shut'); send({ t: 'close' }); }

function measure(show) {
  const pk = $('#pk');
  send({ t: 'size', w: pk.offsetWidth, h: pk.offsetHeight, show });
}

addEventListener('keydown', (e) => {
  const ctrl = e.ctrlKey || e.metaKey;
  if (e.key === 'Escape') { e.preventDefault(); close(); }
  else if (ctrl && e.key.toLowerCase() === 'c' && !getSelection().toString() && document.activeElement !== P.el.hex.input) { e.preventDefault(); copyFmt(P.fmt); }
  else if (ctrl && e.key.toLowerCase() === 'z') { e.preventDefault(); setHex(P.was); }
});

/* ───────────────────────────── ponte ───────────────────────────── */

window.sub = {
  recv(m) {
    if (m.t === 'history') { P.history = m.history || []; drawHistory(); measure(false); return; }
    if (m.t !== 'show') return;
    if (m.cfg) {
      Object.assign(settings, { sounds: m.cfg.sounds !== false, volume: m.cfg.volume ?? 0.55 });
      const dark = m.cfg.dark !== false;
      document.documentElement.className = dark ? 'dark' : 'light';
      body.className = dark ? 'dark' : 'light';
    }
    if (m.fmt) P.fmt = m.fmt;
    P.history = m.history || P.history;
    drawHistory();
    if (m.hex) { P.was = m.hex.toUpperCase(); setHex(m.hex); }
    else update();
    requestAnimationFrame(() => measure(true));
    Sound.init();
  },
  reset() {},
};

build();
setHex('#808080');
new ResizeObserver(() => measure(false)).observe($('#pk'));
send({ t: 'hello' });

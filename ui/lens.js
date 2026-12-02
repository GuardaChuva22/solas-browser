'use strict';
/* ═══════════════════════════ Solas — lente do conta-gotas (Win+C) ═══════════════════════════
 * O Rust lê os 31×31 pixels em volta do cursor, ao vivo, e manda aqui:
 *   {t:'start', fmt, cfg} · {t:'frame', n, px: base64 RGB} · {t:'zoom', d} · {t:'pick', open}
 * A lente mostra o pixel ampliado e responde {t:'colorPick', hex, text, open}.
 */

const settings = { sounds: true, volume: 0.55 };
const lens = $('#lens'), cv = $('canvas', lens), ctx = cv.getContext('2d');
const src = document.createElement('canvas'), sctx = src.getContext('2d');
const CELLS = [7, 11, 15, 21, 31];
let zoom = 2, fmt = 'hex', N = 31, px = null, first = true, queued = false, lastSize = '';

function center() {
  if (!px) return { r: 0, g: 0, b: 0 };
  const i = ((N >> 1) * N + (N >> 1)) * 3;
  return { r: px[i], g: px[i + 1], b: px[i + 2] };
}

function draw() {
  if (queued) return;
  queued = true;
  requestAnimationFrame(() => { queued = false; paint(); });
}

function paint() {
  if (!px) return;
  // os pixels viram uma imagem N×N; a lente amplia o centro sem suavizar
  if (src.width !== N) { src.width = src.height = N; }
  const img = sctx.createImageData(N, N);
  for (let i = 0, j = 0; i < N * N; i++, j += 3) {
    img.data[i * 4] = px[j]; img.data[i * 4 + 1] = px[j + 1]; img.data[i * 4 + 2] = px[j + 2]; img.data[i * 4 + 3] = 255;
  }
  sctx.putImageData(img, 0, 0);
  const n = CELLS[zoom], half = n >> 1, off = (N >> 1) - half;
  const L = Math.round(156 * devicePixelRatio);
  if (cv.width !== L) cv.width = cv.height = L;
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(src, off, off, n, n, 0, 0, L, L);
  const c = L / n;
  if (c >= 7) {
    ctx.strokeStyle = 'rgba(255,255,255,.07)'; ctx.lineWidth = 1;
    ctx.beginPath();
    for (let i = 1; i < n; i++) { const q = Math.round(i * c) + 0.5; ctx.moveTo(q, 0); ctx.lineTo(q, L); ctx.moveTo(0, q); ctx.lineTo(L, q); }
    ctx.stroke();
  }
  // o pixel escolhido: contorno duplo (lê em fundo claro e escuro)
  const o = half * c, lw = Math.max(1, devicePixelRatio);
  ctx.lineWidth = lw * 2; ctx.strokeStyle = 'rgba(0,0,0,.55)'; ctx.strokeRect(o - lw, o - lw, c + lw * 2, c + lw * 2);
  ctx.lineWidth = lw * 1.5; ctx.strokeStyle = '#fff'; ctx.strokeRect(o, o, c, c);

  const rgb = center(), hex = Color.rgbToHex(rgb);
  lens.style.setProperty('--pc', hex);
  $('.ln-hex', lens).textContent = Color.format(rgb, fmt);
  $('.ln-name', lens).textContent = Color.name(rgb);
  if (first) {
    first = false;
    // só aparece depois de pintado: nada de piscar
    requestAnimationFrame(() => {
      const k = `${lens.offsetWidth}x${lens.offsetHeight}`;
      lastSize = k;
      send({ t: 'size', w: lens.offsetWidth, h: lens.offsetHeight });
    });
  }
}

function decode(b64) {
  const s = atob(b64), a = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) a[i] = s.charCodeAt(i);
  return a;
}

function applyCfg(c) {
  if (!c) return;
  Object.assign(settings, { sounds: c.sounds !== false, volume: c.volume ?? 0.55 });
}

window.sub = {
  recv(m) {
    if (m.t === 'start') {
      applyCfg(m.cfg);
      fmt = m.fmt || 'hex';
      first = true; px = null;
    } else if (m.t === 'frame') {
      N = m.n || 31; px = decode(m.px); draw();
    } else if (m.t === 'zoom') {
      // roda para cima = mais perto (menos células)
      const z = clamp(zoom - m.d, 0, CELLS.length - 1);
      if (z !== zoom) { zoom = z; Sound.init(); Sound.play('tick'); draw(); }
    } else if (m.t === 'pick') {
      const rgb = center(), hex = Color.rgbToHex(rgb);
      send({ t: 'colorPick', hex, text: Color.format(rgb, fmt), open: !!m.open });
    }
  },
  reset() { px = null; first = true; },
};
send({ t: 'hello' });

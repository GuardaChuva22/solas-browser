'use strict';
/* ═══════════════════════════ Solas — cor ═══════════════════════════
 * Conversões, formatos de cópia, nomes em português e contraste (WCAG).
 * rgb = { r, g, b } em 0–255 · hsv/hsl com h em 0–360 e o resto em 0–1.
 */

const Color = {
  /* ── básico ── */
  hexToRgb(hex) {
    let s = String(hex || '').trim().replace(/^#/, '');
    if (/^[0-9a-f]{3}$/i.test(s)) s = s.split('').map((c) => c + c).join('');
    if (!/^[0-9a-f]{6}$/i.test(s)) return null;
    const n = parseInt(s, 16);
    return { r: (n >> 16) & 255, g: (n >> 8) & 255, b: n & 255 };
  },
  rgbToHex({ r, g, b }) {
    return '#' + [r, g, b].map((v) => Math.round(clamp(v, 0, 255)).toString(16).padStart(2, '0')).join('').toUpperCase();
  },
  rgbToHsv({ r, g, b }) {
    r /= 255; g /= 255; b /= 255;
    const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
    let h = 0;
    if (d) h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return { h: (h * 60 + 360) % 360, s: mx ? d / mx : 0, v: mx };
  },
  hsvToRgb({ h, s, v }) {
    const f = (n) => { const k = (n + h / 60) % 6; return v - v * s * Math.max(0, Math.min(k, 4 - k, 1)); };
    return { r: f(5) * 255, g: f(3) * 255, b: f(1) * 255 };
  },
  rgbToHsl({ r, g, b }) {
    r /= 255; g /= 255; b /= 255;
    const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn, l = (mx + mn) / 2;
    const s = d ? d / (1 - Math.abs(2 * l - 1)) : 0;
    const { h } = this.rgbToHsv({ r: r * 255, g: g * 255, b: b * 255 });
    return { h, s, l };
  },
  hslToRgb({ h, s, l }) {
    const a = s * Math.min(l, 1 - l);
    const f = (n) => { const k = (n + h / 30) % 12; return l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1)); };
    return { r: f(0) * 255, g: f(8) * 255, b: f(4) * 255 };
  },
  rgbToCmyk({ r, g, b }) {
    r /= 255; g /= 255; b /= 255;
    const k = 1 - Math.max(r, g, b);
    if (k >= 1) return { c: 0, m: 0, y: 0, k: 1 };
    return { c: (1 - r - k) / (1 - k), m: (1 - g - k) / (1 - k), y: (1 - b - k) / (1 - k), k };
  },
  /* OKLab (Björn Ottosson): perceptual, usado no nome e no OKLCH */
  rgbToOklab({ r, g, b }) {
    const lin = (c) => { c /= 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; };
    const R = lin(r), G = lin(g), B = lin(b);
    const l = Math.cbrt(0.4122214708 * R + 0.5363325363 * G + 0.0514459929 * B);
    const m = Math.cbrt(0.2119034982 * R + 0.6806995451 * G + 0.1073969566 * B);
    const s = Math.cbrt(0.0883024619 * R + 0.2817188376 * G + 0.6299787005 * B);
    return {
      L: 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
      a: 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
      b: 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    };
  },
  rgbToOklch(rgb) {
    const { L, a, b } = this.rgbToOklab(rgb);
    const C = Math.hypot(a, b);
    return { L, C, h: C < 1e-4 ? 0 : (Math.atan2(b, a) * 180 / Math.PI + 360) % 360 };
  },

  /* ── formatos de cópia ── */
  FORMATS: [
    ['hex', 'HEX'], ['rgb', 'RGB'], ['hsl', 'HSL'], ['hsv', 'HSV'], ['cmyk', 'CMYK'], ['oklch', 'OKLCH'],
  ],
  format(rgb, id) {
    const R = (v, d = 0) => +v.toFixed(d);
    const P = (v) => `${Math.round(v * 100)}%`;
    switch (id) {
      case 'rgb': return `rgb(${Math.round(rgb.r)}, ${Math.round(rgb.g)}, ${Math.round(rgb.b)})`;
      case 'hsl': { const c = this.rgbToHsl(rgb); return `hsl(${Math.round(c.h)}, ${P(c.s)}, ${P(c.l)})`; }
      case 'hsv': { const c = this.rgbToHsv(rgb); return `hsv(${Math.round(c.h)}, ${P(c.s)}, ${P(c.v)})`; }
      case 'cmyk': { const c = this.rgbToCmyk(rgb); return `cmyk(${P(c.c)}, ${P(c.m)}, ${P(c.y)}, ${P(c.k)})`; }
      case 'oklch': { const c = this.rgbToOklch(rgb); return `oklch(${R(c.L * 100, 1)}% ${R(c.C, 3)} ${R(c.h, 1)})`; }
      default: return this.rgbToHex(rgb);
    }
  },

  /* ── nomes ── */
  NAMES: [
    ['Preto', '#000000'], ['Branco', '#FFFFFF'], ['Cinza', '#808080'], ['Cinza-claro', '#C8C8C8'], ['Cinza-escuro', '#4A4A4A'],
    ['Grafite', '#2A2A2A'], ['Prata', '#B8B8B8'], ['Gelo', '#EEF1F4'], ['Vermelho', '#E53935'], ['Vermelho-escuro', '#8B1A1A'],
    ['Vinho', '#5E1224'], ['Bordô', '#7A1B2E'], ['Carmim', '#B0122F'], ['Rosa', '#F48FB1'], ['Rosa-claro', '#FBD3DF'],
    ['Rosa-choque', '#FF1F8F'], ['Salmão', '#FA8072'], ['Coral', '#FF7F50'], ['Laranja', '#FF8C00'], ['Laranja-queimado', '#CC5500'],
    ['Pêssego', '#FFCBA4'], ['Âmbar', '#FFBF00'], ['Amarelo', '#FFE135'], ['Amarelo-claro', '#FFF3A3'], ['Mostarda', '#C9A227'],
    ['Dourado', '#D4AF37'], ['Bege', '#E8D8B5'], ['Creme', '#FFF6D9'], ['Areia', '#D2B48C'], ['Marrom', '#7B4B2A'],
    ['Caramelo', '#B5733A'], ['Chocolate', '#4E2A1E'], ['Café', '#3B2418'], ['Oliva', '#7A7A1E'], ['Verde-limão', '#A4D63A'],
    ['Verde', '#2E9E44'], ['Verde-claro', '#90E0A0'], ['Verde-escuro', '#0B4F2C'], ['Verde-musgo', '#4A5D23'], ['Menta', '#A8F0C6'],
    ['Verde-água', '#3FE0C5'], ['Turquesa', '#1CC7B8'], ['Petróleo', '#0F5560'], ['Ciano', '#00BCD4'], ['Azul-claro', '#8FD3F4'],
    ['Azul-céu', '#4FA8E8'], ['Azul', '#1E66F5'], ['Azul-royal', '#3A5BD9'], ['Azul-marinho', '#0B1F4D'], ['Azul-escuro', '#122A6B'],
    ['Índigo', '#3F3D99'], ['Violeta', '#8F5CF7'], ['Roxo', '#6A1B9A'], ['Lilás', '#C8A2E8'], ['Lavanda', '#E4DDFA'],
    ['Magenta', '#D81B85'], ['Fúcsia', '#F020D0'], ['Ameixa', '#5B2245'],
  ],
  name(rgb) {
    if (!this._names) this._names = this.NAMES.map(([n, h]) => [n, this.rgbToOklab(this.hexToRgb(h))]);
    const p = this.rgbToOklab(rgb);
    let best = '', bd = Infinity;
    for (const [n, q] of this._names) {
      // a luminosidade pesa um pouco menos: o tom decide o nome
      const d = ((p.L - q.L) * 0.8) ** 2 + (p.a - q.a) ** 2 + (p.b - q.b) ** 2;
      if (d < bd) { bd = d; best = n; }
    }
    return best;
  },

  /* ── contraste (WCAG 2) ── */
  luminance({ r, g, b }) {
    const f = (c) => { c /= 255; return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; };
    return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
  },
  contrast(a, b) {
    const x = this.luminance(a), y = this.luminance(b);
    return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
  },
  /* texto legível por cima da cor */
  ink(rgb) { return this.contrast(rgb, { r: 255, g: 255, b: 255 }) >= this.contrast(rgb, { r: 0, g: 0, b: 0 }) ? '#fff' : '#111'; },
};

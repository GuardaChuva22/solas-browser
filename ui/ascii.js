/* ═══════════════════════════ Solas — campo ASCII da home ═══════════════════════════
 *
 * Fundo animado em caracteres: um campo de ondas que flui suave, acende em volta do
 * cursor e solta uma onda de choque no clique.
 *
 * Roda inteiro na GPU (WebGL): um único triângulo de tela cheia; o fragment shader
 * calcula o campo por célula e recorta o glifo de um atlas. Custo de CPU ~zero por
 * quadro, rodando sempre na taxa nativa do monitor sem limitadores artificiais.
 * Pausa o loop rAF fora da home (ou com janela oculta) sem destruir o contexto WebGL.
 */

const Ascii = {
  CHARS: '.·:-=+*#%@',   // do mais leve ao mais denso (o vazio é "nada")
  CELL_W: 8, CELL_H: 11, // px CSS por célula
  FONT: 8.5,             // px CSS
  RIPPLE_SPEED: 1500,    // px/s
  RIPPLE_LIFE: 0.85,     // s
  home: null, canvas: null, gl: null, u: {}, tex: null, atlasKey: '', color: null, ro: null,
  dpr: 1, w: 0, h: 0,
  mouse: { x: 0, y: 0, on: false },
  waves: [], t0: performance.now(), running: false, rafId: 0, hookedHome: false,

  createCanvas() {
    if (this.ro) { this.ro.disconnect(); this.ro = null; }
    const c = h('canvas.ascii', { 'aria-hidden': 'true' });
    c.addEventListener('webglcontextlost', (e) => {
      e.preventDefault();
      this.pause();
      this.gl = null;
      this.tex = null;
      this.atlasKey = '';
    });
    c.addEventListener('webglcontextrestored', () => {
      this.initGL();
      this.resize();
      this.kick();
    });
    this.ro = new ResizeObserver(() => {
      this.resize();
      if (this.visible()) {
        if (settings.reduceMotion) this.render(performance.now());
        else this.kick();
      }
    });
    this.ro.observe(c);
    this.canvas = c;
    this.w = 0;
    this.h = 0;
    this.initGL();
    return c;
  },

  mount(home) {
    this.home = home;
    if (!this.hookedHome) {
      this.hookedHome = true;
      const pos = (e) => {
        if (!this.canvas) return [0, 0];
        const r = this.canvas.getBoundingClientRect();
        return [e.clientX - r.left, e.clientY - r.top];
      };
      home.addEventListener('pointermove', (e) => {
        [this.mouse.x, this.mouse.y] = pos(e);
        this.mouse.on = true;
        if (settings.reduceMotion) this.render(performance.now());
        else this.kick();
      });
      home.addEventListener('pointerleave', () => {
        this.mouse.on = false;
        if (settings.reduceMotion) this.render(performance.now());
      });
      home.addEventListener('pointerdown', (e) => {
        if (e.button !== 0 || e.target.closest('button, .h-search, input, a')) return;
        const [x, y] = pos(e);
        this.waves.push({ x, y, t: performance.now() });
        if (this.waves.length > 4) this.waves.shift();
        this.kick();
      });
      document.addEventListener('visibilitychange', () => {
        if (document.hidden) this.pause();
        else this.kick();
      });
    }
    // Se o canvas anterior perdeu o contexto WebGL (ex.: reset de driver GPU), troca por um novo limpo.
    if (!this.canvas || (this.gl && this.gl.isContextLost())) {
      this.gl = null;
      this.tex = null;
      this.atlasKey = '';
      this.createCanvas();
    } else if (!this.gl) {
      this.initGL();
    }
    return this.canvas;
  },

  initGL() {
    if (!this.canvas) return;
    const gl = this.canvas.getContext('webgl', {
      alpha: true,
      premultipliedAlpha: true,
      antialias: false,
      depth: false,
      stencil: false,
      powerPreference: 'default',
    });
    if (!gl || gl.isContextLost()) {
      this.gl = null;
      return;
    }
    const vs = 'attribute vec2 p; void main(){ gl_Position = vec4(p, 0.0, 1.0); }';
    const fs = `
precision highp float;
uniform vec2 uRes;        // px do dispositivo
uniform float uDpr;
uniform vec2 uCell;       // px CSS
uniform float uTime;
uniform vec3 uMouse;      // x, y (px CSS), ligado
uniform vec4 uWaves[4];   // x, y, idade (s), ativa
uniform vec2 uCenter;
uniform vec3 uColor;
uniform sampler2D uAtlas;
uniform float uN;
uniform float uSpeed;
uniform float uLife;
void main() {
  vec2 css = vec2(gl_FragCoord.x, uRes.y - gl_FragCoord.y) / uDpr;
  vec2 cell = floor(css / uCell);
  vec2 p = cell * uCell + uCell * 0.5;
  vec2 uv = fract(css / uCell);
  float t = uTime;
  float u = p.x / 14.0, w = p.y / 17.5;
  float v = sin(u * 0.11 + t * 0.6) + sin(w * 0.17 - t * 0.45)
          + sin((u + w) * 0.07 + t * 0.35) + sin(length(vec2(u, w) - uCenter) * 0.16 - t * 0.9);
  v = (v + 4.0) / 8.0;
  v = v * v * 0.75;
  if (uMouse.z > 0.5) {
    vec2 d = p - uMouse.xy;
    float d2 = dot(d, d), R2 = 170.0 * 170.0;
    if (d2 < R2) { float k = 1.0 - d2 / R2; v += k * k * 0.6 + sin(sqrt(d2) * 0.11 - t * 6.0) * k * 0.14; }
  }
  for (int i = 0; i < 4; i++) {
    vec4 wv = uWaves[i];
    if (wv.w > 0.5) {
      float band = abs(length(p - wv.xy) - wv.z * uSpeed);
      if (band < 42.0) v += (1.0 - band / 42.0) * (1.0 - wv.z / uLife) * 0.75;
    }
  }
  if (v < 0.07) { gl_FragColor = vec4(0.0); return; }
  v = min(v, 1.0);
  float ci = min(uN - 1.0, floor(v * uN));
  float g = texture2D(uAtlas, vec2((ci + uv.x) / uN, uv.y)).a;
  float level = min(1.0, floor(v * 6.0) / 5.0);
  float a = g * (0.03 + level * 0.34);
  gl_FragColor = vec4(uColor * a, a);
}`;
    const sh = (type, src) => {
      const s = gl.createShader(type);
      if (!s) return null;
      gl.shaderSource(s, src);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
        console.warn('ascii shader', gl.getShaderInfoLog(s));
        return null;
      }
      return s;
    };
    const vsh = sh(gl.VERTEX_SHADER, vs);
    const fsh = sh(gl.FRAGMENT_SHADER, fs);
    if (!vsh || !fsh) { this.gl = null; return; }
    const prog = gl.createProgram();
    if (!prog) { this.gl = null; return; }
    gl.attachShader(prog, vsh);
    gl.attachShader(prog, fsh);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      console.warn('ascii link', gl.getProgramInfoLog(prog));
      this.gl = null;
      return;
    }
    gl.useProgram(prog);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(prog, 'p');
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
    for (const n of ['uRes', 'uDpr', 'uCell', 'uTime', 'uMouse', 'uWaves', 'uCenter', 'uColor', 'uAtlas', 'uN', 'uSpeed', 'uLife']) {
      this.u[n] = gl.getUniformLocation(prog, n);
    }
    this.tex = gl.createTexture();
    this.atlasKey = '';
    this.gl = gl;
  },

  pause() {
    this.running = false;
    if (this.rafId) {
      cancelAnimationFrame(this.rafId);
      this.rafId = 0;
    }
    this.waves = [];
  },

  // Mantido por compatibilidade com chamadas antigas: pausa sem destruir o contexto WebGL.
  release() {
    this.pause();
  },

  enabled() { return settings.asciiBg !== false; },
  visible() {
    return !!this.gl
      && !this.gl.isContextLost()
      && this.enabled()
      && !document.hidden
      && !!this.canvas?.isConnected
      && body.classList.contains('home')
      && this.shown; // medido pelo ResizeObserver: ler o tamanho aqui recalcularia o estilo da página a cada quadro
  },

  resize() {
    const c = this.canvas; if (!c) return;
    const w = c.offsetWidth, hh = c.offsetHeight; this.shown = w > 0 && hh > 0; if (!this.shown) return;
    const dpr = Math.min(devicePixelRatio || 1, 2);
    const pw = Math.round(w * dpr), ph = Math.round(hh * dpr);
    if (dpr !== this.dpr) this.atlasKey = '';
    this.dpr = dpr; this.w = w; this.h = hh;
    if (c.width !== pw || c.height !== ph) {
      c.width = pw;
      c.height = ph;
    }
  },

  textColor() {
    const x = document.createElement('canvas').getContext('2d');
    x.fillStyle = getComputedStyle(document.documentElement).getPropertyValue('--text').trim() || '#fff';
    x.fillRect(0, 0, 1, 1);
    const d = x.getImageData(0, 0, 1, 1).data;
    return [d[0] / 255, d[1] / 255, d[2] / 255];
  },

  // atlas: os glifos lado a lado, em branco; a cor vem do uniform
  buildAtlas() {
    const key = this.dpr + '|' + this.FONT;
    if (this.atlasKey === key) return;
    this.atlasKey = key;
    const cw = Math.round(this.CELL_W * this.dpr), ch = Math.round(this.CELL_H * this.dpr);
    const a = document.createElement('canvas');
    a.width = cw * this.CHARS.length; a.height = ch;
    const x = a.getContext('2d');
    x.font = `${this.FONT * this.dpr}px "Cascadia Mono", "Cascadia Code", Consolas, monospace`;
    x.textAlign = 'center'; x.textBaseline = 'middle'; x.fillStyle = '#fff';
    [...this.CHARS].forEach((c, i) => x.fillText(c, i * cw + cw / 2, ch / 2 + 0.5));
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, a);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  },

  ensureContext() {
    if (!this.canvas?.isConnected) return false;
    if (this.gl && !this.gl.isContextLost()) return true;
    // Se o canvas atual ficou com contexto perdido, substitui por um elemento novo na DOM.
    const old = this.canvas;
    const fresh = this.createCanvas();
    if (old && old.parentNode) old.replaceWith(fresh);
    return !!(this.gl && !this.gl.isContextLost());
  },

  kick() {
    if (!this.enabled() || !this.canvas?.isConnected || !body.classList.contains('home') || document.hidden) return;
    if (!this.ensureContext()) return;
    this.resize();
    if (!this.visible()) return;
    if (settings.reduceMotion) {
      this.pause();
      this.render(performance.now());
      return;
    }
    if (this.running) return;
    this.running = true;
    // Desenha imediatamente para evitar qualquer frame em branco ao abrir nova aba
    this.render(performance.now());
    this.rafId = requestAnimationFrame((t) => this.frame(t));
  },

  frame(now) {
    this.rafId = 0;
    if (!this.visible() || settings.reduceMotion) {
      this.running = false;
      return;
    }
    // Limite próprio (~60 qps; ~30 atrás de um painel): a 180 Hz o fundo sozinho atrasava o resto da interface.
    if (now - (this.lastDraw || 0) >= (typeof Overlay !== 'undefined' && Overlay.on ? 30 : 14)) {
      this.lastDraw = now;
      this.render(now);
    }
    this.rafId = requestAnimationFrame((t) => this.frame(t));
  },

  render(now) {
    const gl = this.gl;
    if (!gl || gl.isContextLost()) return;
    if (!this.w || !this.h) this.resize();
    if (!this.w || !this.h) return;
    this.buildAtlas();
    if (!this.color) this.color = this.textColor();
    const t = settings.reduceMotion ? 0 : (now - this.t0) / 1000;
    const u = this.u;
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.uniform2f(u.uRes, this.canvas.width, this.canvas.height);
    gl.uniform1f(u.uDpr, this.dpr);
    gl.uniform2f(u.uCell, this.CELL_W, this.CELL_H);
    gl.uniform1f(u.uTime, t);
    gl.uniform3f(u.uMouse, this.mouse.x, this.mouse.y, this.mouse.on ? 1 : 0);
    this.waves = this.waves.filter((w) => (now - w.t) / 1000 < this.RIPPLE_LIFE);
    const wv = new Float32Array(16);
    this.waves.forEach((w, i) => wv.set([w.x, w.y, (now - w.t) / 1000, 1], i * 4));
    gl.uniform4fv(u.uWaves, wv);
    gl.uniform2f(u.uCenter, this.w * 0.7 / 14, this.h * 0.2 / 17.5);
    gl.uniform3fv(u.uColor, this.color);
    gl.uniform1f(u.uN, this.CHARS.length);
    gl.uniform1f(u.uSpeed, this.RIPPLE_SPEED);
    gl.uniform1f(u.uLife, this.RIPPLE_LIFE);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.uniform1i(u.uAtlas, 0);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  },
};

// Volume por aba: o WebView2 só tem mudo, então o ganho é aplicado dentro da página.
// O site continua lendo e gravando o próprio volume; o da aba multiplica por cima.
(() => {
  if (window.__solasVol || !window.HTMLMediaElement) return;
  const MP = HTMLMediaElement.prototype;
  const desc = Object.getOwnPropertyDescriptor(MP, 'volume');
  if (!desc || !desc.configurable) return;
  const get = (el) => Reflect.apply(desc.get, el, []);
  const set = (el, v) => Reflect.apply(desc.set, el, [v]);
  let vol = 1;
  const factor = () => Math.max(vol, 1e-5); // nunca 0: o site ainda precisa receber `volumechange`
  const state = new WeakMap(); // elemento → { want: volume que o site pediu, wired: passa pelo WebAudio }
  const refs = new Set();
  const gains = new Set(); // WeakRef(AudioContext)
  const gainOf = new WeakMap();

  const track = (el) => {
    let s = state.get(el);
    if (!s) {
      s = { want: get(el), wired: false };
      state.set(el, s);
      refs.add(new WeakRef(el));
      if (vol !== 1) apply(el, s);
    }
    return s;
  };
  const target = (s) => (s.wired ? s.want : s.want * factor());
  const apply = (el, s) => { const v = target(s); if (Math.abs(get(el) - v) > 1e-9) set(el, v); };

  Object.defineProperty(MP, 'volume', {
    ...desc,
    get: new Proxy(desc.get, { apply(f, el, a) { const s = state.get(el); return s ? s.want : Reflect.apply(f, el, a); } }),
    set: new Proxy(desc.set, {
      apply(f, el, a) {
        const v = Number(a[0]);
        if (!(el instanceof HTMLMediaElement) || !(v >= 0 && v <= 1)) return Reflect.apply(f, el, a);
        const s = track(el);
        s.want = v;
        Reflect.apply(f, el, [target(s)]);
      },
    }),
  });
  MP.play = new Proxy(MP.play, { apply(f, el, a) { if (el instanceof HTMLMediaElement) track(el); return Reflect.apply(f, el, a); } });

  const seen = (e) => { if (e.target instanceof HTMLMediaElement) track(e.target); };
  for (const n of ['loadstart', 'play', 'playing']) window.addEventListener(n, seen, true);
  // Controles nativos do <video> mudam o volume sem passar pelo setter.
  window.addEventListener('volumechange', (e) => {
    const el = e.target;
    if (!(el instanceof HTMLMediaElement)) return;
    const s = track(el), now = get(el);
    if (Math.abs(now - target(s)) < 1e-6) return;
    s.want = s.wired ? now : Math.min(1, now / factor());
    apply(el, s);
  }, true);

  // WebAudio: um ganho entre a página e a saída de cada contexto.
  if (window.AudioContext && window.AudioNode) {
    const AP = AudioNode.prototype;
    const connect = AP.connect, disconnect = AP.disconnect;
    const out = (dest, make) => {
      if (!(dest instanceof AudioDestinationNode) || !(dest.context instanceof AudioContext)) return dest;
      let g = gainOf.get(dest.context);
      if (!g && make) {
        g = new GainNode(dest.context, { gain: vol });
        Reflect.apply(connect, g, [dest]);
        gainOf.set(dest.context, g);
        gains.add(new WeakRef(dest.context));
      }
      return g || dest;
    };
    AP.connect = new Proxy(connect, {
      apply(f, node, a) {
        const to = out(a[0], true);
        if (to === a[0]) return Reflect.apply(f, node, a);
        Reflect.apply(f, node, [to, ...a.slice(1)]);
        return a[0];
      },
    });
    AP.disconnect = new Proxy(disconnect, { apply: (f, node, a) => Reflect.apply(f, node, a.length ? [out(a[0], false), ...a.slice(1)] : a) });
    // Elemento ligado ao WebAudio já passa pelo ganho: não aplica duas vezes.
    const wire = (el) => { if (el instanceof HTMLMediaElement) { const s = track(el); s.wired = true; apply(el, s); } };
    AudioContext.prototype.createMediaElementSource = new Proxy(AudioContext.prototype.createMediaElementSource, {
      apply(f, ctx, a) { const n = Reflect.apply(f, ctx, a); wire(a[0]); return n; },
    });
    window.MediaElementAudioSourceNode = new Proxy(window.MediaElementAudioSourceNode, {
      construct(f, a, t) { const n = Reflect.construct(f, a, t); wire(a[1]?.mediaElement); return n; },
    });
  }

  const setVol = (v) => {
    v = Math.min(1, Math.max(0, Number(v)));
    if (!Number.isFinite(v)) return;
    if (v !== vol) {
      vol = v;
      for (const r of refs) { const el = r.deref(); if (el) apply(el, state.get(el)); else refs.delete(r); }
      for (const r of gains) {
        const c = r.deref();
        if (!c || c.state === 'closed') gains.delete(r); else gainOf.get(c).gain.value = v;
      }
    }
    for (let i = 0; i < window.length; i++) try { window[i].postMessage({ __solasVol: v }, '*'); } catch {}
  };
  Object.defineProperty(window, '__solasVol', { value: setVol });
  if (window.parent !== window) window.addEventListener('message', (e) => {
    if (e.source !== window.parent || typeof e.data?.__solasVol !== 'number') return;
    e.stopImmediatePropagation();
    setVol(e.data.__solasVol);
  }, true);
})();

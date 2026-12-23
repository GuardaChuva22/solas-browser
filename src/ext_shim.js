/* Solas — ajuste das extensões ao WebView2. Roda antes do código da extensão, no fundo e no popup.
 * Lá cada aba do Solas é uma "janela" própria e todas dizem estar ativas; então "a aba ativa desta
 * janela" passa a ser a última que ficou visível. O painel lateral, que o motor não tem, abre em aba. */
(() => {
  const C = globalThis.chrome;
  if (!C || !C.tabs || !C.tabs.query || globalThis.__solasShim) return;
  globalThis.__solasShim = 1;
  const inner = (t) => /^https?:\/\/solas\.localhost\//.test(t.url || t.pendingUrl || '');
  // O próprio popup também é uma "aba" para o motor: nunca conta como a aba ativa.
  const mf = C.runtime.getManifest();
  const pop = ((mf.action || mf.browser_action || {}).default_popup || '').replace(/^\//, '').split(/[?#]/)[0];
  const isPop = (t) => !!t.url && [pop, 'solas-click.html'].some((p) => p && t.url.split(/[?#]/)[0] === C.runtime.getURL(p));
  const query = C.tabs.query.bind(C.tabs);
  const run = async (q) => {
    // Para o motor toda janela é do tipo "popup": sem tirar o filtro, "normal" não acharia nenhuma aba.
    const { windowType, ...rq } = q || {};
    if (windowType && windowType !== 'normal') return [];
    q = rq;
    const here = q.active && (q.currentWindow || q.lastFocusedWindow || q.windowId === -2);
    if (!here) return (await query(q)).filter((t) => !inner(t));
    const { currentWindow, lastFocusedWindow, windowId, ...rest } = q;
    const all = (await query(rest)).filter((t) => !inner(t) && !isPop(t));
    all.sort((a, b) => (b.lastAccessed || 0) - (a.lastAccessed || 0));
    return all.slice(0, 1);
  };
  const set = (o, k, v) => { try { o[k] = v; if (o[k] !== v) Object.defineProperty(o, k, { value: v, configurable: true, writable: true }); } catch { /* somente leitura: fica o original */ } };
  set(C.tabs, 'query', (q, cb) => { const p = run(q); if (typeof cb === 'function') { p.then(cb, () => cb([])); return undefined; } return p; });

  // Mesmo motivo: as janelas se apresentam como "normal" e a em foco é a da aba ativa.
  if (C.windows) {
    const norm = (w) => (w && w.type === 'popup' ? { ...w, type: 'normal' } : w);
    const opt = (o) => { const { windowTypes, ...r } = o || {}; return r; };
    const wrap = (k, f) => { if (C.windows[k]) set(C.windows, k, (o, cb) => { if (typeof o === 'function') { cb = o; o = {}; } const p = f(o); if (typeof cb === 'function') { p.then(cb, () => cb()); return undefined; } return p; }); };
    const all = C.windows.getAll.bind(C.windows), get = C.windows.get.bind(C.windows), last = C.windows.getLastFocused.bind(C.windows);
    const front = async (o) => { const [t] = await run({ active: true, currentWindow: true }); return norm(t ? await get(t.windowId, opt(o)) : await last(opt(o))); };
    wrap('getAll', async (o) => (await all(opt(o))).map(norm));
    wrap('getLastFocused', front);
    wrap('getCurrent', front);
  }

  const panel = (mf.side_panel || {}).default_path;
  const openPanel = async () => { if (panel) await C.tabs.create({ url: C.runtime.getURL(panel) }); };
  if (C.sidePanel) set(C.sidePanel, 'open', (o, cb) => { const p = openPanel(); if (typeof cb === 'function') p.then(() => cb()); return p; });

  // Botão da barra sem popup: a página solas-click.html avisa e repetimos o clique para a extensão.
  if (typeof document === 'object') return;
  const act = C.action || C.browserAction;
  if (!act || !act.onClicked) return;
  const fns = new Set();
  const add = act.onClicked.addListener.bind(act.onClicked);
  set(act.onClicked, 'addListener', (f) => { fns.add(f); add(f); });
  C.runtime.onMessage.addListener((m, s) => {
    if (m !== 'solas:click' || s.id !== C.runtime.id) return;
    run({ active: true, currentWindow: true }).then(([t]) => { for (const f of fns) f(t || { id: -1 }); });
  });
})();

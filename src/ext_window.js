/* Solas — a "janela" que a extensão abre vira uma aba daqui: quem manda no tamanho e na posição é o
 * Solas. Sem isto, `chrome.windows.update({ width })` espremia a aba (o popout do Bitwarden).
 * Roda no fundo, no popup e nas páginas da extensão abertas em aba. */
(() => {
  const C = globalThis.chrome;
  if (globalThis.location?.protocol !== 'chrome-extension:' || !C?.windows?.update || globalThis.__solasWin) return;
  globalThis.__solasWin = 1;
  const set = (k, v) => { try { C.windows[k] = v; if (C.windows[k] !== v) Object.defineProperty(C.windows, k, { value: v, configurable: true, writable: true }); } catch { /* somente leitura: fica o original */ } };
  const update = C.windows.update.bind(C.windows), create = C.windows.create.bind(C.windows);
  set('update', (id, o, ...cb) => { const { left, top, width, height, state, ...r } = o || {}; return update(id, r, ...cb); });
  // Posição calculada a partir de uma janela minimizada cai fora da tela, e o motor recusa a criação.
  set('create', (o, ...cb) => { if (typeof o === 'function') return create(o); const { left, top, ...r } = o || {}; return create(r, ...cb); });
})();

/* Solas — endereços nas páginas (frame principal de toda aba).
 *  → {solasAddr:1,t:'q'}         foco num campo de um formulário de endereço
 *  → {solasAddr:1,t:'pick',id}   o dono clicou num endereço
 *  ← {solasAddr:'list',items} · {solasAddr:'fill',v}
 * Só preenche campos visíveis e vazios. Sem innerHTML nem <style> (CSP/Trusted Types). */
(() => {
  if (window.top !== window || !window.chrome || !chrome.webview || window.__solasAddr) return;
  window.__solasAddr = 1;
  const post = (m) => { try { chrome.webview.postMessage(Object.assign({ solasAddr: 1 }, m)); } catch { /* aba fechando */ } };
  const vis = (e) => !e.disabled && !e.readOnly && e.offsetWidth > 20 && e.offsetHeight > 8
    && (!e.checkVisibility || e.checkVisibility({ opacityProperty: true, visibilityProperty: true }));

  // autocomplete do HTML → campo nosso; sem ele, o nome do campo decide.
  const AUTO = {
    name: 'name', 'given-name': 'first', 'family-name': 'last', email: 'email', tel: 'phone', 'tel-national': 'phone', organization: 'company',
    'street-address': 'street', 'address-line1': 'street', 'address-level3': 'district', 'address-level2': 'city', 'address-level1': 'state',
    'postal-code': 'zip', country: 'country', 'country-name': 'country',
  };
  const NAMES = [
    ['zip', /\bcep\b|postal|zip/], ['district', /bairro|district|neighbo/], ['city', /cidade|city|municipio/], ['state', /\buf\b|estado|\bstate|province/],
    ['street', /endere[cç]o|logradouro|\brua\b|street|address/], ['email', /e-?mail/], ['phone', /telefone|celular|phone|\btel\b/], ['name', /nome completo|full.?name/],
  ];
  const kind = (e) => {
    if (!(e instanceof HTMLInputElement && /^(text|email|tel|search|)$/.test(e.getAttribute('type') || '')) && !(e instanceof HTMLSelectElement) && !(e instanceof HTMLTextAreaElement)) return '';
    const ac = (e.autocomplete || '').toLowerCase().split(/\s+/).pop();
    if (AUTO[ac]) return AUTO[ac];
    if (/^(cc-|one-time|username|current-|new-)/.test(ac)) return '';
    const n = `${e.name} ${e.id} ${e.placeholder || ''} ${e.getAttribute('aria-label') || ''}`.replace(/([a-z])([A-Z])/g, '$1 $2').replace(/[_\-.[\]]+/g, ' ').toLowerCase();
    if (/busca|search|numero|complemento|line ?2/.test(n)) return '';
    return (NAMES.find(([, re]) => re.test(n)) || [''])[0];
  };
  const fields = (el) => [...(el.form || document).querySelectorAll('input,select,textarea')].filter(vis).map((e) => [e, kind(e)]).filter((x) => x[1]);
  // É formulário de endereço? Precisa de rua/CEP/cidade e mais um campo: login e newsletter ficam de fora.
  const isAddress = (list) => list.length > 1 && list.some(([, k]) => k === 'street' || k === 'zip' || k === 'city');

  let host = null, target = null;
  const close = () => { if (host) { host.remove(); host = null; } };
  const box = (css, text) => { const d = document.createElement('div'); d.style.cssText = css; if (text) d.textContent = text; return d; };
  const show = (items) => {
    close();
    if (!target || !target.isConnected || document.activeElement !== target) return;
    const r = target.getBoundingClientRect();
    host = box(`all:initial;position:fixed;z-index:2147483647;left:${Math.max(4, Math.min(r.left, innerWidth - 330))}px;top:${r.bottom + 6}px`);
    const list = box('min-width:240px;max-width:320px;padding:5px;background:#1c1c1c;color:#f2f2f2;border-radius:12px;box-shadow:0 14px 40px -8px rgba(0,0,0,.55),inset 0 0 0 1px rgba(255,255,255,.14);font:13px/1.35 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif');
    list.append(box('padding:6px 9px;font-size:11px;color:#a8a8a8', 'Preencher com o Solas'));
    for (const it of items) {
      const row = box('padding:7px 9px;border-radius:8px;cursor:pointer');
      row.append(box('font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap', it.name || it.label));
      if (it.name) row.append(box('font-size:12px;color:#b3b3b3;overflow:hidden;text-overflow:ellipsis;white-space:nowrap', it.label));
      row.addEventListener('mouseenter', () => { row.style.background = '#303030'; });
      row.addEventListener('mouseleave', () => { row.style.background = ''; });
      row.addEventListener('mousedown', (e) => { e.preventDefault(); if (e.isTrusted) { post({ t: 'pick', id: it.id }); close(); } });
      list.append(row);
    }
    host.attachShadow({ mode: 'closed' }).append(list);
    document.documentElement.append(host);
  };

  const set = (el, v) => {
    if (el instanceof HTMLSelectElement) {
      const low = String(v).toLowerCase();
      const o = [...el.options].find((x) => x.value.toLowerCase() === low || x.text.trim().toLowerCase() === low);
      if (!o) return;
      el.value = o.value;
    } else {
      const proto = el instanceof HTMLTextAreaElement ? HTMLTextAreaElement : HTMLInputElement;
      Object.getOwnPropertyDescriptor(proto.prototype, 'value').set.call(el, v);
    }
    el.dispatchEvent(new Event('input', { bubbles: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
  };
  const fill = (a) => {
    if (!target || !target.isConnected) return;
    const [first, ...rest] = (a.name || '').split(' ');
    const v = { ...a, first, last: rest.join(' ') };
    for (const [el, k] of fields(target)) {
      if (!v[k] || (el !== target && !(el instanceof HTMLSelectElement) && el.value)) continue;
      set(el, el instanceof HTMLTextAreaElement ? v[k] : String(v[k]).replace(/\s*\n\s*/g, ', '));
    }
  };

  document.addEventListener('focusin', (e) => {
    const el = e.target;
    if (!(el instanceof HTMLElement) || el instanceof HTMLSelectElement || !kind(el) || !isAddress(fields(el))) { close(); return; }
    target = el;
    post({ t: 'q' });
  }, true);
  document.addEventListener('focusout', () => setTimeout(close, 150), true);
  document.addEventListener('input', (e) => { if (e.isTrusted) close(); }, true);
  addEventListener('scroll', close, true);
  chrome.webview.addEventListener('message', (e) => {
    const m = e.data;
    if (m && m.solasAddr === 'list') show(m.items || []);
    else if (m && m.solasAddr === 'fill') fill(m.v || {});
  });
})();

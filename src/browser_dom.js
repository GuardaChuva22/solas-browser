// Evaluated in the isolated main-frame world. Parameters arrive as JSON.
(function solasPage(p) {
  'use strict';
  const SECRET_RE = /bearer\s+[A-Za-z0-9._~+/=-]{12,}|(?:sk-[A-Za-z0-9]{16,}|ghp_[A-Za-z0-9]{16,}|AKIA[0-9A-Z]{16}|eyJ[A-Za-z0-9_-]{12,}\.[A-Za-z0-9_-]{12,})/i;
  const redact = s => SECRET_RE.test(s) ? '[oculto]' : s;
  const clean = (v, n = 180) => redact(String(v || '').replace(/\s+/g, ' ').trim()).slice(0, n);

  const safeHref = raw => {
    try {
      const u = new URL(raw, location.href);
      if (!/^https?:$/.test(u.protocol)) return '';
      u.username = '';
      u.password = '';
      for (const k of Array.from(u.searchParams.keys())) {
        if (/^(token|access_token|id_token|api_key|apikey|key|secret|password|passwd|auth|session|sig|signature|code)$/i.test(k)) {
          u.searchParams.set(k, '[oculto]');
        }
      }
      return u.href.slice(0, 260);
    } catch {
      return '';
    }
  };

  const visible = el => {
    if (!el?.isConnected || el.closest?.('[hidden],[inert],[aria-hidden="true"],#__solas_agent_host')) return false;
    const rect = el.getBoundingClientRect();
    const css = getComputedStyle(el);
    return rect.width > 1 && rect.height > 1 && css.visibility !== 'hidden' && css.display !== 'none' && css.opacity !== '0';
  };

  const sensitive = el => !!el?.closest?.('input[type=password],[autocomplete*="password" i],[autocomplete*="cc-" i],[autocomplete*="one-time-code" i]');

  const label = el => {
    const ids = el.getAttribute?.('aria-labelledby')?.split(/\s+/).slice(0, 8);
    const byId = ids?.map(id => document.getElementById(id)?.innerText).filter(Boolean).join(' ');
    return clean(
      byId ||
      el.getAttribute?.('aria-label') ||
      el.labels?.[0]?.innerText ||
      el.alt ||
      el.placeholder ||
      el.title ||
      (el.tagName !== 'SELECT' && !el.isContentEditable && (el.innerText || el.value)) ||
      el.getAttribute?.('name') ||
      ''
    );
  };

  const role = el => clean(el.getAttribute?.('role') || ({
    BUTTON: 'button', A: 'link', TEXTAREA: 'textbox', SELECT: 'combobox',
    INPUT: ({ checkbox: 'checkbox', radio: 'radio', button: 'button', submit: 'button', reset: 'button', range: 'slider', search: 'searchbox', number: 'spinbutton' })[el.type] || 'textbox',
    SUMMARY: 'button', H1: 'heading', H2: 'heading', H3: 'heading', H4: 'heading', OPTION: 'option',
  })[el.tagName] || el.localName, 48);

  const failure = error => ({ error });
  const text = () => (document.body?.innerText || '').slice(0, 500000);
  const query = sel => {
    try { return document.querySelectorAll(sel); } catch { return null; }
  };

  // Traverse Document + open Shadow DOMs to find interactive elements reliably on modern web apps.
  const INTERACTIVE_SEL = 'a[href],button,input,textarea,select,summary,h1,h2,h3,h4,[role=button],[role=link],[role=textbox],[role=searchbox],[role=combobox],[role=listbox],[role=option],[role=checkbox],[role=radio],[role=switch],[role=tab],[role=menuitem],[contenteditable=true],[contenteditable=""],[onclick],[tabindex]:not([tabindex="-1"])';

  function collectInteractive(root, out, seen) {
    if (!root || out.length > 1500) return;
    let nodes;
    try { nodes = root.querySelectorAll(INTERACTIVE_SEL); } catch { return; }
    for (const el of nodes) {
      if (seen.has(el)) continue;
      seen.add(el);
      out.push(el);
      if (out.length > 1500) return;
    }
    let all;
    try { all = root.querySelectorAll('*'); } catch { return; }
    for (const el of all) {
      if (el.shadowRoot && el.id !== '__solas_agent_host') {
        collectInteractive(el.shadowRoot, out, seen);
        if (out.length > 1500) return;
      }
    }
  }

  function buildObserve(elementOffset, textOffset, includeText) {
    const refs = globalThis.__solasRefs = new Map();
    const candidates = [];
    collectInteractive(document, candidates, new Set());
    const elements = [];
    let truncated = false;
    let index = 0;
    const startIdx = elementOffset || 0;
    for (const el of candidates) {
      if (!visible(el) || sensitive(el)) continue;
      if (index++ < startIdx) continue;
      if (elements.length >= 160) { truncated = true; break; }
      const r = el.getBoundingClientRect();
      const ref = 'e' + (startIdx + elements.length);
      const name = label(el);
      refs.set(ref, { el, name });
      const item = {
        ref,
        role: role(el),
        name,
        tag: el.localName,
        bounds: [r.x, r.y, r.width, r.height].map(Math.round),
      };
      if (el.matches?.(':disabled,[aria-disabled=true]')) item.disabled = true;
      if (el.matches?.('input[type=checkbox],input[type=radio]')) item.checked = el.checked;
      for (const k of ['checked', 'selected', 'expanded', 'pressed']) {
        if (el.hasAttribute?.('aria-' + k)) item[k] = clean(el.getAttribute('aria-' + k), 12);
      }
      if (el.tagName === 'A' && el.href) {
        const h = safeHref(el.href);
        if (h) item.href = h;
      }
      if ((el.tagName === 'INPUT' || el.tagName === 'TEXTAREA') && !['checkbox', 'radio', 'button', 'submit', 'file', 'hidden'].includes(el.type) && el.value) {
        item.value = clean(el.value, 140);
      }
      if (el.tagName === 'SELECT') {
        item.value = clean(el.value, 64);
        item.options = Array.from(el.options).slice(0, 25).map(o => [clean(o.value, 64), clean(o.label, 64), o.selected]);
      }
      elements.push(item);
    }
    const res = {
      ready: document.readyState,
      url: location.href,
      title: document.title || '',
      viewport: [innerWidth, innerHeight],
      scroll: [Math.round(scrollX), Math.round(scrollY)],
      scrollHeight: document.documentElement?.scrollHeight || 0,
      elements,
      nextElement: truncated ? startIdx + elements.length : null,
      frames: document.querySelectorAll('iframe').length,
    };
    if (includeText) {
      const body = text().split('\n').map(redact).join('\n');
      const off = textOffset || 0;
      res.text = body.slice(off, off + 14000);
      res.next = body.length > off + 14000 ? off + 14000 : null;
    }
    return res;
  }

  if (p.action === 'wait') {
    const nodes = p.selector && query(p.selector);
    if (nodes === null) return failure('Seletor CSS inválido.');
    return {
      pending: document.readyState === 'loading' ||
        (!!nodes && !Array.prototype.some.call(nodes, visible)) ||
        (!!p.text && !text().includes(p.text)) ||
        (!!p.url && !location.href.includes(p.url)),
    };
  }

  if (p.action === 'observe') {
    return buildObserve(p.elementOffset || 0, p.offset || 0, true);
  }

  if (p.action === 'observe_marks') {
    return buildObserve(p.elementOffset || 0, 0, false);
  }

  if (p.action === 'extract') {
    const desc = clean(document.querySelector('meta[name="description"]')?.content || '', 300);
    const headings = Array.from(document.querySelectorAll('h1,h2,h3')).filter(visible).slice(0, 40)
      .map(h => ({ level: h.tagName.toLowerCase(), text: clean(h.innerText, 160) })).filter(h => h.text);
    const links = [];
    const seenHref = new Set();
    for (const a of document.querySelectorAll('a[href]')) {
      if (!visible(a)) continue;
      const href = safeHref(a.href);
      const txt = label(a);
      if (!href || !txt || seenHref.has(href)) continue;
      seenHref.add(href);
      links.push({ text: txt, href });
      if (links.length >= 60) break;
    }
    const images = Array.from(document.querySelectorAll('img[src]')).filter(visible).slice(0, 30)
      .map(im => ({ alt: clean(im.alt || im.title, 120), src: safeHref(im.currentSrc || im.src), size: [Math.round(im.getBoundingClientRect().width), Math.round(im.getBoundingClientRect().height)] }))
      .filter(im => im.src);
    const tables = Array.from(document.querySelectorAll('table')).filter(visible).slice(0, 5).map(tb =>
      Array.from(tb.querySelectorAll('tr')).slice(0, 25).map(tr =>
        Array.from(tr.querySelectorAll('th,td')).slice(0, 12).map(td => clean(td.innerText, 120))
      )
    );
    return { title: document.title || '', url: location.href, description: desc, headings, links, images, tables };
  }

  if (p.action === 'scroll' && !p.ref && !p.selector) {
    const dy = p.dy ?? 600;
    const dx = p.dx ?? 0;
    window.scrollBy({ top: dy, left: dx, behavior: 'smooth' });
    return { scroll: [Math.round(scrollX), Math.round(scrollY)], scrollHeight: document.documentElement?.scrollHeight || 0, x: Math.round(innerWidth / 2), y: Math.round(innerHeight / 2) };
  }

  // Helper to resolve target element by ref or CSS selector
  function resolveEl(refKey, sel) {
    if (refKey) {
      const saved = globalThis.__solasRefs?.get(refKey);
      if (!saved?.el || !saved.el.isConnected) return { err: `Elemento ${refKey} não está mais na página. Refaça observe ou screenshot(annotate:true).` };
      return { el: saved.el, name: saved.name || label(saved.el) };
    }
    if (sel) {
      const nodes = query(sel);
      if (nodes === null) return { err: 'Seletor CSS inválido.' };
      if (nodes.length === 0) return { err: 'Nenhum elemento encontrado para o seletor.' };
      const vis = Array.from(nodes).filter(visible);
      if (vis.length === 0) return { err: 'Elemento oculto ou fora da tela.' };
      if (vis.length > 1) return { err: `Seletor ambíguo (${vis.length} elementos visíveis). Use ref de observe ou um seletor mais específico.` };
      return { el: vis[0], name: label(vis[0]) };
    }
    return { err: 'Informe ref, selector ou coordenadas (x, y).' };
  }

  // Resolve coordinates + bounds for real CDP mouse/keyboard actions
  if (p.action === 'resolve') {
    const target = resolveEl(p.ref, p.selector);
    if (target.err) return failure(target.err);
    const el = target.el;
    if (sensitive(el) || (el.control && sensitive(el.control))) return failure('Campo protegido (senha/cartão/código).');
    if (el.matches?.(':disabled,[aria-disabled=true]')) return failure('Controle desativado.');
    el.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' });
    const box = el.getBoundingClientRect();
    if (box.width < 1 || box.height < 1) return failure('Elemento sem dimensões visíveis.');
    // On IA tabs, convert target="_blank" links to _self so clicking stays in the controlled tab cleanly.
    if (p.keepSameTab) {
      const link = el.closest?.('a[href]');
      if (link && link.target && link.target !== '_self') {
        link.target = '_self';
      }
    }
    const x = Math.round(Math.max(2, Math.min(innerWidth - 2, (Math.max(box.left, 0) + Math.min(box.right, innerWidth)) / 2)));
    const y = Math.round(Math.max(2, Math.min(innerHeight - 2, (Math.max(box.top, 0) + Math.min(box.bottom, innerHeight)) / 2)));
    const res = {
      x, y,
      bounds: [box.left, box.top, box.width, box.height].map(Math.round),
      name: target.name || el.localName,
      tag: el.localName,
      editable: !!(el.isContentEditable || el.matches?.('input:not([type=button]):not([type=submit]):not([type=checkbox]):not([type=radio]):not([type=file]),textarea')),
    };
    if (p.toRef || p.toSelector) {
      const dest = resolveEl(p.toRef, p.toSelector);
      if (dest.err) return failure('Destino: ' + dest.err);
      dest.el.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' });
      const db = dest.el.getBoundingClientRect();
      res.toX = Math.round(Math.max(2, Math.min(innerWidth - 2, (Math.max(db.left, 0) + Math.min(db.right, innerWidth)) / 2)));
      res.toY = Math.round(Math.max(2, Math.min(innerHeight - 2, (Math.max(db.top, 0) + Math.min(db.bottom, innerHeight)) / 2)));
      res.toName = dest.name || dest.el.localName;
    }
    return res;
  }

  // Fallback native DOM fill (used after CDP click/clear if element is a standard input/textarea or if CDP insertText didn't update value)
  if (p.action === 'set_value') {
    const target = resolveEl(p.ref, p.selector);
    if (target.err) return failure(target.err);
    const el = target.el;
    if (sensitive(el) || el.readOnly || el.matches?.(':disabled,[aria-disabled=true]')) return failure('Campo protegido ou somente leitura.');
    el.focus({ preventScroll: true });
    if (el.isContentEditable) {
      el.textContent = p.value ?? '';
    } else if (el.matches?.('textarea,input')) {
      const proto = el instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
      Object.getOwnPropertyDescriptor(proto, 'value')?.set?.call(el, p.value ?? '');
    } else {
      return failure('Elemento não é um campo editável.');
    }
    el.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
    return { ok: true, value: clean(el.value ?? el.textContent ?? '', 120) };
  }

  if (p.action === 'select') {
    const target = resolveEl(p.ref, p.selector);
    if (target.err) return failure(target.err);
    const el = target.el;
    if (!(el instanceof HTMLSelectElement)) return failure('Elemento não é um <select>.');
    if (el.disabled) return failure('Controle desativado.');
    const want = String(p.value ?? '');
    const opt = Array.from(el.options).find(o => !o.disabled && (o.value === want || o.label === want || o.text.trim() === want));
    if (!opt) return failure(`Opção "${want}" não encontrada.`);
    el.value = opt.value;
    el.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
    const box = el.getBoundingClientRect();
    return { dispatched: 'select', selected: opt.value, label: opt.label, bounds: [box.left, box.top, box.width, box.height].map(Math.round), x: Math.round(box.left + box.width / 2), y: Math.round(box.top + box.height / 2) };
  }

  if (p.action === 'scroll') {
    const target = resolveEl(p.ref, p.selector);
    if (target.err) return failure(target.err);
    const el = target.el;
    el.scrollBy({ top: p.dy ?? 600, left: p.dx ?? 0, behavior: 'smooth' });
    const box = el.getBoundingClientRect();
    return { top: Math.round(el.scrollTop), left: Math.round(el.scrollLeft), x: Math.round(box.left + box.width / 2), y: Math.round(box.top + box.height / 2) };
  }

  if (p.action === 'focus_el') {
    const target = resolveEl(p.ref, p.selector);
    if (target.err) return failure(target.err);
    const el = target.el;
    if (sensitive(el)) return failure('Campo protegido.');
    el.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' });
    el.focus({ preventScroll: true });
    const box = el.getBoundingClientRect();
    return { ok: true, name: target.name, bounds: [box.left, box.top, box.width, box.height].map(Math.round), x: Math.round(box.left + box.width / 2), y: Math.round(box.top + box.height / 2) };
  }

  // Legacy click fallback if ever invoked directly in isolated smoke test
  if (p.action === 'click') {
    const target = resolveEl(p.ref, p.selector);
    if (target.err) return failure(target.err);
    const el = target.el;
    if (sensitive(el) || el.matches?.(':disabled,[aria-disabled=true]')) return failure('Controle protegido ou desativado.');
    el.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'instant' });
    if (typeof el.click !== 'function') return failure('Elemento sem suporte a clique.');
    el.click();
    return { dispatched: 'click' };
  }

  if (p.action === 'fill') {
    const target = resolveEl(p.ref, p.selector);
    if (target.err) return failure(target.err);
    const el = target.el;
    if (sensitive(el) || el.readOnly || el.matches?.(':disabled,[aria-disabled=true]')) return failure('Campo protegido ou somente leitura.');
    if (el.isContentEditable) el.textContent = p.value ?? '';
    else if (el.matches?.('textarea,input')) {
      const proto = el instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
      Object.getOwnPropertyDescriptor(proto, 'value')?.set?.call(el, p.value ?? '');
    } else return failure('Escolha um campo de texto editável.');
    el.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    el.dispatchEvent(new Event('change', { bubbles: true }));
    return { dispatched: 'fill' };
  }

  return failure('Ação inválida.');
})

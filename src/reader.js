(function (mode, cfg) {
  'use strict';
  const TAG = 'solas-reader';
  const open = document.querySelector(TAG);
  const clean = (s) => (s || '').replace(/\s+/g, ' ').trim();
  const len = (e) => clean(e.textContent).length;
  const seen = (e) => (e.checkVisibility ? e.checkVisibility({ checkVisibilityCSS: true }) : e.offsetParent !== null);

  if (mode === 'close') { open?.solasClose?.(); return false; }
  if (mode === 'check') {
    if (location.pathname === '/' || open) return !!open;
    let n = 0, total = 0;
    for (const p of document.querySelectorAll('p')) {
      const l = len(p);
      if (l < 120 || p.closest('nav,aside,footer,form,header') || !seen(p)) continue;
      n++; total += l;
      if (n >= 4 && total > 1400) return true;
    }
    return false;
  }
  if (open) { open.solasClose?.(); return 'closed'; }

  /* ── extração ── */
  const BAD = /comment|share|social|related|recommend|promo|newsletter|subscribe|sidebar|breadcrumb|cookie|banner|advert|\bads?\b|sponsor|paywall|popup|modal|toolbar|pagination|widget/i;
  const GOOD = /article|post|content|entry|body|text|story|materia|noticia|main/i;
  const DROP = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'IFRAME', 'FORM', 'NAV', 'ASIDE', 'FOOTER', 'BUTTON', 'INPUT', 'TEXTAREA', 'SELECT', 'TEMPLATE', 'DIALOG', 'SVG', 'CANVAS', 'VIDEO', 'AUDIO', 'OBJECT', 'EMBED', 'LINK', 'META']);
  const name = (e) => `${typeof e.className === 'string' ? e.className : ''} ${e.id || ''}`;
  const links = (e) => { const t = len(e) || 1; let l = 0; for (const a of e.querySelectorAll('a')) l += len(a); return l / t; };

  const root = (() => {
    const score = new Map();
    const add = (e, v) => { if (e && e !== document.documentElement) score.set(e, (score.get(e) || 0) + v); };
    for (const p of document.querySelectorAll('p,pre,blockquote,td')) {
      const l = len(p);
      if (l < 40 || p.closest('nav,aside,footer,form') || !seen(p)) continue;
      const v = 1 + (p.textContent.match(/,/g) || []).length + Math.min(l / 100, 4);
      add(p.parentElement, v); add(p.parentElement?.parentElement, v / 2); add(p.parentElement?.parentElement?.parentElement, v / 4);
    }
    let best = null, top = 0;
    for (const [e, v] of score) {
      const n = name(e);
      const s = (v + (GOOD.test(n) || /^(ARTICLE|MAIN)$/.test(e.tagName) ? 20 : 0) - (BAD.test(n) ? 25 : 0)) * (1 - Math.min(links(e), 1));
      if (s > top) { top = s; best = e; }
    }
    const art = [...document.querySelectorAll('article,[itemprop="articleBody"]')].filter(seen).sort((a, b) => len(b) - len(a))[0];
    if (art && best && (art.contains(best) || len(art) > len(best) * 0.8)) return art;
    return best || document.querySelector('main') || document.body;
  })();

  const http = (u) => { try { const x = new URL(u, location.href); return /^(https?:|data:image\/)/.test(x.protocol === 'data:' ? u : x.protocol) ? x.href : ''; } catch { return ''; } };
  const el = (t, a, ...kids) => { const e = document.createElement(t); for (const k in a || {}) if (a[k] != null) e.setAttribute(k, a[k]); e.append(...kids.filter((k) => k != null && k !== '')); return e; };
  const KEEP = { P: 'p', H2: 'h2', H3: 'h3', H4: 'h4', H5: 'h4', H6: 'h4', UL: 'ul', OL: 'ol', LI: 'li', BLOCKQUOTE: 'blockquote', STRONG: 'strong', B: 'strong', EM: 'em', I: 'em', CODE: 'code', FIGURE: 'figure', FIGCAPTION: 'figcaption', TABLE: 'table', THEAD: 'thead', TBODY: 'tbody', TR: 'tr', TH: 'th', TD: 'td', SUP: 'sup', SUB: 'sub', MARK: 'mark', DL: 'dl', DT: 'dt', DD: 'dd' };
  const og = clean(document.querySelector('meta[property="og:title"]')?.content || document.title), h1 = clean(document.querySelector('h1')?.textContent);
  const title = h1.length > 2 && og.toLowerCase().includes(h1.toLowerCase()) ? h1 : og || h1;
  const shots = new Set();
  let budget = 40000;
  const walk = (n, into) => {
    if (budget <= 0) return;
    if (n.nodeType === 3) { if (n.nodeValue.trim() || into.childNodes.length) into.append(n.nodeValue); return; }
    if (n.nodeType !== 1 || DROP.has(n.tagName.toUpperCase()) || n.getAttribute('aria-hidden') === 'true') return;
    budget--;
    const tag = n.tagName;
    if (tag === 'IMG') {
      const src = http(n.currentSrc || n.src || n.dataset.src || '');
      const w = n.naturalWidth || n.width;
      if (!src || shots.has(src) || (w && w < 160)) return;
      shots.add(src);
      into.append(el('img', { src, alt: n.alt || '', loading: 'lazy' }));
      return;
    }
    if (!seen(n) && !/^(TD|TH|TR|TBODY|THEAD)$/.test(tag)) return;
    if (tag === 'BR') { into.append(el('br')); return; }
    if (tag === 'HR') { into.append(el('hr')); return; }
    if (tag === 'PRE') { into.append(el('pre', null, n.innerText)); return; }
    if (n !== root && BAD.test(name(n)) && !GOOD.test(name(n)) && (len(n) < 400 || links(n) > 0.4)) return;
    if (/^(DIV|SECTION|UL|OL|TABLE)$/.test(tag) && links(n) > 0.6 && len(n) > 40) return;
    if (/^H[1-3]$/.test(tag) && clean(n.textContent) === title) return;
    if (tag === 'H1') { const h = el('h2'); [...n.childNodes].forEach((c) => walk(c, h)); if (h.textContent.trim()) into.append(h); return; }
    if (tag === 'A') {
      const u = http(n.getAttribute('href') || '');
      const a = u ? el('a', { href: u }) : el('span');
      [...n.childNodes].forEach((c) => walk(c, a));
      if (a.childNodes.length) into.append(a);
      return;
    }
    const to = KEEP[tag];
    if (!to) {
      // <div> só com texto vira parágrafo
      const text = [...n.childNodes].some((c) => c.nodeType === 3 && c.nodeValue.trim());
      const block = /^(block|flex|grid)$/.test(getComputedStyle(n).display);
      if (block && text && !n.querySelector('p,div,ul,ol,table,h2,h3,pre')) { const p = el('p'); [...n.childNodes].forEach((c) => walk(c, p)); if (p.childNodes.length) into.append(p); return; }
      [...n.childNodes].forEach((c) => walk(c, into));
      return;
    }
    const out = el(to);
    [...n.childNodes].forEach((c) => walk(c, out));
    if (out.textContent.trim() || out.querySelector('img')) into.append(out);
  };
  const doc = el('div', { class: 'doc' });
  walk(root, doc);
  const words = clean(doc.textContent).split(' ').length;
  if (words < 80) return 'none';

  /* ── tela ── */
  const c = Object.assign({ size: 19, serif: true, wide: false, theme: 'auto' }, cfg);
  const host = document.createElement(TAG);
  host.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483647;display:block';
  const sh = host.attachShadow({ mode: 'open' });
  const css = new CSSStyleSheet();
  css.replaceSync(`
    :host{--bg:#fbfaf7;--fg:#22211f;--mut:#6d6a64;--line:#e4e0d8;--link:#1d5fc4;--bar:rgba(251,250,247,.82);--sel:rgba(29,95,196,.18);--card:#f1eee7}
    .r[data-t=sepia]{--bg:#f4ecd9;--fg:#3a2f22;--mut:#7c6a52;--line:#e0d3b8;--link:#8a4b12;--bar:rgba(244,236,217,.82);--sel:rgba(138,75,18,.2);--card:#eadfc6}
    .r[data-t=dark]{--bg:#16171a;--fg:#d9d8d4;--mut:#93928d;--line:#2b2d32;--link:#8ab6ff;--bar:rgba(22,23,26,.8);--sel:rgba(138,182,255,.26);--card:#1f2125;color-scheme:dark}
    .r{position:absolute;inset:0;overflow:auto;background:var(--bg);color:var(--fg);font:400 var(--fs)/1.72 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;scrollbar-gutter:stable;outline:none;animation:in .22s cubic-bezier(.2,.8,.2,1)}
    .r.serif{font-family:"Sitka Text",Georgia,"Times New Roman",serif}
    ::selection{background:var(--sel)}
    @keyframes in{from{opacity:0}}
    .prog{position:sticky;top:0;height:2px;margin-bottom:-2px;z-index:3;background:var(--link);transform-origin:0 0;transform:scaleX(0)}
    .bar{position:sticky;top:0;z-index:2;display:flex;align-items:center;gap:4px;justify-content:flex-end;padding:10px 16px;background:var(--bar);backdrop-filter:blur(14px);font:500 13px/1 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif}
    .bar .site{margin-right:auto;color:var(--mut);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
    button{all:unset;box-sizing:border-box;min-width:34px;height:34px;padding:0 9px;border-radius:9px;display:inline-grid;place-items:center;color:var(--mut);cursor:default;transition:background-color .15s,color .15s;font:inherit}
    button:hover{background:var(--card);color:var(--fg)}
    button:focus-visible{outline:2px solid var(--link);outline-offset:1px}
    button[aria-pressed=true]{color:var(--fg);background:var(--card)}
    .sep{width:1px;height:18px;background:var(--line);margin:0 4px}
    .col{box-sizing:border-box;max-width:min(var(--w),100%);margin:0 auto;padding:28px 28px 120px}
    h1{font-size:1.85em;line-height:1.22;letter-spacing:-.015em;font-weight:700;margin:0 0 14px;text-wrap:balance}
    .by{color:var(--mut);font-size:.78em;line-height:1.5;padding-bottom:22px;margin-bottom:26px;border-bottom:1px solid var(--line)}
    h2,h3,h4{line-height:1.3;margin:1.7em 0 .5em;font-weight:650;text-wrap:balance}h2{font-size:1.36em}h3{font-size:1.16em}h4{font-size:1em}
    p{margin:0 0 1.15em}a{color:var(--link);text-decoration-thickness:1px;text-underline-offset:3px}
    img{max-width:100%;height:auto;border-radius:10px;display:block;margin:1.3em auto}figure{margin:1.6em 0}figcaption{color:var(--mut);font-size:.78em;line-height:1.5;text-align:center}
    blockquote{margin:1.4em 0;padding:.1em 0 .1em 1.1em;border-left:3px solid var(--line);color:var(--mut)}
    pre{overflow:auto;background:var(--card);padding:14px 16px;border-radius:10px;font:13.5px/1.6 "Cascadia Code",Consolas,monospace}code{font:.86em "Cascadia Code",Consolas,monospace;background:var(--card);padding:.12em .35em;border-radius:5px}
    ul,ol{padding-left:1.4em;margin:0 0 1.15em}li{margin:.3em 0}hr{border:0;border-top:1px solid var(--line);margin:2em 0}
    table{border-collapse:collapse;width:100%;font-size:.86em;margin:1.4em 0;display:block;overflow:auto}td,th{border:1px solid var(--line);padding:7px 10px;text-align:left}
    .say{background:var(--sel);border-radius:4px;box-shadow:0 0 0 3px var(--sel)}
    @media (prefers-reduced-motion:reduce){.r{animation:none}}
    @media print{.bar,.prog{display:none}}`);
  sh.adoptedStyleSheets = [css];
  const r = el('div', { class: 'r', tabindex: '-1', role: 'document' });
  const dark = matchMedia('(prefers-color-scheme: dark)');
  const paint = () => {
    r.style.setProperty('--fs', `${c.size}px`);
    r.style.setProperty('--w', c.wide ? '940px' : '720px');
    r.classList.toggle('serif', !!c.serif);
    r.dataset.t = c.theme === 'auto' ? (dark.matches ? 'dark' : 'light') : c.theme;
    for (const b of sh.querySelectorAll('[data-on]')) b.setAttribute('aria-pressed', String(b.dataset.on === 'serif' ? !!c.serif : !!c.wide));
  };
  const keep = () => { paint(); try { chrome.webview.postMessage({ solasReader: { size: c.size, serif: !!c.serif, wide: !!c.wide, theme: c.theme } }); } catch { /* sem canal */ } };
  const btn = (label, face, run, extra) => { const b = el('button', { title: label, 'aria-label': label, ...extra }, face); b.addEventListener('click', run); return b; };

  /* ── ouvir ── */
  const synth = window.speechSynthesis;
  let talk = null;
  const hush = () => { if (!talk) return; talk = null; synth.cancel(); sh.querySelector('.say')?.classList.remove('say'); listen.textContent = 'Ouvir'; };
  const speak = () => {
    if (talk) { hush(); return; }
    const parts = [...doc.querySelectorAll('p,h2,h3,h4,li,blockquote')].filter((e) => e.textContent.trim() && !e.parentElement.closest('li,blockquote'));
    const at = parts.findIndex((e) => e.getBoundingClientRect().bottom > 80);
    const me = (talk = {}); let i = Math.max(0, at);
    listen.textContent = 'Parar';
    const lang = (document.documentElement.lang || 'pt-BR');
    const next = () => {
      if (talk !== me) return;
      sh.querySelector('.say')?.classList.remove('say');
      const e = parts[i++];
      if (!e) { hush(); return; }
      e.classList.add('say'); e.scrollIntoView({ block: 'center', behavior: 'smooth' });
      const u = new SpeechSynthesisUtterance(clean(e.textContent));
      u.lang = lang;
      const v = synth.getVoices().filter((x) => x.lang.toLowerCase().startsWith(lang.slice(0, 2).toLowerCase()));
      u.voice = v.find((x) => /natural|online/i.test(x.name)) || v[0] || null;
      u.onend = next; u.onerror = () => talk === me && hush();
      synth.speak(u);
    };
    next();
  };
  const listen = btn('Ouvir o texto', 'Ouvir', speak);

  const meta = (s) => clean(document.querySelector(s)?.content);
  const who = meta('meta[name="author"]') || clean(document.querySelector('[rel="author"],[itemprop="author"]')?.textContent).slice(0, 80);
  const when = new Date(meta('meta[property="article:published_time"]') || document.querySelector('time[datetime]')?.getAttribute('datetime') || NaN);
  const by = [/^https?:/.test(who) ? '' : who, isNaN(when) ? '' : when.toLocaleDateString('pt-BR', { day: 'numeric', month: 'long', year: 'numeric' }), `${Math.max(1, Math.round(words / 220))} min de leitura`].filter(Boolean).join(' · ');
  const prog = el('div', { class: 'prog' });
  r.append(prog,
    el('div', { class: 'bar' }, el('span', { class: 'site' }, meta('meta[property="og:site_name"]') || location.hostname.replace(/^www\./, '')),
      listen, el('span', { class: 'sep' }),
      btn('Diminuir a letra', 'A−', () => { c.size = Math.max(14, c.size - 1); keep(); }),
      btn('Aumentar a letra', 'A+', () => { c.size = Math.min(30, c.size + 1); keep(); }),
      btn('Letra com serifa', 'Serifa', () => { c.serif = !c.serif; keep(); }, { 'data-on': 'serif' }),
      btn('Coluna larga', 'Larga', () => { c.wide = !c.wide; keep(); }, { 'data-on': 'wide' }),
      btn('Cor do fundo', 'Fundo', () => { const o = ['auto', 'light', 'sepia', 'dark']; c.theme = o[(o.indexOf(c.theme) + 1) % 4]; keep(); }),
      el('span', { class: 'sep' }), btn('Sair do modo leitura (Esc)', '✕', () => close())),
    el('main', { class: 'col' }, el('h1', null, title), el('div', { class: 'by' }, by), doc));
  sh.append(r);
  const over = document.documentElement.style.overflow;
  const key = (e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); close(); } };
  const leave = () => close();
  function close() {
    hush();
    removeEventListener('keydown', key, true); removeEventListener('popstate', leave); dark.removeEventListener('change', paint);
    document.documentElement.style.overflow = over;
    host.remove();
    try { chrome.webview.postMessage({ solasReader: { closed: true } }); } catch { /* sem canal */ }
  }
  host.solasClose = close;
  r.addEventListener('scroll', () => { prog.style.transform = `scaleX(${r.scrollTop / Math.max(1, r.scrollHeight - r.clientHeight)})`; }, { passive: true });
  addEventListener('keydown', key, true); addEventListener('popstate', leave); dark.addEventListener('change', paint);
  document.documentElement.style.overflow = 'hidden';
  paint();
  document.documentElement.append(host);
  r.focus({ preventScroll: true });
  return 'open';
})

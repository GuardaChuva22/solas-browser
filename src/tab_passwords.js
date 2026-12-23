/* Solas — senhas nas páginas (roda no frame principal de toda aba).
 *  → {t:'page',pw}            página carregou (pw = ainda há campo de senha à vista)
 *  → {t:'scan',pw,u}          achei um login vazio: preenche sozinho? (u = usuário já digitado)
 *  → {t:'q',otp,pw}           foco num campo: quais contas valem aqui?
 *  → {t:'pick',id,pw}         o dono escolheu uma conta
 *  → {t:'user',user}          etapa só de usuário (Google, Microsoft…)
 *  → {t:'sub',user,pass,old,nw}  enviou um login · {t:'ok'} o login deu certo
 *  ← {solasPw:'list',items,accent} · {solasPw:'fill',user,pass,auto} · {solasPw:'otp',code}
 * Sem innerHTML nem <style>: sites com Trusted Types/CSP (Google, GitHub…) bloqueiam os dois. */
(() => {
  if (window.top !== window || !window.chrome || !chrome.webview || window.__solasPw) return;
  window.__solasPw = 1;
  const post = (m) => { try { chrome.webview.postMessage(Object.assign({ solasPw: 1 }, m)); } catch { /* aba fechando */ } };

  /* ── campos ── */
  const shown = (e) => !!e && e.isConnected && e.getClientRects().length > 0 && getComputedStyle(e).visibility !== 'hidden';
  const vis = (e) => shown(e) && !e.disabled && !e.readOnly;
  const seen = (e) => vis(e) && e.offsetWidth > 20 && e.offsetHeight > 8 && (!e.checkVisibility || e.checkVisibility({ opacityProperty: true }));
  function deep(root, out) {
    for (const e of root.querySelectorAll('*')) {
      if (e instanceof HTMLInputElement) out.push(e);
      else if (e.shadowRoot) deep(e.shadowRoot, out);
    }
    return out;
  }
  // Busca leve primeiro; só entra em shadow DOM quando não há senha no documento.
  const inputs = (dig) => {
    const a = [...document.querySelectorAll('input')];
    return dig && !a.some((i) => i.type === 'password') ? deep(document, []) : a;
  };
  const about = (e) => [e.name, e.id, e.autocomplete, e.placeholder, e.getAttribute('aria-label')].join(' ').toLowerCase();
  const textish = (e) => /^(text|email|tel|number|)$/.test(e.type || '');
  const USER = /user|usu[aá]rio|mail|login|cpf|cnpj|conta|account|identif|phone|celular|telefone/;
  const NOT_USER = /search|busca|pesquis|cupom|coupon|promo|captcha|one-time|otp|\bcep\b|\bzip\b/;
  const isUser = (e) => textish(e) && !NOT_USER.test(about(e));
  const pwOf = (list) => list.filter((e) => e.type === 'password' && vis(e));
  const isOtp = (e) => {
    if (/one-time-code/i.test(e.autocomplete || '')) return true;
    if (!textish(e)) return false;
    if (e.maxLength === 1 && boxes(e).length >= 4) return true;
    const t = about(e);
    return /otp|totp|2fa|mfa|one.?time|verification|verifica|token|c[oó]digo|code|authenticat|autentica/.test(t)
      && !/user|mail|login|search|busca|zip|cep|promo|coupon|cupom|phone|telefone|country|postal|barra/.test(t);
  };
  const boxes = (e) => inputs(true).filter((i) => i.maxLength === 1 && i.form === e.form && vis(i));
  function userOf(p, list) {
    const c = list.filter((e) => e !== p && isUser(e) && vis(e) && (!p.form || e.form === p.form));
    const before = c.filter((e) => list.indexOf(e) < list.indexOf(p));
    return before.reverse().find((e) => USER.test(about(e))) || before[0] || c.find((e) => USER.test(about(e))) || null;
  }
  // Etapa só de usuário: precisa parecer login, para não preencher newsletter.
  const loginish = (e) => /username/i.test(e.autocomplete || '')
    || (USER.test(about(e)) && /log-?in|sign-?in|auth|account|entrar|acess|sso|identif|session/i.test(location.host + location.pathname + ' ' + (e.form ? e.form.id + ' ' + e.form.className + ' ' + e.form.getAttribute('action') : '')));
  const onlyUser = (list) => list.find((e) => isUser(e) && seen(e) && loginish(e)) || null;
  const isNew = (list, pws) => pws.some((p) => /new-password/i.test(p.autocomplete || '')) || pws.length > 1;

  const proto = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value');
  function setV(el, v, glow) {
    if (!el) return;
    proto.set.call(el, v);
    el.dispatchEvent(new InputEvent('input', { bubbles: true, composed: true, inputType: 'insertReplacementText', data: v }));
    el.dispatchEvent(new Event('change', { bubbles: true, composed: true }));
    if (glow && el.animate) el.animate([{ boxShadow: `inset 0 0 0 100px ${accent}33` }, { boxShadow: `inset 0 0 0 100px ${accent}00` }], { duration: 900, easing: 'ease-out' });
  }

  /* ── menu de contas ── */
  let accent = '#7c9cff', host = null, box = null, rows = [], sel = -1, target = null;
  const CSS = `:host{all:initial}
.b{box-sizing:border-box;width:100%;max-height:264px;overflow:auto;scrollbar-width:thin;background:#1f2026;color:#ececee;border:1px solid #ffffff1f;border-radius:12px;box-shadow:0 16px 40px #0007,0 2px 8px #0004;font:13px/1.35 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;padding:5px}
.i{display:flex;gap:10px;align-items:center;padding:7px 9px;border-radius:8px;cursor:pointer}
.i.on{background:#ffffff14}
.k{flex:none;width:28px;height:28px;border-radius:8px;background:color-mix(in srgb,var(--a) 20%,transparent);color:var(--a);display:grid;place-items:center;font-size:13px;font-weight:650}
.m{min-width:0;flex:1}.u,.s{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.u{font-weight:550}.s{font-size:11.5px;color:#a2a4b0}
.otp .u{font:600 16px/1.3 ui-monospace,Consolas,monospace;letter-spacing:2px}
@media (prefers-color-scheme:light){.b{background:#fff;color:#1b1c20;border-color:#0000001f;box-shadow:0 16px 40px #0003,0 2px 8px #0002}.i.on{background:#0000000d}.s{color:#666975}}`;
  const close = () => { if (host) { host.remove(); host = box = null; rows = []; sel = -1; } };
  const mark = (i) => { sel = i; rows.forEach((r, n) => r.classList.toggle('on', n === i)); rows[i] && rows[i].scrollIntoView({ block: 'nearest' }); };
  const el = (cls, text) => { const d = document.createElement('div'); d.className = cls; if (text != null) d.textContent = text; return d; };
  function place() {
    if (!host) return;
    if (!shown(target)) { close(); return; }
    const r = target.getBoundingClientRect(), w = Math.min(Math.max(r.width, 250), 360, innerWidth - 16), H = box.offsetHeight;
    if (r.bottom < 0 || r.top > innerHeight) { close(); return; }
    const up = r.bottom + 6 + H > innerHeight && r.top - 6 - H > 0;
    host.style.cssText = `all:initial;position:fixed;z-index:2147483647;width:${w}px;left:${Math.min(Math.max(8, r.left), innerWidth - w - 8)}px;top:${up ? r.top - 6 - H : r.bottom + 6}px`;
    host.style.setProperty('--a', accent);
  }
  function choose(i) {
    const it = rows[i] && rows[i].it; if (!it) return;
    post({ t: 'pick', id: it.id, pw: pwOf(inputs(true)).length > 0 });
    close();
  }
  function show(items) {
    close();
    if (!items.length || !vis(target)) return;
    const root = target.getRootNode();
    if ((root.activeElement || document.activeElement) !== target) return;
    if (target.value && items.length < 2 && items[0].k !== 'otp') return;
    host = document.createElement('div');
    const sh = host.attachShadow({ mode: 'closed' });
    const css = new CSSStyleSheet(); css.replaceSync(CSS); sh.adoptedStyleSheets = [css];
    box = el('b');
    rows = items.map((it, n) => {
      const row = el('i' + (it.k === 'otp' ? ' otp' : '')); row.it = it;
      const m = el('m'); m.append(el('u', it.user || '(sem usuário)'), el('s', it.sub || ''));
      row.append(el('k', it.k === 'otp' ? '#' : it.k === 'lock' ? '•' : (it.user || it.sub || '•')[0].toUpperCase()), m);
      row.addEventListener('mousemove', () => sel !== n && mark(n));
      row.addEventListener('mousedown', (e) => { e.preventDefault(); if (e.isTrusted) choose(n); });
      box.append(row);
      return row;
    });
    sh.append(box);
    document.documentElement.append(host);
    place();
    box.animate([{ opacity: 0, transform: 'translateY(-4px)' }, { opacity: 1, transform: 'none' }], { duration: 130, easing: 'ease-out' });
  }

  function ask(e) {
    if (e.type !== 'password' && isOtp(e)) { target = e; post({ t: 'q', otp: 1 }); return; }
    const list = inputs(true), pws = pwOf(list);
    const login = e.type === 'password' ? !(/new-password/i.test(e.autocomplete || '')) : pws.length ? pws.some((p) => userOf(p, list) === e) : isUser(e) && loginish(e);
    if (!login) { close(); return; }
    target = e;
    post({ t: 'q', pw: pws.length > 0 });
  }
  const field = (e) => { const t = e.composedPath()[0]; return t instanceof HTMLInputElement ? t : null; };
  document.addEventListener('focusin', (e) => { const f = field(e); if (f) { ask(f); later(); } }, true);
  document.addEventListener('mousedown', (e) => { const f = field(e); if (f && !host && f === (f.getRootNode().activeElement)) ask(f); }, true);
  document.addEventListener('focusout', () => setTimeout(() => { if (host && target && target.getRootNode().activeElement !== target) close(); }, 120), true);
  document.addEventListener('input', (e) => { if (host && e.isTrusted) close(); }, true);
  let raf = 0;
  const move = () => { if (host && !raf) raf = requestAnimationFrame(() => { raf = 0; place(); }); };
  window.addEventListener('scroll', move, true);
  window.addEventListener('resize', move);

  /* ── preenchimento sozinho ── */
  const tried = new WeakSet();
  function scan() {
    const list = inputs(false), pws = pwOf(list).filter(seen);
    if (pws.length) {
      if (isNew(list, pws) || pws[0].value || tried.has(pws[0])) return;
      tried.add(pws[0]);
      const u = userOf(pws[0], list);
      if (u) tried.add(u);
      post({ t: 'scan', pw: true, has: !!u, u: u ? u.value : '' });
    } else {
      const u = onlyUser(list);
      if (!u || u.value || tried.has(u)) return;
      tried.add(u);
      post({ t: 'scan', pw: false, has: true, u: '' });
    }
  }
  let scanT = 0;
  const later = () => { if (!scanT) scanT = setTimeout(() => { scanT = 0; scan(); }, 350); };
  function fill(m) {
    const list = inputs(true);
    const p = target && target.type === 'password' && vis(target) && !m.auto ? target : pwOf(list)[0];
    const u = p ? userOf(p, list) : onlyUser(list) || (target && vis(target) ? target : null);
    if (m.auto && p && p.value) return;
    if (u && m.user && !(m.auto && u.value)) setV(u, m.user, true);
    if (p && m.pass) setV(p, m.pass, true);
    close();
  }
  function fillOtp(code) {
    if (!target) return;
    const b = target.maxLength === 1 ? boxes(target) : [];
    if (b.length >= 4) b.forEach((e, i) => code[i] && setV(e, code[i])); else setV(target, code, true);
  }
  chrome.webview.addEventListener('message', (e) => {
    const m = e.data; if (!m || !m.solasPw) return;
    if (/^#[0-9a-f]{6}$/i.test(m.accent || '')) accent = m.accent;
    if (m.solasPw === 'list') show(m.items || []);
    else if (m.solasPw === 'otp') fillOtp(String(m.code || ''));
    else if (m.solasPw === 'fill') fill(m);
  });

  /* ── salvar: guarda o que foi enviado e só avisa quando o login dá certo ── */
  let watch = 0, last = '';
  function grab() {
    const list = inputs(true), pws = pwOf(list).filter((p) => p.value);
    if (!pws.length) {
      const u = onlyUser(list);
      if (u && u.value) post({ t: 'user', user: u.value });
      return;
    }
    const marked = pws.find((p) => /new-password/i.test(p.autocomplete || ''));
    const n = pws.length, twin = n > 1 && pws[n - 1].value === pws[n - 2].value;
    const p = marked || (twin ? pws[n - 2] : n === 2 && /current-password/i.test(pws[0].autocomplete || '') ? pws[1] : pws[0]);
    const nw = !!marked || twin;
    const old = pws[0] !== p && pws[0].value !== p.value ? pws[0].value : '';
    const u = userOf(pws[0], list), m = { t: 'sub', user: u ? u.value : '', pass: p.value, old, nw };
    const key = JSON.stringify(m);
    if (key === last && watch) return;
    last = key;
    post(m);
    // Sem trocar de página (SPA): o campo sumir e continuar sumido é sinal de que entrou.
    clearInterval(watch);
    let gone = 0, ticks = 0;
    watch = setInterval(() => {
      const still = shown(p) || pwOf(inputs(true)).length > 0;
      gone = still ? 0 : gone + 1;
      ticks++;
      const wrong = () => !!document.querySelector('input[aria-invalid=true]');
      const ok = gone >= 3 || (nw && still && ticks >= 6 && !wrong());
      if (ok) post({ t: 'ok' });
      if (ok || ticks > 50) { clearInterval(watch); watch = 0; }
    }, 400);
  }
  const GO = /entrar|acessar|log ?-?in|sign ?-?(in|up)|continu|avan[cç]ar|pr[oó]xim|next|confirm|salvar|save|cadastr|criar|create|regist|atualizar|update|alterar|change|enviar|submit|\bok\b/i;
  const NO = /mostrar|exibir|show|hide|ocultar|esquec|forgot|cancel|fechar|close|google|facebook|apple|microsoft/i;
  document.addEventListener('submit', grab, true);
  document.addEventListener('keydown', (e) => {
    if (host && e.isTrusted) {
      const stop = () => { e.preventDefault(); e.stopImmediatePropagation(); };
      if (e.key === 'ArrowDown') { stop(); mark((sel + 1) % rows.length); return; }
      if (e.key === 'ArrowUp') { stop(); mark((sel <= 0 ? rows.length : sel) - 1); return; }
      if (e.key === 'Escape') { stop(); close(); return; }
      if (e.key === 'Enter' && sel >= 0) { stop(); choose(sel); return; }
    }
    if (e.key === 'Enter' && field(e)) grab();
  }, true);
  document.addEventListener('click', (e) => {
    const b = e.composedPath().find((n) => n instanceof Element && n.matches('button,input[type=submit],input[type=button],[role=button],a'));
    if (!b) return;
    const t = ((b.innerText || b.value || '') + ' ' + (b.getAttribute('aria-label') || '')).trim().slice(0, 80);
    if (!NO.test(t) && (b.type === 'submit' || GO.test(t))) grab();
  }, true);

  const start = () => {
    later();
    new MutationObserver(later).observe(document.documentElement, { childList: true, subtree: true });
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start); else start();
  window.addEventListener('load', () => setTimeout(() => post({ t: 'page', pw: pwOf(inputs(true)).length > 0 }), 1200));
  window.addEventListener('pageshow', (e) => { if (e.persisted) post({ t: 'page', pw: pwOf(inputs(true)).length > 0 }); });
})();

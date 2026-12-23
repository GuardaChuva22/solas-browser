'use strict';
/* ═══════════════════════════ Solas — notificações e cards flutuantes ═══════════════════════════
 * Uma janelinha de vidro, por cima de tudo, para o Windows inteiro:
 *   toast → pilha de notificações unificadas (WhatsApp, Discord, capturas, downloads, IA…)
 *   menu  → menu do ícone da bandeja
 * ResizeObserver mede o card/pilha e ajusta o tamanho exato da janela no Rust.
 */

const settings = { sounds: true, volume: 0.55 };

const FI = {
  open: ICONS.appWindow,
  capture: ICONS.scan,
  cog: ICONS.settings,
  exit: ICONS.logOut,
  tray: ICONS.inbox,
  check: ICONS.check,
  edit: ICONS.pencil,
  picker: ICONS.pipette,
  x: ICONS.x,
  download: ICONS.download,
  warn: ICONS.triangleAlert,
  ai: ICONS.sparkles || ICONS.cpu || ICONS.check,
};

const LOGO = '<svg viewBox="0 0 32 24" fill="currentColor" stroke="none"><path d="M8.094,10.5A12,12 0 0 1 31.906,10.5Z"/><path d="M23.906,13.5A12,12 0 0 1 0.094,13.5Z"/></svg>';
const WA_SVG = '<svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><path d="M17.472 14.382c-.297-.149-1.758-.867-2.03-.967-.273-.099-.471-.148-.67.15-.197.297-.767.966-.94 1.164-.173.199-.347.223-.644.075-.297-.15-1.255-.463-2.39-1.475-.883-.788-1.48-1.761-1.653-2.059-.173-.297-.018-.458.13-.606.134-.133.298-.347.446-.52.149-.174.198-.298.298-.497.099-.198.05-.371-.025-.52-.075-.149-.669-1.612-.916-2.207-.242-.579-.487-.5-.669-.51-.173-.008-.371-.01-.57-.01-.198 0-.52.074-.792.372-.272.297-1.04 1.016-1.04 2.479 0 1.462 1.065 2.875 1.213 3.074.149.198 2.096 3.2 5.077 4.487.709.306 1.262.489 1.694.625.712.227 1.36.195 1.871.118.571-.085 1.758-.719 2.006-1.413.248-.694.248-1.289.173-1.413-.074-.124-.272-.198-.57-.347m-5.421 7.403h-.004a9.87 9.87 0 01-5.031-1.378l-.361-.214-3.741.982.998-3.648-.235-.374a9.86 9.86 0 01-1.51-5.26c.001-5.45 4.436-9.884 9.888-9.884 2.64 0 5.122 1.03 6.988 2.898a9.825 9.825 0 012.893 6.994c-.003 5.45-4.437 9.884-9.885 9.884m8.413-18.297A11.815 11.815 0 0012.05 0C5.495 0 .16 5.335.157 11.892c0 2.096.547 4.142 1.588 5.945L.057 24l6.305-1.654a11.882 11.882 0 005.683 1.448h.005c6.554 0 11.89-5.335 11.893-11.893a11.821 11.821 0 00-3.48-8.413Z"/></svg>';
const DC_SVG = '<svg viewBox="0 0 24 24" fill="currentColor" stroke="none"><path d="M20.317 4.3698a19.7913 19.7913 0 00-4.8851-1.5152.0741.0741 0 00-.0785.0371c-.211.3753-.4447.8648-.6083 1.2495-1.8447-.2762-3.68-.2762-5.4868 0-.1636-.3933-.4058-.8742-.6177-1.2495a.077.077 0 00-.0785-.037 19.7363 19.7363 0 00-4.8852 1.515.0699.0699 0 00-.0321.0277C.5334 9.0458-.319 13.5799.0992 18.0578a.0824.0824 0 00.0312.0561c2.0528 1.5076 4.0413 2.4228 5.9929 3.0294a.0777.0777 0 00.0842-.0276c.4616-.6304.8731-1.2952 1.226-1.9942a.076.076 0 00-.0416-.1057c-.6528-.2476-1.2743-.5495-1.8722-.8923a.077.077 0 01-.0076-.1277c.1258-.0943.2517-.1923.3718-.2914a.0743.0743 0 01.0776-.0105c3.9278 1.7933 8.18 1.7933 12.0614 0a.0739.0739 0 01.0785.0095c.1202.099.246.1981.3728.2924a.077.077 0 01-.0066.1276 12.2986 12.2986 0 01-1.873.8914.0766.0766 0 00-.0407.1067c.3604.698.7719 1.3628 1.225 1.9932a.076.076 0 00.0842.0286c1.961-.6067 3.9495-1.5219 6.0023-3.0294a.077.077 0 00.0313-.0552c.5004-5.177-.8382-9.6739-3.5485-13.6604a.061.061 0 00-.0312-.0286zM8.02 15.3312c-1.1825 0-2.1569-1.0857-2.1569-2.419 0-1.3332.9555-2.4189 2.157-2.4189 1.2108 0 2.1757 1.0952 2.1568 2.419 0 1.3332-.9555 2.4189-2.1569 2.4189zm7.9748 0c-1.1825 0-2.1569-1.0857-2.1569-2.419 0-1.3332.9554-2.4189 2.1569-2.4189 1.2108 0 2.1757 1.0952 2.1568 2.419 0 1.3332-.946 2.4189-2.1568 2.4189Z"/></svg>';

const APPS = {
  whatsapp: { label: 'WhatsApp', color: '#25D366', svg: WA_SVG, brand: true },
  discord:  { label: 'Discord',  color: '#5865F2', svg: DC_SVG, brand: true },
  capture:  { label: 'Captura',  color: '#38BDF8', icon: FI.capture },
  color:    { label: 'Conta-gotas', color: null,   icon: FI.picker },
  download: { label: 'Downloads', color: '#60A5FA', icon: FI.download },
  ai:       { label: 'Área de IA', color: '#A855F7', icon: FI.ai },
  error:    { label: 'Solas',    color: '#EF4444', icon: FI.warn },
  solas:    { label: 'Solas',    color: null,      svg: LOGO },
};

const card = $('#card');
let kind = null, cur = -1, seq = 0, hover = false, lastSize = '';
const toasts = new Map(); // id -> { id, el, timer, left, until }

function appMeta(m) {
  let key = m.app || '';
  if (!key) {
    if (m.swatch) key = 'color';
    else if (m.img) key = 'capture';
    else if (m.sound === 'error') key = 'error';
    else if (m.icon === 'download') key = 'download';
    else key = 'solas';
  }
  const base = APPS[key] || APPS.solas;
  const color = m.color || (key === 'color' ? m.swatch : null) || base.color || '';
  return { key, label: m.appLabel || base.label, color, svg: base.svg, icon: base.icon, brand: !!base.brand };
}

function appGlyph(app, fallbackIcon) {
  if (app.svg) return h('span.t-gly', { html: app.svg });
  return svg(app.icon || FI[fallbackIcon] || FI.check);
}

function initialsOf(name) {
  const parts = String(name || '?').trim().split(/\s+/).filter(Boolean);
  if (!parts.length) return '?';
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase();
}

function applyCfg(c) {
  if (!c) return;
  Object.assign(settings, { sounds: c.sounds !== false, volume: c.volume ?? 0.55 });
  const dark = c.dark !== false;
  document.documentElement.className = dark ? 'dark' : 'light';
  body.className = dark ? 'dark' : 'light';
}

function show(m) {
  applyCfg(m.cfg);
  lastSize = '';
  if (m.kind === 'menu') {
    clearAllToasts();
    kind = 'menu';
    card.className = 'menu';
    card.replaceChildren(menuEl(m.items || []));
    card.offsetWidth;
    card.classList.add('in');
    fit();
    return;
  }

  // Modo toast: empilha até 4 notificações simultâneas
  if (kind !== 'toast') {
    card.replaceChildren();
    toasts.clear();
  }
  kind = 'toast';
  card.className = 'toast in';
  pushToast(m);
  if (m.sound) { Sound.init(); setTimeout(() => Sound.play(m.sound), 30); }
}

function clearAllToasts() {
  for (const t of toasts.values()) clearTimeout(t.timer);
  toasts.clear();
}

function hide() {
  clearAllToasts();
  card.classList.remove('in');
  card.replaceChildren();
  lastSize = '';
  send({ t: 'hide' });
}

/* ── pilha de notificações ── */
function pushToast(m) {
  const id = ++seq;
  const app = appMeta(m);
  const ms = m.ms || 5400;
  const clickable = !!m.clickCmd;

  // Visual principal à esquerda: swatch, captura, avatar + badge do app, ou ícone temático
  let lead;
  if (m.swatch) {
    lead = h('div.t-swatch', { style: `--c:${m.swatch}` });
  } else if (m.img) {
    lead = h('button.t-thumb', {
      type: 'button',
      title: m.open ? 'Abrir' : null,
      onclick: (e) => { e.stopPropagation(); if (m.open) cmd('open', m.open, id); },
    }, h('img', { src: m.img, alt: '' }));
  } else if (m.avatar || app.brand) {
    const fb = h('span.t-av-fb', null, initialsOf(m.title || app.label));
    const av = h('div.t-av', null, fb);
    if (m.avatar) {
      const img = h('img', { src: m.avatar, alt: '', referrerpolicy: 'no-referrer' });
      img.onload = () => img.classList.add('ok');
      img.onerror = () => img.remove();
      av.append(img);
    }
    const badge = h('span.t-av-badge', null, appGlyph(app, m.icon));
    lead = h('div.t-av-wrap', null, av, badge);
  } else {
    lead = h('div.t-ico', null, appGlyph(app, m.icon));
  }

  // Cabeçalho (ícone + app + contexto como grupo/servidor/canal)
  const eyebrow = h('div.t-app', null,
    appGlyph(app, m.icon),
    h('span.t-app-name', null, app.label),
    m.meta ? h('span.t-app-meta', { title: m.meta }, `· ${m.meta}`) : null,
  );

  const acts = (m.actions || []).map((a) =>
    UI.button(a.label, {
      variant: a.primary ? 'primary' : '',
      size: 'sm',
      onClick: (e) => { e.stopPropagation(); cmd(a.cmd, a.arg, id); },
    })
  );

  const closeBtn = UI.iconButton(FI.x, {
    label: 'Fechar',
    onClick: (e) => { e.stopPropagation(); closeToast(id, true); },
  });
  closeBtn.classList.add('t-close');

  const el = h('div.toast-item' + (clickable ? '.clickable' : ''), {
    style: app.color ? `--nt-c:${app.color}` : null,
    onclick: clickable ? () => cmd(m.clickCmd, m.clickArg, id) : null,
  },
    lead,
    h('div.t-body', null,
      eyebrow,
      h('div.t-title', { title: m.title || null }, m.title || ''),
      m.sub ? h('div.t-sub', { title: m.sub }, m.sub) : null,
      acts.length ? h('div.t-acts', null, acts) : null,
    ),
    closeBtn,
    h('div.t-bar', { style: `animation-duration:${ms}ms` }),
  );

  const item = { id, el, timer: null, left: ms, until: 0 };
  toasts.set(id, item);
  card.append(el);

  // Máximo de 4 notificações empilhadas: remove a mais antiga
  if (toasts.size > 4) {
    const oldest = toasts.keys().next().value;
    if (oldest != null && oldest !== id) closeToast(oldest, false);
  }

  armToast(item, ms);
  fit();
}

function armToast(item, ms) {
  clearTimeout(item.timer);
  item.left = ms;
  if (!ms) return;
  item.until = performance.now() + ms;
  if (!hover) item.timer = setTimeout(() => closeToast(item.id, false), ms);
}

function closeToast(id, user = false) {
  const item = toasts.get(id);
  if (!item) return;
  toasts.delete(id);
  clearTimeout(item.timer);
  if (user) Sound.play('close');
  item.el.classList.add('out');
  setTimeout(() => {
    item.el.remove();
    if (kind === 'toast' && !toasts.size) hide();
    else fit();
  }, 190);
}

card.addEventListener('mouseenter', () => {
  if (kind !== 'toast') return;
  hover = true;
  for (const t of toasts.values()) {
    if (t.left) {
      clearTimeout(t.timer);
      t.left = Math.max(0, t.until - performance.now());
    }
  }
});

card.addEventListener('mouseleave', () => {
  if (kind !== 'toast') return;
  hover = false;
  for (const t of toasts.values()) {
    if (t.left) {
      const next = Math.max(t.left, 2000);
      t.until = performance.now() + next;
      t.timer = setTimeout(() => closeToast(t.id, false), next);
    }
  }
});

function cmd(c, arg, toastId = null) {
  send({ t: 'cmd', cmd: c, arg });
  if (kind === 'toast') {
    if (toastId != null) closeToast(toastId, false);
    else hide();
  }
}

/* ── menu da bandeja ── */
function menuEl(items) {
  cur = -1;
  const list = h('div.menu-l', { role: 'menu' }, h('div.m-head', null, h('span', { html: LOGO }), 'Solas'));
  for (const it of items) {
    if (it === '-') { list.append(h('div.m-sep')); continue; }
    const b = h('button.m-it', { type: 'button', role: 'menuitem' }, svg(FI[it.icon] || FI.open), h('span', null, it.label), it.key ? UI.kbd(it.key) : null);
    b.addEventListener('mouseenter', () => focusItem($$('.m-it', list).indexOf(b)));
    b.addEventListener('click', () => { Sound.play('click'); cmd(it.cmd); });
    list.append(b);
  }
  return list;
}

function focusItem(i) {
  const its = $$('.m-it', card);
  if (!its.length) return;
  cur = (i + its.length) % its.length;
  its.forEach((b, j) => b.classList.toggle('cur', j === cur));
}

function fit() {
  requestAnimationFrame(() => {
    const empty = kind === 'toast' ? !toasts.size : !card.childElementCount;
    const w = empty ? 0 : card.offsetWidth;
    const hh = empty ? 0 : card.offsetHeight;
    const k = `${w}x${hh}`;
    if (k === lastSize) return;
    lastSize = k;
    send({ t: 'size', w, h: hh });
  });
}
new ResizeObserver(() => { if (card.classList.contains('in')) fit(); }).observe(card);

addEventListener('keydown', (e) => {
  if (e.key === 'Escape') { e.preventDefault(); hide(); return; }
  if (kind !== 'menu') return;
  if (e.key === 'ArrowDown') { e.preventDefault(); focusItem(cur + 1); Sound.play('tick'); }
  else if (e.key === 'ArrowUp') { e.preventDefault(); focusItem(cur - 1); Sound.play('tick'); }
  else if (e.key === 'Enter' && cur >= 0) { e.preventDefault(); $$('.m-it', card)[cur].click(); }
});

window.sub = {
  recv(m) { if (m.t === 'show') show(m); },
  reset() { clearAllToasts(); card.classList.remove('in'); lastSize = ''; },
};
send({ t: 'hello' });

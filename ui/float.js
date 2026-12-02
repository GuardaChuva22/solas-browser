'use strict';
/* ═══════════════════════════ Solas — cards flutuantes ═══════════════════════════
 * Uma janelinha de vidro, por cima de tudo, para o Windows inteiro:
 *   toast → notificação (captura pronta, aviso da bandeja…)
 *   menu  → menu do ícone da bandeja
 * Mede o card e pede ao Rust o tamanho exato da janela.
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
};
const LOGO = '<svg viewBox="0 0 32 24"><path d="M8.094,10.5A12,12 0 0 1 31.906,10.5Z"/><path d="M23.906,13.5A12,12 0 0 1 0.094,13.5Z"/></svg>';

const card = $('#card');
let timer = null, kind = null, cur = -1;

function show(m) {
  if (m.cfg) {
    Object.assign(settings, { sounds: m.cfg.sounds !== false, volume: m.cfg.volume ?? 0.55 });
    const dark = m.cfg.dark !== false;
    document.documentElement.className = dark ? 'dark' : 'light';
    body.className = dark ? 'dark' : 'light';
  }
  clearTimeout(timer);
  kind = m.kind;
  card.className = kind;
  card.replaceChildren(kind === 'menu' ? menuEl(m.items || []) : toastEl(m));
  card.offsetWidth; // reinicia a animação de entrada
  card.classList.add('in');
  requestAnimationFrame(() => send({ t: 'size', w: card.offsetWidth, h: card.offsetHeight }));
  if (m.sound) { Sound.init(); setTimeout(() => Sound.play(m.sound), 30); }
}

function hide() {
  clearTimeout(timer);
  card.classList.remove('in');
  send({ t: 'hide' });
}

/* ── notificação ── */
function toastEl(m) {
  const ms = m.ms || 5200;
  const lead = m.swatch
    ? h('div.t-swatch', { style: `--c:${m.swatch}` })
    : m.img
    ? h('button.t-thumb', { type: 'button', title: m.open ? 'Abrir' : null, onclick: () => m.open && cmd('open', m.open) }, h('img', { src: m.img, alt: '' }))
    : h('div.t-ico', null, svg(FI[m.icon] || FI.check));
  const acts = (m.actions || []).map((a) => UI.button(a.label, { variant: a.primary ? 'primary' : '', size: 'sm', onClick: () => cmd(a.cmd, a.arg) }));
  const el = h('div.toast', null,
    lead,
    h('div.t-body', null, h('div.t-title', null, m.title || ''), m.sub ? h('div.t-sub', null, m.sub) : null, h('div.t-acts', null, acts)),
    UI.iconButton(FI.x, { label: 'Fechar', onClick: hide }),
    h('div.t-bar', { style: `animation-duration:${ms}ms` }));
  const arm = (t) => { clearTimeout(timer); timer = setTimeout(hide, t); };
  el.addEventListener('mouseenter', () => clearTimeout(timer));
  el.addEventListener('mouseleave', () => arm(1800));
  arm(ms);
  return el;
}

function cmd(c, arg) {
  send({ t: 'cmd', cmd: c, arg });
  if (kind === 'toast') hide();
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

addEventListener('keydown', (e) => {
  if (e.key === 'Escape') { e.preventDefault(); hide(); return; }
  if (kind !== 'menu') return;
  if (e.key === 'ArrowDown') { e.preventDefault(); focusItem(cur + 1); Sound.play('tick'); }
  else if (e.key === 'ArrowUp') { e.preventDefault(); focusItem(cur - 1); Sound.play('tick'); }
  else if (e.key === 'Enter' && cur >= 0) { e.preventDefault(); $$('.m-it', card)[cur].click(); }
});

window.sub = {
  recv(m) { if (m.t === 'show') show(m); },
  reset() { clearTimeout(timer); card.classList.remove('in'); },
};
send({ t: 'hello' });

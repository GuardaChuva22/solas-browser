'use strict';
/* ═══════════════════════════ Solas — extensões do Chrome ═══════════════════════════
 * Botão na barra (com as fixadas ao lado), confirmação com as permissões e o gerenciador.
 * Quem baixa, confere e instala é o Rust (extensions.rs).
 */

const ExtUI = (() => {
  const STORE = 'https://chromewebstore.google.com/category/extensions?hl=pt-BR';
  let list = [];
  let manager = null;          // redesenha o gerenciador, se estiver aberto
  let last = { id: '', at: 0 };
  let asked = 0;               // extensões pedidas pelo dono (para avisar o fim)

  const icon = (e) => (e.icon ? h('img.x-ico', { src: e.icon, alt: '' }) : h('span.x-ico.x-letter', null, (e.name || '?')[0].toUpperCase()));
  const store = () => { Pop.hide({ instant: true }); newTab(STORE); };

  /* ── abrir ── */
  function open(e, anchor) {
    // Clicar no botão com o popup aberto só fecha (o clique já o fechou por estar fora dele).
    if (last.id === e.id && Date.now() - last.at < 400) { last.id = ''; return; }
    if (e.panel && !e.popup) { newTab(`chrome-extension://${e.id}/${e.panel}`); return; }
    if (!e.popup && !e.click) {
      if (e.options) { options(e); return; }
      toast(`${e.name} não tem janela própria: ela age direto nos sites`, 3200); return;
    }
    const r = anchor.getBoundingClientRect();
    last = { id: e.id, at: 0 };
    send({ t: 'extPopup', ext: e.id, x: r.right, y: r.bottom + 6 });
  }
  function options(e) { Pop.hide({ instant: true }); newTab(`chrome-extension://${e.id}/${e.options}`); }

  function drawBar() {
    const el = $('#ext-pins'); if (!el) return;
    el.replaceChildren(...list.filter((e) => e.enabled && e.pinned).map((e) => {
      const b = h('button.ib', { type: 'button', 'aria-label': e.name }, icon(e));
      b.addEventListener('click', () => { Tip.hide(); open(e, b); });
      b.addEventListener('mouseenter', () => Tip.show(b, e.name));
      b.addEventListener('mouseleave', () => Tip.hide());
      return b;
    }));
  }

  function popover() {
    const on = list.filter((e) => e.enabled);
    const btn = $('#b-ext');
    const rows = on.map((e) => {
      const pin = UI.iconButton(e.pinned ? ICONS.pinOff : ICONS.pin, { label: e.pinned ? 'Tirar da barra' : 'Fixar na barra', active: e.pinned, onClick: (ev) => { ev.stopPropagation(); send({ t: 'extPin', ext: e.id, on: !e.pinned }); Pop.hide({ instant: true }); } });
      const row = h('div.x-row', null, h('button.x-open', { type: 'button', onclick: () => { Pop.hide({ instant: true }); open(e, btn); } }, icon(e), h('span', null, e.name)), pin);
      return row;
    });
    const el = h('div.glass.x-pop', { tabindex: '-1' },
      h('div.x-list', null, rows.length ? rows : UI.empty('Nenhuma extensão ligada.')),
      h('div.dlg-actions', null, UI.button('Loja', { variant: 'ghost', icon: ICONS.externalLink, onClick: store }), UI.button('Gerenciar', { onClick: panel })));
    Pop.show(el, { anchor: btn, align: 'right' });
    Sound.play('open');
  }

  /* ── confirmar ── */
  function prompt(e) {
    let done = false;
    const reply = (ok) => { done = true; if (ok) asked++; send({ t: 'extConfirm', ext: e.id, ok }); Pop.hide(); };
    sheet(e.update ? 'Reinstalar a extensão?' : 'Adicionar a extensão?', [
      h('div.x-head', null, icon(e), h('div', null, h('b', null, e.name), h('small', null, `Versão ${e.version}`))),
      e.desc ? UI.note(e.desc) : '',
      h('div.x-perms', null, h('b', null, e.perms && e.perms.length ? 'Ela vai poder:' : 'Não pede nenhuma permissão sensível.'), e.perms && e.perms.length ? h('ul', null, e.perms.map((p) => h('li', null, p))) : ''),
      e.caveat ? h('p.note.x-caveat', null, svg(ICONS.info), h('span', null, e.caveat)) : '',
      h('div.dlg-actions', null, UI.button('Cancelar', { onClick: () => reply(false) }), UI.button('Adicionar', { variant: 'primary', icon: ICONS.puzzle, onClick: () => reply(true) })),
    ], { width: 460, onClose: () => { if (!done) send({ t: 'extConfirm', ext: e.id, ok: false }); } });
  }

  /* ── gerenciador ── */
  function panel() {
    const box = h('div.x-list');
    const add = (v) => { if (v.trim()) { send({ t: 'extAdd', ref: v.trim() }); f.input.value = ''; } };
    const f = UI.field({ placeholder: 'Cole o link da Chrome Web Store', icon: ICONS.puzzle, onEnter: add });
    const card = (e) => {
      const acts = h('div.x-acts');
      const idle = () => acts.replaceChildren(
        ...(e.options ? [UI.iconButton(ICONS.settings, { label: 'Opções', onClick: () => options(e) })] : []),
        UI.iconButton(e.pinned ? ICONS.pinOff : ICONS.pin, { label: e.pinned ? 'Tirar da barra' : 'Fixar na barra', active: e.pinned, onClick: () => send({ t: 'extPin', ext: e.id, on: !e.pinned }) }),
        UI.iconButton(ICONS.trash, { label: 'Remover', onClick: () => acts.replaceChildren(
          UI.button('Cancelar', { size: 'sm', variant: 'ghost', onClick: idle }),
          UI.button('Remover', { size: 'sm', variant: 'danger', onClick: () => { send({ t: 'extRemove', ext: e.id }); toast(`${e.name} removida`); } })) }),
        UI.toggle(e.enabled, (v) => send({ t: 'extToggle', ext: e.id, on: v }), { label: `Ligar ${e.name}` }));
      idle();
      return h('div.x-card' + (e.enabled ? '' : '.off'), null, icon(e),
        h('div.x-meta', null, h('b', null, e.name, h('small', null, ` ${e.version}`)), h('p', null, e.desc || (e.store ? '' : 'Carregada de uma pasta'))), acts);
    };
    const draw = () => box.replaceChildren(...(list.length ? list.map(card) : [UI.empty('Nenhuma extensão ainda. Abra a loja ou importe as do seu navegador antigo.')]));
    manager = draw; draw();
    sheet('Extensões', [
      h('div.x-add', null, f, UI.button('Adicionar', { variant: 'primary', onClick: () => add(f.input.value) })),
      box,
      UI.note('O bloqueador de anúncios (uBlock Origin) já vem no Solas e fica no escudo da barra.'),
      h('div.dlg-actions', null,
        UI.button('Carregar pasta', { variant: 'ghost', icon: ICONS.folder, onClick: () => send({ t: 'extFolder' }) }),
        list.length ? UI.button('Buscar atualizações', { variant: 'ghost', icon: I.reload, onClick: () => { send({ t: 'extUpdate' }); toast('Buscando atualizações…'); } }) : '',
        UI.button('Abrir a loja', { icon: ICONS.externalLink, onClick: store })),
    ], { width: 640, onClose: () => { manager = null; } });
  }

  function recv(m) {
    switch (m.t) {
      case 'extList': list = m.list || []; drawBar(); manager && manager(); break;
      case 'extFetching': toast('Baixando a extensão…', 6000); break;
      case 'extPrompt': $('#toast').classList.remove('on'); prompt(m.ext); break;
      case 'extPopupClosed': last.at = Date.now(); break;
      case 'extChecked': toast(m.n ? `${m.n} ${m.n === 1 ? 'extensão atualizada' : 'extensões atualizadas'}` : 'Tudo já está na última versão'); break;
      case 'extDone':
        ImportUI.recv(m);
        if (m.error) { if (!m.name || asked) toast(m.name ? `${m.name}: ${m.error}` : m.error[0].toUpperCase() + m.error.slice(1), 4200); }
        else if (asked) { toast(`${m.name} adicionada`); Sound.play('star'); }
        if (asked && m.name) asked--;
        break;
    }
  }

  function init() {
    if (BOOT.incognito) { $('#b-ext').hidden = true; return; }
    $('#b-ext').onclick = popover;
    send({ t: 'extList' });
  }
  return { init, panel, popover, recv, add: (ref) => send({ t: 'extAdd', ref }), has: (id) => list.some((e) => e.id === id) };
})();

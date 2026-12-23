'use strict';
/* ═══════════════════════════ Solas — Senhas e importação de navegadores ═══════════════════════════
 * Cofre no Rust (DPAPI). Aqui: gerenciador de senhas, importação (Chrome, Edge, Brave, Vivaldi,
 * Opera, Firefox + CSV) e o aviso "Salvar senha?" quando um login novo dá certo numa aba.
 * Só componentes do kit (UI.*) — depende de app.js (send, sheet, toast, Pop, settings…).
 */

const PwUI = (() => {
  let items = [];
  let never = [];
  let listEl = null;
  let query = '';
  const revealed = new Map(); // pid → senha visível (some ao fechar o painel)

  const fmtN = (n) => Number(n || 0).toLocaleString('pt-BR');

  /* ── gerenciador ── */
  function drawList() {
    if (!listEl) return;
    const q = query.trim().toLowerCase();
    const vis = q ? items.filter((c) => c.host.includes(q) || (c.user || '').toLowerCase().includes(q)) : items;
    if (!vis.length) {
      listEl.replaceChildren(UI.empty(items.length ? 'Nada encontrado.' : 'Nenhuma senha salva ainda. Importe de outro navegador ou entre num site pelo Solas.'));
      return;
    }
    listEl.replaceChildren(...vis.map((c) => {
      const pass = revealed.get(c.id);
      const passEl = h('span.pw-pass', null, pass != null ? pass : '••••••••••');
      return h('div.pw-item', null,
        favEl('', c.origin, c.host),
        h('div.pw-meta', null,
          h('span.pw-host', null, c.host),
          h('span.pw-user', null, c.user || '(sem usuário)')),
        passEl,
        h('div.pw-acts', null,
          UI.iconButton(pass != null ? ICONS.eyeOff : ICONS.eye, { label: pass != null ? 'Esconder' : 'Mostrar senha', onClick: () => {
            if (revealed.has(c.id)) { revealed.delete(c.id); drawList(); } else send({ t: 'pwReveal', pid: c.id });
          } }),
          UI.iconButton(ICONS.copy, { label: 'Copiar senha', onClick: () => send({ t: 'pwReveal', pid: c.id, copy: true }) }),
          UI.iconButton(ICONS.copyPlus, { label: 'Copiar usuário', onClick: () => { navigator.clipboard?.writeText(c.user || ''); toast('Usuário copiado'); } }),
          UI.iconButton(ICONS.trash, { label: 'Apagar', onClick: () => confirmDelete(c) })));
    }));
  }

  function confirmDelete(c) {
    sheet('Apagar senha?', [
      UI.note(`${c.user || '(sem usuário)'} em ${c.host}. Não dá para desfazer.`),
      h('div.dlg-actions', null,
        UI.button('Cancelar', { onClick: () => panel() }),
        UI.button('Apagar', { variant: 'danger', icon: ICONS.trash, onClick: () => { send({ t: 'pwDelete', pid: c.id }); revealed.delete(c.id); panel(); toast('Senha apagada'); } })),
    ], { width: 420 });
  }

  function panel() {
    revealed.clear();
    const qF = UI.field({ placeholder: 'Buscar site ou usuário', icon: I.search, value: query, onInput: (v) => { query = v; drawList(); } });
    qF.style.marginBottom = '8px';
    listEl = h('div.pw-list');
    const neverEl = h('div.chips');
    const drawNever = () => neverEl.replaceChildren(...(never.length
      ? never.map((x) => UI.chip(x, () => send({ t: 'pwNever', host: x, on: false })))
      : [UI.empty('Nenhum.')]));
    panel.drawNever = drawNever;
    drawNever();
    drawList();
    sheet('Senhas', [
      UI.row('Importar de outro navegador', 'Chrome, Edge, Brave, Opera, Vivaldi, Firefox ou um CSV', UI.button('Importar', { icon: I.download, onClick: () => ImportUI.panel() })),
      qF, listEl,
      h('div', { style: 'padding:10px 2px 0' }, h('small', { style: 'color:var(--text3);display:block;margin-bottom:8px' }, 'Nunca salvar nestes sites:'), neverEl),
    ], { width: 640, onClose: () => { listEl = null; revealed.clear(); } });
    send({ t: 'pwList' });
  }

  /* ── "Salvar senha?" ──
   * Cartão no canto da página: não escurece, não rouba o foco e some sozinho. O Rust só manda
   * depois que o login deu certo e se a senha não está nem no Cofre nem no navegador. */
  let card = null;
  function closeCard(a = 'expire', extra = {}) {
    if (!card) return;
    const { el, m, timer, ro } = card;
    card = null;
    clearTimeout(timer); ro.disconnect();
    UI.closeDropdown(true);
    send({ t: 'pwOfferReply', tab: m.id, a, ...extra });
    send({ t: 'uiCardRect' });
    el.classList.remove('in');
    BlurSync.kick(240);
    setTimeout(() => el.remove(), 200);
  }

  function offer(m) {
    closeCard();
    const hasVault = VaultUI.exists();
    let dest = hasVault && settings.pwDest !== 'browser' ? 'cofre' : 'browser';
    const user = m.update ? null : UI.field({ placeholder: 'Usuário ou e-mail', icon: ICONS.atSign, value: m.user || '', onEnter: () => go() });
    const master = UI.field({ placeholder: 'Senha mestra do Cofre', icon: ICONS.lock, onEnter: () => go() });
    master.input.type = 'password';
    const drawMaster = () => { master.hidden = m.update || dest !== 'cofre' || VaultUI.unlocked(); };
    const saveIt = () => closeCard('save', { dest, ...(user ? { user: user.input.value } : {}) });
    function go() {
      if (master.hidden) { saveIt(); return; }
      const v = master.input.value;
      if (!v) { master.input.focus(); return; }
      master.input.value = '';
      const mine = card;
      VaultUI.unlockThen(v, () => { if (card === mine) saveIt(); });
    }
    drawMaster();
    const el = h('section.glass.pw-card', { role: 'dialog', 'aria-label': m.update ? 'Atualizar senha' : 'Salvar senha' },
      h('header', null, favEl('', m.origin, m.host),
        h('div.pw-meta', null, h('b', null, m.update ? 'Atualizar a senha?' : 'Salvar a senha?'), h('span.pw-user', null, m.update && m.user ? `${m.user} · ${m.host}` : m.host)),
        UI.iconButton(ICONS.x, { label: 'Fechar', onClick: () => closeCard('dismiss') })),
      user,
      !m.update && hasVault ? UI.seg([['cofre', 'Cofre'], ['browser', 'Navegador']], dest, (v) => { dest = settings.pwDest = v; save('settings'); drawMaster(); }) : null,
      master,
      h('footer', null,
        m.update ? null : UI.button('Nunca neste site', { variant: 'ghost', onClick: () => { closeCard('never'); toast('Não vou mais perguntar neste site'); } }),
        h('span.sp'),
        UI.button('Agora não', { onClick: () => closeCard('dismiss') }),
        UI.button(m.update ? 'Atualizar' : 'Salvar', { variant: 'primary', onClick: go })));
    const place = () => {
      const s = $('#stage').getBoundingClientRect();
      el.style.top = s.top + 12 + 'px';
      el.style.right = Math.max(12, innerWidth - s.right + 12) + 'px';
      const r = { w: el.offsetWidth, h: el.offsetHeight, x: el.offsetLeft, y: el.offsetTop };
      send({ t: 'uiCardRect', ...r });
      BlurSync.kick(80);
    };
    const ro = new ResizeObserver(place);
    const mine = card = { el, m, ro, timer: 0 };
    const arm = () => { clearTimeout(mine.timer); mine.timer = setTimeout(() => { if (card === mine) closeCard(); }, 25000); };
    el.addEventListener('pointerenter', () => clearTimeout(mine.timer));
    el.addEventListener('pointerleave', () => { if (!el.contains(document.activeElement)) arm(); });
    el.addEventListener('focusin', () => clearTimeout(mine.timer));
    el.addEventListener('focusout', arm);
    el.addEventListener('keydown', (e) => { if (e.key === 'Escape') { e.stopPropagation(); closeCard('dismiss'); } });
    $('#layers').append(el);
    place();
    ro.observe(el); ro.observe($('#stage'));
    requestAnimationFrame(() => { el.classList.add('in'); BlurSync.kick(300); });
    Sound.play('pop');
    arm();
  }

  function recv(m) {
    switch (m.t) {
      case 'pwList':
        items = m.items || []; never = m.never || [];
        drawList(); panel.drawNever && panel.drawNever();
        break;
      case 'pwReveal':
        if (m.pass == null) { toast('Senha não encontrada'); break; }
        if (m.copy) { navigator.clipboard?.writeText(m.pass); toast('Senha copiada'); }
        else { revealed.set(m.pid, m.pass); drawList(); }
        break;
      case 'csvImported':
        if (m.error) toast(m.error, 3600);
        else { toast(`CSV: ${fmtN(m.added)} nova${m.added === 1 ? '' : 's'}, ${fmtN(m.updated)} atualizada${m.updated === 1 ? '' : 's'}. Agora apague o arquivo CSV.`, 4200); send({ t: 'pwList' }); }
        break;
      case 'pwOffer': offer(m); break;
      case 'pwSaved':
        if (m.ok) toast(m.update ? 'Senha atualizada' : m.cofre ? 'Senha salva no Cofre' : 'Senha salva');
        else { toast('Não consegui salvar: o Cofre está trancado', 3200); Sound.play('error'); }
        break;
    }
  }

  const sync = () => send({ t: 'pwSettings', offer: settings.pwOffer !== false, fill: settings.pwFill !== false, auto: settings.pwAuto !== false, accent: getComputedStyle(body).getPropertyValue('--accent').trim() });

  return { panel, recv, sync };
})();

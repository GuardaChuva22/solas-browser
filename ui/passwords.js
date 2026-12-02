'use strict';
/* ═══════════════════════════ Solas — Senhas e importação de navegadores ═══════════════════════════
 * Cofre no Rust (DPAPI). Aqui: gerenciador de senhas, importação (Chrome, Edge, Brave, Vivaldi,
 * Opera, Firefox + CSV) e o aviso "Salvar senha?" quando um login é enviado numa aba.
 * Só componentes do kit (UI.*) — depende de app.js (send, sheet, toast, Pop, settings…).
 */

const PwUI = (() => {
  let items = [];
  let never = [];
  let browsers = null;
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
      UI.row('Importar de outro navegador', 'Chrome, Edge, Brave, Opera, Vivaldi, Firefox ou um CSV', UI.button('Importar', { icon: I.download, onClick: () => importPanel() })),
      qF, listEl,
      h('div', { style: 'padding:10px 2px 0' }, h('small', { style: 'color:var(--text3);display:block;margin-bottom:8px' }, 'Nunca salvar nestes sites:'), neverEl),
    ], { width: 640, onClose: () => { listEl = null; revealed.clear(); } });
    send({ t: 'pwList' });
  }

  /* ── importação ── */
  function importPanel() {
    const body = h('div');
    const draw = () => {
      if (!browsers) { body.replaceChildren(UI.note('Procurando navegadores instalados…')); return; }
      const opts = browsers.map((b) => [b.key, b.browser, { hint: b.profile }]);
      let cur = opts.length ? opts[0][0] : '';
      const pick = { bookmarks: true, history: true, passwords: true };
      const sel = opts.length ? UI.select(opts, cur, (v) => { cur = v; syncFx(); }, { label: 'Navegador e perfil', width: 300 }) : null;
      const fxNote = UI.note('O Firefox protege as senhas com a chave dele: exporte em about:logins › ⋯ › Exportar logins e use “Importar CSV” abaixo.');
      const syncFx = () => { fxNote.style.display = (browsers.find((b) => b.key === cur)?.kind === 'firefox' && pick.passwords) ? '' : 'none'; };
      const csvBtn = UI.button('Importar CSV de senhas', { icon: I.download, onClick: () => pickCsv() });
      body.replaceChildren(
        opts.length ? UI.row('De onde', null, sel) : UI.note('Nenhum navegador encontrado neste usuário do Windows.'),
        opts.length ? UI.row('Favoritos', null, UI.toggle(true, (v) => { pick.bookmarks = v; })) : '',
        opts.length ? UI.row('Histórico', 'Até 4.000 sites mais recentes', UI.toggle(true, (v) => { pick.history = v; })) : '',
        opts.length ? UI.row('Senhas', 'Guardadas criptografadas (Windows DPAPI) só neste PC', UI.toggle(true, (v) => { pick.passwords = v; syncFx(); })) : '',
        fxNote,
        h('div.dlg-actions', null,
          csvBtn,
          opts.length ? UI.button('Importar', { variant: 'primary', icon: I.download, onClick: (e) => {
            if (!pick.bookmarks && !pick.history && !pick.passwords) { toast('Escolha o que importar'); return; }
            e.currentTarget.disabled = true;
            e.currentTarget.querySelector('span').textContent = 'Importando…';
            send({ t: 'browserImport', key: cur, ...pick });
          } }) : ''),
      );
      syncFx();
    };
    importPanel.draw = draw;
    sheet('Importar de outro navegador', [body,
      h('small', { style: 'color:var(--text3);display:block;margin-top:10px;line-height:1.5' },
        'Dica: feche o outro navegador antes, para o histórico vir completo. Logins dos sites (cookies) não vêm: entre de novo uma vez.')],
    { width: 520, onClose: () => { importPanel.draw = null; } });
    draw();
    send({ t: 'browsersScan' });
  }

  // Seletor de arquivo do Windows (o input fica escondido; o botão é do kit).
  function pickCsv() {
    const inp = h('input', { type: 'file', accept: '.csv,text/csv', style: 'display:none' });
    inp.addEventListener('change', () => {
      const f = inp.files && inp.files[0];
      inp.remove();
      if (!f) return;
      f.text().then((text) => { send({ t: 'pwImportCsv', text }); toast('Lendo o CSV…'); });
    });
    document.body.append(inp);
    inp.click();
  }

  function mergeImported(m) {
    let nb = 0, nh = 0;
    const have = new Set(bookmarks.map((b) => b.u));
    for (const b of m.bookmarks || []) {
      if (!have.has(b.u)) { bookmarks.push({ u: b.u, t: b.t }); have.add(b.u); nb++; }
    }
    for (const e of m.history || []) {
      const cur = histIdx.get(e.u);
      if (cur) { cur.n = Math.max(cur.n || 1, e.n || 1); if (!cur.t) cur.t = e.t; if ((e.ts || 0) > (cur.ts || 0)) cur.ts = e.ts; continue; }
      const it = { u: e.u, t: e.t, ts: e.ts || Date.now(), n: e.n || 1 };
      history.push(it); histIdx.set(e.u, it); nh++;
    }
    if (nh) {
      history.sort((a, b) => (b.ts || 0) - (a.ts || 0));
      if (history.length > 4000) for (const x of history.splice(4000)) histIdx.delete(x.u);
      save('history', 0);
    }
    if (nb) save('bookmarks', 0);
    return { nb, nh };
  }

  function importDone(m) {
    if (m.error) { toast(m.error, 3200); importPanel.draw && importPanel.draw(); return; }
    const { nb, nh } = mergeImported(m);
    const pw = m.pw || {};
    const lines = [];
    if (nb) lines.push(`${fmtN(nb)} favorito${nb > 1 ? 's' : ''}`);
    if (nh) lines.push(`${fmtN(nh)} site${nh > 1 ? 's' : ''} no histórico`);
    if (pw.added || pw.updated) lines.push(`${fmtN((pw.added || 0) + (pw.updated || 0))} senha${(pw.added + pw.updated) > 1 ? 's' : ''}`);
    const kids = [UI.note(lines.length ? `Importado do ${m.browser}: ${lines.join(' · ')}.` : `Nada novo para importar do ${m.browser}.`)];
    if (pw.locked) {
      kids.push(UI.note(`${fmtN(pw.locked)} senha${pw.locked > 1 ? 's estão protegidas' : ' está protegida'} pelo ${m.browser} e não dá para ler direto. Abra as senhas do ${m.browser} › Exportar senhas, e importe o CSV aqui. Depois apague o arquivo.`));
    }
    if (pw.note === 'firefox') {
      kids.push(UI.note('Senhas do Firefox: exporte em about:logins › ⋯ › Exportar logins e importe o CSV aqui. Depois apague o arquivo.'));
    }
    kids.push(h('div.dlg-actions', null,
      (pw.locked || pw.note) ? UI.button('Importar CSV de senhas', { icon: I.download, onClick: () => pickCsv() }) : '',
      UI.button('Ver senhas', { onClick: () => panel() }),
      UI.button('Pronto', { variant: 'primary', onClick: () => Pop.hide() })));
    sheet('Importação concluída', kids, { width: 480 });
    Sound.play('star');
    render();
  }

  /* ── "Salvar senha?" ── */
  function offer(m) {
    const reply = (a) => { send({ t: 'pwOfferReply', tab: m.id, a }); Pop.hide(); };
    sheet(m.update ? 'Atualizar a senha?' : 'Salvar a senha?', [
      UI.note(`${m.user || '(sem usuário)'} em ${m.host}`),
      UI.row('Preencher sozinho da próxima vez', 'Fica só neste PC, criptografada', null),
      h('div.dlg-actions', null,
        m.update ? '' : UI.button('Nunca neste site', { onClick: () => { reply('never'); toast('Não vou mais perguntar neste site'); } }),
        UI.button('Agora não', { onClick: () => reply('dismiss') }),
        UI.button(m.update ? 'Atualizar' : 'Salvar', { variant: 'primary', onClick: () => { reply('save'); toast('Senha salva'); } })),
    ], { width: 420, onClose: () => send({ t: 'pwOfferReply', tab: m.id, a: 'dismiss' }) });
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
      case 'browsers': browsers = m.list || []; importPanel.draw && importPanel.draw(); break;
      case 'imported': importDone(m); break;
      case 'csvImported':
        if (m.error) toast(m.error, 3600);
        else { toast(`CSV: ${fmtN(m.added)} nova${m.added === 1 ? '' : 's'}, ${fmtN(m.updated)} atualizada${m.updated === 1 ? '' : 's'}. Agora apague o arquivo CSV.`, 4200); send({ t: 'pwList' }); }
        break;
      case 'pwOffer': offer(m); break;
    }
  }

  const sync = () => send({ t: 'pwSettings', offer: settings.pwOffer !== false, fill: settings.pwFill !== false });

  return { panel, importPanel, recv, sync };
})();

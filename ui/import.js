'use strict';
/* ═══════════════════════════ Solas — importar de outros navegadores ═══════════════════════════
 * A mesma tela serve às Configurações e às boas-vindas (ImportUI.view). O Rust (importer.rs) lê os
 * perfis; favoritos, histórico, abas e buscador voltam para cá, que é quem guarda essas listas.
 * Também mora aqui o painel de favoritos (com pastas).
 */

const ImportUI = (() => {
  let browsers = null;            // [{ key, browser, profile, kind, icon }]
  const exts = new Map();         // key → [{ id, name }]
  const picked = new Set();
  const want = { bookmarks: true, history: true, passwords: true, cookies: true, tabs: true, addresses: true, search: true, extensions: true };
  let live = null;                // tela aberta: { body, onDone }
  let run = null;                 // importação em andamento
  let phase = 'pick';

  const KINDS = [
    ['bookmarks', 'Favoritos', ICONS.star], ['history', 'Histórico', ICONS.history], ['passwords', 'Senhas', ICONS.lock],
    ['cookies', 'Contas logadas', ICONS.shieldCheck], ['tabs', 'Abas abertas', ICONS.appWindow], ['addresses', 'Endereços', ICONS.mapPin],
    ['search', 'Buscador padrão', ICONS.search], ['extensions', 'Extensões', ICONS.puzzle],
  ];
  const num = (n) => Number(n || 0).toLocaleString('pt-BR');
  const plural = (n, one, many) => `${num(n)} ${n === 1 ? one : many}`;
  // Dois perfis do mesmo navegador não podem virar dois espaços com o mesmo nome.
  const wsName = (m) => {
    const b = (browsers || []).find((x) => x.key === m.key), n = m.browser.replace(/^(Google|Microsoft) /, '');
    const twin = (browsers || []).filter((x) => x.browser === (b || {}).browser).length > 1;
    return twin && b.profile ? `${n} · ${b.profile}` : n;
  };
  const nameOf = (b) => `${b.browser}${b.profile && b.profile !== 'Padrão' ? ` · ${b.profile}` : ''}`;

  /* ── escolher ── */
  function profileCard(b) {
    const on = picked.has(b.key);
    const el = h('button.im-prof' + (on ? '.on' : ''), { type: 'button', role: 'checkbox', 'aria-checked': String(on) },
      b.icon ? h('img', { src: b.icon, alt: '' }) : h('span.im-letter', null, b.browser.replace(/^(Google|Microsoft) /, '')[0]),
      h('span.im-name', null, h('b', null, b.browser), h('small', null, b.profile || 'Padrão')),
      h('span.im-check', null, svg(ICONS.check)));
    el.addEventListener('click', () => {
      const v = !picked.has(b.key);
      if (v) { picked.add(b.key); askExts(b.key); } else picked.delete(b.key);
      el.classList.toggle('on', v); el.setAttribute('aria-checked', String(v));
      Sound.play('tick'); drawFoot();
    });
    return el;
  }
  function kindChip([k, label, icon]) {
    const el = h('button.im-kind' + (want[k] ? '.on' : ''), { type: 'button', role: 'checkbox', 'aria-checked': String(want[k]) }, svg(icon), h('span', null, label));
    el.addEventListener('click', () => {
      want[k] = !want[k];
      el.classList.toggle('on', want[k]); el.setAttribute('aria-checked', String(want[k]));
      Sound.play('tick'); drawFoot();
    });
    return el;
  }
  const askExts = (key) => { if (!exts.has(key)) { exts.set(key, []); send({ t: 'importExts', key }); } };
  const pickedExts = () => {
    const m = new Map();
    if (want.extensions) for (const k of picked) for (const e of exts.get(k) || []) m.set(e.id, e.name);
    return [...m.values()];
  };

  function drawFoot() {
    if (!live || phase !== 'pick' || !live.foot) return;
    const chosen = (browsers || []).filter((b) => picked.has(b.key));
    const names = pickedExts();
    const notes = [];
    if (names.length) notes.push(`Extensões que vêm: ${names.slice(0, 6).join(', ')}${names.length > 6 ? ` e mais ${names.length - 6}` : ''}. Elas mantêm as permissões que já tinham.`);
    if (want.passwords && chosen.some((b) => b.kind === 'firefox')) notes.push('As senhas do Firefox entram por CSV: about:logins › ⋯ › Exportar logins.');
    if (want.cookies && chosen.some((b) => b.kind !== 'firefox')) notes.push('Contas logadas: feche o navegador de origem antes. O Solas abre uma sessão dele por alguns segundos, sem janela, só para trazer as sessões.');
    if (want.cookies && chosen.some((b) => b.kind === 'firefox')) notes.push('As contas logadas do Firefox ainda não migram (só Chrome, Edge, Brave e Vivaldi).');
    live.foot.replaceChildren(
      h('div.im-notes', null, notes.map((n) => UI.note(n))),
      h('div.dlg-actions', null,
        UI.button('Importar CSV de senhas', { variant: 'ghost', onClick: pickCsv }),
        UI.button(chosen.length > 1 ? `Importar ${chosen.length} perfis` : 'Importar', {
          variant: 'primary', icon: I.download, disabled: !chosen.length || !Object.values(want).some(Boolean), onClick: () => start(chosen),
        })));
  }

  function draw() {
    if (!live) return;
    if (phase === 'run') return drawRun();
    if (phase === 'done') return drawDone();
    if (!browsers) { live.body.replaceChildren(UI.note('Procurando navegadores neste PC…')); return; }
    live.foot = h('div');
    live.body.replaceChildren(
      browsers.length ? h('div.im-profs', { role: 'group', 'aria-label': 'Navegadores e perfis' }, browsers.map(profileCard)) : UI.note('Nenhum outro navegador encontrado neste usuário do Windows. Você ainda pode importar um CSV de senhas.'),
      browsers.length ? h('div.im-kinds', { role: 'group', 'aria-label': 'O que importar' }, KINDS.map(kindChip)) : '',
      live.foot);
    drawFoot();
  }

  /* ── importar ── */
  function start(list) {
    run = { list, i: 0, bookmarks: 0, history: 0, tabs: 0, pw: 0, cookies: 0, cookiesFail: [], cookiesFirefox: false, addresses: 0, exts: 0, extNeed: 0, extFail: [], locked: [], firefox: false, errors: [], search: '' };
    phase = 'run'; draw(); next();
  }
  function next() {
    const b = run.list[run.i];
    if (!b) {
      const keys = want.extensions ? run.list.filter((x) => x.kind !== 'firefox' && (exts.get(x.key) || []).length).map((x) => x.key) : [];
      if (keys.length && !run.extKeys) { run.extKeys = keys; draw(); nextExt(); return; }
      finish(); return;
    }
    draw();
    send({ t: 'browserImport', key: b.key, ...want });
  }
  // Um perfil por vez: o mesmo ID em dois perfis não baixa duas vezes.
  function nextExt() {
    if (run.exts + run.extFail.length < run.extNeed) return; // o motor ainda está instalando
    const key = run.extKeys.shift();
    run.extBusy = !!key;
    if (key) send({ t: 'extImport', key }); else finish();
  }
  function finish() {
    phase = 'done';
    Sound.play('star');
    render(); syncStage();
    if (live) draw(); else toast('Importação concluída');
  }
  function drawRun() {
    const b = run.list[run.i];
    const p = (run.i + (b ? 0.4 : 0)) / (run.list.length + (want.extensions ? 1 : 0));
    live.body.replaceChildren(h('div.im-run', { 'aria-live': 'polite' },
      h('div.im-spin', { html: '<svg viewBox="0 0 48 48" aria-hidden="true"><circle cx="24" cy="24" r="20"/><circle cx="24" cy="24" r="20" class="a"/></svg>' }),
      h('b', null, b ? `Trazendo ${nameOf(b)}` : 'Instalando as extensões'),
      h('small', null, b ? 'O outro navegador não é alterado.' : 'Baixando cada uma direto da Chrome Web Store.'),
      h('div.im-bar', null, h('span', { style: `transform:scaleX(${p})` }))));
  }

  function merge(m) {
    // favoritos (quem já estava aqui sem pasta ganha a pasta)
    const have = new Map(bookmarks.map((b) => [b.u, b]));
    for (const b of m.bookmarks || []) {
      const cur = have.get(b.u);
      const d = b.d && b.d.length ? b.d : undefined;
      if (cur) { if (d && !cur.d) cur.d = d; if (!cur.f && b.f) cur.f = b.f; continue; }
      const it = { u: b.u, t: b.t, f: b.f, d };
      bookmarks.push(it); have.set(b.u, it); run.bookmarks++;
    }
    for (const e of m.history || []) {
      const cur = histIdx.get(e.u);
      if (cur) { cur.n = Math.max(cur.n || 1, e.n || 1); cur.t = cur.t || e.t; cur.f = cur.f || e.f; cur.ts = Math.max(cur.ts || 0, e.ts || 0); continue; }
      const it = { u: e.u, t: e.t, f: e.f, ts: e.ts || Date.now(), n: e.n || 1 };
      history.push(it); histIdx.set(e.u, it); run.history++;
    }
    if ((m.history || []).length) {
      history.sort((a, b) => (b.ts || 0) - (a.ts || 0));
      if (history.length > HIST_MAX) for (const x of history.splice(HIST_MAX)) histIdx.delete(x.u);
      save('history', 0);
    }
    if ((m.bookmarks || []).length) { save('bookmarks', 0); BmBar.render(); }
    // abas: um espaço próprio; cada uma só carrega quando for aberta
    const open = new Set(Object.values(S.tabs).map((t) => t.url));
    const tabs = (m.tabs || []).filter((t) => !open.has(t.u));
    if (tabs.length) {
      const id = 'w' + (S.wseq = (S.wseq || S.ws.length + 1) + 1);
      const w = { id, name: wsName(m), icon: '📥', active: null, mru: [], tabs: [] };
      for (const t of tabs.sort((a, b) => (b.p ? 1 : 0) - (a.p ? 1 : 0))) {
        const tid = 't' + S.seq++;
        S.tabs[tid] = { id: tid, url: t.u, title: t.t || hostOf(t.u), fav: histIdx.get(t.u)?.f || '', pinned: !!t.p, ws: id };
        w.tabs.push(tid);
      }
      w.active = w.tabs[0]; w.mru = [...w.tabs];
      S.ws.push(w); run.tabs += tabs.length;
      save('session', 0);
    }
    if (m.search && SEARCH[m.search] && !run.search) { run.search = m.search; settings.search = m.search; save('settings'); }
  }

  function drawDone() {
    const r = run;
    const got = [
      [r.bookmarks, ICONS.star, plural(r.bookmarks, 'favorito', 'favoritos')], [r.history, ICONS.history, `${plural(r.history, 'site', 'sites')} no histórico`],
      [r.pw, ICONS.lock, plural(r.pw, 'senha', 'senhas')], [r.cookies, ICONS.shieldCheck, `${plural(r.cookies, 'cookie de sessão', 'cookies de sessão')} (contas logadas)`],
      [r.tabs, ICONS.appWindow, plural(r.tabs, 'aba', 'abas')],
      [r.addresses, ICONS.mapPin, plural(r.addresses, 'endereço', 'endereços')], [r.exts, ICONS.puzzle, plural(r.exts, 'extensão', 'extensões')],
      [r.search ? 1 : 0, ICONS.search, `Busca pelo ${SEARCH[r.search]?.name}`],
    ].filter((x) => x[0]);
    const locked = r.locked.reduce((a, x) => a + x.n, 0);
    const kids = [
      got.length ? h('div.im-got', null, got.map(([, ic, text], i) => h('div', { style: `--i:${i}` }, svg(ic), h('span', null, text)))) : UI.note('Nada novo: tudo o que foi encontrado já estava no Solas.'),
    ];
    if (locked) {
      kids.push(h('div.im-steps', null,
        h('b', null, `Faltam ${plural(locked, 'senha', 'senhas')} de ${r.locked.map((x) => x.name).join(' e ')}`),
        h('p', null, 'O navegador tranca as senhas com uma chave só dele, então elas saem pela exportação oficial:'),
        h('ol', null, h('li', null, 'No outro navegador, abra as configurações do gerenciador de senhas.'), h('li', null, 'Escolha “Exportar senhas” e salve o arquivo.'), h('li', null, 'Importe o arquivo aqui e depois apague-o.')),
        UI.button('Importar CSV de senhas', { icon: I.download, onClick: pickCsv })));
    } else if (r.firefox) {
      kids.push(UI.note('Senhas do Firefox: exporte em about:logins › ⋯ › Exportar logins e importe o CSV aqui.'));
    }
    for (const e of [...r.errors, ...r.extFail, ...r.cookiesFail]) kids.push(UI.note(e));
    if (r.cookies) kids.push(UI.note('Contas logadas trazidas: abra os sites no Solas para confirmar. Em alguns, por segurança, pode ser preciso entrar de novo.'));
    else if (want.cookies && !r.cookiesFail.length && !r.cookiesFirefox) kids.push(UI.note('Nenhuma conta logada nova: ou não havia sessões, ou elas já estavam no Solas.'));
    else if (!want.cookies) kids.push(UI.note('Os logins dos sites não vieram: marque “Contas logadas” para trazer as sessões abertas.'));
    kids.push(h('div.dlg-actions', null,
      UI.button('Importar mais', { variant: 'ghost', onClick: () => { phase = 'pick'; picked.clear(); draw(); } }),
      live.onDone ? '' : UI.button('Pronto', { variant: 'primary', onClick: () => Pop.hide() })));
    live.body.replaceChildren(...kids);
    live.onDone && live.onDone();
  }

  /* ── telas ── */
  function view({ onDone = null } = {}) {
    const body = h('div.im');
    live = { body, onDone };
    if (phase === 'done') { phase = 'pick'; picked.clear(); }
    draw();
    send({ t: 'browsersScan' });
    return body;
  }
  const leave = (body) => { if (live && live.body === body) live = null; };
  function panel() {
    const body = view();
    sheet('Importar de outro navegador', [body], { width: 620, onClose: () => leave(body) });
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

  function recv(m) {
    switch (m.t) {
      case 'browsers':
        browsers = m.list || [];
        for (const k of [...picked]) if (!browsers.some((b) => b.key === k)) picked.delete(k);
        if (phase === 'pick') draw();
        break;
      case 'importExts': exts.set(m.key, m.list || []); drawFoot(); break;
      case 'imported': {
        if (!run || phase !== 'run' || run.list[run.i]?.key !== m.key) break;
        const b = run.list[run.i];
        if (m.error) run.errors.push(`${nameOf(b)}: ${m.error}`);
        else {
          merge(m);
          const pw = m.pw || {};
          run.pw += (pw.added || 0) + (pw.updated || 0);
          run.addresses += m.addresses || 0;
          run.cookies += m.cookies || 0;
          if (m.cookiesFailed) run.cookiesFail.push(`${nameOf(b)}: ${m.cookiesFailed}`);
          run.cookiesFirefox = run.cookiesFirefox || !!m.cookiesFirefox;
          if (pw.locked) run.locked.push({ name: nameOf(b), n: pw.locked });
          run.firefox = run.firefox || !!pw.firefox;
        }
        run.i++; next();
        break;
      }
      case 'extDone':
        if (!run || !run.extKeys || phase !== 'run' || !m.name) break;
        if (m.error) run.extFail.push(`${m.name}: ${m.error}.`); else run.exts++;
        if (!run.extBusy) nextExt();
        break;
      case 'extImported': if (run && phase === 'run') { run.extBusy = false; run.extNeed += m.n || 0; nextExt(); } break;
    }
  }

  return { panel, view, leave, recv, pickCsv, done: () => phase === 'done' };
})();

/* ── favoritos com pastas ── */
function bookmarksPanel() {
  const closed = new Set();
  let q = '';
  const list = h('div.bm-list');
  const open = (u) => { Pop.hide({ instant: true }); const t = activeTab(); if (t && !t.url) go(u); else newTab(u); };
  const row = (b, depth) => {
    const el = h('div.hist-item.bm-item', { style: `--d:${depth}`, title: b.u }, favEl(b.f, b.u, b.t), h('span.ht', null, b.t || hostOf(b.u)), h('span.hu', null, hostOf(b.u)),
      UI.iconButton(ICONS.pencil, { label: 'Editar', onClick: (e) => { e.stopPropagation(); bookmarkEdit(b, () => bookmarksPanel()); } }),
      UI.iconButton(ICONS.trash, { label: 'Remover', onClick: (e) => { e.stopPropagation(); bookmarks = bookmarks.filter((x) => x !== b); saveBookmarks(); draw(); } }));
    el.addEventListener('click', () => open(b.u));
    return el;
  };
  function draw() {
    const s = q.trim().toLowerCase();
    if (s) {
      const hit = bookmarks.filter((b) => (b.t || '').toLowerCase().includes(s) || b.u.toLowerCase().includes(s)).slice(0, 300);
      list.replaceChildren(...(hit.length ? hit.map((b) => row(b, 0)) : [UI.empty('Nada encontrado.')]));
      return;
    }
    const root = { dirs: new Map(), items: [] };
    for (const b of bookmarks) {
      let n = root;
      for (const d of b.d || []) { if (!n.dirs.has(d)) n.dirs.set(d, { dirs: new Map(), items: [] }); n = n.dirs.get(d); }
      n.items.push(b);
    }
    const out = [];
    const count = (n) => n.items.length + [...n.dirs.values()].reduce((a, x) => a + count(x), 0);
    const walk = (n, path, depth) => {
      for (const b of n.items) out.push(row(b, depth));
      for (const [name, sub] of n.dirs) {
        const key = [...path, name].join('\u0000');
        const isOpen = !closed.has(key) && (depth > 0 || out.length < 400);
        const el = h('button.bm-dir' + (isOpen ? '.open' : ''), { type: 'button', style: `--d:${depth}`, 'aria-expanded': String(isOpen) },
          svg(ICONS.chevronRight), svg(ICONS.folder), h('span', null, name), h('small', null, String(count(sub))));
        el.addEventListener('click', () => { if (closed.has(key)) closed.delete(key); else closed.add(key); Sound.play('tick'); draw(); });
        out.push(el);
        if (isOpen) walk(sub, [...path, name], depth + 1);
      }
    };
    walk(root, [], 0);
    list.replaceChildren(...(out.length ? out : [UI.empty('Nenhum favorito ainda. Use a estrela na barra de endereço ou importe de outro navegador.')]));
  }
  const f = UI.field({ placeholder: 'Buscar nos favoritos', icon: I.search, autofocus: true, onInput: (v) => { q = v; draw(); } });
  draw();
  sheet('Favoritos', [f, list, h('div.dlg-actions', null, UI.button('Importar de outro navegador', { icon: I.download, onClick: () => ImportUI.panel() }))], { width: 640 });
}

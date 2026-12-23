/* ═══════════════════════════ Solas — recursos de navegação ═══════════════════════════
 * Barra e edição de favoritos, limpeza por período, painel do site, buscas com atalho e link sob o mouse.
 */

/* ── favoritos ── */

const bmPath = (b) => (b.d || []).join('/');
function saveBookmarks() { save('bookmarks'); renderAddress(); BmBar.render(); }

function openBookmark(u, inNew = false) {
  const t = activeTab();
  if (inNew) newTab(u, { activate: false, after: t?.id }); else go(u);
}

function bookmarkEdit(b, done = null) {
  const name = UI.field({ value: b.t || '', placeholder: 'Nome', autofocus: true });
  const url = UI.field({ value: b.u, placeholder: 'https://…' });
  const dir = UI.field({ value: bmPath(b), placeholder: 'Sem pasta' });
  const ok = () => {
    const u = resolveInput(url.input.value);
    if (!u || isSearchUrl(u)) { toast('Endereço inválido'); Sound.play('error'); return; }
    if (u !== b.u && bookmarks.some((x) => x.u === u)) { toast('Esse endereço já está nos favoritos'); return; }
    if (u !== b.u) b.f = '';
    b.u = u; b.t = name.input.value.trim() || hostOf(u);
    const d = dir.input.value.split('/').map((s) => s.trim()).filter(Boolean);
    if (d.length) b.d = d; else delete b.d;
    saveBookmarks();
    Pop.hide(); done && done();
  };
  for (const f of [name, url, dir]) f.input.addEventListener('keydown', (e) => { if (e.key === 'Enter') ok(); });
  sheet('Editar favorito', [
    UI.row('Nome', null, name), UI.row('Endereço', null, url), UI.row('Pasta', 'Use / para subpastas', dir),
    UI.actions(
      UI.button('Remover', { variant: 'danger', onClick: () => { bookmarks = bookmarks.filter((x) => x !== b); saveBookmarks(); Pop.hide(); done && done(); } }),
      UI.button('Salvar', { variant: 'primary', onClick: ok })),
  ], { width: 460 });
}

const BmBar = {
  on: () => settings.bmBar && !settings.focus && !BOOT.incognito,
  render() {
    const el = $('#bmbar');
    el.hidden = !this.on();
    if (el.hidden) return;
    const dirs = new Map(), out = [];
    for (const b of bookmarks) {
      const d = b.d?.[0];
      if (!d) out.push(this.item(b));
      else if (!dirs.has(d)) { dirs.set(d, true); out.push(this.dir(d)); }
      if (out.length >= 60) break; // o resto não cabe em tela nenhuma
    }
    el.replaceChildren(...(out.length ? out : [h('span.bm-none', null, 'Favorite uma página com Ctrl+D para ela aparecer aqui')]));
  },
  item(b) {
    const el = h('button.bmb', { title: `${b.t || ''}\n${b.u}`, draggable: 'true' }, favEl(b.f, b.u, b.t), h('span', null, b.t || hostOf(b.u)));
    el.addEventListener('click', (e) => openBookmark(b.u, e.ctrlKey));
    el.addEventListener('mousedown', (e) => { if (e.button === 1) e.preventDefault(); });
    el.addEventListener('auxclick', (e) => { if (e.button === 1) openBookmark(b.u, true); });
    el.addEventListener('contextmenu', (e) => { e.preventDefault(); this.menu(b, { x: e.clientX, y: e.clientY }); });
    el.addEventListener('dragstart', (e) => { this.drag = b; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', b.u); });
    el.addEventListener('dragend', () => { this.drag = null; });
    el.addEventListener('dragover', (e) => { if (this.drag && this.drag !== b) { e.preventDefault(); el.classList.add('drop'); } });
    el.addEventListener('dragleave', () => el.classList.remove('drop'));
    el.addEventListener('drop', (e) => {
      e.preventDefault();
      const from = this.drag; this.drag = null;
      if (!from || from === b) return;
      const right = bookmarks.indexOf(from) < bookmarks.indexOf(b);
      bookmarks = bookmarks.filter((x) => x !== from);
      bookmarks.splice(bookmarks.indexOf(b) + (right ? 1 : 0), 0, from);
      saveBookmarks(); Sound.play('tick');
    });
    return el;
  },
  dir(name) {
    const el = h('button.bmb', { title: name }, svg(ICONS.folder), h('span', null, name));
    const show = () => this.folder([name], el);
    el.addEventListener('click', show);
    el.addEventListener('dragover', (e) => { if (this.drag) { e.preventDefault(); el.classList.add('drop'); } });
    el.addEventListener('dragleave', () => el.classList.remove('drop'));
    el.addEventListener('drop', (e) => { e.preventDefault(); if (this.drag) { this.drag.d = [name]; this.drag = null; saveBookmarks(); Sound.play('tick'); } });
    return el;
  },
  folder(path, anchor) {
    const subs = new Set(), items = [];
    for (const b of bookmarks) {
      const d = b.d || [];
      if (!path.every((p, i) => d[i] === p)) continue;
      if (d.length > path.length) subs.add(d[path.length]); else items.push(b);
    }
    menu([
      ...[...subs].map((s) => ({ label: s, icon: ICONS.folder, run: () => this.folder([...path, s], anchor) })),
      ...items.map((b) => ({ label: b.t || hostOf(b.u), icon: I.globe, run: () => openBookmark(b.u) })),
    ], anchor);
    Pop.cur.el.classList.add('bm-menu');
  },
  menu(b, at) {
    menu([
      { label: 'Abrir em nova aba', icon: I.plus, run: () => openBookmark(b.u, true) },
      { label: 'Copiar endereço', icon: I.copy, run: () => { navigator.clipboard.writeText(b.u); toast('Endereço copiado'); } },
      '-',
      { label: 'Editar…', icon: I.edit, run: () => bookmarkEdit(b) },
      { label: 'Remover', icon: I.trash, danger: true, run: () => { bookmarks = bookmarks.filter((x) => x !== b); saveBookmarks(); } },
    ], at);
  },
  toggle() {
    settings.bmBar = !settings.bmBar;
    layout(); save('settings'); Sound.play('toggle');
  },
};

/* mudanças vindas de janelas anônimas */
function applyBookmarkOps(ops) {
  for (const o of ops) {
    if (o.del) { bookmarks = bookmarks.filter((b) => b.u !== o.del); continue; }
    if (!o.put?.u) continue;
    const old = bookmarks.find((b) => b.u === o.put.u);
    if (old) Object.assign(old, o.put); else bookmarks.unshift(o.put);
  }
  if (ops.length) saveBookmarks();
}

/* ── limpar dados por período ── */

function clearDataPanel() {
  const HOUR = 3600e3;
  let span = String(HOUR);
  const want = { history: true, cookies: false, cache: true };
  const box = (k, label, sub) => UI.row(label, sub, UI.toggle(want[k], (v) => { want[k] = v; }, { label }));
  sheet('Limpar dados de navegação', [
    UI.row('Período', null, UI.select([[String(HOUR), 'Última hora'], [String(24 * HOUR), 'Últimas 24 horas'], [String(7 * 24 * HOUR), 'Últimos 7 dias'],
      [String(28 * 24 * HOUR), 'Últimas 4 semanas'], ['0', 'Todo o período']], span, (v) => { span = v; }, { label: 'Período' })),
    box('history', 'Histórico', 'Páginas visitadas'),
    box('cookies', 'Cookies e dados de sites', 'Você sai das contas nos sites, inclusive do WhatsApp da gaveta'),
    box('cache', 'Imagens e arquivos em cache', 'Alguns sites abrem mais devagar na próxima visita'),
    UI.actions(
      UI.button('Cancelar', { onClick: () => Pop.hide() }),
      UI.button('Limpar', { variant: 'danger', onClick: () => {
        const since = +span ? Date.now() - span : 0;
        if (want.history) {
          history = since ? history.filter((e) => e.ts < since) : [];
          histIdx.clear(); for (const e of history) histIdx.set(e.u, e);
          save('history', 0);
        }
        if (want.cookies || want.cache) send({ t: 'clearData', cookies: want.cookies, cache: want.cache, since: since / 1000 });
        else if (want.history) toast('Histórico limpo');
        Pop.hide();
      } })),
  ], { width: 480 });
}

/* ── painel do site ── */

const PERMS = [[2, 'Câmera'], [1, 'Microfone'], [3, 'Localização'], [4, 'Notificações'], [6, 'Área de transferência'], [7, 'Vários downloads']];
const SitePanel = {
  id: null, el: null,
  open() {
    const t = activeTab(), u = t && parseUrl(t.url);
    if (!u || !/^https?:$/.test(u.protocol) || rt(t).managed) return;
    const safe = u.protocol === 'https:';
    this.id = t.id;
    this.cert = h('small', null, safe ? 'Lendo o certificado…' : 'Não digite senhas nem cartões aqui');
    this.count = h('small', null, 'Contando cookies…');
    this.perms = h('div', null);
    let armed = false;
    const wipe = UI.button('Apagar', { variant: 'danger', onClick: () => {
      if (!armed) { armed = true; wipe.textContent = 'Apagar mesmo?'; return; }
      send({ t: 'siteClear', id: t.id }); Pop.hide(); toast('Dados do site apagados');
    } });
    const el = h('div.glass.shield-panel.site-panel', null,
      h('div.sp-top', null, h('div.sp-ico' + (safe ? '' : '.off'), null, svg(ICONS.lock)),
        h('div', null, h('h3', null, u.hostname.replace(/^www\./, '')), h('p', null, safe ? 'Conexão segura' : 'Conexão não segura'))),
      h('div.site-cert', null, this.cert),
      this.perms,
      h('div.row', null, h('div.rl', null, 'Cookies e dados', this.count), wipe));
    Pop.show(el, { mode: 'dim', anchor: $('#o-lock'), onClose: () => { this.id = null; } });
    Sound.play('open');
    send({ t: 'siteInfo', id: t.id });
  },
  recv(m) {
    if (m.id !== this.id) return;
    if (m.cookies !== undefined) this.count.textContent = m.cookies === 1 ? '1 cookie' : `${m.cookies} cookies`;
    if (m.cert) this.cert.textContent = `Certificado de ${m.cert.name || 'nome não informado'} · emitido por ${m.cert.issuer || '—'} · válido até ${new Date(m.cert.until).toLocaleDateString('pt-BR')}`;
    if (m.perms) {
      const id = m.id;
      this.perms.replaceChildren(...PERMS.map(([k, label]) => UI.row(label, null,
        UI.select([['0', 'Perguntar'], ['1', 'Permitir'], ['2', 'Bloquear']], String(m.perms[k] || 0),
          (v) => { send({ t: 'sitePerm', id, kind: k, state: +v }); toast('Vale ao recarregar a página'); }, { label }))));
    }
  },
};

/* ── buscas com atalho: "yt gatos" ── */

function engineMatch(q) {
  const m = /^(\S+)\s+(\S.*)$/.exec(q.trim());
  const e = m && (settings.engines || []).find((x) => x.k === m[1].toLowerCase());
  return e ? { kind: 'eng', e, q: m[2] } : null;
}
const engineUrl = (e, q) => e.u.replace('%s', () => encodeURIComponent(q));

function enginesPanel() {
  const list = h('div');
  const k = UI.field({ placeholder: 'yt', width: 80 }), n = UI.field({ placeholder: 'Nome', width: 130 }), u = UI.field({ placeholder: 'https://site.com/busca?q=%s' });
  const draw = () => list.replaceChildren(...(settings.engines.length ? settings.engines.map((e) =>
    UI.row(h('span', null, UI.kbd(e.k), ' ', e.n), e.u, UI.iconButton(ICONS.trash, { label: 'Remover', onClick: () => { settings.engines = settings.engines.filter((x) => x !== e); save('settings'); draw(); } })))
    : [UI.empty('Nenhuma busca com atalho.')]));
  const add = () => {
    const key = k.input.value.trim().toLowerCase(), url = u.input.value.trim();
    if (!key || /\s/.test(key)) return toast('Escolha um atalho sem espaços');
    if (!/^https?:\/\//.test(url) || !url.includes('%s') || !parseUrl(url)) return toast('O endereço precisa começar com https:// e ter %s no lugar da busca');
    settings.engines = [...settings.engines.filter((x) => x.k !== key), { k: key, n: n.input.value.trim() || hostOf(url), u: url }];
    save('settings'); draw(); Sound.play('star');
    for (const f of [k, n, u]) { f.input.value = ''; f.classList.remove('filled'); }
  };
  draw();
  sheet('Buscas com atalho', [UI.note('Na barra de endereço, digite o atalho, um espaço e a busca. Exemplo: yt gatos'), list,
    h('div.eng-add', null, k, n, u, UI.button('Adicionar', { variant: 'primary', onClick: add }))], { width: 600 });
}

/* ── sugestões do buscador ── */

const Suggest = {
  q: '', list: [], timer: 0,
  ask(q, looksUrl) {
    clearTimeout(this.timer);
    q = q.trim();
    if (q === this.q) return;
    if (!settings.suggest || BOOT.incognito || q.length < 2 || q.startsWith('@') || looksUrl || engineMatch(q)) { this.q = ''; this.list = []; return; }
    this.timer = setTimeout(() => send({ t: 'suggest', q, engine: settings.search }), 140);
  },
  recv(m) {
    if (!Pal.open || $('#o-input').value.trim() !== m.q) return;
    this.q = m.q; this.list = m.list;
    // Só acrescenta: não mexe na seleção nem no que já está na lista.
    const have = new Set(Pal.items.filter((x) => x.kind === 'search').map((x) => x.q.toLowerCase()));
    const add = m.list.filter((s) => !have.has(s.toLowerCase())).slice(0, 5).map((q) => ({ kind: 'search', q, sug: true }));
    if (!add.length) return;
    Pal.items.push(...add);
    drawPalette();
  },
};

/* ── link sob o mouse ── */

function showStatus(text) {
  const el = $('#status');
  let s = text || '';
  try { s = decodeURI(s); } catch { /* % solto: mostra como veio */ }
  el.classList.toggle('on', !!s);
  if (s) el.textContent = s;
}

function translatePage(t) {
  newTab('https://translate.google.com/translate?sl=auto&tl=pt&u=' + encodeURIComponent(t.url), { after: t.id });
}

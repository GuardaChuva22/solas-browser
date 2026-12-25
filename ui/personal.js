/* Do seu jeito: atalhos de teclado, backup e página inicial. */

/* ── atalhos ── settings.keys = { ação: 'ctrl+alt+x' | '' }. O switch de handleCombo continua falando na tecla de fábrica. */
const KEY_ACTIONS = [
  ['Abas', [
    ['newTab', 'Nova aba', 'ctrl+t', 1], ['closeTab', 'Fechar aba', 'ctrl+w'], ['reopen', 'Reabrir aba fechada', 'ctrl+shift+t'], ['split', 'Dividir a tela / separar', 'ctrl+shift+e', 1],
    ['group', 'Agrupar a aba / tirar do grupo', 'ctrl+shift+g', 1], ['mute', 'Silenciar a aba', 'ctrl+shift+m'], ['private', 'Nova janela anônima', 'ctrl+shift+n'], ['side', 'Abas na lateral ou no topo', 'ctrl+b'],
  ]],
  ['Página', [
    ['address', 'Ir para o endereço', 'ctrl+l', 1], ['commands', 'Comandos e busca', 'ctrl+k', 1], ['find', 'Localizar na página', 'ctrl+f', 1], ['reader', 'Modo leitura', 'f9'],
    ['askPage', 'Perguntar à IA sobre a página', 'ctrl+shift+q', 1], ['later', 'Guardar em Ler depois', 'ctrl+shift+l'], ['star', 'Adicionar aos favoritos', 'ctrl+d'],
  ]],
  ['Painéis', [
    ['ai', 'Área de IA', 'ctrl+shift+a', 1], ['whatsapp', 'WhatsApp', 'ctrl+shift+w', 1], ['history', 'Histórico', 'ctrl+h', 1], ['downloads', 'Downloads', 'ctrl+j', 1], ['bookmarks', 'Favoritos', 'ctrl+shift+o', 1],
    ['bmBar', 'Barra de favoritos', 'ctrl+shift+b'], ['settings', 'Configurações', 'ctrl+,', 1], ['focus', 'Modo foco', 'ctrl+shift+s', 1], ['full', 'Tela cheia', 'f11'],
  ]],
];
const Keys = {
  all: KEY_ACTIONS.flatMap(([, l]) => l),
  /* Fixos: seguem o que todo navegador faz (e o painel que está de saída). */
  FIXED: ['ctrl+tab', 'ctrl+shift+tab', 'ctrl+e', 'f6', 'alt+d', 'ctrl+shift+d', ...'123456789'.split('').flatMap((n) => [`ctrl+${n}`, `alt+${n}`])],
  TAKEN: ['ctrl+c', 'ctrl+v', 'ctrl+x', 'ctrl+a', 'ctrl+z', 'ctrl+y', 'ctrl+r', 'ctrl+p', 'ctrl+0', 'ctrl+shift+i', 'ctrl+shift+r', 'f5', 'f12', 'alt+f4'],
  FIXED_UI: ['ctrl+tab', 'ctrl+shift+tab', 'ctrl+e', 'f6', 'alt+d', 'ctrl+shift+d'],
  now(id) { const a = this.all.find((x) => x[0] === id); const c = settings.keys?.[id]; return typeof c === 'string' ? c : a?.[2] || ''; },
  /** Tecla apertada → tecla de fábrica da ação dela; null = ficou livre. */
  resolve(k) {
    const own = settings.keys || {};
    for (const [id, , def] of this.all) if (typeof own[id] === 'string' && own[id] === k) return def;
    const a = this.all.find((x) => x[2] === k);
    return a && typeof own[a[0]] === 'string' ? null : k;
  },
  label(k) { const a = this.all.find((x) => x[2] === String(k).toLowerCase()); if (!a) return k; const n = this.now(a[0]); return n ? this.show(n) : ''; },
  show: (k) => k.split('+').map((p) => p.length === 1 || /^f\d+$/.test(p) ? p.toUpperCase() : p[0].toUpperCase() + p.slice(1)).join('+'),
  sync() {
    const on = this.all.map((a) => [this.now(a[0]), a[3]]).filter((x) => x[0]);
    send({ t: 'accels', keys: [...this.FIXED, ...on.map((x) => x[0])], ui: [...this.FIXED_UI, ...on.filter((x) => x[1]).map((x) => x[0])] });
    for (const c of COMMANDS) { c.k0 ??= c.k || ''; const a = c.k0 && this.all.find((x) => x[2] === c.k0.toLowerCase()); if (a) { const n = this.now(a[0]); c.k = n ? this.show(n) : ''; } }
  },
  why(k) {
    if (!/^(ctrl\+|alt\+)/.test(k) && !/^(shift\+)?f([1-9]|1[0-2])$/.test(k)) return 'Use Ctrl, Alt ou uma tecla de função';
    if (!/^(ctrl\+)?(shift\+)?(alt\+)?([a-z0-9,.]|f([1-9]|1[0-2]))$/.test(k)) return 'Essa tecla não funciona como atalho';
    if (this.FIXED.includes(k) || this.TAKEN.includes(k)) return `${this.show(k)} já tem função própria`;
    return '';
  },
  set(id, k) {
    const own = { ...(settings.keys || {}) }, a = this.all.find((x) => x[0] === id);
    let freed = '';
    if (k) for (const o of this.all) if (o[0] !== id && this.now(o[0]) === k) { own[o[0]] = ''; freed = o[1]; }
    if (k === a[2]) delete own[id]; else own[id] = k;
    settings.keys = own; save('settings'); this.sync();
    if (freed) toast(`“${freed}” ficou sem atalho`);
  },
  rec: null,
  /** Chamado antes de tudo no keydown enquanto um atalho é gravado. */
  capture(e) {
    e.preventDefault(); e.stopImmediatePropagation();
    if (['Control', 'Shift', 'Alt', 'Meta', 'AltGraph', 'CapsLock', 'Dead'].includes(e.key)) return;
    const { id, done } = this.rec;
    const plain = !e.ctrlKey && !e.altKey && !e.shiftKey;
    if (e.key === 'Escape' && plain) { this.rec = null; done(); return; }
    if ((e.key === 'Backspace' || e.key === 'Delete') && plain) { this.rec = null; this.set(id, ''); Sound.play('tick'); done(); return; }
    const k = comboOf(e), why = this.why(k);
    if (why) { toast(why); Sound.play('error'); return; }
    this.rec = null; this.set(id, k); Sound.play('pop'); done();
  },
  /** Linhas para a página de Configurações. */
  groups(row) {
    const redraw = () => SettingsUI.redraw();
    return KEY_ACTIONS.map(([title, list], gi) => ({
      title, note: gi === 0 ? 'Clique num atalho e aperte as teclas novas. Esc cancela e Backspace deixa sem atalho.' : undefined,
      rows: list.map(([id, label]) => {
        const k = this.now(id), changed = typeof settings.keys?.[id] === 'string';
        const b = h('button.ks-btn', { type: 'button', 'aria-label': `Atalho de ${label}: ${k ? this.show(k) : 'nenhum'}. Clique para trocar` }, k ? UI.kbd(this.show(k)) : h('span.none', null, 'Sem atalho'));
        b.addEventListener('click', () => { if (this.rec) { const d = this.rec.done; this.rec = null; d(); return; } Sound.play('click'); b.classList.add('rec'); b.textContent = 'Aperte as teclas…'; b.focus(); this.rec = { id, done: redraw }; });
        b.addEventListener('blur', () => { if (this.rec?.id === id) { this.rec = null; redraw(); } });
        return row(label, null, h('div.ks', null, changed ? UI.iconButton(ICONS.undo, { label: 'Voltar ao original', onClick: () => { this.set(id, this.all.find((x) => x[0] === id)[2]); redraw(); } }) : null, b), 'atalho teclado tecla');
      }),
    }));
  },
  reset() { settings.keys = {}; save('settings'); this.sync(); SettingsUI.redraw(); toast('Atalhos originais de volta'); },
};

/* ── backup ── */
const BACKUP_PARTS = [
  ['settings', 'Configurações', 'Tema, atalhos, buscas e página inicial'], ['bookmarks', 'Favoritos', null], ['readlater', 'Ler depois', null], ['history', 'Histórico', null],
  ['session', 'Espaços e abas abertas', 'Na restauração, troca as abas de agora'], ['ai', 'Agentes, memórias, prompts, tarefas e Documentos', null], ['convs', 'Conversas da Área de IA', null],
];
const Backup = {
  picks(on, sub) {
    const st = Object.fromEntries(BACKUP_PARTS.map(([k]) => [k, on(k)]));
    const rows = BACKUP_PARTS.filter(([k]) => st[k] !== null).map(([k, l, s]) => UI.row(l, sub?.(k) ?? s, UI.toggle(st[k], (v) => { st[k] = v; }, { label: l })));
    return { rows, get: () => Object.keys(st).filter((k) => st[k]) };
  },
  panel() {
    const p = this.picks(() => true);
    const btn = UI.button('Salvar em Downloads', { variant: 'primary', icon: ICONS.download, onClick: () => {
      const parts = p.get(); if (!parts.length) { toast('Escolha pelo menos um item'); return; }
      btn.disabled = true;
      const data = { day: new Date().toLocaleDateString('sv-SE') };
      for (const k of ['settings', 'bookmarks', 'history', 'session', 'readlater']) data[k] = serialize(k);
      send({ t: 'backupSave', parts, data });
    } });
    this.btn = btn;
    sheet('Salvar um backup', [...p.rows, UI.note('Senhas, logins, contas de IA e conexões não entram. Para trocar de PC, você entra de novo nelas.'), UI.actions(btn)], { width: 500, onClose: () => { this.btn = null; } });
  },
  pick: () => send({ t: 'backupPick' }),
  recv(m) {
    if (this.btn) this.btn.disabled = false;
    if (m.ev === 'error') { toast(m.msg || 'Não deu certo'); Sound.play('error'); }
    else if (m.ev === 'saved') { if (this.btn) Pop.hide(); if (m.skipped) toast(`${m.skipped} ${m.skipped === 1 ? 'arquivo' : 'arquivos'} com mais de 25 MB ${m.skipped === 1 ? 'ficou' : 'ficaram'} fora do backup`); }
    else if (m.ev === 'staged') toast('Feche e abra o Solas para terminar a restauração');
    else if (m.ev === 'picked') this.restore(m);
  },
  restore({ path, info }) {
    const n = (v, a, b) => `${v.toLocaleString('pt-BR')} ${v === 1 ? a : b}`;
    const sub = { bookmarks: () => n(info.bookmarks, 'favorito', 'favoritos'), readlater: () => n(info.readlater, 'página', 'páginas'), history: () => n(info.history, 'endereço', 'endereços'), session: () => `${n(info.session, 'aba', 'abas')}. Troca as abas de agora`, ai: () => `${n(info.agents, 'agente', 'agentes')} · ${n(info.prompts, 'prompt', 'prompts')}`, convs: () => n(info.convs, 'conversa', 'conversas'), settings: () => 'Troca as configurações de agora' };
    const p = this.picks((k) => (info[k] ? k !== 'session' : null), (k) => sub[k]?.());
    if (!p.rows.length) { toast('Este backup está vazio'); return; }
    const go = UI.button('Restaurar e reiniciar', { variant: 'primary', onClick: () => { const parts = p.get(); if (!parts.length) { toast('Escolha pelo menos um item'); return; } go.disabled = true; send({ t: 'backupRestore', path, parts }); } });
    sheet('Restaurar um backup', [
      h('div.bk-info', null, h('b', null, `Backup de ${new Date(info.date * 1000).toLocaleString('pt-BR', { dateStyle: 'long', timeStyle: 'short' })}`), h('span', null, `Feito no Solas ${info.version}`)),
      ...p.rows, UI.note(`O que você já tem continua: a restauração acrescenta o que falta.${info.schedules ? ' As tarefas agendadas voltam desligadas.' : ''} O Solas reinicia para terminar.`), UI.actions(UI.button('Cancelar', { onClick: () => Pop.hide() }), go)], { width: 500 });
  },
};

/* ── página inicial ── settings.home = { name, clock, greet, tiles: bookmarks|top|none, later, closed, hints, bg: ascii|plain|image } */
const Home = {
  url: '',
  get(k) { const v = settings.home?.[k]; return v ?? { name: '', clock: true, greet: true, tiles: 'bookmarks', later: true, closed: false, hints: true, bg: settings.asciiBg === false ? 'plain' : 'ascii' }[k]; },
  set(k, v) { settings.home = { ...(settings.home || {}), [k]: v }; if (k === 'bg') { settings.asciiBg = v === 'ascii'; applyAppearance(); } save('settings'); if (body.classList.contains('home')) renderHome(); },
  /* A imagem fica no banco local da interface, fora das configurações. */
  db(mode, run) {
    return new Promise((ok, no) => {
      const q = indexedDB.open('solas-home', 1);
      q.onupgradeneeded = () => q.result.createObjectStore('img');
      q.onerror = () => no(q.error);
      q.onsuccess = () => { const tx = q.result.transaction('img', mode), r = run(tx.objectStore('img')); tx.oncomplete = () => { q.result.close(); ok(r?.result); }; tx.onerror = () => { q.result.close(); no(tx.error); }; };
    });
  },
  async image() {
    if (this.url) return this.url;
    const b = await this.db('readonly', (s) => s.get('bg')).catch(() => null);
    return (this.url = b instanceof Blob ? URL.createObjectURL(b) : '');
  },
  async setImage(file) {
    try {
      const img = await createImageBitmap(file), k = Math.min(1, 2560 / img.width);
      const c = new OffscreenCanvas(Math.round(img.width * k), Math.round(img.height * k));
      c.getContext('2d').drawImage(img, 0, 0, c.width, c.height); img.close();
      const blob = await c.convertToBlob({ type: 'image/jpeg', quality: 0.86 });
      await this.db('readwrite', (s) => s.put(blob, 'bg'));
      if (this.url) URL.revokeObjectURL(this.url);
      this.url = URL.createObjectURL(blob);
      this.set('bg', 'image'); Sound.play('star');
      return true;
    } catch { toast('Não consegui usar essa imagem'); Sound.play('error'); return false; }
  },
  bg(home) {
    const on = this.get('bg') === 'image';
    home.classList.toggle('has-img', on && !!this.url);
    if (!on || BOOT.incognito) { home.classList.remove('has-img'); return ''; }
    const el = h('div.h-bg');
    if (this.url) el.style.backgroundImage = `url("${this.url}")`;
    else this.image().then((u) => { if (u && el.isConnected) { el.style.backgroundImage = `url("${u}")`; home.classList.add('has-img'); } });
    return el;
  },
  tiles() {
    const src = this.get('tiles'); if (src === 'none') return [];
    const top = () => { const seen = new Set(); return [...history].sort((a, b) => (b.n || 1) - (a.n || 1)).filter((e) => { const k = hostOf(e.u); if (seen.has(k) || isSearchUrl(e.u) || !/^https?:/.test(e.u)) return false; seen.add(k); return true; }).slice(0, 12).map((e) => ({ u: new URL(e.u).origin, t: hostOf(e.u), f: e.f })); };
    if (src === 'top') return top();
    const l = bookmarks.slice(0, 12).map((b) => ({ u: b.u, t: b.t, f: b.f }));
    if (l.length >= 4) return l;
    const seen = new Set(l.map((x) => hostOf(x.u)));
    return l.concat(top().filter((x) => !seen.has(x.t))).slice(0, 12);
  },
  lists() {
    const col = (title, items, open, more) => items.length ? h('div.h-col', null, h('h3', null, title), ...items.map((x) => h('button.h-line', { type: 'button', title: x.u, onclick: () => open(x) }, favEl(x.f, x.u, x.t), h('span', null, x.t || hostOf(x.u)))), more) : null;
    const later = this.get('later') && !BOOT.incognito ? Later.open() : [];
    const closed = this.get('closed') && !BOOT.incognito ? S.closed.slice(0, 4).map((c) => ({ u: c.url, t: c.title, f: c.fav })) : [];
    const cols = [
      col('Ler depois', later.slice(0, 4), (x) => go(x.u), later.length > 4 ? h('button.h-more', { type: 'button', onclick: () => Later.panel() }, `Ver as ${later.length}`) : null),
      col('Fechadas há pouco', closed, (x) => go(x.u)),
    ].filter(Boolean);
    return cols.length ? h('div.h-rows', null, ...cols) : '';
  },
  panel() {
    const t = (k, label, sub) => UI.row(label, sub, UI.toggle(!!this.get(k), (v) => this.set(k, v), { label }));
    const name = UI.field({ value: this.get('name'), placeholder: 'Como te chamar', width: 190, onInput: () => this.set('name', name.input.value.trim().slice(0, 30)) });
    const file = h('input', { type: 'file', accept: 'image/*', hidden: true });
    file.addEventListener('change', async () => { if (file.files[0] && await this.setImage(file.files[0])) draw(); file.value = ''; });
    const slot = h('div');
    const draw = () => slot.replaceChildren(UI.row('Fundo', null, h('div.hb-pick', null,
      this.get('bg') === 'image' ? UI.button('Trocar imagem', { size: 'sm', onClick: () => file.click() }) : null,
      UI.seg([['ascii', 'Animado'], ['plain', 'Liso'], ['image', 'Imagem']], this.get('bg'), async (v) => { if (v === 'image' && !(await this.image())) { file.click(); draw(); return; } this.set('bg', v); draw(); }))));
    draw();
    sheet('Página inicial', [
      slot, file,
      UI.row('Seu nome', 'Aparece na saudação', name), t('clock', 'Relógio'), t('greet', 'Saudação'),
      UI.row('Atalhos de sites', null, UI.seg([['bookmarks', 'Favoritos'], ['top', 'Mais visitados'], ['none', 'Nenhum']], this.get('tiles'), (v) => this.set('tiles', v))),
      t('later', 'Ler depois', 'As quatro mais recentes da lista'), t('closed', 'Abas fechadas há pouco'), t('hints', 'Dicas de teclado'),
    ], { width: 540 });
  },
};

/* ── novidades da versão ── um cartão na página inicial, até a pessoa abrir ou dispensar. settings.news = última versão vista */
const News = {
  v: '0.6',
  items: [
    ['Tela dividida', 'Duas páginas lado a lado. Arraste uma aba para a metade da página ou use', 'Ctrl+Shift+E', () => ICONS.columns, () => Split.toggle()],
    ['Grupos de abas', 'Nome, cor e um clique para recolher', 'Ctrl+Shift+G', () => ICONS.folderPlus, null],
    ['Perguntar à IA sobre a página', 'No botão direito, na barra de endereço ou por', 'Ctrl+Shift+Q', () => I.ai, null],
    ['Comparar modelos', 'A mesma pergunta para até quatro IAs, lado a lado', '', () => ICONS.sparkles || I.ai, () => AiUI.go('compare')],
    ['Biblioteca da IA', 'Prompts com campos, mensagens favoritas, uso e lixeira de 30 dias', '', () => ICONS.book, () => AiUI.go('library', 'prompts')],
    ['Modo leitura', 'Só o texto, com fonte, fundo e leitura em voz alta', 'F9', () => ICONS.bookOpen, null],
    ['Ler depois', 'Guarda a página para outra hora', 'Ctrl+Shift+L', () => ICONS.bookmark, () => Later.panel()],
    ['Atalhos do seu jeito', 'Troque a tecla de cada ação', '', () => ICONS.keyboard, () => SettingsUI.open('atalhos')],
    ['Backup', 'Favoritos, abas, ajustes e Área de IA num arquivo, sem senhas', '', () => ICONS.archive, () => Backup.panel()],
    ['Página inicial', 'Sua foto de fundo, seu nome e o que aparece nela', '', () => ICONS.image, () => Home.panel()],
  ],
  seen() { if (settings.news !== this.v) { settings.news = this.v; save('settings'); } document.querySelector('.h-news')?.remove(); },
  card() {
    if (BOOT.incognito || settings.news === this.v || !settings.onboarded && !history.length) return '';
    return h('div.h-news', { role: 'status' }, svg(ICONS.sparkles || I.star), h('span', null, `Novidades do Solas ${this.v}`),
      UI.button('Ver', { size: 'sm', onClick: () => this.panel() }), h('button.ib.sm', { type: 'button', 'aria-label': 'Dispensar', onclick: () => this.seen() }, svg(I.x)));
  },
  panel() {
    this.seen();
    sheet(`Novidades do Solas ${this.v}`, this.items.map(([n, d, k, icon, run]) => h('div.row.nw', null, h('span.nw-i', null, svg(icon())),
      h('div.rl', null, h('b', null, n), h('small', null, d, k ? ' ' : '', k ? h('kbd', null, Keys.label(k)) : '')),
      run ? UI.button('Abrir', { size: 'sm', onClick: () => { Pop.hide({ silent: true }); setTimeout(run, 160); } }) : '')), { width: 560 });
  },
};

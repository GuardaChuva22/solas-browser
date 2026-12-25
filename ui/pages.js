/* A página aberta: menu do botão direito, perguntas à IA, modo leitura e lista "Ler depois". */

const Page = {
  menu(t, act, v) {
    if (act === 'ask') v?.page ? this.ask(t, v.how) : this.sel(t, v);
    else if (act === 'reader') Reader.toggle(t);
    else if (act === 'later') v?.url ? Later.add(v.url, v.title) : Later.add(t.url, t.title, t.fav);
    else if (act === 'search') newTab(searchUrl(v.text), { after: t.id });
    else if (act === 'split') {
      if (!v?.url) { Split.of(t.id) ? Split.menu({ x: innerWidth / 2, y: 120 }) : Split.pick(t); return; }
      const o = Split.other(t.id);
      if (o) { go(v.url, S.tabs[o]); activate_(o); return; }
      const n = newTab(v.url, { after: t.id, activate: false, silent: true });
      Split.make(t.id, n.id); activate_(n.id);
    }
  },
  /** Leva o texto da página para uma conversa nova; a pergunta fica com o usuário. */
  ask(t = activeTab(), how = '') {
    if (!/^https?:/.test(t?.url || '')) { toast('Abra uma página para perguntar sobre ela'); return; }
    if (rt(t).managed) { toast('A IA já está trabalhando nesta aba'); return; }
    this.how = how;
    send({ t: 'askPage', id: t.id });
  },
  text(m) {
    if (m.err) { toast(m.err); Sound.play('error'); return; }
    const title = (m.title || hostOf(m.url)).slice(0, 120);
    const file = new File([`# ${title}\n\nFonte: ${m.url}\n\n${m.body}`], `${title.replace(/[\\/:*?"<>|\x00-\x1f]+/g, ' ').trim().slice(0, 60) || 'Página'}.md`, { type: 'text/markdown' });
    const q = { summary: 'Resuma esta página nos pontos principais.', points: 'Liste os fatos, números e conclusões mais importantes desta página, em tópicos curtos.' }[this.how];
    AiUI.ask({ file, text: q || '', now: !!q });
  },
  sel(t, v) {
    const text = String(v?.text || '').trim(); if (!text) return;
    const q = { explain: 'Explique este trecho de forma simples e direta.', summary: 'Resuma este trecho nos pontos principais.', translate: 'Traduza este trecho para português do Brasil. Responda só com a tradução.', review: 'Revise a gramática e a clareza deste trecho. Mostre a versão corrigida e, abaixo, o que mudou.' }[v.how];
    const quote = text.split('\n').map((l) => `> ${l}`).join('\n');
    const from = `Trecho de ${t.title || hostOf(t.url)} (${t.url}):`;
    AiUI.ask({ text: q ? `${q}\n\n${from}\n\n${quote}` : `${from}\n\n${quote}\n\n`, now: !!q });
  },
};

const Reader = {
  timer: 0,
  /** Pergunta à página se ela tem cara de artigo; o botão só aparece quando tem. */
  check(t) {
    clearTimeout(this.timer);
    if (!t || !/^https?:/.test(t.url || '')) return;
    const r = rt(t);
    if (r.loading || r.readFor === t.url || r.managed) return;
    this.timer = setTimeout(() => { if (activeTab() === t && !r.loading && r.live) { r.readAsk = t.url; send({ t: 'reader', id: t.id, mode: 'check' }); } }, 700);
  },
  toggle(t = activeTab()) {
    if (!/^https?:/.test(t?.url || '')) { toast('Abra uma página para usar o modo leitura'); return; }
    send({ t: 'reader', id: t.id, mode: 'toggle', cfg: settings.reader || {} });
  },
  recv(t, m) {
    const r = rt(t);
    if (m.mode === 'check') { r.readFor = r.readAsk; r.article = m.v === true; }
    else if (m.v === 'open') { r.reading = t.url; Sound.play('open'); if (t === activeTab()) send({ t: 'focusPage' }); }
    else if (m.v === 'closed') r.reading = '';
    else { toast('Esta página não tem um texto corrido para ler'); Sound.play('error'); }
    if (t === activeTab()) renderAddress();
  },
  cfg(t, v) {
    if (v?.closed) { rt(t).reading = ''; if (t === activeTab()) renderAddress(); return; }
    const c = settings.reader = { size: clamp(Math.round(+v?.size || 19), 14, 30), serif: !!v?.serif, wide: !!v?.wide, theme: ['light', 'sepia', 'dark'].includes(v?.theme) ? v.theme : 'auto' };
    void c; save('settings');
  },
  paint(t) {
    const b = $('#b-reader'), r = t && rt(t), on = !!r && !!t.url && r.reading === t.url;
    if (!b.firstChild) b.append(svg(ICONS.bookOpen));
    b.hidden = !(on || (r && r.article && r.readFor === t.url));
    b.classList.toggle('on', on);
    b.setAttribute('aria-pressed', String(on));
  },
};

/* ── ler depois ── [{ u, t, f, at, done }] */
let readlater = Array.isArray(BOOT.readlater) ? BOOT.readlater.filter((x) => x && typeof x.u === 'string') : [];
const Later = {
  open: () => readlater.filter((x) => !x.done),
  add(u, t = '', f = '') {
    if (!/^https?:/.test(u || '')) { toast('Só páginas da web entram na lista'); return; }
    if (BOOT.incognito) { toast('A janela anônima não guarda a lista'); return; }
    const old = readlater.find((x) => x.u === u);
    if (old && !old.done) { toast('Já está em Ler depois'); return; }
    readlater = [{ u, t: (t || hostOf(u)).slice(0, 200), f: f || '', at: Date.now() }, ...readlater.filter((x) => x.u !== u)].slice(0, 500);
    this.save(); Sound.play('pop'); toast('Guardado em Ler depois');
  },
  save() { save('readlater'); if (body.classList.contains('home')) renderHome(); this.draw?.(); },
  go(x) { Pop.hide({ instant: true }); const t = activeTab(); if (t && !t.url) go(x.u); else newTab(x.u); },
  mark(x, done) { if (done) x.done = Date.now(); else delete x.done; this.save(); },
  panel() {
    let view = 'open';
    const list = h('div.rl-list');
    const f = UI.field({ placeholder: 'Buscar na lista', icon: I.search, onInput: () => draw() });
    const draw = () => {
      const q = f.input.value.trim().toLowerCase();
      const items = readlater.filter((x) => (view === 'open') === !x.done && (!q || x.t.toLowerCase().includes(q) || x.u.toLowerCase().includes(q))).sort((a, b) => (b.done || b.at) - (a.done || a.at));
      list.replaceChildren(...(items.length ? items.map((x) => {
        const it = h('div.rl-it', { tabindex: '0', role: 'link' }, favEl(x.f, x.u, x.t),
          h('div.rl-x', null, h('b', null, x.t), h('span', null, `${hostOf(x.u)} · ${new Date(x.at).toLocaleDateString('pt-BR', { day: 'numeric', month: 'short' })}`)),
          UI.iconButton(x.done ? ICONS.undo : ICONS.check, { label: x.done ? 'Voltar para a lista' : 'Marcar como lido', onClick: (e) => { e.stopPropagation(); this.mark(x, !x.done); } }),
          UI.iconButton(I.x, { label: 'Tirar da lista', onClick: (e) => { e.stopPropagation(); readlater = readlater.filter((y) => y !== x); this.save(); } }));
        it.addEventListener('click', () => this.go(x));
        it.addEventListener('keydown', (e) => { if (e.key === 'Enter' && e.target === it) this.go(x); });
        return it;
      }) : [UI.empty(q ? 'Nada com esse nome.' : view === 'open' ? 'Nada para ler. Na página, use o botão direito ou Ctrl+Shift+L para guardar.' : 'O que você marcar como lido aparece aqui.')]));
    };
    this.draw = () => list.isConnected && draw();
    const seg = UI.seg([['open', 'Para ler'], ['done', 'Lidos']], view, (v) => { view = v; draw(); });
    draw();
    sheet('Ler depois', [h('div.rl-top', null, f, seg), list], { width: 600, onClose: () => { this.draw = null; } });
  },
};

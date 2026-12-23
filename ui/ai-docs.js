'use strict';
/* ═══════════════════════════ Solas — Documentos ═══════════════════════════
 * Notas, páginas, conversas, imagens, tabelas e arquivos que o usuário e os agentes guardam e editam juntos.
 * O motor vive em src/ai/docs; a busca por sentido vem do cérebro.
 */

const createAiDocs = (d) => {
  const { AI, aiSend } = d;
  const D = { list: null, kind: '', q: '', hits: null, page: null, id: '', doc: null, edit: false, code: false, dirty: false, busy: false, seq: 0, timer: 0, findT: 0, side: false, vers: null, ver: 0, near: null, face: '', arm: '', from: 'docs' };

  const KIND = {
    doc: ['Nota', 'fileText'], page: ['Página', 'appWindow'], web: ['Site', 'globe'], chat: ['Conversa', 'messageSquare'],
    image: ['Imagem', 'image'], table: ['Tabela', 'grid'], file: ['Arquivo', 'paperclip'],
  };
  const TABS = [['', 'Todos'], ['doc', 'Notas'], ['page', 'Páginas'], ['web', 'Sites'], ['chat', 'Conversas'], ['image', 'Imagens'], ['table', 'Tabelas'], ['file', 'Arquivos'], ['gone', 'Lixeira']];
  const BLANK = 'Sem título';
  const WRITABLE = new Set(['doc', 'chat', 'web']);
  const n = (v) => (v || 0).toLocaleString('pt-BR');
  const icon = (k) => svg(ICONS[(KIND[k] || KIND.doc)[1]]);
  const host = (u) => { try { return new URL(u).hostname.replace(/^www\./, ''); } catch { return ''; } };
  const size = (b) => (b >= 1048576 ? `${(b / 1048576).toFixed(1).replace('.', ',')} MB` : `${Math.max(1, Math.round(b / 1024))} KB`);
  const agent = (id) => AI.agents.find((a) => a.id === id);
  const who = (id) => (id === 'user' ? 'Você' : agent(id)?.name || 'IA');
  const sees = (a) => (!a ? 'Todos os agentes' : a === '-' ? 'Só você' : a.split(',').filter(Boolean).map(who).join(', '));
  const fold = (t) => t.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const face = (id) => (agent(id) ? d.makeAgentAvatarEl(agent(id), 'xs') : null);

  /* ───────── biblioteca ───────── */

  function render() {
    const page = D.page;
    if (!page || AI.view !== 'docs') return;
    page.classList.toggle('reading', !!D.id);
    if (D.id) { renderDoc(); return; }
    const inner = page.firstChild;
    if (inner._lib) { fillLib(); return; }
    const find = UI.field({ value: D.q, placeholder: 'Buscar pelo sentido: "aquele print do painel azul"', icon: ICONS.search, onInput: (v) => { D.q = v.trim(); D.hits = null; clearTimeout(D.findT); if (D.q.length > 2) D.findT = setTimeout(() => aiSend('docSearch', { q: D.q }), 240); fillLib(); } });
    inner.replaceChildren(
      h('div.ai-conn-head', null,
        h('div.ai-conn-head-txt', null, h('h1', null, 'Documentos'),
          h('p', null, 'O que você e seus agentes guardam, editam juntos e encontram depois.')),
        h('div.ai-conn-head-acts', null,
          UI.button('Importar', { icon: ICONS.download, variant: 'ghost', onClick: () => aiSend('docImport') }),
          UI.button('Nova nota', { icon: ICONS.plus, variant: 'primary', onClick: create }))),
      h('div.dx-bar', null, find, h('div.dx-tabs')),
      h('div.dx-grid'));
    inner._lib = true;
    fillLib();
  }

  function fillLib() {
    const inner = D.page?.firstChild;
    const grid = inner?.querySelector('.dx-grid');
    if (!grid) return;
    if (!D.list) { grid.replaceChildren(h('div.ai-set-loading', null, h('span.ai-spinner'))); return; }
    const live = D.list.filter((x) => !x.gone), gone = D.list.length - live.length;
    const count = (k) => (k === 'gone' ? gone : k ? live.filter((x) => x.kind === k).length : live.length);
    if (D.kind && !count(D.kind)) D.kind = '';
    const tabs = TABS.filter(([k]) => !k || count(k));
    inner.querySelector('.dx-tabs').replaceChildren(...(tabs.length > 2 || gone ? [UI.seg(tabs.map(([k, l]) => [k, l]), D.kind, (k) => { D.kind = k; fillLib(); }, { size: 'sm' })] : []));
    let l = D.kind === 'gone' ? D.list.filter((x) => x.gone) : live.filter((x) => !D.kind || x.kind === D.kind);
    const said = new Map();
    if (D.q) {
      const words = fold(D.q).split(/\s+/);
      const by = new Map(l.map((x) => [x.id, x]));
      // Título que bate aparece na hora; o sentido completa em seguida.
      const first = l.filter((x) => words.every((w) => fold(`${x.title} ${x.excerpt}`).includes(w)));
      const more = (D.hits?.q === D.q ? D.hits.hits : []).filter((x) => { said.set(x.id, x.text); return by.has(x.id); }).map((x) => by.get(x.id));
      l = [...new Set([...first, ...more])];
    }
    if (!l.length) { grid.replaceChildren(empty()); return; }
    grid.replaceChildren(...l.map((x) => tile(x, said.get(x.id))));
  }

  function empty() {
    if (D.q) return h('div.dx-empty', null, D.q.length > 2 && D.hits?.q !== D.q ? h('span.ai-spinner') : UI.empty('Nenhum documento parecido com isso.'));
    if (D.kind) return h('div.dx-empty', null, UI.empty('Nada por aqui.'));
    return h('div.dx-empty', null, h('span.dx-empty-ico', null, svg(ICONS.book)), h('b', null, 'Guarde aqui o que vale reler'),
      h('p', null, 'Escreva uma nota, cole um print ou solte arquivos nesta página. No menu de uma aba, de uma conversa ou de uma mensagem há "Guardar nos Documentos". Seus agentes também criam e editam aqui.'));
  }

  function tile(x, said) {
    const [kind] = KIND[x.kind] || KIND.doc;
    const img = x.kind === 'image' && x.file;
    const go = () => (x.gone ? null : open(x.id));
    return h(`article.dx-tile${img ? '.pic' : ''}${x.gone ? '.gone' : ''}`, { tabindex: x.gone ? null : '0', 'aria-label': x.title, onclick: go, onkeydown: (e) => { if (e.key === 'Enter' && e.target === e.currentTarget) go(); }, oncontextmenu: (e) => { e.preventDefault(); menu(x, e.clientX, e.clientY); } },
      img ? h('img', { src: d.mediaUrl(x.file), alt: '', loading: 'lazy' }) : null,
      h('div.dx-tile-b', null, h('b', null, x.title), said || (!img && x.excerpt) ? h('p', null, said || x.excerpt) : null),
      h('footer', null, h('span.dx-kind', { title: kind }, icon(x.kind), x.kind === 'web' && host(x.url) ? host(x.url) : kind),
        h('span.dx-when', null, x.pinned ? svg(ICONS.pin) : null, x.author !== 'user' ? face(x.author) : null, d.fmtRelTime(x.updated)),
        x.gone ? h('div.dx-back', null, UI.button('Restaurar', { size: 'sm', icon: ICONS.rotateCcw, onClick: () => set(x.id, 'gone', '0') }),
          UI.button(D.arm === x.id ? 'Apagar mesmo?' : 'Apagar', { size: 'sm', variant: 'danger', onClick: () => { if (D.arm === x.id) { D.arm = ''; aiSend('docPurge', { id: x.id }); } else { D.arm = x.id; fillLib(); setTimeout(() => { if (D.arm === x.id) { D.arm = ''; fillLib(); } }, 3000); } } })) : null));
  }

  const set = (id, k, v) => aiSend('docSet', { id, k, v });
  const toTrash = (x) => { set(x.id, 'gone', '1'); if (D.id === x.id) back(); toast('Foi para a lixeira por 30 dias'); Sound.play('close'); };
  const item = (ico, label, fn, danger) => h(`button.ai-ctx-item${danger ? '.danger' : ''}`, { onclick: () => { d.closeCtx(); fn(); } }, svg(ICONS[ico]), h('span', null, label));

  function menu(x, px, py) {
    if (x.gone) return;
    d.closeCtx();
    d.placeCtx(h('div.ai-ctx', null,
      item('messageSquare', 'Usar na conversa', () => cite(x)),
      item(x.pinned ? 'pinOff' : 'pin', x.pinned ? 'Desafixar' : 'Fixar no topo', () => set(x.id, 'pinned', x.pinned ? '0' : '1')),
      x.url ? item('externalLink', 'Abrir o site', () => newTab(x.url)) : null,
      x.file ? item('externalLink', 'Abrir o original', () => send({ t: 'openPath', path: x.file })) : null,
      x.conv && AI.conversations.some((c) => c.id === x.conv) ? item('messagesSquare', 'Abrir a conversa', () => d.openConversation(x.conv)) : null,
      item('download', 'Salvar em Downloads', () => aiSend('docExport', { id: x.id })),
      h('div.ai-ctx-sep'), item('trash', 'Mover para a lixeira', () => toTrash(x), true)), px, py);
  }

  /* ───────── abrir, criar, citar ───────── */

  function open(id, opts = {}) {
    leave();
    Object.assign(D, { id, doc: null, edit: !!opts.edit, code: false, vers: null, ver: 0, near: null, side: false, face: '', from: opts.from || (AI.view === 'docs' ? 'docs' : 'chat') });
    if (D.page) D.page.firstChild._lib = false;
    if (AI.view !== 'docs') d.setView('docs'); else render();
    aiSend('docGet', { id });
  }

  function back() {
    leave();
    const from = D.from;
    Object.assign(D, { id: '', doc: null, edit: false, from: 'docs' });
    if (D.page) { D.page.firstChild._lib = false; D.page.firstChild._doc = ''; }
    if (from === 'chat') d.setView('chat'); else render();
  }

  // Sair sem salvar o que acabou de ser digitado nunca acontece.
  function leave() {
    clearTimeout(D.timer);
    const x = D.doc;
    // Nota aberta e abandonada em branco não vira entulho.
    if (x && D.edit && x.kind === 'doc' && x.title === BLANK && !x.body.trim()) aiSend('docPurge', { id: x.id });
    else { if (x && D.edit) autoTitle(x); if (D.dirty && x) push(true); }
    D.dirty = false; D.busy = false;
  }

  /** Quem não deu título ganha a primeira linha. */
  function autoTitle(x) {
    if (x.kind !== 'doc' || (x.title.trim() && x.title !== BLANK)) return;
    const l = x.body.split('\n').map((t) => t.replace(/^[#>*\-\s]+|\*\*|`|\[[ xX]\]\s/g, '').trim()).find(Boolean);
    if (l) { x.title = l.length > 70 ? `${l.slice(0, 69)}…` : l; D.dirty = true; }
  }

  const create = () => aiSend('docNew', { kind: 'doc', open: true });
  const cite = (x) => { leave(); d.setView('chat'); setTimeout(() => d.insertDoc(x), 80); };

  /* ───────── gravação ───────── */

  function changed() {
    D.dirty = true;
    state('Salvando…');
    clearTimeout(D.timer);
    D.timer = setTimeout(() => push(), 700);
  }

  function push(last) {
    // Uma gravação por vez: a próxima parte da versão que a anterior devolveu.
    if (D.busy && !last) { D.timer = setTimeout(() => push(), 200); return; }
    D.dirty = false; D.busy = true;
    aiSend('docSave', { id: D.doc.id, rev: D.doc.rev, title: D.doc.title, body: D.doc.body, n: ++D.seq });
  }

  function state(t) { const el = D.page?.querySelector('.dx-state'); if (el) el.textContent = t; }

  function saved(v) {
    if (v.id !== D.id || !D.doc) return;
    D.busy = false;
    D.doc.rev = v.rev;
    if (v.body != null && !D.dirty) { D.doc.body = v.body; const ta = area(); if (ta) keepCaret(ta, v.body); else fillBody(); }
    if (v.clash) toast('Um agente mexeu no mesmo trecho. Ficou o seu; o dele está no histórico', 4200);
    if (!D.dirty) state(v.body != null ? 'Salvo, junto com a edição do agente' : 'Salvo');
  }

  const area = () => D.page?.querySelector('.dx-ta');
  function keepCaret(ta, next) {
    const old = ta.value, at = ta.selectionStart, end = ta.selectionEnd;
    let top = 0; while (top < at && old[top] === next[top]) top++;
    const shift = top < at ? next.length - old.length : 0;
    ta.value = next; ta.setSelectionRange(at + shift, end + shift); grow(ta);
  }

  /* ───────── documento aberto ───────── */

  function renderDoc() {
    const inner = D.page.firstChild, x = D.doc;
    if (!x) { inner._doc = ''; inner.replaceChildren(h('div.ai-set-loading', null, h('span.ai-spinner'))); return; }
    const can = WRITABLE.has(x.kind) || ((x.kind === 'table' || x.kind === 'page') && D.code);
    const title = h('input.dx-title', { value: x.title, 'aria-label': 'Título', placeholder: 'Sem título', spellcheck: 'false', oninput: (e) => { x.title = e.target.value; changed(); }, onkeydown: (e) => { if (e.key === 'Enter') { e.preventDefault(); area()?.focus(); } } });
    const more = UI.iconButton(ICONS.ellipsis, { label: 'Mais opções', onClick: (e) => { const r = (e?.currentTarget || more).getBoundingClientRect(); menu({ ...x, excerpt: '' }, r.left, r.bottom + 6); } });
    const acts = [
      WRITABLE.has(x.kind) ? UI.button(D.edit ? 'Pronto' : 'Editar', { size: 'sm', icon: D.edit ? ICONS.check : ICONS.pencil, variant: D.edit ? 'primary' : 'ghost', onClick: () => editing(!D.edit) }) : null,
      x.kind === 'page' || x.kind === 'table' ? UI.seg([[false, x.kind === 'page' ? 'Página' : 'Tabela'], [true, x.kind === 'page' ? 'Código' : 'Texto']], D.code, (v) => { D.code = v; D.edit = v; renderDoc(); }, { size: 'sm' }) : null,
      UI.button('Usar na conversa', { size: 'sm', variant: 'ghost', icon: ICONS.messageSquare, onClick: () => cite(x) }),
      UI.iconButton(ICONS.history, { label: 'Histórico e detalhes', active: D.side, onClick: () => { D.side = !D.side; if (D.side) { aiSend('docVers', { id: x.id }); if (!D.near) aiSend('docNear', { id: x.id }); } else D.ver = 0; renderDoc(); } }),
      more,
    ];
    inner._doc = x.id;
    inner.replaceChildren(
      h('div.dx-top', null, UI.iconButton(ICONS.arrowLeft, { label: D.from === 'chat' ? 'Voltar para a conversa' : 'Todos os documentos', onClick: back }), h('span.dx-state', { 'aria-live': 'polite' }, ''), h('div.dx-acts', null, ...acts)),
      h(`div.dx-split${D.side ? '.on' : ''}`, null,
        h('section.dx-paper', null, title, meta(x), D.edit && can ? tools() : null, h('div.dx-body')),
        D.side ? h('aside.dx-side') : null));
    fillBody();
    fillSide();
  }

  function meta(x) {
    return h('div.dx-meta', null, h('span', null, icon(x.kind), (KIND[x.kind] || KIND.doc)[0]),
      h('span', null, face(x.author), x.author === 'user' ? 'Criado por você' : `Criado por ${who(x.author)}`),
      h('span', null, `Mudou ${d.fmtRelTime(x.updated)}`),
      x.url ? h('button', { title: x.url, onclick: () => newTab(x.url) }, svg(ICONS.externalLink), host(x.url)) : null,
      D.face ? h('button.dx-live', { onclick: () => { D.side = true; D.face = ''; aiSend('docVers', { id: x.id }); D.ver = -1; renderDoc(); } }, svg(ICONS.sparkles), `${who(D.face)} editou agora. Ver o que mudou`) : null);
  }

  function editing(on) {
    D.edit = on;
    if (!on) autoTitle(D.doc);
    if (!on && D.dirty) { clearTimeout(D.timer); push(); }
    renderDoc();
    if (on) { const ta = area(); ta?.focus(); }
  }

  const grow = (ta) => { const y = D.page.scrollTop; ta.style.height = 'auto'; ta.style.height = `${ta.scrollHeight + 4}px`; D.page.scrollTop = y; };

  function fillBody() {
    const el = D.page?.querySelector('.dx-body'), x = D.doc;
    if (!el) return;
    if (D.ver) { el.replaceChildren(diffView()); return; }
    if (D.edit && (WRITABLE.has(x.kind) || D.code)) {
      const ta = h(`textarea.dx-ta${D.code ? '.mono' : ''}`, { placeholder: 'Escreva em Markdown: # título, **negrito**, - lista, - [ ] tarefa', spellcheck: D.code ? 'false' : 'true', oninput: () => { x.body = ta.value; grow(ta); changed(); }, onkeydown: (e) => keys(e, ta) });
      ta.value = x.body;
      el.replaceChildren(ta);
      requestAnimationFrame(() => grow(ta));
      return;
    }
    if (x.kind === 'page') {
      // Isolada: sem acesso ao Solas, sem rede. Código de agente roda numa caixa fechada.
      const f = h('iframe.dx-frame', { sandbox: 'allow-scripts', title: x.title, referrerpolicy: 'no-referrer' });
      f.srcdoc = `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; media-src data: blob:; font-src data:">${x.body}`;
      el.replaceChildren(f);
      return;
    }
    if (x.kind === 'image' || x.kind === 'file') { el.replaceChildren(...original(x)); return; }
    if (!x.body.trim()) { el.replaceChildren(h('button.dx-blank', { onclick: () => editing(true) }, 'Documento vazio. Clique para escrever.')); return; }
    const md = h('div.ai-md.dx-md');
    // O título já está no alto: repetido no corpo, some na leitura.
    const lead = /^\s*#\s+(.+?)\s*(?:\n|$)/.exec(x.body), read = lead && fold(lead[1].replace(/[*`]/g, '')) === fold(x.title.trim()) ? x.body.slice(lead[0].length) : x.body;
    md.innerHTML = d.renderMarkdown(x.kind === 'table' ? `\`\`\`csv\n${x.body}\n\`\`\`` : read);
    d.wire(md);
    if (WRITABLE.has(x.kind)) { md.addEventListener('dblclick', (e) => { if (!e.target.closest('a,button,table')) editing(true); }); checks(md, x); }
    el.replaceChildren(md);
  }

  // Marcar uma tarefa na leitura muda o texto por baixo.
  function checks(md, x) {
    md.querySelectorAll('.ai-task-box').forEach((box, nth) => {
      const li = box.parentElement;
      const flip = () => {
        let i = -1, code = false;
        x.body = x.body.split('\n').map((l) => {
          if (/^\s*```/.test(l)) code = !code;
          return code ? l : l.replace(/^(\s*[-*+]\s+\[)( |x|X)(\]\s)/, (all, a, v, b) => (++i === nth ? `${a}${v === ' ' ? 'x' : ' '}${b}` : all));
        }).join('\n');
        Sound.play('tick'); clearTimeout(D.timer); push(); fillBody();
      };
      Object.entries({ role: 'checkbox', tabindex: '0', 'aria-checked': String(li.classList.contains('done')), 'aria-label': li.textContent.trim() }).forEach(([k, v]) => box.setAttribute(k, v));
      box.addEventListener('click', flip);
      box.addEventListener('keydown', (e) => { if (e.key === ' ' || e.key === 'Enter') { e.preventDefault(); flip(); } });
    });
  }

  function original(x) {
    const out = [];
    if (x.kind === 'image') out.push(h('button.dx-pic', { 'aria-label': 'Ampliar imagem', onclick: () => d.openLightbox([{ source: 'local', src: x.file, url: d.mediaUrl(x.file), name: x.title, caption: x.title, origin: '' }]) }, h('img', { src: d.mediaUrl(x.file), alt: x.title })));
    else out.push(h('div.dx-file', null, icon('file'), h('div.rd-main', null, h('b', null, x.file.split(/[\\/]/).pop().split('.').pop().toUpperCase()), h('small', null, size(x.size))),
      d.canRead(x.file) ? UI.button('Ler aqui', { size: 'sm', variant: 'primary', icon: ICONS.eye, onClick: () => d.read(x.file) }) : null,
      UI.button('Abrir no app', { size: 'sm', variant: 'ghost', icon: ICONS.externalLink, onClick: () => send({ t: 'openPath', path: x.file }) })));
    const ta = h('textarea.dx-ta.dx-note', { placeholder: x.kind === 'image' ? 'Descreva a imagem para achar mais fácil depois' : 'Anote algo sobre este arquivo', oninput: () => { x.body = ta.value; grow(ta); changed(); } });
    ta.value = x.body;
    out.push(h('div.dx-about', null, ta, x.kind === 'image' && !x.body.trim() ? UI.button(D.busyIa ? 'Olhando…' : 'Descrever com IA', { size: 'sm', variant: 'ghost', icon: ICONS.sparkles, disabled: D.busyIa, title: 'Usa um modelo leve da sua assinatura', onClick: () => { D.busyIa = true; aiSend('docDescribe', { id: x.id }); fillBody(); } }) : null));
    requestAnimationFrame(() => ta.isConnected && grow(ta));
    if (x.text?.trim()) out.push(h('details.dx-read', null, h('summary', null, svg(ICONS.chevronRight), x.kind === 'image' ? 'Texto lido na imagem' : 'Texto do arquivo'), h('pre', null, x.text.slice(0, 60000))));
    return out;
  }

  /* ───────── escrever ───────── */

  function wrap(ta, a, b = a) {
    const { selectionStart: i, selectionEnd: j, value: v } = ta, sel = v.slice(i, j);
    if (v.slice(i - a.length, i) === a && v.slice(j, j + b.length) === b) { ta.setSelectionRange(i - a.length, j + b.length); insert(ta, sel); ta.setSelectionRange(i - a.length, j - a.length); return; }
    insert(ta, a + sel + b);
    ta.setSelectionRange(i + a.length, i + a.length + sel.length);
  }
  // execCommand mantém o Ctrl+Z do navegador funcionando.
  function insert(ta, t) { ta.focus(); if (!(t ? document.execCommand('insertText', false, t) : document.execCommand('delete'))) { ta.setRangeText(t, ta.selectionStart, ta.selectionEnd, 'end'); ta.dispatchEvent(new Event('input')); } }
  function lines(ta, fn) {
    const v = ta.value, a = v.lastIndexOf('\n', ta.selectionStart - 1) + 1, e = v.indexOf('\n', Math.max(ta.selectionEnd - (ta.selectionEnd > ta.selectionStart ? 1 : 0), a)), z = e < 0 ? v.length : e;
    const next = v.slice(a, z).split('\n').map(fn).join('\n');
    ta.setSelectionRange(a, z); insert(ta, next); ta.setSelectionRange(a, a + next.length);
  }
  const prefix = (p) => (l, i) => { const bare = l.replace(/^(\s*)(#{1,6} |[-*+] \[[ xX]\] |[-*+] |\d+\. |> )/, '$1'), t = p === '1. ' ? `${i + 1}. ` : p; return l.trimStart().startsWith(t) ? bare : bare.replace(/^(\s*)/, `$1${t}`); };

  function tools() {
    const run = (fn) => () => { const ta = area(); if (ta) fn(ta); };
    const b = (ico, label, fn) => { const x = UI.iconButton(ICONS[ico], { label, size: 'sm', onClick: run(fn) }); x.addEventListener('mousedown', (e) => e.preventDefault()); return x; };
    const t = (txt, label, fn) => { const x = h('button.dx-tool', { title: label, 'aria-label': label, onclick: run(fn) }, txt); x.addEventListener('mousedown', (e) => e.preventDefault()); return x; };
    if (D.code) return null;
    return h('div.dx-tools', { role: 'toolbar', 'aria-label': 'Formatação' },
      t('T1', 'Título', (ta) => lines(ta, prefix('# '))), t('T2', 'Subtítulo', (ta) => lines(ta, prefix('## '))), h('i'),
      t(h('b', null, 'N'), 'Negrito (Ctrl+B)', (ta) => wrap(ta, '**')), t(h('em', null, 'I'), 'Itálico (Ctrl+I)', (ta) => wrap(ta, '*')), b('code', 'Código', (ta) => wrap(ta, '`')), h('i'),
      b('menu', 'Lista', (ta) => lines(ta, prefix('- '))), t('1.', 'Lista numerada', (ta) => lines(ta, prefix('1. '))), b('checkCheck', 'Tarefas', (ta) => lines(ta, prefix('- [ ] '))), b('reply', 'Citação', (ta) => lines(ta, prefix('> '))), h('i'),
      b('grid', 'Tabela', (ta) => insert(ta, '\n| Coluna | Coluna |\n| --- | --- |\n| | |\n')), b('externalLink', 'Link (Ctrl+K)', (ta) => wrap(ta, '[', '](https://)')));
  }

  function keys(e, ta) {
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); if (!D.code) editing(false); return; }
    const k = e.key.toLowerCase();
    if (e.ctrlKey && !e.altKey && !e.shiftKey && !D.code && 'bik'.includes(k)) { e.preventDefault(); e.stopPropagation(); if (k === 'b') wrap(ta, '**'); else if (k === 'i') wrap(ta, '*'); else wrap(ta, '[', '](https://)'); return; }
    if (e.ctrlKey && (k === 's' || e.key === 'Enter')) { e.preventDefault(); e.stopPropagation(); clearTimeout(D.timer); if (k === 's') { push(); } else editing(false); return; }
    if (e.key === 'Tab') { e.preventDefault(); if (ta.selectionStart === ta.selectionEnd && !e.shiftKey) insert(ta, '  '); else lines(ta, (l) => (e.shiftKey ? l.replace(/^ {1,2}/, '') : `  ${l}`)); return; }
    if (e.key === 'Enter' && !e.shiftKey && !D.code && ta.selectionStart === ta.selectionEnd) {
      const line = ta.value.slice(ta.value.lastIndexOf('\n', ta.selectionStart - 1) + 1, ta.selectionStart);
      const m = /^(\s*)([-*+] \[[ xX]\] |[-*+] |(\d+)\. |> )(.*)$/.exec(line);
      if (!m) return;
      e.preventDefault();
      // Enter num item vazio encerra a lista.
      if (!m[4].trim()) { ta.setSelectionRange(ta.selectionStart - line.length, ta.selectionStart); insert(ta, ''); } else insert(ta, `\n${m[1]}${m[3] ? `${+m[3] + 1}. ` : m[2].replace(/\[[xX]\]/, '[ ]')}`);
    }
  }

  /* ───────── histórico e detalhes ───────── */

  function fillSide() {
    const el = D.page?.querySelector('.dx-side'), x = D.doc;
    if (!el) return;
    const mode = !x.agents ? 'all' : x.agents === '-' ? 'me' : 'some', some = new Set(x.agents.split(',').filter((a) => a && a !== '-'));
    const pick = (v) => set(x.id, 'agents', v);
    el.replaceChildren(
      h('section', null, h('h2', null, 'Quem vê'),
        UI.seg([['all', 'Todos'], ['some', 'Alguns'], ['me', 'Só você']], D.choose ? 'some' : mode, (v) => { D.choose = v === 'some'; if (v === 'all') pick(''); else if (v === 'me') pick('-'); else fillSide(); }, { size: 'sm' }),
        D.choose || mode === 'some' ? h('div.dx-who', null, ...AI.agents.map((a) => h(`button${some.has(a.id) ? '.on' : ''}`, { 'aria-pressed': String(some.has(a.id)), onclick: () => { if (some.has(a.id)) some.delete(a.id); else some.add(a.id); D.choose = true; pick(some.size ? [...some].join(',') : '-'); } }, d.makeAgentAvatarEl(a, 'xs'), a.name))) : null,
        x.secret ? h('p.dx-lock', null, svg(ICONS.lock), 'Tem senha ou chave aqui. Os agentes leem "[oculto]" no lugar, e a busca também não vê.') : null),
      h('section', null, h('h2', null, 'Histórico'), ...(D.vers ? D.vers.map((v, i) => version(v, i)) : [h('span.ai-spinner')])),
      D.near?.length ? h('section', null, h('h2', null, 'Tem a ver com isto'), ...D.near.map((r) => h('button.dx-near', { title: r.text, onclick: () => related(r) }, svg(ICONS[r.kind === 'doc' ? 'fileText' : r.kind === 'mem' ? 'brain' : 'messageSquare']), h('span', null, r.kind === 'mem' ? r.text : r.title || r.text)))) : null);
  }

  function related(r) {
    if (r.kind === 'doc') open(r.id); else if (r.kind === 'msg') { leave(); d.openConversation(r.id.split('/')[0]); } else if (agent(r.owner)) d.openBrain(r.owner);
  }

  function version(v, i) {
    const on = D.ver === v.rev || (D.ver === -1 && i === 0);
    if (on) D.ver = v.rev;
    return h(`div.dx-ver${on ? '.on' : ''}`, null,
      h('button', { 'aria-pressed': String(on), onclick: () => { D.ver = on ? 0 : v.rev; renderDoc(); } }, face(v.author), h('span', null, h('b', null, who(v.author)), h('small', null, `${i === 0 ? 'Atual · ' : ''}${d.fmtRelTime(v.ts)}`))),
      on && i > 0 ? UI.button('Voltar a esta', { size: 'sm', icon: ICONS.rotateCcw, onClick: () => { D.ver = 0; aiSend('docRestore', { id: D.id, rev: v.rev }); toast('Versão restaurada'); } }) : null);
  }

  /** Diferença por linha entre uma versão e a anterior. */
  function diff(a, b) {
    a = a.split('\n'); b = b.split('\n');
    let s = 0; while (s < a.length && s < b.length && a[s] === b[s]) s++;
    let e = 0; while (e < a.length - s && e < b.length - s && a[a.length - 1 - e] === b[b.length - 1 - e]) e++;
    const x = a.slice(s, a.length - e), y = b.slice(s, b.length - e), mid = [];
    if (x.length * y.length > 4e6) { x.forEach((l) => mid.push(['-', l])); y.forEach((l) => mid.push(['+', l])); } else {
      const w = y.length + 1, t = new Uint32Array((x.length + 1) * w);
      for (let i = x.length - 1; i >= 0; i--) for (let j = y.length - 1; j >= 0; j--) t[i * w + j] = x[i] === y[j] ? t[(i + 1) * w + j + 1] + 1 : Math.max(t[(i + 1) * w + j], t[i * w + j + 1]);
      let i = 0, j = 0;
      while (i < x.length || j < y.length) {
        if (i < x.length && j < y.length && x[i] === y[j]) { mid.push([' ', x[i]]); i++; j++; } else if (i < x.length && (j >= y.length || t[(i + 1) * w + j] >= t[i * w + j + 1])) mid.push(['-', x[i++]]); else mid.push(['+', y[j++]]);
      }
    }
    return [...a.slice(0, s).map((l) => [' ', l]), ...mid, ...a.slice(a.length - e).map((l) => [' ', l])];
  }

  function diffView() {
    const i = (D.vers || []).findIndex((v) => v.rev === D.ver), v = D.vers?.[i];
    if (!v) return h('span.ai-spinner');
    const prev = D.vers[i + 1], rows = diff(prev ? prev.body : '', v.body), out = [];
    let hid = 0;
    const flush = () => { if (hid) out.push(h('div.dx-gap', null, `${n(hid)} ${hid === 1 ? 'linha igual' : 'linhas iguais'}`)); hid = 0; };
    rows.forEach(([op, l], k) => {
      if (op === ' ' && !rows.slice(Math.max(0, k - 2), k + 3).some((r) => r[0] !== ' ')) { hid++; return; }
      flush();
      out.push(h(`div.dx-line${op === '+' ? '.add' : op === '-' ? '.del' : ''}`, null, l || '\u00a0'));
    });
    flush();
    return h('div.dx-diff', null, h('p', null, prev ? `O que ${who(v.author)} mudou nesta versão` : 'Primeira versão'), ...(rows.some((r) => r[0] !== ' ') ? out : [h('p', null, 'Só o título mudou.')]));
  }

  /* ───────── entrada por colar e soltar ───────── */

  function wirePage(page) {
    D.page = page;
    const file = (f) => {
      if (f.size > 60 * 1048576) { toast('Acima de 60 MB, use Importar'); return; }
      const r = new FileReader();
      r.onload = () => aiSend('docPaste', { data: String(r.result).split(',')[1] || '', ext: (f.name.split('.').pop() || f.type.split('/')[1] || 'bin').toLowerCase(), title: /^image\.\w+$/.test(f.name) ? `Imagem colada, ${new Date().toLocaleDateString('pt-BR', { day: '2-digit', month: 'short' }).replace('.', '')}` : f.name.replace(/\.[^.]+$/, '') });
      r.readAsDataURL(f);
    };
    document.addEventListener('paste', (e) => {
      if (AI.view !== 'docs' || page.hidden || !AI.open) return;
      const fs = [...(e.clipboardData?.files || [])];
      if (fs.length) { e.preventDefault(); fs.forEach(file); return; }
      if (D.id || e.target.matches?.('input,textarea')) return;
      const t = e.clipboardData?.getData('text/plain')?.trim();
      if (t) { e.preventDefault(); aiSend('docNew', { kind: 'doc', body: t, open: true }); }
    });
    page.addEventListener('dragover', (e) => { if ([...(e.dataTransfer?.types || [])].includes('Files')) { e.preventDefault(); e.stopPropagation(); page.classList.add('drop'); } });
    page.addEventListener('dragleave', (e) => { if (!page.contains(e.relatedTarget)) page.classList.remove('drop'); });
    page.addEventListener('drop', (e) => { page.classList.remove('drop'); const fs = [...(e.dataTransfer?.files || [])]; if (fs.length) { e.preventDefault(); e.stopPropagation(); fs.forEach(file); } });
  }

  /* ───────── eventos ───────── */

  function recv(ev, v) {
    switch (ev) {
      case 'docs': {
        D.list = v.list;
        if (AI.view === 'docs') d.renderTop();
        if (D.id && D.doc) {
          const c = v.list.find((x) => x.id === D.id);
          // Mudou por fora (um agente): busca o texto novo, sem atropelar quem está digitando.
          if (c && c.rev > D.doc.rev && !D.busy && !D.dirty) aiSend('docGet', { id: D.id });
        } else if (!D.id) render();
        break;
      }
      case 'doc': {
        if (v.id !== D.id) break;
        if (v.missing || v.gone) { if (v.missing) toast('Esse documento não existe mais'); D.dirty = false; back(); break; }
        // Com texto ainda por salvar, só o que não é conteúdo muda na tela.
        if (D.dirty || D.busy) { if (D.doc) { Object.assign(D.doc, { agents: v.agents, pinned: v.pinned }); fillSide(); } break; }
        const old = D.doc, first = !old;
        D.doc = v; D.busyIa = false;
        if (old && v.rev > old.rev && v.by !== 'user') D.face = v.by;
        const ta = area();
        if (!first && ta && document.activeElement === ta) { if (ta.value !== v.body) { keepCaret(ta, v.body); state('Um agente editou agora'); } fillSide(); } else render();
        if (first && D.edit) { const t = D.page.querySelector('.dx-title'); if (!v.body && v.title === BLANK) t?.select(); }
        if (D.side) aiSend('docVers', { id: v.id });
        break;
      }
      case 'docSaved': saved(v); break;
      case 'docVers': if (v.id === D.id) { D.vers = v.list; fillSide(); if (D.ver) fillBody(); } break;
      case 'docNear': if (v.id === D.id) { D.near = v.hits; fillSide(); } break;
      case 'docHits': if (v.q === D.q) { D.hits = v; fillLib(); } break;
      case 'docNew': if (v.open) { Sound.play('pop'); open(v.id, { edit: true }); } else { Sound.play('star'); toast(`Guardado nos Documentos: ${v.title}`, 2600); } break;
      case 'docError': D.busyIa = false; Sound.play('error'); toast(v.text, 3200); if (v.id && v.id === D.id) { if (D.busy) { D.busy = false; D.dirty = true; state('Não salvou. Tenta de novo na próxima letra'); } if (D.doc?.kind === 'image') fillBody(); } break;
      case 'docExported': toast('Salvo em Downloads'); send({ t: 'revealPath', path: v.path }); break;
      default: return false;
    }
    return true;
  }

  return {
    recv, render, open, wirePage, cite,
    enter: () => { aiSend('docsOpen'); render(); },
    leave: () => { leave(); if (D.page) { D.page.firstChild._lib = false; D.page.firstChild.replaceChildren(); } Object.assign(D, { id: '', doc: null, edit: false, from: 'docs' }); },
    escape: () => { if (!D.id) return false; if (D.ver) { D.ver = 0; renderDoc(); } else back(); return true; },
    count: () => (D.list || []).filter((x) => !x.gone).length,
    saveMsg: (body, author) => aiSend('docMsg', { title: '', body, conv: AI.activeConv?.id || '', author: author || 'ia' }),
    saveConv: (id) => aiSend('docConv', { id }),
    saveFiles: (paths) => aiSend('docImport', { paths }),
    dragging: (on) => D.page?.classList.toggle('drop', on),
    match: (q) => (D.list || []).filter((x) => !x.gone && (!q || fold(`${x.title} ${(KIND[x.kind] || KIND.doc)[0]}`).includes(fold(q)))).slice(0, q ? 8 : 4),
    icon: (k) => ICONS[(KIND[k] || KIND.doc)[1]],
    kind: (id) => (D.list || []).find((x) => x.id === id)?.kind || 'doc',
    kindName: (k) => (KIND[k] || KIND.doc)[0],
  };
};

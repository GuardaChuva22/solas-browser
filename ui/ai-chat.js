'use strict';
/* ═══════════════════════════ Solas — conversas ═══════════════════════════
 * Busca no conteúdo, favoritas, tentar de novo com versões, ramos, comparar modelos, biblioteca de prompts,
 * uso, lixeira e exportação. O trabalho pesado é do Rust: src/ai/convs.rs.
 */

const createAiChat = (d) => {
  const { AI, aiSend } = d;
  const C = {
    page: null, tab: 'prompts', q: '', hits: null, find: 0, jump: '', undo: null, undoT: 0,
    prompts: [], pq: '', del: '', stars: null, trash: null, usage: null, days: 30, by: 'model', table: false, after: null, exportAs: '',
    cmp: { sides: [], text: '', runs: [], live: false },
  };
  const n = (v) => Math.round(v || 0).toLocaleString('pt-BR');
  const plural = (x, a, b) => `${n(x)} ${x === 1 ? a : b}`;
  const compact = (v) => (v >= 1e6 ? `${(v / 1e6).toFixed(1).replace('.', ',').replace(',0', '')} mi` : v >= 1e4 ? `${Math.round(v / 1e3)} mil` : n(v));
  const fold = (t) => String(t).normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const modelName = (acc, id) => (d.findAccount(acc)?.models || AI.accounts.flatMap((a) => a.models || [])).find((m) => m.id === id)?.name || niceId(id);
  // Conta removida ou modelo aposentado: o código vira um nome legível.
  const niceId = (id) => (id || '').replace(/^gpt-/, 'GPT-').replace(/-\d{8}$/, '').replace(/(\d)-(?=\d)/g, '$1.').replace(/(?!^GPT)-/g, (m, i, s) => (/^GPT/.test(s) && i === 3 ? '-' : ' ')).replace(/(^|\s)[a-z]/g, (x) => x.toUpperCase());
  const provIcon = (p) => h(`span.ai-model-ico.${p || 'claude'}`, null, svg(d.providerIcon(p)));
  const act = (icon, label, onclick, cls = '') => h(`button.ai-msg-act${cls}`, { type: 'button', title: label, 'aria-label': label, onclick }, svg(icon));
  const item = (icon, label, run, cls = '') => h(`button.ai-ctx-item${cls}`, { onclick: () => { d.closeCtx(); run(); } }, svg(icon), h('span', null, label));
  const menuAt = (el, ...kids) => { d.closeCtx(); const r = el.getBoundingClientRect(); d.placeCtx(h('div.ai-ctx', { role: 'menu' }, ...kids.filter(Boolean)), r.left, r.bottom + 4); };

  /* ───────── busca no conteúdo ───────── */

  function search(q) {
    clearTimeout(C.find);
    C.q = q.trim();
    if (C.q.length < 3) { C.hits = null; return; }
    C.find = setTimeout(() => aiSend('convSearch', { q: C.q }), 170);
  }
  const hits = () => (C.q.length >= 3 && C.hits?.q === C.q ? C.hits.hits : []);
  const pending = () => C.q.length >= 3 && C.hits?.q !== C.q;

  const bare = (t) => String(t || '').replace(/\*\*|__|`/g, '');
  function hitsSection() {
    const l = hits();
    if (!l.length) return null;
    return h('section.ai-side-sec.ai-hits', null,
      h('div.ai-sec-hd', null, h('span.ai-sec-lbl', null, 'Nas mensagens')),
      ...l.map((x) => h('button.ai-hit', { type: 'button', title: x.title, onclick: () => openAt(x.convId, x.msgId) },
        h('span.ai-hit-top', null, provIcon(x.provider), h('b', null, x.title || 'Nova conversa'), x.count > 1 ? h('small', null, String(x.count)) : null),
        h('span.ai-hit-txt', null, bare(x.text[0]), h('mark', null, x.text[1]), bare(x.text[2])))));
  }

  /** Abre a conversa e para na mensagem. */
  function openAt(convId, msgId) {
    C.jump = msgId;
    const ag = AI.agents.find((a) => a.dmConvId === convId);
    if (AI.activeConvId === convId && AI.activeConv) { if (AI.view !== 'chat') d.setView('chat'); landed(); return; }
    ag ? d.openAgentDm(ag.id) : d.openConversation(convId);
  }
  function landed() {
    if (!C.jump) return;
    const el = d.refs().feedInner?.querySelector(`.ai-msg[data-mid="${CSS.escape(C.jump)}"]`);
    if (!el) return;
    C.jump = '';
    AI.atBottom = false;
    const go = () => el.scrollIntoView({ block: 'center' });
    go(); requestAnimationFrame(go); // imagens e código acima ainda podem mudar de altura
    el.classList.add('found');
    setTimeout(() => el.classList.remove('found'), 2200);
  }

  /* ───────── rodapé da resposta ───────── */

  const isLast = (msg) => AI.activeConv?.messages?.at(-1)?.id === msg.id;
  const versions = (msg) => [...(msg.alts || []), msg].sort((a, b) => a.ts - b.ts || (a.id < b.id ? -1 : 1));

  function star(msg, btn) {
    msg.starred = !msg.starred;
    aiSend('convStar', { convId: AI.activeConvId, msgId: msg.id, on: msg.starred });
    btn.classList.toggle('on', msg.starred);
    btn.setAttribute('aria-pressed', String(msg.starred));
    Sound.play(msg.starred ? 'star' : 'tick');
  }

  function foot(msg) {
    const st = act(ICONS.star, 'Favoritar resposta', () => star(msg, st), `.star${msg.starred ? '.on' : ''}`);
    st.setAttribute('aria-pressed', String(!!msg.starred));
    const again = act(ICONS.rotateCw, 'Tentar de novo', () => retryMenu(msg, again), '.last-only');
    const all = versions(msg), at = all.indexOf(msg);
    const go = (to) => aiSend('convVersion', { convId: AI.activeConvId, msgId: msg.id, to });
    return [
      msg.content ? st : null,
      again,
      msg.content ? act(ICONS.copyPlus, 'Ramificar daqui em outra conversa', () => aiSend('convFork', { convId: AI.activeConvId, msgId: msg.id })) : null,
      all.length > 1 ? h('span.ai-vers.last-only', { role: 'group', 'aria-label': 'Versões da resposta' },
        h('button.ai-msg-act', { type: 'button', disabled: at === 0, 'aria-label': 'Versão anterior', onclick: () => go(at - 1) }, svg(ICONS.chevronLeft)),
        h('span', null, `${at + 1}/${all.length}`),
        h('button.ai-msg-act', { type: 'button', disabled: at === all.length - 1, 'aria-label': 'Próxima versão', onclick: () => go(at + 1) }, svg(ICONS.chevronRight))) : null,
    ];
  }

  function retryMenu(msg, btn) {
    if (AI.runningConvs.has(AI.activeConvId)) { toast('Espere a resposta terminar'); return; }
    const conv = AI.activeConvId, files = d.changedFiles(msg.id);
    const same = { accountId: d.findAccount(msg.accountId)?.status === 'connected' ? msg.accountId : AI.selectedAccountId, model: msg.model, effort: msg.effort };
    const run = (o, undo = false) => {
      const go = () => { Sound.play('pop'); AI.atBottom = true; aiSend('convRetry', { convId: conv, msgId: msg.id, ...o }); };
      if (!undo) { go(); return; }
      const ask = AI.activeConv.messages.findLast((m) => m.role === 'user');
      C.after = go;
      aiSend('changesRewind', { convId: conv, msgId: ask.id, files: true, talk: false });
    };
    const other = (undo) => d.toggleModelPicker(btn, { accountId: same.accountId, model: same.model, onPick: (accountId, model) => run({ accountId, model, effort: msg.effort }, undo) });
    menuAt(btn,
      item(ICONS.rotateCw, 'Mesmo modelo', () => run(same)),
      item(ICONS.arrowRightLeft, 'Outro modelo…', () => other(false)),
      files ? h('div.ai-ctx-sep') : null,
      files ? h('div.ai-ctx-sublbl', null, `Esta resposta mudou ${plural(files, 'arquivo', 'arquivos')}`) : null,
      files ? item(ICONS.undo, 'Desfazer e repetir', () => run(same, true)) : null,
      files ? item(ICONS.arrowRightLeft, 'Desfazer e trocar modelo…', () => other(true)) : null);
  }

  /* ───────── lixeira ───────── */

  /** Aviso na barra lateral: some sozinho, mas a conversa segue na lixeira por 30 dias. */
  function binned(convId) {
    C.undo = convId;
    clearTimeout(C.undoT);
    C.undoT = setTimeout(() => { C.undo = null; undoBar(); }, 9000);
    undoBar();
    Sound.play('close');
  }
  function undoBar() {
    const host = d.refs().undoSlot;
    if (!host) return;
    host.replaceChildren(...(C.undo ? [h('div.ai-undo', { role: 'status' }, svg(ICONS.trash), h('span', null, 'Foi para a lixeira'),
      UI.button('Desfazer', { size: 'sm', onClick: () => { aiSend('convRestore', { convId: C.undo, open: true }); C.undo = null; undoBar(); } }))] : []));
  }

  /* ───────── página Biblioteca ───────── */

  const TABS = [['prompts', 'Prompts'], ['stars', 'Favoritas'], ['usage', 'Uso'], ['trash', 'Lixeira']];
  const ABOUT = {
    prompts: 'Pedidos que você repete. Escreva / na conversa para usar.',
    stars: 'As respostas que você marcou com a estrela.',
    usage: 'Tokens que os modelos escreveram nas conversas guardadas neste PC.',
    trash: 'Conversas excluídas ficam aqui por 30 dias.',
  };

  function enter(tab = '') {
    if (tab) C.tab = tab;
    C.del = '';
    if (C.tab === 'stars') { C.stars = null; aiSend('convStars'); }
    if (C.tab === 'trash') { C.trash = null; aiSend('convTrash'); }
    if (C.tab === 'usage') aiSend('convUsage', { days: C.days });
    render();
  }

  function render() {
    const inner = C.page?.firstChild;
    if (!inner || AI.view !== 'library') return;
    const acts = {
      prompts: () => [UI.button('Novo prompt', { icon: ICONS.plus, variant: 'primary', onClick: () => editPrompt() })],
      trash: () => (C.trash?.length ? (C.del === 'all'
        ? [UI.button('Esvaziar de vez', { variant: 'danger', onClick: () => { C.del = ''; aiSend('convPurge', { all: true }); } }), UI.button('Cancelar', { variant: 'ghost', onClick: () => { C.del = ''; render(); } })]
        : [UI.button('Esvaziar', { icon: ICONS.trash, variant: 'ghost', onClick: () => { C.del = 'all'; render(); } })]) : []),
      usage: () => [UI.seg([[7, '7 dias'], [30, '30 dias'], [90, '90 dias']], C.days, (v) => { C.days = v; aiSend('convUsage', { days: v }); }, { size: 'sm' })],
    };
    const keep = document.activeElement?.closest?.('.lb-find') ? document.activeElement.selectionStart : null;
    inner.replaceChildren(
      h('div.ai-conn-head', null, h('div.ai-conn-head-txt', null, h('h1', null, 'Biblioteca'), h('p', null, ABOUT[C.tab])),
        h('div.ai-conn-head-acts', null, ...(acts[C.tab]?.() || []))),
      h('div.lb-tabs', null, UI.seg(TABS, C.tab, (t) => enter(t), { size: 'sm' })),
      h('div.lb-body', null, ...[({ prompts: promptsView, stars: starsView, usage: usageView, trash: trashView })[C.tab]()].flat().filter(Boolean)));
    if (keep !== null) { const f = inner.querySelector('.lb-find input'); f?.focus(); f?.setSelectionRange(keep, keep); }
  }
  const wait = () => h('div.wk-wait', null, h('span.ai-spinner'));
  const blank = (title, text, ...kids) => h('div.wk-empty', null, h('b', null, title), h('span', null, text), ...kids);

  /* prompts */

  const fieldsOf = (t) => [...new Set([...t.matchAll(/\{\{\s*([^{}\n]{1,60}?)\s*\}\}/g)].map((m) => m[1]))];
  const ranked = () => [...C.prompts].sort((a, b) => (b.uses || 0) - (a.uses || 0) || b.at - a.at);
  const matchPrompts = (q) => ranked().filter((p) => !q || fold(`${p.title} ${p.text}`).includes(fold(q)));

  function promptsView() {
    if (!C.prompts.length) {
      return blank('Guarde os pedidos que você mais repete', 'Use {{nome}} onde o texto muda. O Solas pergunta na hora de usar.',
        UI.button('Criar o primeiro', { icon: ICONS.plus, onClick: () => editPrompt() }));
    }
    const find = UI.field({ value: C.pq, placeholder: 'Buscar prompt', icon: ICONS.search, onInput: (v) => { C.pq = v; render(); } });
    find.classList.add('lb-find');
    const l = matchPrompts(C.pq);
    return [C.prompts.length > 6 || C.pq ? find : null, l.length ? h('div.lb-grid', null, ...l.map((p) => h('article.lb-card', null,
      h('button.lb-open', { type: 'button', title: 'Usar na conversa', onclick: () => usePrompt(p) }, h('b', null, p.title), h('p', null, p.text)),
      h('footer', null,
        h('small', null, [fieldsOf(p.text).length ? plural(fieldsOf(p.text).length, 'campo', 'campos') : '', p.uses ? `usado ${plural(p.uses, 'vez', 'vezes')}` : ''].filter(Boolean).join(' · ')),
        ...(C.del === p.id
          ? [UI.button('Excluir', { size: 'sm', variant: 'danger', onClick: () => { C.del = ''; aiSend('convPromptDelete', { id: p.id }); } }), UI.button('Manter', { size: 'sm', variant: 'ghost', onClick: () => { C.del = ''; render(); } })]
          : [UI.iconButton(ICONS.pencil, { label: 'Editar', size: 'sm', onClick: () => editPrompt(p) }), UI.iconButton(ICONS.trash, { label: 'Excluir', size: 'sm', onClick: () => { C.del = p.id; render(); } })])))))
      : UI.empty('Nenhum prompt com esse texto')];
  }

  function editPrompt(p = null, text = '') {
    const f = { id: p?.id || '', title: p?.title || '', text: p?.text || text };
    const save = () => {
      if (!f.text.trim()) { d.fmInvalid('text', 'Escreva o pedido'); return; }
      const title = f.title.trim() || f.text.trim().split('\n')[0].slice(0, 60);
      aiSend('convPromptSave', { id: f.id, title, text: f.text.trim() });
      d.closeModal(); Sound.play('star'); toast('Prompt salvo');
    };
    const note = h('p.ai-fm-hint');
    const paint = () => { const v = fieldsOf(f.text); note.textContent = v.length ? `Pergunta antes de usar: ${v.join(', ')}` : 'Escreva {{nome}} no que muda a cada uso, e o Solas pergunta antes.'; };
    d.openEditor('prompt', { title: p ? 'Editar prompt' : 'Novo prompt', state: f, save,
      render: () => { AI.modalEl._body.replaceChildren(
        d.fmBlock('title', 'Nome', d.fmText('lb-name', { value: f.title, placeholder: 'Ex.: Revisar texto de cliente', onInput: (v) => { f.title = v; } })),
        d.fmBlock('text', 'Pedido', d.fmArea({ value: f.text, cls: '.big', placeholder: 'Ex.: Revise este texto para {{cliente}} em tom {{tom}}:', onInput: (v) => { f.text = v; paint(); } }), note)); paint(); },
      actions: () => [UI.button('Cancelar', { variant: 'ghost', onClick: () => AI.modalEl?._tryClose() }), UI.button('Salvar', { variant: 'primary', title: 'Ctrl+Enter', onClick: save })] });
  }

  function usePrompt(p) {
    const names = fieldsOf(p.text), vals = {};
    const put = () => {
      aiSend('convPromptUsed', { id: p.id });
      if (AI.view !== 'chat') d.setView('chat');
      d.compose(p.text.replace(/\{\{\s*([^{}\n]{1,60}?)\s*\}\}/g, (_, k) => vals[k] ?? ''));
    };
    if (!names.length) { put(); return; }
    const save = () => {
      const miss = names.find((k) => !vals[k]?.trim());
      if (miss) { d.fmInvalid(miss, 'Preencha este campo'); return; }
      d.closeModal(); put();
    };
    d.openEditor('fill', { title: p.title, state: {}, save,
      render: () => AI.modalEl._body.replaceChildren(...names.map((k) => d.fmBlock(k, k, d.fmArea({ value: '', placeholder: k, cls: '.line', onInput: (v) => { vals[k] = v; } })))),
      actions: () => [UI.button('Cancelar', { variant: 'ghost', onClick: () => d.closeModal() }), UI.button('Usar', { variant: 'primary', title: 'Ctrl+Enter', onClick: save })] });
    setTimeout(() => AI.modalEl?._body.querySelector('textarea')?.focus(), 50);
  }

  /* favoritas */

  function starsView() {
    if (!C.stars) return wait();
    if (!C.stars.length) return blank('Nenhuma favorita ainda', 'Passe o mouse sobre uma resposta e clique na estrela para achá-la aqui depois.');
    return h('div.lb-list', null, ...C.stars.map((x) => h('article.lb-star', null,
      h('button.lb-open', { type: 'button', onclick: () => openAt(x.convId, x.msgId) },
        h('span.lb-top', null, provIcon(x.provider), h('b', null, x.title || 'Nova conversa'), h('time', null, d.ago(x.ts))),
        h('p', null, x.text.replace(/```[\s\S]*?(```|$)/g, ' [código] ').replace(/[*_`#>]/g, ''))),
      UI.iconButton(ICONS.star, { label: 'Tirar das favoritas', size: 'sm', active: true, onClick: () => {
        aiSend('convStar', { convId: x.convId, msgId: x.msgId, on: false });
        const m = AI.activeConv?.messages?.find((y) => y.id === x.msgId);
        if (m) m.starred = false;
        C.stars = C.stars.filter((y) => y !== x); render();
      } }))));
  }

  /* lixeira */

  function trashView() {
    if (!C.trash) return wait();
    if (!C.trash.length) return blank('A lixeira está vazia', 'O que você excluir fica 30 dias aqui antes de sumir.');
    return h('div.lb-list', null, ...C.trash.map((x) => h('article.lb-row', null, provIcon(x.provider),
      h('div', null, h('b', null, x.title || 'Nova conversa'), h('small', null, `${plural(x.count, 'mensagem', 'mensagens')} · ${x.days > 0 ? `some em ${plural(x.days, 'dia', 'dias')}` : 'some hoje'}`)),
      ...(C.del === x.id
        ? [UI.button('Excluir de vez', { size: 'sm', variant: 'danger', onClick: () => { C.del = ''; aiSend('convPurge', { convId: x.id }); } }), UI.button('Manter', { size: 'sm', variant: 'ghost', onClick: () => { C.del = ''; render(); } })]
        : [UI.button('Restaurar', { size: 'sm', onClick: () => aiSend('convRestore', { convId: x.id }) }), UI.iconButton(ICONS.trash, { label: 'Excluir de vez', size: 'sm', onClick: () => { C.del = x.id; render(); } })]))));
  }

  /* uso */

  const dayLabel = (i, long) => new Date(i * 864e5).toLocaleDateString('pt-BR', { timeZone: 'UTC', day: 'numeric', month: long ? 'long' : 'short', ...(long ? { weekday: 'long' } : {}) }).replace('.', '');

  function usageView() {
    const u = C.usage;
    if (!u || u.days !== C.days) return wait();
    if (!u.rows.length) return blank('Sem respostas neste período', 'O uso aparece aqui conforme você conversa.');
    const sum = (l, k) => l.reduce((t, r) => t + r[k], 0);
    const days = Array.from({ length: u.days }, (_, i) => { const rows = u.rows.filter((r) => r.day === u.first + i); return { day: u.first + i, out: sum(rows, 'out'), turns: sum(rows, 'turns') }; });
    const group = new Map();
    for (const r of u.rows) {
      const k = C.by === 'model' ? r.model : r.accountId;
      const g = group.get(k) || { name: C.by === 'model' ? modelName(r.accountId, r.model) : d.findAccount(r.accountId)?.label || r.label || 'Conta removida', provider: r.provider, out: 0, in: 0, turns: 0, ms: 0 };
      g.out += r.out; g.in += r.in; g.turns += r.turns; g.ms += r.ms;
      group.set(k, g);
    }
    const list = [...group.values()].sort((a, b) => b.out - a.out), max = list[0]?.out || 1;
    const tile = (v, l) => h('div.lb-tile', null, h('b', null, v), h('span', null, l));
    const ms = sum(u.rows, 'ms');
    return [
      h('div.lb-tiles', null, tile(compact(sum(u.rows, 'out')), 'tokens escritos'), tile(n(sum(u.rows, 'turns')), 'respostas'),
        tile(ms >= 36e5 ? `${(ms / 36e5).toFixed(1).replace('.', ',')} h` : `${Math.round(ms / 6e4)} min`, 'de trabalho'), tile(n(days.filter((x) => x.turns).length), 'dias com uso')),
      h('section.lb-sec', null, h('header', null, h('h2', null, 'Tokens escritos por dia'),
        UI.button(C.table ? 'Ver gráfico' : 'Ver tabela', { size: 'sm', variant: 'ghost', onClick: () => { C.table = !C.table; render(); } })),
        C.table ? dayTable(days) : dayChart(days)),
      h('section.lb-sec', null, h('header', null, h('h2', null, 'Quem trabalhou'), UI.seg([['model', 'Por modelo'], ['account', 'Por conta']], C.by, (v) => { C.by = v; render(); }, { size: 'sm' })),
        h('div.lb-bars', { role: 'table', 'aria-label': 'Uso' }, ...list.map((g) => h('div.lb-bar', { role: 'row', title: `${n(g.in)} tokens lidos` },
          h('span.lb-who', { role: 'cell' }, provIcon(g.provider), h('b', null, g.name)),
          h('span.lb-trk', { 'aria-hidden': 'true' }, h('i', { style: `width:${Math.max(.6, g.out / max * 100)}%` })),
          h('span.lb-val', { role: 'cell' }, compact(g.out)), h('small', { role: 'cell' }, plural(g.turns, 'resposta', 'respostas')))))),
      u.top.length ? h('section.lb-sec', null, h('header', null, h('h2', null, 'Conversas que mais usaram')),
        h('div.lb-list', null, ...u.top.map((x) => h('button.lb-line', { type: 'button', onclick: () => d.openConversation(x.convId) }, h('b', null, x.title || 'Nova conversa'), h('span', null, `${compact(x.out)} tokens`))))) : null,
    ].filter(Boolean);
  }

  const dayTable = (days) => h('div.lb-table', null, h('table', null,
    h('thead', null, h('tr', null, h('th', null, 'Dia'), h('th', null, 'Tokens'), h('th', null, 'Respostas'))),
    h('tbody', null, ...days.filter((x) => x.turns).reverse().map((x) => h('tr', null, h('td', null, dayLabel(x.day, true)), h('td', null, n(x.out)), h('td', null, n(x.turns)))))));

  function dayChart(days) {
    const peak = Math.max(...days.map((x) => x.out), 1);
    // Escala em número redondo: 1, 2 ou 5 vezes uma potência de dez.
    const pow = 10 ** Math.floor(Math.log10(peak)), top = [1, 2, 5, 10].map((k) => k * pow).find((v) => v >= peak);
    const tip = h('div.lb-tip', { hidden: true, role: 'status' });
    const cols = h('div.lb-cols', { onpointerleave: () => { tip.hidden = true; } }, ...days.map((x) => {
      const show = () => {
        tip.hidden = false;
        tip.replaceChildren(h('b', null, `${n(x.out)} tokens`), h('span', null, `${plural(x.turns, 'resposta', 'respostas')} · ${dayLabel(x.day, true)}`));
        const c = col.getBoundingClientRect(), p = plot.getBoundingClientRect();
        tip.style.left = `${clamp(c.left - p.left + c.width / 2, 80, p.width - 80)}px`;
      };
      const col = h('button.lb-col', { type: 'button', 'aria-label': `${dayLabel(x.day, true)}: ${n(x.out)} tokens`, onpointerenter: show, onfocus: show, onblur: () => { tip.hidden = true; } },
        x.out ? h('i', { style: `height:${Math.max(1.5, x.out / top * 100)}%` }) : null);
      return col;
    }));
    const every = Math.ceil(days.length / 6);
    const plot = h('div.lb-plot', null, h('div.lb-grid-y', { 'aria-hidden': 'true' }, ...[top, top / 2, 0].map((v) => h('span', null, compact(v)))), cols, tip);
    return h('div.lb-chart', null, plot, h('div.lb-x', { 'aria-hidden': 'true' }, ...days.filter((_, i) => i % every === 0).map((x) => h('span', null, dayLabel(x.day)))));
  }

  /* ───────── comparar modelos ───────── */

  const cmpId = () => `cmp_${crypto.getRandomValues(new Uint32Array(2)).join('_')}`;

  function startSides() {
    const conn = d.connectedAccounts(), out = [];
    const cur = d.findAccount(AI.selectedAccountId);
    if (cur?.status === 'connected' && AI.selectedModel) out.push({ accountId: cur.id, model: AI.selectedModel });
    for (const a of conn) if (out.length < 2 && a.models?.length && !out.some((x) => d.findAccount(x.accountId)?.provider === a.provider)) out.push({ accountId: a.id, model: a.models[0].id });
    for (const m of conn.flatMap((a) => (a.models || []).map((x) => ({ accountId: a.id, model: x.id })))) if (out.length < 2 && !out.some((x) => x.model === m.model)) out.push(m);
    return out;
  }

  function dropRuns() {
    const ids = C.cmp.runs.map((r) => r.id);
    if (ids.length) aiSend('convCompareEnd', { ids });
    C.cmp.runs = [];
  }

  function runCompare() {
    const c = C.cmp;
    if (!c.text.trim()) { toast('Escreva a pergunta'); C.cmpPage?.querySelector('textarea')?.focus(); return; }
    if (c.sides.length < 2) { toast('Escolha pelo menos dois modelos'); return; }
    dropRuns();
    c.runs = c.sides.map((s) => ({ ...s, id: cmpId(), msg: null, done: false, err: '' }));
    aiSend('convCompare', { text: c.text.trim(), cwd: '', sides: c.runs.map((r) => ({ convId: r.id, accountId: r.accountId, model: r.model, effort: 'medium' })) });
    Sound.play('pop');
    renderCompare();
  }

  function renderCompare() {
    const inner = C.cmpPage?.firstChild, c = C.cmp;
    if (!inner || AI.view !== 'compare') return;
    if (!c.sides.length) c.sides = startSides();
    const busy = c.runs.some((r) => !r.done);
    const pick = (i, el) => d.toggleModelPicker(el, { accountId: c.sides[i]?.accountId || '', model: c.sides[i]?.model || '', onPick: (accountId, model) => {
      if (i < 0) c.sides.push({ accountId, model }); else c.sides[i] = { accountId, model };
      renderCompare();
    } });
    const ta = d.fmArea({ value: c.text, placeholder: 'O que você quer perguntar a todos?', cls: '.cp-ask', onInput: (v) => { c.text = v; } });
    ta.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); if (!busy) runCompare(); } });
    const add = h('button.cp-side.add', { type: 'button', onclick: () => pick(-1, add) }, svg(ICONS.plus), h('span', null, 'Modelo'));
    inner.replaceChildren(...[
      h('div.ai-conn-head', null, h('div.ai-conn-head-txt', null, h('h1', null, 'Comparar modelos'),
        h('p', null, 'A mesma pergunta para até quatro modelos ao mesmo tempo. Eles só leem, não mudam arquivos, e cada um gasta a cota da própria assinatura.'))),
      h('div.cp-form', null, ta, h('div.cp-bar', null,
        ...c.sides.map((s, i) => { const el = h('span.cp-side', null,
          h('button', { type: 'button', title: 'Trocar modelo', disabled: busy, onclick: () => pick(i, el) }, provIcon(d.findAccount(s.accountId)?.provider), h('span', null, modelName(s.accountId, s.model))),
          c.sides.length > 2 && !busy ? h('button.x', { type: 'button', 'aria-label': 'Tirar', onclick: () => { c.sides.splice(i, 1); renderCompare(); } }, svg(ICONS.x)) : null); return el; }),
        c.sides.length < 4 && !busy ? add : null, h('span.cp-gap'),
        busy ? UI.button('Parar', { icon: ICONS.stopSquare, onClick: () => { for (const r of c.runs) if (!r.done) aiSend('stopTurn', { convId: r.id }); } })
          : UI.button(c.runs.length ? 'Comparar de novo' : 'Comparar', { variant: 'primary', onClick: runCompare }))),
      c.runs.length ? h('div.cp-cols', { style: `--n:${c.runs.length}` }, ...c.runs.map((r) => { r.el = h('article.cp-col'); paintRun(r); return r.el; })) : null].filter(Boolean));
    if (!c.runs.length) setTimeout(() => ta.focus(), 40);
  }

  function paintRun(r) {
    r.wait = 0;
    if (!r.el) return;
    const m = r.msg, md = h('div.ai-md');
    if (m?.content) { md.innerHTML = d.renderMarkdown(m.content); if (r.done) d.wireMarkdown(md); }
    const top = r.el.querySelector('.cp-out')?.scrollTop || 0;
    r.el.replaceChildren(...[
      h('header', null, provIcon(d.findAccount(r.accountId)?.provider), h('b', null, modelName(r.accountId, r.model)),
        r.done ? h('small', null, r.err ? 'Falhou' : [m?.durationMs ? d.fmtWorked(m.durationMs) : '', m?.tokensOut ? `${compact(m.tokensOut)} tokens` : ''].filter(Boolean).join(' · ')) : h('span.ai-spinner', { role: 'img', 'aria-label': 'Respondendo' })),
      h('div.cp-out', { tabindex: '0' }, m?.content ? md : r.err ? h('div.ai-err-box', null, r.err) : h('span.cp-wait', null, m?.tools?.length ? 'Pesquisando…' : 'Pensando…')),
      r.done && m?.content && !r.err ? h('footer', null,
        UI.button('Continuar com este', { size: 'sm', variant: 'primary', onClick: () => aiSend('convFork', { convId: r.id, msgId: '' }) }),
        act(ICONS.copy, 'Copiar resposta', () => { navigator.clipboard?.writeText(m.content); toast('Copiado'); })) : null].filter(Boolean));
    const out = r.el.querySelector('.cp-out');
    if (out) out.scrollTop = top;
  }

  function compareEvent(ev, v) {
    const r = C.cmp.runs.find((x) => x.id === v.convId);
    if (!r) return;
    const soon = () => { r.wait ||= setTimeout(() => paintRun(r), 110); };
    if (ev === 'turnStart') { r.msg = v.assistantMsg; soon(); }
    else if (ev === 'turnDelta' && r.msg) { r.msg.content = (r.msg.content || '') + (v.text || ''); soon(); }
    else if (ev === 'turnPromoteThinking' && r.msg) { r.msg.content = ''; soon(); }
    else if (ev === 'turnTool' && r.msg) { (r.msg.tools ||= []).push(v.tool); soon(); }
    else if (ev === 'turnDone' || ev === 'turnStopped' || ev === 'convError') {
      clearTimeout(r.wait);
      if (v.msg && ev === 'turnDone') r.msg = v.msg;
      r.done = true;
      r.err = ev === 'convError' ? v.msg : v.error || (ev === 'turnStopped' && !r.msg?.content ? 'Parado antes de responder.' : '');
      if (C.cmp.runs.every((x) => x.done)) { Sound.play('recv'); renderCompare(); } else paintRun(r);
    }
  }

  /* ───────── exportar ───────── */

  const exportMenu = (c) => [h('div.ai-ctx-sep'), h('div.ai-ctx-sublbl', null, 'Exportar'),
    ...[['md', 'Markdown', ICONS.fileText], ['html', 'Página HTML', ICONS.code], ['pdf', 'PDF', ICONS.printer]].map(([k, l, i]) => item(i, l, () => { toast('Preparando…'); aiSend('convFull', { convId: c.id, use: k }); }))];

  // Blocos interativos e fotos deste PC não funcionam fora do Solas: viram uma linha de texto.
  const plain = (t) => t.replace(/```solas-[a-z0-9]+[\s\S]*?(```|$)/g, '_[bloco interativo do Solas]_').replace(/!\[([^\]]*)\]\((?!https?:)[^)]*\)/g, (_, a) => `_[arquivo: ${a || 'imagem'}]_`);
  const who = (m) => (m.role === 'user' ? 'Você' : modelName(m.accountId, m.model) || 'IA');
  const when = (ts) => new Date(ts * 1000).toLocaleString('pt-BR', { dateStyle: 'short', timeStyle: 'short' });

  function exportConv(c, kind) {
    const l = (c.messages || []).filter((m) => ['user', 'assistant'].includes(m.role) && m.content?.trim());
    if (!l.length) { toast('Conversa vazia'); return; }
    const title = c.title || 'Conversa';
    let data;
    if (kind === 'md') data = `# ${title}\n\n${l.map((m) => `## ${who(m)}\n_${when(m.ts)}_\n\n${plain(m.content)}`).join('\n\n')}\n`;
    else {
      const css = 'body{max-width:760px;margin:40px auto;padding:0 24px;font:16px/1.6 "Segoe UI",system-ui,sans-serif;color:#1a1a1a;background:#fff}h1{font-size:26px;line-height:1.25}article{margin:28px 0}article>header{display:flex;gap:10px;align-items:baseline;margin-bottom:6px;font-size:13px;color:#666}article>header b{color:#1a1a1a;font-size:14px}.me>div{background:#f3f3f3;border-radius:14px;padding:12px 16px}pre{background:#f6f6f7;border-radius:10px;padding:14px;overflow:auto;white-space:pre-wrap;font:13px/1.5 Consolas,monospace}code{font-family:Consolas,monospace;font-size:.92em}table{border-collapse:collapse;width:100%}td,th{border:1px solid #ddd;padding:6px 10px;text-align:left}img{max-width:100%}blockquote{margin:0;padding-left:14px;border-left:3px solid #ddd;color:#555}article>div>:first-child,article>div>:only-child>:first-child{margin-top:0}article>div>:last-child,article>div>:only-child>:last-child{margin-bottom:0}button,svg{display:none}@media print{body{margin:0;max-width:none;padding:0;font-size:11.5pt}article{margin:20px 0}article>header{break-after:avoid}pre,tr,img{break-inside:avoid}*{print-color-adjust:exact}}';
      const body = l.map((m) => {
        const box = h('div');
        box.innerHTML = d.renderMarkdown(plain(m.content));
        for (const x of box.querySelectorAll('.ai-code-head, button, svg, script, iframe')) x.remove();
        return `<article class="${m.role === 'user' ? 'me' : 'ai'}"><header><b>${escapeHtml(who(m))}</b><time>${when(m.ts)}</time></header><div>${box.innerHTML}</div></article>`;
      }).join('\n');
      data = `<!doctype html><html lang="pt-BR"><head><meta charset="utf-8"><title>${escapeHtml(title)}</title><style>${css}</style></head><body><h1>${escapeHtml(title)}</h1>\n${body}</body></html>`;
    }
    send({ t: 'exportDoc', name: title, kind, data });
  }

  /* ───────── avisos de fim ───────── */

  /** Resposta longa que terminou com o Solas fora da frente. */
  function finished(v) {
    const m = v.msg, c = AI.conversations.find((x) => x.id === v.convId);
    if (!settings.aiDone || !m || !c || c.agentId || c.parentId || /^(job|cmp|run|side)_/.test(v.convId)) return;
    if (!(document.hidden || body.classList.contains('unfocused')) || (m.durationMs || 0) < 15000) return;
    const text = (v.error || m.content || '').replace(/```[\s\S]*?(```|$)/g, ' ').replace(/[*_`#>]|\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/\s+/g, ' ').trim();
    send({ t: 'aiDone', title: c.title || 'Resposta pronta', sub: (v.error ? 'Parou: ' : '') + text.slice(0, 140), convId: v.convId });
  }

  /* ───────── eventos ───────── */

  function recv(ev, v) {
    if (v?.convId?.startsWith?.('cmp_') && ev !== 'convForked') { compareEvent(ev, v); return true; }
    if (ev === 'convHits') { if (v.q === C.q) { C.hits = v; if (AI.searchOpen) d.renderConvList(); } }
    else if (ev === 'convBinned') binned(v.convId);
    else if (ev === 'convRestored') { Sound.play('open'); toast('Conversa restaurada'); if (v.open) d.openConversation(v.convId); }
    else if (ev === 'convTrash') { C.trash = v.items; if (C.tab === 'trash') render(); }
    else if (ev === 'convStars') { C.stars = v.items; if (C.tab === 'stars') render(); }
    else if (ev === 'convUsage') { C.usage = v; if (C.tab === 'usage') render(); }
    else if (ev === 'prompts') { C.prompts = v.items || []; if (C.tab === 'prompts') render(); }
    else if (ev === 'convForked') {
      const from = C.cmp.runs.length && AI.view === 'compare';
      if (from) { dropRuns(); C.cmp.text = ''; }
      d.openConversation(v.convId); Sound.play('star'); toast(from ? 'Conversa criada com a resposta escolhida' : 'Ramo criado. A conversa original continua igual');
    } else if (ev === 'convVersion') {
      const c = AI.activeConv;
      if (c?.id === v.convId) { const i = c.messages.findIndex((m) => m.id === v.old); if (i >= 0) c.messages[i] = v.msg; d.renderFeed(); }
    } else if (ev === 'convFull') exportConv(v.conv, v.use);
    else if (ev === 'convRescued') toast(`${plural(v.titles.length, 'conversa danificada foi recuperada', 'conversas danificadas foram recuperadas')}: ${v.titles.slice(0, 2).join(', ')}`, 6000);
    else if (ev === 'convError') { Sound.play('error'); toast(v.msg, 5200); if (v.convId && AI.activeConvId === v.convId) aiSend('openConv', { convId: v.convId }); }
    else if (ev === 'changesRewound' && C.after) { const go = C.after; C.after = null; go(); return true; }
    else if (ev === 'changesError' && C.after) { C.after = null; return false; }
    else { if (ev === 'turnDone') finished(v); return false; }
    return true;
  }

  return {
    recv, search, hits, pending, hitsSection, landed, foot, enter, render, renderCompare, matchPrompts, usePrompt, editPrompt, exportMenu, openAt,
    wire: (page, cmpPage) => { C.page = page; C.cmpPage = cmpPage; },
  };
};

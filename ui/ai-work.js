'use strict';
/* ═══════════════════════════ Solas — trabalho dos agentes ═══════════════════════════
 * Mudanças de cada resposta (ver, rejeitar, salvar no git), voltar no tempo, o Quadro de tarefas
 * em paralelo e o "Quando acontecer" das automações. O trabalho é do Rust: changes.rs, jobs.rs, triggers.rs.
 */

const createAiWork = (d) => {
  const { AI, aiSend } = d;
  const W = { recs: new Map(), undo: new Map(), asked: new Set(), open: new Set(), view: null, back: null, board: null, form: null, more: new Set(), del: '', trig: {}, port: 0, pc: null, when: null };
  const plural = (n, a, b) => `${n} ${n === 1 ? a : b}`;
  const name = (p) => String(p).split(/[\\/]/).pop();
  const folder = (p) => String(p).split(/[\\/]/).slice(0, -1).join('/');
  const nums = (f) => (f.add < 0 ? h('span.wk-num', null, 'binário') : h('span.wk-num', null, f.add ? h('i.add', null, `+${f.add}`) : null, f.del ? h('i.del', null, `−${f.del}`) : null));
  const sum = (files) => ({ add: files.reduce((n, f) => n + Math.max(0, f.add), 0), del: files.reduce((n, f) => n + Math.max(0, f.del), 0) });
  const rec = (msgId) => W.recs.get(AI.activeConvId)?.[msgId];

  /* ───────── cartão de mudanças na conversa ───────── */

  function checkLine(c) {
    if (!c || (c.ok === undefined && !c.running)) return null;
    if (c.running) return h('div.wk-check', null, h('span.ai-spinner'), h('span', null, 'Outro modelo está conferindo'));
    const cls = c.ok === true ? '.ok' : c.ok === false ? '.bad' : '';
    const txt = c.ok === true ? (c.model ? 'Conferido por outro modelo' : 'O teste passou') : c.ok === false ? c.note || 'Não passou na conferência' : c.note || 'Sem conferência';
    return h(`div.wk-check${cls}`, { title: c.model || '' }, svg(c.ok === true ? ICONS.shieldCheck : c.ok === false ? ICONS.triangleAlert : ICONS.info), h('span', null, txt));
  }

  function card(msgId, r) {
    const { add, del } = sum(r.files), open = W.open.has(msgId), running = AI.runningConvs.has(AI.activeConvId);
    const rows = open ? r.files.slice(0, 60).map((f) => h(`button.wk-file${f.review === 'rejected' ? '.off' : ''}`, { type: 'button', title: f.path, onclick: () => openDiff(msgId, f.path) },
      h(`i.wk-st.${f.status}`, null, { A: 'novo', D: 'apagado' }[f.status] || 'editado'), h('b', null, name(f.path)), h('small', null, folder(f.path)), nums(f))) : [];
    return h('section.wk-card', { dataset: { sig: JSON.stringify([r.files, r.check, open, running]) } },
      h('header', null,
        h('button.wk-sum', { type: 'button', 'aria-expanded': String(open), onclick: () => { open ? W.open.delete(msgId) : W.open.add(msgId); sync(); } },
          svg(open ? ICONS.chevronDown : ICONS.chevronRight), h('b', null, plural(r.files.length, 'arquivo mudou', 'arquivos mudaram')), nums({ add, del })),
        h('div.wk-acts', null,
          UI.button('Ver mudanças', { size: 'sm', onClick: () => openDiff(msgId) }),
          r.check?.running ? null : UI.button('Conferir', { size: 'sm', variant: 'ghost', title: 'Outro modelo compara o pedido com o que mudou', onClick: () => aiSend('changesVerify', { convId: AI.activeConvId, msgId }) }),
          UI.button('Desfazer', { size: 'sm', variant: 'ghost', icon: ICONS.undo, disabled: running, title: running ? 'Espere a resposta terminar' : 'Voltar ao que era antes desta resposta', onClick: () => askBack(msgId) }))),
      rows.length ? h('div.wk-files', null, ...rows, r.files.length > 60 ? h('small.wk-note', null, `e mais ${r.files.length - 60}`) : null) : null,
      r.shared ? h('small.wk-note', null, 'Outra tarefa usou esta pasta ao mesmo tempo: a lista pode misturar as duas.') : null,
      checkLine(r.check));
  }

  // Encaixa os cartões no que já está na tela, sem refazer as mensagens.
  function sync() {
    const id = AI.activeConvId, feed = d.refs().feedInner;
    if (!feed || !id) return;
    if (!W.asked.has(id)) { W.asked.add(id); aiSend('changesGet', { convId: id }); }
    const recs = W.recs.get(id) || {};
    for (const [mid, r] of Object.entries(recs)) {
      const el = feed.querySelector(`[data-mid="${CSS.escape(mid)}"]`);
      if (!el) continue;
      const old = el.querySelector(':scope > .wk-card'), fresh = card(mid, r);
      // Antes do rodapé: ele flutua no vão entre as mensagens e ficaria embaixo do cartão.
      const foot = el.querySelector(':scope > .ai-msg-foot');
      const keep = old && old.dataset.sig === fresh.dataset.sig ? old : fresh;
      if (old && keep !== old) old.remove();
      if (!keep.parentNode || keep.nextElementSibling !== foot) el.insertBefore(keep, foot);
    }
    const undo = W.undo.get(id), bar = feed.querySelector(':scope > .wk-undo');
    if (!undo) bar?.remove();
    else if (!bar || bar !== feed.lastElementChild) {
      bar?.remove();
      feed.append(h('div.wk-undo', { role: 'status' }, svg(ICONS.history), h('span', null, 'Você voltou no tempo.'),
        UI.button('Desfazer', { size: 'sm', onClick: () => aiSend('changesUndo', { convId: id, id: undo }) })));
    }
  }

  /** Botão "Voltar até aqui" no rodapé das mensagens do usuário. */
  const backBtn = (msg) => h('button.ai-msg-act', { type: 'button', title: 'Voltar até aqui', 'aria-label': 'Voltar até aqui', onclick: () => askBack(msg.id) }, svg(ICONS.history));

  /* ───────── ver mudanças ───────── */

  function openDiff(msgId, path = '', job = null) {
    const files = job ? job.files : rec(msgId)?.files;
    if (!files?.length) return;
    W.view = { msgId, job: job?.id || '', convId: job ? '' : AI.activeConvId, path: path || files[0].path, hunks: null, git: false, message: '', busy: false };
    d.openEditor('changes', { title: job ? job.title : 'Mudanças desta resposta', state: {}, render: renderDiff, save: () => {}, actions: () => [UI.button('Fechar', { variant: 'primary', onClick: () => d.closeModal() })] });
    loadDiff(W.view.path);
  }
  function loadDiff(path) {
    const v = W.view;
    v.path = path; v.hunks = null;
    aiSend(v.job ? 'jobsDiff' : 'changesDiff', { id: v.job, convId: v.convId, msgId: v.msgId, path });
    renderDiff();
  }
  const viewFiles = () => (W.view.job ? (W.board?.jobs || []).find((j) => j.id === W.view.job)?.files : W.recs.get(W.view.convId)?.[W.view.msgId]?.files) || [];

  function hunkEl(x, file) {
    const lines = x.text.replace(/\n$/, '').split('\n');
    const at = lines[0].match(/@@ -(\d+)(?:,\d+)? \+(\d+)/);
    let a = +(at?.[1] || 0), b = +(at?.[2] || 0);
    return h(`div.wk-hunk${x.rejected ? '.off' : ''}`, null,
      h('header', null, h('span', null, `Linha ${b || a}`),
        W.view.job ? null : x.rejected ? h('small', null, 'Rejeitado')
          : UI.button('Rejeitar trecho', { size: 'sm', variant: 'ghost', disabled: W.view.busy, onClick: () => reject(file.path, x.id) })),
      h('div.wk-code', null, ...lines.slice(1).map((l) => {
        const k = l[0] === '+' ? 'add' : l[0] === '-' ? 'del' : '';
        if (l[0] === '\\') return h('div.wk-l.meta', null, h('i'), h('code', null, 'Sem quebra de linha no fim'));
        const n = k === 'del' ? a++ : (k ? b++ : (a++, b++));
        return h(`div.wk-l${k ? `.${k}` : ''}`, null, h('i', null, String(n)), h('code', null, l.slice(1).replace(/\r$/, '') || ' '));
      })));
  }
  function reject(path, hunk = '') {
    W.view.busy = true;
    aiSend('changesReject', { convId: W.view.convId, msgId: W.view.msgId, path, hunk });
    renderDiff();
  }

  function renderDiff() {
    const box = AI.modalEl?._kind === 'changes' && AI.modalEl._body, v = W.view;
    if (!box || !v) return;
    const files = viewFiles(), f = files.find((x) => x.path === v.path) || files[0];
    if (!f) return;
    const list = h('nav.wk-side', { 'aria-label': 'Arquivos' }, ...files.map((x) => h(`button.wk-file${x.path === f.path ? '.on' : ''}${x.review === 'rejected' ? '.off' : ''}`,
      { type: 'button', title: x.path, onclick: () => loadDiff(x.path) }, h('b', null, name(x.path)), h('small', null, folder(x.path)), nums(x))));
    const body = !v.hunks ? h('div.wk-wait', null, h('span.ai-spinner'))
      : v.hunks.length ? h('div', null, ...v.hunks.map((x) => hunkEl(x, f)))
        : UI.empty(f.add < 0 ? 'Arquivo binário: não dá para mostrar as linhas.' : f.status === 'A' ? 'Arquivo novo e vazio.' : 'Sem linhas para mostrar.');
    const git = v.job ? null : v.git
      ? h('div.wk-git', null, d.fmText('wk-msg', { value: v.message, placeholder: 'Mensagem do commit', onInput: (t) => { v.message = t; }, next: '.wk-git .btn' }),
          h('small.wk-note', null, 'Salva os arquivos inteiros desta lista, menos os rejeitados. Se você também editou algum deles, sua edição vai junto.'),
          UI.actions(UI.button('Cancelar', { variant: 'ghost', onClick: () => { v.git = false; renderDiff(); } }),
            UI.button('Commit e abrir PR', { disabled: v.busy, title: 'Envia um ramo ao GitHub e abre a página do PR para você revisar', onClick: () => commit(true) }),
            UI.button('Fazer commit', { variant: 'primary', disabled: v.busy, onClick: () => commit(false) })))
      : null;
    const top = box.querySelector('.wk-main')?.scrollTop || 0, same = box.dataset.path === f.path;
    box.dataset.path = f.path;
    box.replaceChildren(...[h('div.wk-diff', null, list, h('div.wk-main', null,
      h('header.wk-hd', null, h('b', { title: f.path }, f.path),
        v.job ? null : h('div.wk-acts', null,
          f.review === 'rejected' ? h('small', null, 'Rejeitado') : UI.button('Rejeitar arquivo', { size: 'sm', variant: 'danger', disabled: v.busy, onClick: () => reject(f.path) }),
          v.git ? null : UI.button('Salvar no git', { size: 'sm', onClick: () => { v.git = true; renderDiff(); } }))),
      body)), git].filter(Boolean));
    if (same) box.querySelector('.wk-main').scrollTop = top;
  }
  function commit(pr) {
    if (!W.view.message.trim()) { toast('Escreva a mensagem do commit'); return; }
    W.view.busy = true;
    aiSend('changesCommit', { convId: W.view.convId, msgId: W.view.msgId, message: W.view.message, pr });
    renderDiff();
  }

  /* ───────── voltar no tempo ───────── */

  function askBack(msgId) {
    if (AI.runningConvs.has(AI.activeConvId)) { toast('Espere a resposta terminar ou clique em Parar'); return; }
    W.back = { convId: AI.activeConvId, msgId, data: null, mode: 'both', busy: false };
    d.openEditor('back', { title: 'Voltar até aqui', state: {}, render: renderBack, save: goBack, actions: () => [
      UI.button('Cancelar', { variant: 'ghost', onClick: () => d.closeModal() }),
      UI.button('Voltar', { variant: 'primary', onClick: goBack })] });
    aiSend('changesPreview', { convId: AI.activeConvId, msgId });
  }
  function goBack() {
    const b = W.back;
    if (!b?.data || b.busy) return;
    b.busy = true;
    aiSend('changesRewind', { convId: b.convId, msgId: b.msgId, files: b.mode !== 'talk' && !!b.data.files.length, talk: b.mode !== 'files' });
  }
  function renderBack() {
    const box = AI.modalEl?._kind === 'back' && AI.modalEl._body, b = W.back;
    if (!box || !b) return;
    if (!b.data) { box.replaceChildren(h('div.wk-wait', null, h('span.ai-spinner'))); return; }
    const files = b.data.files, later = files.filter((f) => f.changedLater).length;
    if (!files.length) b.mode = 'talk';
    box.replaceChildren(...[
      files.length ? UI.seg([['both', 'Arquivos e conversa'], ['files', 'Só arquivos'], ['talk', 'Só conversa']], b.mode, (m) => { b.mode = m; renderBack(); }) : null,
      h('p.ai-fm-hint', null, b.mode === 'files' ? 'Os arquivos voltam ao que eram antes desta mensagem. A conversa fica como está.'
        : b.mode === 'talk' ? `${plural(b.data.messages, 'mensagem sai', 'mensagens saem')} da conversa e o seu texto volta para o campo de digitação.${files.length ? ' Os arquivos ficam como estão.' : ' Nenhum arquivo precisa voltar.'}`
          : `Os arquivos voltam ao que eram antes desta mensagem, e ${plural(b.data.messages, 'mensagem sai', 'mensagens saem')} da conversa.`),
      b.mode !== 'talk' && later ? h('div.wk-check.bad', null, svg(ICONS.triangleAlert), h('span', null, `${plural(later, 'arquivo mudou', 'arquivos mudaram')} depois, por você ou outra tarefa. Essas mudanças também saem.`)) : null,
      b.mode !== 'talk' ? h('div.wk-files', null, ...files.map((f) => h('div.wk-file', { title: f.path }, h('i.wk-st', null, f.act), h('b', null, name(f.path)), h('small', null, folder(f.path)), f.changedLater ? h('span.wk-num', null, 'mudou depois') : null))) : null,
      h('small.wk-note', null, 'Dá para desfazer até você mandar a próxima mensagem. Arquivos ignorados pelo git não são guardados.'),
    ].filter(Boolean));
  }

  /* ───────── quadro ───────── */

  const COLS = [['queued', 'Na fila'], ['running', 'Rodando'], ['needs', 'Precisa de você'], ['done', 'Pronto']];
  const colOf = (j) => ((W.board.waiting || []).includes(j.id) ? 'needs' : j.status === 'checking' ? 'running' : j.status);

  function renderBoard() {
    const inner = d.refs().workPage?.firstChild;
    if (!inner) return;
    if (!W.board) { aiSend('jobsGet'); inner.replaceChildren(h('div.wk-wait', null, h('span.ai-spinner'))); return; }
    const jobs = W.board.jobs || [];
    const head = h('div.ai-conn-head', null,
      h('div.ai-conn-head-txt', null, h('h1', null, 'Quadro'), h('p', null, 'Tarefas que rodam ao mesmo tempo, cada uma na sua cópia do projeto. Nada entra na sua pasta sem você aplicar.')),
      h('div.ai-conn-head-acts', null,
        UI.select([1, 2, 3, 4, 6, 8].map((n) => [String(n), n === 1 ? 'Uma por vez' : `Até ${n} juntas`]), String(W.board.maxParallel), (n) => aiSend('jobsConfig', { maxParallel: +n }), { width: 130, label: 'Quantas ao mesmo tempo' }),
        UI.button('Nova tarefa', { variant: 'primary', icon: ICONS.plus, onClick: () => openTask() })));
    if (!jobs.length) {
      inner.replaceChildren(head, h('div.wk-empty', null, h('b', null, 'Passe várias tarefas de uma vez'), h('span', null, 'Cada agente trabalha separado, outro modelo confere e você decide o que levar.'),
        UI.button('Criar a primeira', { icon: ICONS.plus, onClick: () => openTask() })));
      return;
    }
    inner.replaceChildren(head, h('div.wk-board', null, ...COLS.map(([id, label]) => {
      const list = jobs.filter((j) => colOf(j) === id).sort((a, b) => (id === 'queued' ? a.createdAt - b.createdAt : (b.finishedAt || b.startedAt) - (a.finishedAt || a.startedAt)));
      return h(`section.wk-col.${id}`, { 'aria-label': label }, h('header', null, h('b', null, label), h('small', null, String(list.length))), ...list.map(jobEl));
    })));
  }

  function jobEl(j) {
    const waiting = (W.board.waiting || []).includes(j.id), col = colOf(j), { add, del } = sum(j.files || []);
    const mdl = d.findAccount(j.accountId)?.models?.find((m) => m.id === j.model);
    const talk = () => { if (j.convId) d.openConversation(j.convId); };
    const b = (t, op, o = {}) => UI.button(t, { size: 'sm', ...o, onClick: o.onClick || (() => aiSend(op, { id: j.id })) });
    const live = ['running', 'checking'].includes(j.status), has = !!j.files?.length;
    const acts = W.del === j.id
      ? [b('Excluir', 'jobsDelete', { variant: 'danger', onClick: () => { W.del = ''; aiSend('jobsDelete', { id: j.id }); } }), b('Manter', '', { variant: 'ghost', onClick: () => { W.del = ''; renderBoard(); } })]
      : [
        waiting ? b('Responder', '', { variant: 'primary', onClick: talk }) : null,
        live && !waiting && j.status === 'running' ? b('Parar', '', { onClick: () => aiSend('stopTurn', { convId: j.convId }) }) : null,
        col === 'needs' && !waiting ? b('Continuar', 'jobsRetry', { variant: 'primary' }) : null,
        !live && has && j.worktree && !j.appliedAt ? b('Aplicar na pasta', 'jobsApply', { variant: j.status === 'done' ? 'primary' : undefined }) : null,
        j.appliedAt && j.undoTree ? b('Tirar da pasta', 'jobsUnapply') : null,
        !live && has && j.worktree ? b('Ver mudanças', '', { variant: 'ghost', onClick: () => openDiff(j.id, '', j) }) : null,
        !live && has && j.worktree && !j.dirty ? b('Abrir PR', 'jobsPr', { variant: 'ghost', title: 'Envia o ramo ao GitHub e abre a página do PR' }) : null,
        col === 'needs' && !waiting && has ? b('Aceitar assim', 'jobsAccept', { variant: 'ghost' }) : null,
        live ? null : UI.iconButton(ICONS.trash, { label: 'Excluir', size: 'sm', onClick: () => { W.del = j.id; renderBoard(); } }),
      ];
    return h('article.wk-job', null,
      h('button.wk-open', { type: 'button', disabled: !j.convId, title: j.convId ? 'Abrir a conversa' : 'Ainda não começou', onclick: talk },
        h('b', null, j.title), h('small', null, [name(j.dir), mdl?.name || j.model, j.worktree || j.status === 'queued' ? '' : 'direto na pasta'].filter(Boolean).join(' · '))),
      W.del === j.id && has && j.worktree && !j.appliedAt ? h('div.wk-check.bad', null, svg(ICONS.triangleAlert), h('span', null, 'As mudanças desta tarefa ainda não foram para a sua pasta e serão perdidas.')) : null,
      waiting ? h('div.wk-check.bad', null, svg(ICONS.bell), h('span', null, 'Fez uma pergunta')) : j.status === 'checking' ? checkLine({ running: true }) : j.reason ? h('div.wk-check.bad', null, svg(ICONS.triangleAlert), h('span', null, j.reason)) : col === 'done' ? checkLine(j.check) : null,
      j.check?.shot && !live ? h('button.wk-shot', { type: 'button', title: 'Ver a foto da página', onclick: () => d.openLightbox([{ id: j.id, source: 'local', src: j.check.shot, url: d.mediaUrl(j.check.shot), name: j.title, caption: j.title, origin: '' }], 0) }, h('img', { src: d.mediaUrl(j.check.shot), alt: 'Foto da página', loading: 'lazy' })) : null,
      has ? h('div.wk-line', null, plural(j.files.length, 'arquivo', 'arquivos'), nums({ add, del }), j.appliedAt ? h('span', null, 'Já na sua pasta') : null) : null,
      h('div.wk-acts', null, ...acts.filter(Boolean)));
  }

  function openTask() {
    const acc = d.findAccount(AI.selectedAccountId) || d.connectedAccounts()[0];
    W.form = { prompt: '', criteria: '', dir: d.cwd() || '', accountId: acc?.id || '', model: AI.selectedModel || '', effort: AI.draftEffort || 'medium', verify: true, testCmd: '', shotUrl: '', _adv: false, _git: null };
    d.openEditor('job', { title: 'Nova tarefa', state: W.form, render: renderTask, save: saveTask, actions: () => [
      UI.button('Cancelar', { variant: 'ghost', onClick: () => AI.modalEl?._tryClose() }), UI.button('Pôr na fila', { variant: 'primary', title: 'Ctrl+Enter', onClick: saveTask })] });
    if (W.form.dir) aiSend('jobsDetect', { dir: W.form.dir });
  }
  function saveTask() {
    const f = W.form;
    if (!f) return;
    if (!f.prompt.trim()) { d.fmInvalid('prompt', 'Escreva o que precisa ser feito'); return; }
    if (!f.dir) { d.fmInvalid('dir', 'Escolha a pasta do projeto'); return; }
    const { _adv, _git, ...out } = f;
    d.editorSend('jobsCreate', out);
  }
  function renderTask() {
    const box = AI.modalEl?._kind === 'job' && AI.modalEl._body, f = W.form;
    if (!box || !f) return;
    UI.closeDropdown(true);
    box.replaceChildren(...[
      d.fmBlock('prompt', 'O que fazer', d.fmArea({ value: f.prompt, placeholder: 'Ex.: Corrija o menu que não fecha no celular', onInput: (v) => { f.prompt = v; } })),
      d.fmBlock('criteria', 'Está pronto quando', d.fmArea({ value: f.criteria, placeholder: 'Ex.: o menu fecha ao tocar fora e nada mais muda', next: '.wk-dir', onInput: (v) => { f.criteria = v; } })),
      h('div.ai-fm-rows', null,
        h('div', { 'data-f': 'dir' }, d.fmRow('Projeto', f._git === null ? '' : f._git ? 'Trabalha numa cópia separada' : 'Sem git: trabalha direto na pasta, uma tarefa por vez',
          h('button.ai-foot-chip.wk-dir', { type: 'button', title: f.dir, onclick: () => aiSend('jobsPickFolder', { current: f.dir }) }, svg(ICONS.folder), h('span', null, f.dir ? name(f.dir) : 'Escolher pasta')))),
        d.fmRow('Modelo', '', ...d.fmModel(f, renderTask)),
        d.fmToggle('Conferir ao terminar', 'Outro modelo confere; se faltar algo, a tarefa volta sozinha até duas vezes', f.verify, (v) => { f.verify = v; renderTask(); })),
      f.verify ? d.fmMore(f, () => (f.testCmd ? `testa com ${f.testCmd}` : 'sem comando de teste'),
        d.fmRow('Comando de teste', 'Roda na pasta da tarefa e precisa passar', UI.field({ value: f.testCmd, placeholder: 'npm test', width: 220, onInput: (v) => { f.testCmd = v; } })),
        d.fmRow('Fotografar página', 'Um .html da pasta ou um endereço que esteja no ar', UI.field({ value: f.shotUrl, placeholder: 'index.html', width: 220, onInput: (v) => { f.shotUrl = v; } }))) : null,
    ].filter(Boolean));
  }

  /* ───────── gatilhos ───────── */

  const newEvent = () => ({ source: 'folder', path: '', pattern: '', sub: false, changed: false, everyMin: 15 });
  const evText = (e) => ({ folder: `Arquivo em ${name(e?.path || '')}`, page: `Mudança em ${String(e?.url || '').replace(/^https?:\/\/(www\.)?/, '').split('/')[0]}`, app: `Novidade em ${e?.label || e?.app || ''}`, hook: 'Chamada no endereço local' })[e?.source] || 'Quando acontecer';
  function evBad(e) {
    if (e.source === 'folder' && !e.path) return 'Escolha a pasta';
    if (e.source === 'page' && !/^https?:\/\/\S+\.\S|^https?:\/\/localhost/.test(e.url || '')) return 'Informe o endereço completo, com https://';
    if (e.source === 'app' && !(e.app && e.tool)) return 'Escolha o app';
    return '';
  }

  /** Campos do "Quando acontecer" dentro do formulário de agendamento. */
  function whenFields(sp, rerender, paint) {
    const e = (sp.event ||= newEvent());
    W.when = { e, rerender };
    const set = (k) => (v) => { e[k] = v; paint(); };
    const every = () => d.fmRow('Olhar a cada', '', UI.select([5, 10, 15, 30, 60, 180, 360, 720, 1440].map((m) => [String(m), m < 60 ? `${m} min` : m < 1440 ? `${m / 60} h` : '1 dia']), String(e.everyMin || 15), (v) => { e.everyMin = +v; }, { width: 110, label: 'Olhar a cada' }));
    const pick = UI.select([['folder', 'Chegar um arquivo', { icon: ICONS.folder }], ['page', 'Uma página mudar', { icon: ICONS.globe }], ['app', 'Novidade num app', { icon: ICONS.plug }], ['hook', 'Um programa chamar', { icon: ICONS.code }]],
      e.source, (v) => { e.source = v; if (v === 'app') Object.assign(e, { app: '', tool: '', args: {}, label: '' }); rerender(); }, { width: 210, label: 'O que dispara' });
    let rows;
    if (e.source === 'folder') rows = [
      d.fmRow('Pasta', '', h('button.ai-foot-chip', { type: 'button', title: e.path, onclick: () => aiSend('jobsPickPath', { current: e.path }) }, svg(ICONS.folder), h('span', null, e.path ? name(e.path) : 'Escolher pasta'))),
      d.fmRow('Só estes arquivos', 'Vazio vale para todos', UI.field({ value: e.pattern || '', placeholder: '*.pdf; nota*', width: 180, onInput: set('pattern') })),
      d.fmToggle('Incluir subpastas', '', e.sub, set('sub')),
      d.fmToggle('Também quando um arquivo for alterado', '', e.changed, set('changed'))];
    else if (e.source === 'page') rows = [
      d.fmRow('Endereço', 'Só páginas abertas, sem login', UI.field({ value: e.url || '', placeholder: 'https://', width: 260, onInput: set('url') })),
      d.fmRow('Só quando aparecer', 'Vazio avisa a cada texto novo', UI.field({ value: e.contains || '', placeholder: 'Ex.: em estoque', width: 180, onInput: set('contains') })), every()];
    else if (e.source === 'app') rows = [d.sourceFields(e, rerender), every()];
    else rows = [h('p.ai-fm-hint', null, e.key ? 'Programas deste PC disparam com um POST neste endereço. O que vier no corpo chega ao agente como dado.' : 'O endereço aparece aqui depois de salvar. Só programas deste PC conseguem chamar.'),
      e.key ? h('button.ai-foot-chip.wk-hook', { type: 'button', title: 'Copiar endereço', onclick: () => { navigator.clipboard?.writeText(hookUrl(e)); toast('Endereço copiado'); } }, svg(ICONS.copy), h('span', null, hookUrl(e))) : null];
    return { line: [pick], extra: h('div.ai-fm-rows.wk-when', null, ...rows.filter(Boolean)) };
  }
  const hookUrl = (e) => `http://127.0.0.1:${W.port || 47615}/hook/${e.key}`;
  const trigState = (t) => { const s = W.trig[t.id]; return !s ? 'Começando' : s.error ? 'Com problema' : s.pending ? plural(s.pending, 'na espera', 'na espera') : s.fired ? `Disparou ${d.ago(s.fired)}` : 'De olho'; };
  const trigError = (t) => W.trig[t.id]?.error || '';

  /* ───────── configurações ───────── */

  function settings() {
    if (!W.pc) aiSend('pcGet');
    if (!W.board) aiSend('jobsGet');
    return h('div.ai-fm-rows', null,
      d.fmToggle('Usar os programas do Windows', 'Os agentes veem a tela e usam mouse e teclado. Sempre pedem licença antes, e param se você mexer no mouse ou apertar Esc', !!W.pc?.on, (v) => aiSend('pcSet', { on: v })),
      d.fmToggle('Conferir respostas que mudam arquivos', 'Outro modelo confere sozinho cada resposta. Gasta um pouco mais de cota', !!W.board?.verifyChats, (v) => aiSend('jobsConfig', { verifyChats: v })));
  }

  /* ───────── eventos ───────── */

  function recv(ev, v) {
    if (ev === 'changes') {
      W.asked.add(v.convId); W.recs.set(v.convId, v.records || {});
      v.undo ? W.undo.set(v.convId, v.undo) : W.undo.delete(v.convId);
      if (AI.shellBuilt && AI.activeConvId === v.convId) { sync(); d.pin(); }
      if (W.view?.convId === v.convId) renderDiff();
    } else if (ev === 'changesDiff') {
      if (W.view && W.view.msgId === v.msgId && W.view.path === v.path) { W.view.hunks = v.hunks; W.view.busy = false; renderDiff(); }
    } else if (ev === 'changesPreview') { if (W.back?.msgId === v.msgId) { W.back.data = v; renderBack(); } }
    else if (ev === 'changesRewound') {
      if (AI.modalEl?._kind === 'back') d.closeModal();
      if (v.draft && AI.activeConvId === v.convId) d.compose(v.draft);
      Sound.play('close');
      toast(v.undone ? 'Tudo como estava antes de voltar' : [v.files ? plural(v.files, 'arquivo voltou', 'arquivos voltaram') : '', v.talk ? 'conversa voltou' : ''].filter(Boolean).join(' · ') || 'Nada para voltar');
    } else if (ev === 'changesCommitted') {
      if (AI.modalEl?._kind === 'changes') d.closeModal();
      Sound.play('star');
      if (v.url) { toast('Ramo enviado. Revise e crie o PR na página'); d.openUrl(v.url); } else toast(`Commit ${v.sha} feito em ${v.branch}`);
    } else if (ev === 'changesError') {
      if (W.view) W.view.busy = false;
      if (W.back) W.back.busy = false;
      if (AI.modalEl?._kind === 'back' && !W.back?.data) d.closeModal();
      AI.modalEl?._setBusy?.(false);
      renderDiff(); Sound.play('error'); toast(v.msg, 5200);
    } else if (ev === 'jobs') {
      const first = !W.board;
      W.board = v; badge();
      if (AI.view === 'work') renderBoard();
      else if (AI.view === 'settings' && first) d.renderSettings();
    } else if (ev === 'jobsSaved') { d.closeModal(); Sound.play('star'); toast('Na fila'); if (AI.view !== 'work') d.setView('work'); }
    else if (ev === 'jobsDetect') {
      if (AI.modalEl?._kind === 'job' && W.form) { W.form.dir = v.dir; W.form._git = v.git; W.form.testCmd = v.test; renderTask(); }
    } else if (ev === 'jobsNote') { Sound.play('star'); toast(v.msg); }
    else if (ev === 'eventFolder') { if (AI.modalEl?._kind === 'schedule' && W.when) { W.when.e.path = v.path; W.when.rerender(); } }
    else if (ev === 'triggers') { W.trig = v.states || {}; W.port = v.port; if (AI.view === 'schedules' && !AI.modalEl) d.renderSchedules(); }
    else if (ev === 'pc') { W.pc = v; if (AI.view === 'settings') d.renderSettings(); }
    else return false;
    return true;
  }

  function badge() {
    const el = d.refs().workBadge;
    if (!el || !W.board) return;
    const need = W.board.jobs.filter((j) => colOf(j) === 'needs').length, live = W.board.jobs.filter((j) => colOf(j) === 'running').length;
    el.hidden = !(need || live);
    el.textContent = String(need || live);
    el.classList.toggle('live', !!live || !!need);
    el.classList.toggle('pulse', !!live && !need);
    el.title = need ? plural(need, 'tarefa precisa de você', 'tarefas precisam de você') : plural(live, 'tarefa rodando', 'tarefas rodando');
  }

  const changedFiles = (msgId) => rec(msgId)?.files?.length || 0;

  return { recv, sync, backBtn, changedFiles, renderBoard, whenFields, newEvent, evText, evBad, trigState, trigError, settings, close: () => { W.view = null; W.back = null; W.form = null; W.when = null; } };
};

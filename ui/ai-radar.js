'use strict';
/* ═══════════════════════════ Solas — radar e conversas dos agentes ═══════════════════════════
 * Aba "Radar" do Cérebro (vigias em qualquer conector, foco, silêncio, atividade), etiqueta das
 * mensagens que o agente manda sozinho e troca entre conversa principal e paralelas.
 */

const createAiRadar = (d) => {
  const { AI, aiSend } = d;
  const R = { data: null, sources: null, form: null, saving: false, confirm: '', host: null };

  const PRESETS = [
    { app: 'tinder', tool: 'tinder_matches', label: 'Tinder', hint: 'Mensagem ou match novo', mode: 'always', everyMin: 5,
      args: { filtro: 'todos', quantidade: 60 }, instructions: 'Leia a conversa e sugira uma ou duas respostas prontas para copiar, no meu tom.' },
    { app: 'gmail', tool: 'gmail_buscar', label: 'Gmail', hint: 'E-mails não lidos, sem promoções', mode: 'smart', everyMin: 10,
      args: { busca: 'in:inbox is:unread newer_than:2d -category:promotions -category:social', quantidade: 20 } },
    { app: 'agenda', tool: 'agenda_eventos', label: 'Agenda', hint: 'Evento criado ou alterado', mode: 'smart', everyMin: 30, args: {} },
    { app: 'whatsapp', tool: 'whatsapp_chats', label: 'WhatsApp', hint: 'Conversas não lidas, sem grupos nem silenciados', mode: 'smart', everyMin: 5,
      args: { unread: true, groups: false, muted: false, limit: 40 } },
    { app: 'instagram', tool: 'instagram_conversas', label: 'Instagram', hint: 'DM esperando resposta', mode: 'smart', everyMin: 10, args: { quantidade: 20 } },
  ];
  const STATUS = {
    queue: ['Na fila', ''], wake: ['Vai acordar o agente', 'hot'], waking: ['Agente trabalhando', 'hot'], woke: ['Virou mensagem', 'ok'],
    notice: ['Avisou você', 'ok'], kept: ['Guardado', ''], dropped: ['Descartado', 'off'], silent: ['Agente achou que não precisava', 'off'],
  };
  const EVERY = [2, 5, 10, 15, 30, 60, 180, 360, 720, 1440];
  const everyLbl = (m) => (m < 60 ? `${m} min` : m < 1440 ? `${m / 60} h` : '1 dia');
  const ago = (ts) => { const s = d.fmtRelTime(ts); return /^\d+[mh]$/.test(s) ? `há ${s.replace('m', ' min').replace('h', ' h')}` : s; };
  const everyOpts = (cur) => [...new Set([...EVERY, cur])].sort((a, b) => a - b).map((m) => [String(m), `A cada ${everyLbl(m)}`]);
  const rulesOf = (id) => ({ on: true, focus: '', quietFrom: '23:00', quietTo: '08:00', maxWakes: 12, ...(R.data?.cfg?.agents?.[id] || {}) });
  const appIcon = (app) => (app === 'web' ? svg(ICONS.globe) : d.connIcon(app));

  /* ───────── aba Radar ───────── */

  function render(agentId) {
    if (!R.data) aiSend('radarGet');
    if (!R.sources) aiSend('radarSources');
    const watches = h('div.rd-watches'), add = h('div.rd-add'), activity = h('div.rd-activity'), general = h('div.rd-general');
    const root = h('div.rd', null, general, watches, add, h('div.rd-rules'), activity);
    R.host = { agentId, root, watches, add, activity, general, rules: root.children[3] };
    fillRules();
    refresh();
    return root;
  }

  function refresh() {
    const H = R.host;
    if (!H?.root || !R.data) return;
    fillGeneral(); fillWatches(); fillActivity();
    // O formulário aberto não é refeito enquanto a pessoa preenche.
    if (!H.add.childElementCount || !R.form) fillAdd();
    if (!H.rules.childElementCount) fillRules();
  }

  const saveRules = (id, patch) => {
    const rules = { ...rulesOf(id), ...patch };
    if (R.data) (R.data.cfg.agents ||= {})[id] = rules;
    aiSend('radarRules', { agentId: id, rules });
  };

  function fillGeneral() {
    const { general, agentId } = R.host, r = rulesOf(agentId), c = R.data.cfg;
    const n = R.data.wakes?.[agentId] || 0;
    general.replaceChildren(
      UI.row('Iniciativa', !c.on ? 'O radar está desligado para todos os agentes'
        : `O código vigia de graça. ${n ? `Acordou ${n} de ${r.maxWakes} vezes hoje` : 'Ainda não acordou hoje'}`,
      UI.toggle(c.on && r.on, (v) => { if (v && !c.on) aiSend('radarConfig', { on: true }); saveRules(agentId, { on: v }); })),
    );
    if (R.data.triageError) general.append(UI.note(`Filtro parado: ${R.data.triageError}`));
  }

  function fillWatches() {
    const { watches, agentId } = R.host;
    const list = R.data.cfg.watches.filter((w) => w.agentId === agentId);
    watches.replaceChildren(h('div.ai-m-sec-title', null, h('span', null, 'Vigias')));
    if (!list.length) watches.append(UI.empty('Nada sendo vigiado ainda. Escolha uma fonte abaixo.'));
    for (const w of list) {
      const t = R.data.tracks?.[w.id];
      const sub = t?.error ? `Falhou: ${t.error}` : `${w.mode === 'always' ? 'Sempre avisa' : 'Só o que importa'} · a cada ${everyLbl(w.everyMin)}${t?.last ? ` · leu ${ago(t.last)}` : ''}`;
      const sure = R.confirm === w.id;
      watches.append(h(`div.rd-watch${w.enabled ? '' : '.off'}`, null,
        h('span.rd-ico', null, appIcon(w.app)),
        h('div.rd-main', null, h('b', null, w.label), h(`small${t?.error ? '.err' : ''}`, { title: sub }, sub)),
        sure
          ? h('div.rd-acts', null,
              UI.button('Remover', { size: 'sm', variant: 'danger', onClick: () => { R.confirm = ''; aiSend('radarDeleteWatch', { id: w.id }); } }),
              UI.button('Manter', { size: 'sm', variant: 'ghost', onClick: () => { R.confirm = ''; fillWatches(); } }))
          : h('div.rd-acts', null,
              UI.iconButton(ICONS.rotateCw, { label: 'Ler agora', size: 'sm', onClick: () => { aiSend('radarCheckNow', { id: w.id }); toast(`${w.label}: lendo em instantes`); } }),
              UI.iconButton(ICONS.pencil, { label: 'Editar', size: 'sm', onClick: () => { R.form = structuredClone(w); fillAdd(); R.host.add.scrollIntoView({ block: 'nearest', behavior: 'smooth' }); } }),
              UI.iconButton(ICONS.trash, { label: 'Remover', size: 'sm', onClick: () => { R.confirm = w.id; fillWatches(); } }),
              UI.toggle(w.enabled, (v) => aiSend('radarToggleWatch', { id: w.id, on: v }), { label: w.label })),
      ));
    }
  }

  const sourceOf = (app) => (R.sources || []).find((s) => s.app === app);
  const open = (w) => { R.form = { id: '', agentId: R.host.agentId, enabled: true, mode: 'smart', everyMin: 10, args: {}, instructions: '', label: '', ...structuredClone(w) }; fillAdd(); };

  function fillAdd() {
    const { add } = R.host;
    if (R.form) return add.replaceChildren(buildForm());
    if (!R.sources) return add.replaceChildren(h('span.ai-spinner'));
    const ready = PRESETS.filter((p) => sourceOf(p.app)?.tools.some((t) => t.name === p.tool)
      && !R.data.cfg.watches.some((w) => w.agentId === R.host.agentId && w.app === p.app && w.tool === p.tool));
    add.replaceChildren(
      h('div.rd-picks', null,
        ...ready.map((p) => h('button.rd-pick', { type: 'button', title: p.hint, onclick: () => { Sound.play('click'); const { hint, ...w } = p; open(w); } },
          appIcon(p.app), h('span', null, p.label))),
        h('button.rd-pick', { type: 'button', title: 'Notícias sobre um assunto', onclick: () => { Sound.play('click'); open({ app: 'web', tool: 'noticias', everyMin: 60 }); } }, svg(ICONS.globe), h('span', null, 'Internet')),
        h('button.rd-pick', { type: 'button', onclick: () => { Sound.play('click'); const s = R.sources[0]; open({ app: s?.app || 'web', tool: s?.tools[0]?.name || 'noticias' }); } }, svg(ICONS.plus), h('span', null, 'Outro conector'))),
      UI.note('Ou peça no chat: “fica de olho nas tarefas atrasadas do ClickUp”. O agente cria a vigia sozinho.'),
    );
  }

  const label = (t, el) => h('div.ai-sched-field', null, h('label', null, t), el);
  const area = (value, placeholder, onInput) => {
    const ta = h('textarea.ai-sched-ta.rd-ta', { rows: 2, placeholder, oninput: () => onInput(ta.value) });
    ta.value = value || '';
    return ta;
  };

  // Campos saem do próprio esquema da ferramenta, então serve para qualquer conector.
  function argField(f, name, sc) {
    const cur = f.args[name], title = sc.title || name;
    const set = (v) => { if (v === '' || v === undefined) delete f.args[name]; else f.args[name] = v; };
    if (sc.type === 'boolean') return UI.row(title, sc.description ? sc.description.slice(0, 110) : '', UI.toggle(!!cur, set));
    if (Array.isArray(sc.enum)) return label(title, UI.select([['', 'Padrão'], ...sc.enum.map((e) => [String(e), String(e)])], String(cur ?? ''), set, { label: title }));
    const list = sc.type === 'array', num = sc.type === 'integer' || sc.type === 'number';
    return label(title, UI.field({
      value: list ? (cur || []).join(', ') : typeof cur === 'object' ? '' : String(cur ?? ''),
      placeholder: (sc.description || '').slice(0, 90) || (list ? 'Separe por vírgula' : ''),
      onInput: (v) => {
        const s = v.trim();
        set(!s ? '' : list ? s.split(',').map((x) => x.trim()).filter(Boolean) : num ? (Number.isFinite(+s) ? +s : '') : s);
      },
    }));
  }

  function buildForm() {
    const f = R.form, web = f.app === 'web';
    const again = () => R.host.add.replaceChildren(buildForm());
    const src = sourceOf(f.app), tool = src?.tools.find((t) => t.name === f.tool) || src?.tools[0];
    if (!web && tool && f.tool !== tool.name) f.tool = tool.name;
    const props = Object.entries(tool?.schema?.properties || {}).filter(([, s]) => s && s.type !== 'object');
    const req = new Set(tool?.schema?.required || []);
    const main = props.filter(([k]) => req.has(k) || f.args[k] !== undefined), rest = props.filter(([k]) => !req.has(k) && f.args[k] === undefined).slice(0, 14);
    const extra = h('div.rd-args', { hidden: true }, ...rest.map(([k, s]) => argField(f, k, s)));
    const more = rest.length ? UI.button('Mais filtros', { size: 'sm', variant: 'ghost', onClick: () => { extra.hidden = false; more.remove(); } }) : null;
    return h('div.ai-sched-box.rd-form', null,
      h('div.ai-m-sec-title', null, h('span', null, f.id ? 'Editar vigia' : 'Nova vigia')),
      h('div.ai-sched-grid2', null,
        label('Fonte', UI.select([['web', 'Internet (notícias)', { icon: ICONS.globe }], ...(R.sources || []).map((s) => [s.app, s.name])], f.app, (v) => {
          Object.assign(f, { app: v, tool: v === 'web' ? 'noticias' : sourceOf(v)?.tools[0]?.name || '', args: {}, label: '' }); again();
        }, { label: 'Fonte' })),
        web ? label('Assunto', UI.field({ value: f.args.q || '', placeholder: 'Ex.: GTA 6, Lei Rouanet, concorrente X', onInput: (v) => { f.args.q = v; } }))
          : label('O que ler', UI.select((src?.tools || []).map((t) => [t.name, t.title || t.name, { hint: t.name }]), f.tool, (v) => { f.tool = v; f.args = {}; again(); }, { label: 'O que ler' })),
      ),
      web ? null : h('div.rd-args', null, ...main.map(([k, s]) => argField(f, k, s))), web ? null : more, web ? null : extra,
      h('div.ai-sched-grid2', null,
        label('Quando avisar', UI.seg([['smart', 'Só o que importa'], ['always', 'Sempre']], f.mode, (v) => { f.mode = v; }, { size: 'sm' })),
        label('Frequência', UI.select(everyOpts(f.everyMin), String(f.everyMin), (v) => { f.everyMin = +v; }, { label: 'Frequência' })),
      ),
      label('O que fazer quando chegar algo', area(f.instructions, 'Ex.: resuma e me diga se preciso responder hoje', (v) => { f.instructions = v; })),
      UI.actions(
        UI.button('Cancelar', { variant: 'ghost', onClick: () => { R.form = null; fillAdd(); } }),
        UI.button(f.id ? 'Salvar' : 'Ligar vigia', { variant: 'primary', icon: ICONS.check, onClick: () => aiSend('radarSaveWatch', { watch: f }) }),
      ),
    );
  }

  /** Escolha de app e leitura, usada também pelos gatilhos das automações. */
  function sourceFields(f, again) {
    if (!R.sources) { R.wait = again; aiSend('radarSources'); return h('span.ai-spinner'); }
    if (!f.app && R.sources.length) Object.assign(f, pickSource(R.sources[0].app));
    if (!R.sources.length) return UI.empty('Nenhum app conectado. Conecte um em Conexões.');
    const src = sourceOf(f.app), tool = src?.tools.find((t) => t.name === f.tool), req = new Set(tool?.schema?.required || []);
    f.args ||= {};
    const props = Object.entries(tool?.schema?.properties || {}).filter(([k, s]) => s && s.type !== 'object' && (req.has(k) || f.args[k] !== undefined));
    return h('div.wk-src', null,
      h('div.ai-sched-grid2', null,
        label('App', UI.select(R.sources.map((s) => [s.app, s.name]), f.app, (v) => { Object.assign(f, pickSource(v)); again(); }, { label: 'App' })),
        label('O que observar', UI.select((src?.tools || []).map((t) => [t.name, t.title || t.name]), f.tool, (v) => { f.tool = v; f.args = {}; again(); }, { label: 'O que observar' }))),
      ...props.map(([k, s]) => argField(f, k, s)));
  }
  function pickSource(app) {
    const s = sourceOf(app), p = PRESETS.find((x) => x.app === app && s?.tools.some((t) => t.name === x.tool));
    return { app, label: s?.name || app, tool: p?.tool || s?.tools[0]?.name || '', args: structuredClone(p?.args || {}) };
  }

  function fillRules() {
    const { rules, agentId } = R.host;
    if (!R.data) return;
    const r = rulesOf(agentId), c = R.data.cfg;
    const hours = [['', 'Nunca'], ...Array.from({ length: 24 }, (_, i) => { const v = `${String(i).padStart(2, '0')}:00`; return [v, `${i}h`]; })];
    for (const v of [r.quietFrom, r.quietTo]) if (v && !hours.some((x) => x[0] === v)) hours.push([v, v]);
    const cheap = d.connectedAccounts().flatMap((a) => (a.models || []).filter((m) => /helium|luna|haiku/i.test(m.id)).map((m) => [`${a.id}|${m.id}`, m.name || m.id, { hint: a.label }]));
    const auto = R.data.triageModel;
    const ta = area(r.focus, 'Ex.: clientes da agência, prazos de entrega, dinheiro e qualquer pessoa me esperando responder', () => {});
    ta.onblur = () => { if (ta.value.trim() !== rulesOf(agentId).focus) saveRules(agentId, { focus: ta.value.trim() }); };
    rules.replaceChildren(
      label('O que importa para mim', ta),
      h('div.ai-sched-grid2', null,
        label('Silêncio a partir de', UI.select(hours, r.quietFrom, (v) => saveRules(agentId, { quietFrom: v }), { label: 'Início do silêncio' })),
        label('até', UI.select(hours, r.quietTo, (v) => saveRules(agentId, { quietTo: v }), { label: 'Fim do silêncio' })),
        label('Acordar no máximo', UI.select([3, 6, 12, 24, 50].concat([3, 6, 12, 24, 50].includes(r.maxWakes) ? [] : [r.maxWakes]).map((n) => [String(n), `${n} vezes por dia`]), String(r.maxWakes), (v) => saveRules(agentId, { maxWakes: +v }), { label: 'Limite diário' })),
        label('Modelo do filtro (todos os agentes)', UI.select([['|', 'Automático', { hint: auto ? `${auto.model} · ${auto.label}` : 'nenhum disponível' }], ...cheap], `${c.accountId || ''}|${c.model || ''}`, (v) => {
          const i = v.indexOf('|'); aiSend('radarConfig', { accountId: v.slice(0, i), model: v.slice(i + 1) });
        }, { label: 'Modelo do filtro' })),
      ),
      UI.row('Aprender com as conversas', 'Quando a conversa esfria, o modelo leve anota na memória o que vale lembrar. Vale para todos os agentes.',
        UI.toggle(c.learn, (v) => aiSend('radarConfig', { learn: v }))),
    );
  }

  function votes(ids, cur, after) {
    const vote = (up) => { Sound.play('tick'); aiSend('radarFeedback', { signals: ids, up }); after?.(up); };
    return h('span.rd-votes', null,
      h(`button${cur > 0 ? '.on' : ''}`, { type: 'button', title: 'Útil, quero mais disso', 'aria-label': 'Útil', onclick: () => vote(true) }, svg(ICONS.thumbsUp)),
      h(`button${cur < 0 ? '.on' : ''}`, { type: 'button', title: 'Não me avise disso', 'aria-label': 'Inútil', onclick: () => vote(false) }, svg(ICONS.thumbsDown)));
  }

  function fillActivity() {
    const { activity, agentId } = R.host;
    const list = (R.data.signals || []).filter((x) => x.agentId === agentId).slice(0, 40);
    const top = activity.querySelector('.rd-log')?.scrollTop || 0;
    activity.replaceChildren(h('div.ai-m-sec-title', null, h('span', null, 'O que passou pelo radar')));
    if (!list.length) return activity.append(UI.empty('Nada novo ainda. A primeira leitura só marca o ponto de partida.'));
    const log = h('div.rd-log');
    for (const x of list) {
      const [lbl, tone] = STATUS[x.status] || [x.status, ''];
      log.append(h('div.rd-sig', null,
        h('span.rd-ico', null, appIcon(x.app)),
        h('div.rd-main', null,
          h('span.rd-txt', { title: x.text }, x.text),
          h('small', null, h(`i.${tone || 'mid'}`), `${lbl}${x.reason ? ` · ${x.reason}` : ''} · ${ago(x.ts)}`)),
        votes([x.id], x.feedback, (up) => { x.feedback = up ? 1 : -1; })));
    }
    activity.append(log);
    log.scrollTop = top;
  }

  /* ───────── mensagem que o agente mandou sozinho ───────── */

  function originChip(msg) {
    const o = msg.origin;
    if (!o) return null;
    const [ico, txt] = o.kind === 'routine' ? [ICONS.repeat, 'Rotina'] : o.kind === 'mission' ? [ICONS.rocket, 'Missão'] : o.kind === 'side' ? [ICONS.messagesSquare, 'Conversa paralela'] : o.kind === 'project' ? [ICONS.folder, o.name ? 'Projeto' : 'Fora de projetos'] : [ICONS.bell, 'Por conta própria'];
    const alive = o.convId && AI.conversations.some((c) => c.id === o.convId);
    const el = h('div.dm-origin', null,
      h(alive ? 'button' : 'span', alive ? { type: 'button', title: 'Abrir a conversa de origem', onclick: () => d.openConversation(o.convId) } : null,
        svg(ico), h('span', null, o.name ? `${txt} · ${o.name}` : txt)), d.seal(o));
    if (o.signals?.length) {
      const sig = (R.data?.signals || []).find((x) => o.signals.includes(x.id));
      let cur = R.voted?.[msg.id] ?? sig?.feedback ?? 0;
      const slot = h('span');
      const draw = () => slot.replaceChildren(votes(o.signals, cur, (up) => { cur = up ? 1 : -1; (R.voted ||= {})[msg.id] = cur; draw(); toast(up ? 'Anotado: quero mais disso' : 'Anotado: menos disso'); }));
      draw();
      el.append(slot);
    }
    return el;
  }

  /* ───────── conversa principal × paralelas ───────── */

  const sidesOf = (id) => AI.conversations.filter((c) => c.agentId === id && c.id.startsWith('side_') && (c.messageCount || c.id === AI.activeConvId))
    .sort((a, b) => b.updatedAt - a.updatedAt);
  const isSide = () => (AI.activeConvId || '').startsWith('side_');
  const isRun = () => (AI.activeConvId || '').startsWith('run_');

  function newSide(ag) { Sound.play('pop'); aiSend('newAgentSide', { agentId: ag.id }); }

  function topActions(ag) {
    if (!R.data && !R.asked) { R.asked = true; aiSend('radarGet'); }
    const out = [];
    if (isSide() || isRun()) {
      out.push(h('button.ai-ag-top-btn', { title: 'Voltar para a conversa principal', onclick: () => d.openAgentDm(ag.id) }, svg(ICONS.arrowLeft), h('span', null, 'Principal')));
      if (isSide()) out.push(h('button.ai-ib', { title: 'Levar a última resposta para a conversa principal', onclick: () => { aiSend('sideToDm', { convId: AI.activeConvId }); Sound.play('whoosh'); toast('Levando para a conversa principal'); } }, svg(ICONS.arrowUpRight)));
    }
    out.push(h('button.ai-ib', { title: 'Nova conversa paralela: outro assunto, mesma memória', onclick: () => newSide(ag) }, svg(ICONS.messagesSquare)));
    const n = R.data?.cfg?.watches.filter((w) => w.agentId === ag.id && w.enabled).length || 0;
    out.push(h('button.ai-ag-top-btn', { title: 'Radar: o que ele vigia e quando te chama', onclick: () => d.openBrain(ag.id, 'radar') }, svg(ICONS.bell), h('span', null, n ? `Radar · ${n}` : 'Radar')));
    return out;
  }

  const place = () => {
    const c = AI.activeConv;
    return !c ? '' : isSide() ? c.title || 'Conversa paralela' : isRun() ? `Execução · ${c.title}` : '';
  };

  /* ───────── eventos ───────── */

  function recv(ev, v) {
    if (ev === 'radar') {
      R.data = v; refresh();
      if (AI.shellBuilt && AI.view === 'chat' && d.activeAgent()) d.renderTopBar();
    } else if (ev === 'radarSources') { R.sources = v.sources || []; const go = R.wait; R.wait = null; go?.(); if (R.host && R.data && !R.form) fillAdd(); }
    else if (ev === 'radarSaved') { R.form = null; Sound.play('star'); toast('Vigia ligada'); if (R.host && R.data) fillAdd(); }
    else if (ev === 'radarError') { Sound.play('error'); toast(v.msg); }
    else if (ev === 'agentPing') ping(v);
    else return false;
    return true;
  }

  function ping(v) {
    const here = AI.open && AI.view === 'chat' && AI.activeConvId === v.convId && AI.activeConv;
    if (here) {
      if (!AI.activeConv.messages.some((m) => m.id === v.msg.id)) AI.activeConv.messages.push(v.msg);
      d.renderFeed();
      if (!document.hidden && !body.classList.contains('unfocused')) { Sound.play('recv'); aiSend('agentDmSeen', { agentId: v.agentId }); return; }
    }
    if (v.notify === false) return;
    const text = (v.msg.content || '').replace(/[*_`#>]|\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/\s+/g, ' ').trim();
    send({ t: 'agentNotify', title: v.name, sub: text.slice(0, 140), avatar: v.avatar || '', color: v.color || '', agentId: v.agentId });
  }

  return { render, recv, sourceFields, originChip, topActions, sidesOf, newSide, place, isRun, close: () => { R.host = null; R.form = null; R.confirm = ''; } };
};

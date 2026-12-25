'use strict';
/* ═══════════════════════════ Solas — autonomia dos agentes ═══════════════════════════
 * Cartões de aprovação (na DM e na aba "Autonomia" do Cérebro), missões e o que cada agente
 * pode fazer sozinho. As regras valem no código (src/ai/guard.rs); aqui só se escolhe e decide.
 */

const createAiGuard = (d) => {
  const { AI, aiSend } = d;
  const G = { data: null, tools: null, host: null, edit: {}, open: new Set(), confirm: '', form: null, rule: null, log: false };

  const LEVELS = [['free', 'Livre'], ['ask', 'Pede ok'], ['never', 'Nunca']];
  const MISSION = { active: ['Em andamento', 'hot'], checking: ['Conferindo', 'hot'], paused: ['Pausada', ''], blocked: ['Travada', 'bad'], done: ['Concluída', 'ok'] };
  const DONE = { done: ['Feito', 'ok'], auto: ['Fez sozinho', 'ok'], error: ['Falhou', 'bad'], rejected: ['Recusado', 'off'], expired: ['Venceu', 'off'], running: ['Executando', 'hot'] };
  const EVERY = [[60, '1 h'], [180, '3 h'], [360, '6 h'], [720, '12 h'], [1440, '1 dia'], [2880, '2 dias'], [10080, '1 semana']];
  const ago = (ts) => { const s = d.fmtRelTime(ts); return /^\d+[mh]$/.test(s) ? `há ${s.replace('m', ' min').replace('h', ' h')}` : s; };
  const label = (t, el) => h('div.ai-sched-field', null, h('label', null, t), el);
  const human = (k) => { const s = String(k).replace(/([a-z])([A-Z])/g, '$1 $2').replace(/[_-]+/g, ' ').trim(); return s.charAt(0).toUpperCase() + s.slice(1); };
  const area = (value, onInput, { rows = 3, placeholder = '' } = {}) => {
    const ta = h('textarea.ai-sched-ta', { rows, placeholder, oninput: () => onInput(ta.value) });
    ta.value = value || '';
    return ta;
  };
  const mine = (id) => (G.data?.approvals || []).filter((a) => a.agentId === id);
  const pending = (id) => mine(id).filter((a) => a.status === 'pending');
  const act = (name) => { const s = human(name); return s.length > 60 ? `${s.slice(0, 60)}…` : s; };

  /* ───────── cartão de aprovação ───────── */

  const long = (v) => typeof v === 'string' && (v.length > 70 || v.includes('\n'));
  const show = (v) => (typeof v === 'string' ? v : typeof v === 'boolean' ? (v ? 'Sim' : 'Não') : JSON.stringify(v));

  function argsView(a) {
    const list = Object.entries(a.args || {}).filter(([, v]) => v !== '' && v !== null && !(Array.isArray(v) && !v.length));
    return list.length ? h('dl.gd-args', null, ...list.map(([k, v]) => h(`div${long(v) ? '.long' : ''}`, null, h('dt', null, human(k)), h('dd', null, show(v))))) : null;
  }

  // Cada tipo volta como veio: texto continua texto, número continua número.
  function argsForm(a) {
    const out = (G.edit[a.id] ||= structuredClone(a.args || {})), bad = new Set();
    const el = h('div.gd-form', null, ...Object.entries(a.args || {}).map(([k, v]) => {
      if (typeof v === 'boolean') return UI.row(human(k), '', UI.toggle(out[k], (x) => { out[k] = x; }, { label: human(k) }));
      if (typeof v === 'string') return label(human(k), long(v) ? area(out[k], (x) => { out[k] = x; }, { rows: Math.min(9, v.split('\n').length + 2) }) : UI.field({ value: out[k], onInput: (x) => { out[k] = x; } }));
      const f = UI.field({ value: JSON.stringify(out[k]), onInput: (x) => {
        try { out[k] = JSON.parse(x); bad.delete(k); } catch { bad.add(k); }
        f.classList.toggle('gd-bad', bad.has(k));
      } });
      return label(human(k), f);
    }));
    el._ok = () => !bad.size;
    return el;
  }

  function decide(a, ok, extra = {}) {
    a.status = ok ? 'running' : 'rejected';
    delete G.edit[a.id];
    aiSend('guardDecide', { id: a.id, ok, ...extra });
    refresh();
  }

  function card(a) {
    const wait = a.status === 'pending', editing = wait && G.edit[a.id];
    const [lbl, tone] = DONE[a.status] || ['', ''];
    const form = editing ? argsForm(a) : null;
    const simple = !a.destructive && a.app !== 'whatsapp';
    return h(`section.gd-card${wait ? '' : '.past'}`, { 'aria-label': `${a.appName}: ${a.title}` },
      h('header', null, h('span.rd-ico', null, d.connIcon(a.app)),
        h('div.rd-main', null, h('b', null, act(a.title)), h('small', null, a.appName, a.reason ? ` · ${a.reason}` : '')),
        a.destructive && wait ? UI.badge('Não dá para desfazer', 'danger') : null,
        wait ? null : h('span.gd-st', null, h(`i.${tone || 'mid'}`), lbl)),
      form || argsView(a),
      !wait && a.result ? h(`p.gd-res${a.status === 'error' ? '.err' : ''}`, { title: a.result }, a.result) : null,
      !wait ? null : editing
        ? h('footer', null,
            UI.button('Aprovar assim', { size: 'sm', variant: 'primary', icon: ICONS.check, onClick: () => { if (!form._ok()) { toast('Um dos campos está num formato inválido'); return; } decide(a, true, { args: G.edit[a.id] }); } }),
            UI.button('Cancelar edição', { size: 'sm', variant: 'ghost', onClick: () => { delete G.edit[a.id]; refresh(); } }))
        : h('footer', null,
            UI.button('Aprovar', { size: 'sm', variant: 'primary', icon: ICONS.check, onClick: () => decide(a, true) }),
            Object.keys(a.args || {}).length ? UI.button('Editar', { size: 'sm', onClick: () => { G.edit[a.id] = structuredClone(a.args); refresh(); } }) : null,
            UI.button('Recusar', { size: 'sm', variant: 'ghost', onClick: () => decide(a, false) }),
            simple && a.agentId ? h('button.gd-always', { type: 'button', title: `Este agente passa a fazer isso sozinho, até ${G.data.limit} vezes por dia`, onclick: () => { Sound.play('click'); decide(a, true, { always: true }); } }, 'Aprovar sempre') : null),
    );
  }

  /** A resposta a que o cartão pertence: o que espera decisão fica na última; o resolvido, naquela em que foi resolvido. */
  function owner(a) {
    const l = (AI.activeConv?.messages || []).filter((m) => m.role === 'assistant' && !m.origin);
    if (a.status === 'pending' || a.status === 'running') return l.at(-1)?.id;
    const at = a.status === 'expired' ? a.createdAt : a.decidedAt || a.createdAt;
    return l.findLast((m) => m.ts <= at)?.id;
  }
  /** Cartões que nasceram na execução desta mensagem ou que pertencem a ela nesta conversa. */
  function slotCards(msg) {
    const conv = msg.origin?.convId || (msg.origin ? '' : AI.activeConvId);
    if (!conv || !G.data) return [];
    return G.data.approvals.filter((a) => a.convId === conv && a.status !== 'auto' && (msg.origin || owner(a) === msg.id)).sort((x, y) => x.createdAt - y.createdAt);
  }
  function inline(msg) {
    if (!G.data && !G.asked) { G.asked = true; aiSend('guardGet'); }
    const el = h('div.gd-slot');
    el._fill = (soft) => {
      const l = slotCards(msg), key = l.map((a) => a.id + a.status).join();
      if (soft && key === el._key) return;
      // Quem está digitando num cartão não pode perder o texto por causa de um evento.
      if (el.contains(document.activeElement) && /TEXTAREA|INPUT/.test(document.activeElement.tagName)) return;
      el._key = key;
      el.replaceChildren(...l.map(card));
    };
    el._fill();
    // Chegou resposta nova: o cartão à espera desce para ela e sai da anterior.
    queueMicrotask(() => { for (const x of document.querySelectorAll('.gd-slot')) x._fill?.(true); });
    return el;
  }

  /* ───────── aba Autonomia ───────── */

  function render(agentId) {
    if (!G.data) aiSend('guardGet');
    if (!G.tools) aiSend('guardTools');
    const part = () => h('div.gd-part');
    const H = G.host = { agentId, ask: part(), missions: part(), rules: part(), general: part(), log: part() };
    H.root = h('div.rd.gd', null, H.ask, H.missions, H.rules, H.general, H.log);
    refresh();
    return H.root;
  }

  function refresh() {
    for (const el of document.querySelectorAll('.gd-slot')) el._fill?.();
    const H = G.host;
    if (!H || !G.data) return;
    const busy = (el) => el.contains(document.activeElement) && /TEXTAREA|INPUT/.test(document.activeElement.tagName);
    if (!busy(H.ask)) fillAsk();
    if (!busy(H.missions)) fillMissions();
    if (!busy(H.rules)) fillRules();
    fillGeneral(); fillLog();
  }

  const title = (t, extra) => h('div.ai-m-sec-title', null, h('span', null, t), extra || null);

  function fillAsk() {
    const { ask, agentId } = G.host, list = pending(agentId);
    const tips = (G.data.suggest || []).filter((k) => k.startsWith(`${agentId}|`));
    ask.replaceChildren(...(list.length ? [title(`Esperando seu ok (${list.length})`), ...list.map(card)] : []),
      ...tips.map((k) => {
        const [app, tool] = [k.split('|')[1].split('.')[0], k.split('|')[1].split('.').slice(1).join('.')];
        return h('div.rd-watch', null, h('span.rd-ico', null, d.connIcon(app)),
          h('div.rd-main', null, h('b', null, `Liberar “${act(tool)}”?`), h('small', null, 'Você aprovou várias seguidas, sem mudar nada')),
          h('div.rd-acts', null,
            UI.button('Liberar', { size: 'sm', variant: 'primary', onClick: () => aiSend('guardRule', { key: k, level: 'free' }) }),
            UI.button('Agora não', { size: 'sm', variant: 'ghost', onClick: () => aiSend('guardLater', { key: k }) })));
      }));
  }

  /* ───────── missões ───────── */

  const inTime = (ts) => { const m = Math.round((ts - Date.now() / 1000) / 60); return m <= 1 ? 'em instantes' : m < 60 ? `em ${m} min` : m < 1440 ? `em ${Math.round(m / 60)} h` : `em ${Math.round(m / 1440)} dias`; };
  const day = (ts) => new Date(ts * 1000).toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit' });

  function mission(m) {
    const [lbl, tone] = MISSION[m.status] || [m.status, ''];
    const done = m.steps.filter((s) => s.status === 'done' || s.status === 'skipped').length, open = G.open.has(m.id);
    const late = m.deadline && m.deadline < Date.now() / 1000 && m.status !== 'done';
    const sub = [lbl, m.steps.length ? `${done} de ${m.steps.length} etapas` : 'montando o plano', m.deadline ? `${late ? 'venceu' : 'até'} ${day(m.deadline)}` : '', m.status === 'active' ? `próxima sessão ${inTime(m.nextRunAt)}` : ''].filter(Boolean).join(' · ');
    const go = (op) => () => aiSend(op, { id: m.id });
    return h('div.gd-mission', null,
      h('div.rd-watch', null,
        h('button.gd-open', { type: 'button', 'aria-expanded': String(open), onclick: () => { Sound.play('tick'); if (open) G.open.delete(m.id); else G.open.add(m.id); fillMissions(); } },
          h('div.rd-main', null, h('b', null, m.title), h(`small${late ? '.err' : ''}`, { title: sub }, h(`i.${tone || 'mid'}`), sub))),
        G.confirm === m.id
          ? h('div.rd-acts', null,
              UI.button('Remover', { size: 'sm', variant: 'danger', onClick: () => { G.confirm = ''; aiSend('guardMissionDelete', { id: m.id }); } }),
              UI.button('Manter', { size: 'sm', variant: 'ghost', onClick: () => { G.confirm = ''; fillMissions(); } }))
          : h('div.rd-acts', null,
              m.status === 'active' ? UI.iconButton(ICONS.pause, { label: 'Pausar', onClick: go('guardMissionPause') }) : null,
              ['paused', 'blocked', 'done'].includes(m.status) ? UI.iconButton(ICONS.play, { label: m.status === 'done' ? 'Reabrir' : 'Retomar', onClick: go('guardMissionResume') }) : null,
              m.status === 'active' ? UI.iconButton(ICONS.rotateCw, { label: 'Trabalhar agora', onClick: go('guardMissionResume') }) : null,
              UI.iconButton(ICONS.trash, { label: 'Remover', onClick: () => { G.confirm = m.id; fillMissions(); } }))),
      m.steps.length ? h('div.gd-bar', { role: 'progressbar', 'aria-valuenow': String(done), 'aria-valuemax': String(m.steps.length) }, h('i', { style: `transform:scaleX(${done / m.steps.length})` })) : null,
      open ? h('div.gd-more', null,
        h('p', null, h('b', null, 'Objetivo '), m.goal), h('p', null, h('b', null, 'Pronto quando '), m.doneWhen),
        m.proof ? h('p', null, h('b', null, 'Prova '), m.proof) : null,
        m.steps.length ? h('ol', null, ...m.steps.map((s) => h(`li.${s.status}`, null, h('span', null, s.text), s.note ? h('small', null, s.note) : null))) : null,
        m.log.length ? h('div.gd-log', null, ...m.log.slice(-8).reverse().map((e) => h('small', null, h('time', null, ago(e.ts)), e.text))) : null) : null);
  }

  function fillMissions() {
    const { missions, agentId } = G.host, f = G.form;
    const list = (G.data.missions || []).filter((m) => m.agentId === agentId).sort((a, b) => (a.status === 'done') - (b.status === 'done') || b.updatedAt - a.updatedAt);
    missions.replaceChildren(title('Missões'), ...list.map(mission),
      f ? h('div.ai-sched-box.rd-form', null,
        label('Objetivo', area(f.goal, (v) => { f.goal = v; }, { rows: 2, placeholder: 'Ex.: conseguir 3 reuniões com clientes novos' })),
        label('Pronto quando', UI.field({ value: f.doneWhen, placeholder: 'Ex.: 3 reuniões marcadas na minha agenda', onInput: (v) => { f.doneWhen = v; } })),
        h('div.ai-sched-grid2', null,
          label('Prazo', UI.select([['0', 'Sem prazo'], ['3', '3 dias'], ['7', '1 semana'], ['14', '2 semanas'], ['30', '1 mês'], ['90', '3 meses']], f.days, (v) => { f.days = v; }, { label: 'Prazo' })),
          label('Trabalhar a cada', UI.select(EVERY.map(([m, t]) => [String(m), t]), f.every, (v) => { f.every = v; }, { label: 'Ritmo' }))),
        UI.actions(UI.button('Cancelar', { variant: 'ghost', onClick: () => { G.form = null; fillMissions(); } }),
          UI.button('Começar missão', { variant: 'primary', icon: ICONS.rocket, onClick: () => aiSend('guardMissionSave', { agentId, goal: f.goal, doneWhen: f.doneWhen, deadlineInDays: +f.days, everyMin: +f.every }) })))
        : h('div.rd-picks', null, h('button.rd-pick', { type: 'button', onclick: () => { Sound.play('click'); G.form = { goal: '', doneWhen: '', days: '0', every: '720' }; fillMissions(); } }, svg(ICONS.plus), h('span', null, 'Nova missão'))),
      list.length || f ? '' : UI.note('Um resultado que leva dias. O agente monta o plano, trabalha um pouco por vez e só te chama quando importa.'));
  }

  /* ───────── regras ───────── */

  const appOf = (k) => (G.tools || []).find((a) => a.app === k);
  function fillRules() {
    const { rules, agentId } = G.host, r = G.rule;
    const mineRules = Object.entries(G.data.rules || {}).filter(([k]) => k.startsWith(`${agentId}|`));
    const lvl = (key, cur) => UI.seg(LEVELS.filter(([l]) => l !== 'free' || !key.includes('|whatsapp')), cur.level, (v) => aiSend('guardRule', { key, level: v, limit: cur.limit }), { size: 'sm' });
    rules.replaceChildren(title('O que ele faz sozinho'),
      UI.note('Ler é sempre livre. Quando trabalha sem você, qualquer ação vira um cartão para aprovar, a não ser que você libere aqui.'),
      ...mineRules.map(([k, v]) => {
        const id = k.split('|')[1], i = id.indexOf('.'), app = i < 0 ? id : id.slice(0, i), tool = i < 0 ? '' : id.slice(i + 1), used = G.data.used?.[k] || 0;
        const t = appOf(app)?.tools.find((x) => x.name === tool);
        const sub = v.level !== 'free' ? (tool ? appOf(app)?.name || app : 'Todas as ações do app')
          : `${tool ? `${used} de ${v.limit || G.data.limit} hoje` : `Até ${v.limit || G.data.limit} de cada por dia · apagar e gastar ainda pedem ok`}`;
        return h('div.rd-watch', null, h('span.rd-ico', null, d.connIcon(app)),
          h('div.rd-main', null, h('b', null, tool ? act(t?.title || tool) : appOf(app)?.name || human(app)), h('small', { title: sub }, sub)),
          h('div.rd-acts', null, lvl(k, v), UI.iconButton(ICONS.x, { label: 'Voltar ao padrão', onClick: () => aiSend('guardRule', { key: k, level: '' }) })));
      }),
      !r ? h('div.rd-picks', null, h('button.rd-pick', { type: 'button', disabled: !G.tools?.length, onclick: () => { Sound.play('click'); G.rule = { app: G.tools[0].app, tool: '', level: G.tools[0].app === 'whatsapp' ? 'ask' : 'free', limit: '30' }; fillRules(); } }, svg(ICONS.plus), h('span', null, 'Nova regra')))
        : h('div.ai-sched-box.rd-form', null,
          h('div.ai-sched-grid2', null,
            label('App', UI.select(G.tools.map((a) => [a.app, a.name]), r.app, (v) => { r.app = v; r.tool = ''; if (v === 'whatsapp' && r.level === 'free') r.level = 'ask'; fillRules(); }, { label: 'App' })),
            label('Ação', UI.select([['', 'Todas'], ...(appOf(r.app)?.tools || []).map((t) => [t.name, t.title || human(t.name), { hint: t.destructive ? 'apaga ou gasta' : '' }])], r.tool, (v) => { r.tool = v; }, { label: 'Ação' })),
            label('Quando ele quiser fazer', UI.seg(LEVELS.filter(([l]) => l !== 'free' || r.app !== 'whatsapp'), r.level, (v) => { r.level = v; fillRules(); }, { size: 'sm' })),
            r.level === 'free' ? label('No máximo', UI.select(['5', '10', '30', '100'].map((n) => [n, `${n} por dia`]), r.limit, (v) => { r.limit = v; }, { label: 'Limite diário' })) : null),
          UI.actions(UI.button('Cancelar', { variant: 'ghost', onClick: () => { G.rule = null; fillRules(); } }),
            UI.button('Salvar regra', { variant: 'primary', icon: ICONS.check, onClick: () => { aiSend('guardRule', { key: `${agentId}|${r.app}${r.tool ? `.${r.tool}` : ''}`, level: r.level, limit: r.level === 'free' ? +r.limit : 0 }); G.rule = null; } }))));
  }

  function fillGeneral() {
    const c = G.data;
    G.host.general.replaceChildren(title('Para todos os agentes'),
      UI.row('Conferir antes de entregar', 'Outro modelo, leve, compara o pedido com o que foi feito de fato. Se faltar algo, o agente corrige antes de te avisar.', UI.toggle(c.verify, (v) => aiSend('guardConfig', { verify: v }), { label: 'Conferir antes de entregar' })),
      UI.row('E-mail com o PC desligado', 'O que os agentes fizerem no seu servidor chega no seu próprio Gmail. A aprovação continua aqui no Solas.', UI.toggle(c.mail, (v) => aiSend('guardConfig', { mail: v }), { label: 'E-mail com o PC desligado' })));
  }

  function fillLog() {
    const { log, agentId } = G.host, list = mine(agentId).filter((a) => a.status !== 'pending');
    if (!list.length) return log.replaceChildren();
    const top = log.querySelector('.rd-log')?.scrollTop || 0;
    const box = h('div.rd-log', null, ...list.slice(0, 50).map((a) => {
      const [lbl, tone] = DONE[a.status] || [a.status, ''];
      const what = Object.values(a.args || {}).filter((v) => typeof v === 'string').join(' · ').slice(0, 160);
      return h('div.rd-sig', null, h('span.rd-ico', null, d.connIcon(a.app)),
        h('div.rd-main', null, h('span.rd-txt', { title: what }, act(a.title), what ? ` · ${what}` : ''),
          h('small', { title: a.result }, h(`i.${tone || 'mid'}`), `${lbl} · ${ago(a.decidedAt || a.createdAt)}${a.status === 'error' ? ` · ${a.result}` : ''}`)));
    }));
    log.replaceChildren(title('Histórico de ações'), box);
    box.scrollTop = top;
  }

  /* ───────── barra do topo e eventos ───────── */

  function topActions(ag) {
    if (!G.data && !G.asked) { G.asked = true; aiSend('guardGet'); }
    const n = pending(ag.id).length, m = (G.data?.missions || []).filter((x) => x.agentId === ag.id && ['active', 'checking'].includes(x.status)).length;
    return [h(`button.ai-ag-top-btn${n ? '.gd-hot' : ''}`, { title: 'Autonomia: aprovações, missões e o que ele faz sozinho', onclick: () => d.openBrain(ag.id, 'guard') },
      svg(ICONS.shieldCheck), h('span', null, n ? `Aprovar · ${n}` : m ? `Missões · ${m}` : 'Autonomia'))];
  }

  function recv(ev, v) {
    if (ev === 'guard') {
      G.data = v; refresh();
      if (AI.shellBuilt && AI.view === 'chat' && d.activeAgent()) d.renderTopBar();
    } else if (ev === 'guardTools') { G.tools = v.apps || []; if (G.host && G.data) fillRules(); }
    else if (ev === 'guardDone') { Sound.play(v.ok ? 'star' : 'error'); toast(v.ok ? `${v.app}: feito` : `${v.app}: não deu certo. ${v.result}`); }
    else if (ev === 'guardMissionSaved') { G.form = null; Sound.play('star'); toast('Missão criada'); if (G.host && G.data) fillMissions(); }
    else if (ev === 'guardError') { Sound.play('error'); toast(v.msg); }
    else return false;
    return true;
  }

  /** Selo "Conferido" ao lado da origem da mensagem. */
  const seal = (o) => (!o?.check ? null : h(`span.gd-seal${o.check.ok ? '' : '.bad'}`, { title: o.check.ok ? `Outro modelo conferiu (${o.check.model || 'leve'})` : o.check.note },
    svg(o.check.ok ? ICONS.shieldCheck : ICONS.bell), h('span', null, o.check.ok ? 'Conferido' : `Revisor discorda: ${o.check.note}`)));

  return { render, recv, inline, topActions, seal, close: () => { G.host = null; G.form = null; G.rule = null; G.confirm = ''; } };
};

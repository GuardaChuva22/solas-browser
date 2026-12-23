'use strict';
/* ═══════════════════════════ Solas — cérebro dos agentes ═══════════════════════════
 * Busca por sentido em memórias, conversas e documentos, histórico do que mudou, ajustes,
 * o "Lembrou de…" de cada resposta e o mapa 3D da teia. A memória vive em src/ai/brain.
 */

const createAiBrain = (d) => {
  const { AI, aiSend } = d;
  const B = { data: null, host: null, set: false, hist: null, hits: null, q: '', timer: 0, open: '', src: {}, inst: null, asleep: false, used: {}, asked: new Set(), map: null, key: '' };

  const KIND = { mem: ['Memória', 'brain'], msg: ['Conversa', 'messageSquare'], doc: ['Documento', 'fileText'] };
  const n = (v) => (v || 0).toLocaleString('pt-BR');
  const s = (v, one, many) => `${n(v)} ${v === 1 ? one : many}`;
  const set = (k, v) => aiSend('brainSet', { k, v });

  /* ───────── cabeçalho da aba Memória ───────── */

  function head(agentId) {
    const el = h('div.br-head');
    B.host = { el, agentId };
    if (!B.data) aiSend('brainOpen');
    fillHead();
    return el;
  }

  function fillHead() {
    const { el, agentId } = B.host || {};
    if (!el) return;
    const v = B.data;
    if (!v) { el.replaceChildren(); return; }
    // Digitar a chave não pode perder o foco quando chega um aviso novo.
    if (el.contains(document.activeElement) && document.activeElement.matches('input')) return;
    const kids = [];
    const e = v.engine || {}, st = v.stats || {};
    if (!e.installed) {
      const on = B.inst || e.installing;
      kids.push(h('section.br-card', null, h('span.br-ico', null, svg(ICONS.brain)),
        h('div.rd-main', null, h('b', null, on ? (B.inst?.label || 'Preparando') : 'Ative a busca por sentido'),
          h('small', null, on ? `${Math.round((B.inst?.pct || 0) * 100)}%` : `Acha "sobremesa" quando você diz "doce". Roda só neste PC, sem gastar tokens. Baixa ${e.mb || 332} MB uma vez.`),
          on ? h('div.br-bar', null, h('i', { style: `transform:scaleX(${B.inst?.pct || 0})` })) : null),
        on ? null : UI.button('Ativar', { size: 'sm', variant: 'primary', icon: ICONS.download, onClick: () => { B.inst = { label: 'Preparando', pct: 0 }; fillHead(); aiSend('brainInstall'); } })));
    }
    const done = st.chunks ? 1 - (st.pending || 0) / st.chunks : 1;
    kids.push(h('div.br-stats', null,
      h('span', { title: 'Memórias curadas de todos os agentes' }, h('b', null, n(st.memories)), st.memories === 1 ? ' memória' : ' memórias'),
      h('span', { title: 'Mensagens de conversas que entram na busca' }, h('b', null, n(st.messages)), ' mensagens'),
      h('span', { title: 'Pessoas, clientes, projetos e termos ligados entre si' }, h('b', null, n(st.names)), ' nomes na teia'),
      e.installed && done < 0.995 ? h('span.br-live', { title: 'Lendo tudo pela primeira vez, em segundo plano' }, h('i'), `Aprendendo ${Math.floor(done * 100)}%`) : null,
      h('div.br-acts', null,
        UI.iconButton(ICONS.compass, { label: 'Mapa da memória em 3D', size: 'sm', onClick: () => openMap(agentId) }),
        UI.iconButton(ICONS.history, { label: 'O que mudou', size: 'sm', active: !!B.hist, onClick: () => { if (B.hist) { B.hist = null; fillHead(); } else { B.hist = []; aiSend('brainHistory', { agentId }); fillHead(); } } }),
        UI.iconButton(ICONS.sliders, { label: 'Ajustes do cérebro', size: 'sm', active: B.set, onClick: () => { B.set = !B.set; fillHead(); } }))));
    if (B.set) kids.push(settings(v));
    if (B.hist) kids.push(historyView(agentId));
    el.replaceChildren(...kids);
  }

  function settings(v) {
    const flag = (k, title, sub) => UI.row(title, sub, UI.toggle(v[k], (x) => { v[k] = x; set(k, x ? '1' : '0'); }, { label: title }));
    const night = v.stats?.nights?.[0];
    const key = UI.field({ value: '', placeholder: v.hasKey ? 'Chave salva. Cole outra para trocar' : 'Chave do Google AI Studio', icon: ICONS.lock, onInput: (x) => { B.key = x; }, onEnter: () => saveKey() });
    key.querySelector('input').type = 'password';
    const saveKey = () => { if (!B.key.trim()) { toast('Cole a chave primeiro'); return; } document.activeElement?.blur(); set('key', B.key.trim()); B.key = ''; set('judge', 'decision'); Sound.play('star'); toast('Chave salva neste PC'); };
    return h('section.br-set', null,
      flag('auto', 'Lembrar sozinho', 'Traz o que tem a ver com cada mensagem, sem você pedir'),
      flag('chats', 'Usar as conversas gerais', 'Os agentes também lembram dos seus chats fora das DMs'),
      flag('sleep', 'Organizar com o PC parado', 'Uma vez por dia junta repetidas e atualiza o que mudou. Gasta pouca cota de um modelo leve'),
      UI.row('Quem escolhe as lembranças', v.judge === 'decision' ? 'Gemini Decision: os trechos vão para o Google' : v.judge === 'ask' ? 'Cole a chave para usar o Gemini' : 'Modelo local: nada sai deste PC',
        UI.seg([['local', 'Local'], ['decision', 'Gemini']], v.judge === 'local' ? 'local' : 'decision', (x) => { if (x === 'decision' && !v.hasKey) { v.judge = 'ask'; fillHead(); return; } v.judge = x; set('judge', x); fillHead(); }, { size: 'sm' })),
      v.judge !== 'local' ? h('div.br-key', null,
        h('p', null, 'No plano grátis, o Google pode usar o conteúdo e revisores podem ler, e ele pede para não enviar nada pessoal. Aqui iriam trechos das suas conversas: use uma chave de projeto com cobrança ativa.'),
        h('div', null, key, UI.button('Salvar', { size: 'sm', variant: 'primary', onClick: saveKey }), v.hasKey ? UI.button('Remover', { size: 'sm', variant: 'ghost', onClick: () => { set('key', ''); toast('Chave removida'); } }) : null)) : null,
      h('div.br-night', null,
        h('div.rd-main', null, h('b', null, B.asleep ? 'Organizando a memória…' : night ? `Última organização: ${d.fmtRelTime(night.ts)}` : 'Ainda não organizou nenhuma vez'),
          ...(night && !B.asleep ? (night.report || []).map((t) => h('small.br-wrap', null, t)) : [])),
        UI.button('Organizar agora', { size: 'sm', variant: 'ghost', icon: ICONS.sparkles, disabled: B.asleep, onClick: () => { B.asleep = true; fillHead(); aiSend('brainSleep'); } })));
  }

  function historyView(agentId) {
    const l = B.hist;
    if (!l.length) return h('section.br-set', null, UI.empty('Nada mudou ainda. Quando uma informação for atualizada, a versão antiga fica guardada aqui.'));
    return h('section.br-hist', null, ...l.map((m) => h('div.br-old', null,
      h('div.rd-main', null, h('span.br-wrap', null, m.content), h('small', null, `Valeu até ${d.fmtRelTime(m.until)}`)),
      UI.iconButton(ICONS.rotateCcw, { label: 'Voltar a esta versão', size: 'sm', onClick: () => { aiSend('brainRestore', { agentId, id: m.id }); toast('Versão antiga voltou a valer'); } }))));
  }

  /* ───────── busca por sentido ───────── */

  function search(agentId, q, slot) {
    clearTimeout(B.timer);
    B.q = q.trim(); B.slot = slot; B.agentId = agentId;
    if (B.q.length < 3) { B.hits = null; return false; }
    B.timer = setTimeout(() => aiSend('brainSearch', { agentId, q: B.q }), 260);
    fillHits();
    return true;
  }

  function fillHits() {
    const slot = B.slot;
    if (!slot) return;
    const r = B.hits?.agentId === B.agentId ? B.hits : null;
    if (!r) { slot.replaceChildren(h('div.ai-set-loading', null, h('span.ai-spinner'))); return; }
    if (!r.hits.length) { slot.replaceChildren(UI.empty('Nada parecido na memória, nas conversas nem nos documentos.')); return; }
    slot.replaceChildren(h('div.br-hits', { style: r.q === B.q ? '' : 'opacity:.55' },
      ...r.hits.map((x) => hitRow(x)),
      h('small.br-ms', null, `${r.hits.length} de ${n((B.data?.stats?.messages || 0) + (B.data?.stats?.memories || 0) + (B.data?.stats?.docs || 0))} lembranças em ${r.ms} ms`)));
  }

  const where = (x) => (x.kind === 'mem' ? d.catLabel(x.cat) : x.title || KIND[x.kind]?.[0]);

  function hitRow(x) {
    const open = B.open === x.id, [kind, ico] = KIND[x.kind] || KIND.msg;
    const row = h(`div.br-hit${open ? '.open' : ''}${x.until ? '.past' : ''}`, null,
      h('button.br-hit-btn', { 'aria-expanded': String(open), onclick: () => { B.open = open ? '' : x.id; if (!open && !B.src[x.id]) aiSend('brainSource', { agentId: B.agentId, id: x.id }); fillHits(); } },
        h('span.br-ico', { title: kind }, svg(ICONS[ico])),
        h('div.rd-main', null, h('span.br-text', null, x.text), h('small', null, `${where(x)} · ${d.fmtRelTime(x.ts)}${x.until ? ' · não vale mais' : ''}${x.trust === 1 ? ' · veio de fora' : ''}`))));
    if (open) row.append(h('div.br-src', null, B.src[x.id] ? h('pre', null, B.src[x.id]) : h('span.ai-spinner'),
      x.kind === 'mem' ? null : UI.button(x.kind === 'doc' ? 'Abrir documento' : 'Abrir conversa', { size: 'sm', variant: 'ghost', icon: ICONS.arrowUpRight, onClick: () => (x.kind === 'doc' ? d.openDoc(x.id) : d.openConv(x.id.split('/')[0])) })));
    return row;
  }

  /** Marcas ao lado de cada memória da lista. */
  function marks(m) {
    return [
      m.due ? h('span.br-mark.hot', { title: 'Vai lembrar neste momento' }, svg(ICONS.bell), m.due) : null,
      m.trust === 1 ? h('span.br-mark', { title: `Veio de conteúdo de fora${m.origin ? ` (${m.origin})` : ''}: o agente confere antes de usar` }, svg(ICONS.globe), 'de fora') : null,
      m.wins >= 1 ? h('span.br-mark.ok', { title: `Lembrada ${s(m.used, 'vez', 'vezes')}` }, svg(ICONS.thumbsUp), `ajudou ${Math.round(m.wins)}×`) : null,
    ].filter(Boolean);
  }

  /* ───────── "Lembrou de…" na resposta ───────── */

  function chip(msg) {
    const conv = AI.activeConv?.id;
    const slot = h('div.br-slot', { dataset: { brMid: msg.id } });
    if (conv && !B.asked.has(conv)) { B.asked.add(conv); aiSend('brainUsed', { convId: conv }); }
    fillChip(slot, msg.id);
    return slot;
  }

  function fillChip(slot, mid) {
    const l = B.used[mid];
    if (!l?.length) { slot.replaceChildren(); return; }
    const open = slot.dataset.open === '1';
    slot.replaceChildren(
      h('button.br-chip', { 'aria-expanded': String(open), title: 'O que o cérebro trouxe para esta resposta', onclick: () => { slot.dataset.open = open ? '' : '1'; fillChip(slot, mid); } },
        svg(ICONS.brain), h('span', null, `Lembrou de ${s(l.length, 'coisa', 'coisas')}`)),
      ...(open ? [h('div.br-used', null, ...l.map((x) => h('div.br-old', null,
        h('span.br-ico', null, svg(ICONS[(KIND[x.kind] || KIND.msg)[1]])),
        h('div.rd-main', null, h('span.br-wrap', null, x.text), h('small', null, `${where(x)} · ${d.fmtRelTime(x.ts)}`)),
        UI.iconButton(ICONS.thumbsUp, { label: 'Ajudou', size: 'sm', active: x.used === 1, onClick: () => vote(slot, mid, x, 1) }),
        UI.iconButton(ICONS.thumbsDown, { label: 'Não tinha a ver', size: 'sm', active: x.vote === 0, onClick: () => vote(slot, mid, x, 0) }))))] : []));
  }

  function vote(slot, mid, x, good) {
    if (x.vote === good) return;
    x.vote = good; x.used = good;
    aiSend('brainVote', { msgId: mid, id: x.id, v: good ? '1' : '0' });
    fillChip(slot, mid);
  }

  /* ───────── mapa 3D ───────── */

  function openMap(agentId) {
    closeMap();
    const cv = h('canvas', { 'aria-label': 'Mapa 3D da memória. Arraste para girar, role para aproximar, clique num ponto para ver.' });
    const side = h('aside.br-side'), tip = h('div.br-tip');
    const M = { agentId, cv, side, tip, nodes: [], links: [], yaw: 0.5, pitch: 0.25, zoom: 1, px: 0, py: 0, heat: 1, span: 420, sel: null, hover: null, find: '', loose: false, raf: 0, spin: !matchMedia('(prefers-reduced-motion: reduce)').matches };
    const find = UI.field({ placeholder: 'Achar no mapa…', icon: ICONS.search, width: 220, onInput: (v) => { M.find = v.trim().toLowerCase(); M.dirty = true; } });
    const key = (e) => { if (e.key === 'Escape') { e.stopPropagation(); e.preventDefault(); if (M.sel) { M.sel = null; fillSide(); M.dirty = true; } else closeMap(); } };
    M.el = h('div.br-map', { role: 'dialog', 'aria-label': 'Mapa da memória' }, cv, tip,
      h('header', null, h('div.br-map-t', null, svg(ICONS.brain), h('b', null, 'Mapa da memória'), M.count = h('small')),
        find, UI.button('Pontos soltos', { size: 'sm', variant: 'ghost', title: 'Mostra o que ainda não se liga a nada', onClick: (e) => { M.loose = !M.loose; e.currentTarget?.classList.toggle('active', M.loose); M.dirty = true; } }),
        UI.iconButton(ICONS.x, { label: 'Fechar mapa', onClick: closeMap })),
      h('footer', null, h('span', null, h('i.mem'), 'Memória'), h('span', null, h('i.doc'), 'Documento'), h('span', null, h('i.ent'), 'Pessoa, cliente, projeto ou termo')), side);
    M.off = () => { removeEventListener('keydown', key, true); M.ro.disconnect(); };
    addEventListener('keydown', key, true);
    M.ro = new ResizeObserver(() => { const r = cv.getBoundingClientRect(), k = Math.min(devicePixelRatio || 1, 2); M.w = r.width; M.h = r.height; M.k = k; cv.width = r.width * k; cv.height = r.height * k; M.dirty = true; });
    B.map = M;
    document.body.append(M.el);
    M.ro.observe(cv);
    wireMap(M);
    aiSend('brainGraph', { agentId });
    M.raf = requestAnimationFrame(frame);
  }

  function closeMap() {
    const M = B.map;
    if (!M) return;
    cancelAnimationFrame(M.raf); M.off(); M.el.remove(); B.map = null;
  }

  function loadMap(g) {
    const M = B.map;
    if (!M || g.agentId !== M.agentId) return;
    const by = new Map();
    // Espiral de Fibonacci: começa espalhado por igual, sem sorte nem emaranhado.
    M.nodes = g.nodes.map((x, i) => {
      const y = 1 - (2 * (i + 0.5)) / g.nodes.length, r = Math.sqrt(1 - y * y), a = i * 2.39996;
      const o = { ...x, x: Math.cos(a) * r * 260, y: y * 260, z: Math.sin(a) * r * 260, vx: 0, vy: 0, vz: 0, near: [], glow: 0, r: (x.t === 'ent' ? 2 : 2.6) + Math.min(5, Math.sqrt(x.n || 1) * 0.55), low: x.name.toLowerCase() };
      by.set(x.id, o);
      return o;
    });
    M.links = [];
    for (const [a, b, w] of g.links) {
      const p = by.get(a), q = by.get(b);
      if (!p || !q) continue;
      p.near.push([q, w]); q.near.push([p, w]);
      M.links.push([p, q, Math.min(1, 0.25 + Math.log2(w + 1) / 5)]);
    }
    M.tags = M.nodes.filter((o) => o.t === 'ent').sort((a, b) => b.near.length - a.near.length).slice(0, 28);
    M.heat = 1;
    M.count.textContent = `${n(M.nodes.length)} pontos · ${n(M.links.length)} ligações`;
    if (!M.nodes.length) M.side.replaceChildren(UI.empty('Ainda não há o que mostrar. O mapa cresce conforme você conversa.'));
  }

  // Molas nas ligações, repulsão entre todos e um puxão leve para o centro; esfria e para.
  function settleMap(M) {
    const N = M.nodes, len = N.length, k = M.heat;
    for (let i = 0; i < len; i++) {
      const a = N[i];
      for (let j = i + 1; j < len; j++) {
        const b = N[j], dx = a.x - b.x, dy = a.y - b.y, dz = a.z - b.z, q = dx * dx + dy * dy + dz * dz + 30;
        if (q > 90000) continue;
        const f = (420 * k) / q, fx = dx * f / 12, fy = dy * f / 12, fz = dz * f / 12;
        a.vx += fx; a.vy += fy; a.vz += fz; b.vx -= fx; b.vy -= fy; b.vz -= fz;
      }
    }
    for (const [a, b, w] of M.links) {
      const dx = b.x - a.x, dy = b.y - a.y, dz = b.z - a.z, l = Math.hypot(dx, dy, dz) || 1;
      const f = ((l - 46) / l) * 0.06 * w * k / Math.sqrt(Math.min(a.near.length, b.near.length) || 1);
      a.vx += dx * f; a.vy += dy * f; a.vz += dz * f; b.vx -= dx * f; b.vy -= dy * f; b.vz -= dz * f;
    }
    for (const a of N) {
      a.vx = (a.vx - a.x * 0.006 * k) * 0.82; a.vy = (a.vy - a.y * 0.006 * k) * 0.82; a.vz = (a.vz - a.z * 0.006 * k) * 0.82;
      a.x += a.vx; a.y += a.vy; a.z += a.vz;
    }
    M.heat *= 0.985;
    // Enquadra a nuvem inteira, sem salto.
    const size = Math.sqrt(N.reduce((t, a) => t + a.x * a.x + a.y * a.y + a.z * a.z, 0) / len) * 1.62 + 40;
    M.span += (size - M.span) * 0.12;
  }

  function colors(M) {
    const light = document.documentElement.classList.contains('light') || document.body.classList.contains('light');
    if (M.pal?.light === light) return M.pal;
    const cs = getComputedStyle(M.el), v = (k) => cs.getPropertyValue(k).trim();
    M.pal = { light, mem: v('--br-mem'), doc: v('--br-doc'), ent: v('--br-ent'), text: v('--ai-text'), line: v('--br-line') };
    // Brilho pronto numa imagem: desenhar gradiente ponto a ponto seria lento.
    M.sprite = Object.fromEntries(['mem', 'doc', 'ent'].map((t) => {
      const c = document.createElement('canvas'); c.width = c.height = 64;
      const x = c.getContext('2d'), g = x.createRadialGradient(32, 32, 0, 32, 32, 32);
      g.addColorStop(0, M.pal[t]); g.addColorStop(0.22, M.pal[t]); g.addColorStop(0.3, `${M.pal[t]}${light ? '38' : '60'}`); g.addColorStop(1, `${M.pal[t]}00`);
      x.fillStyle = g; x.fillRect(0, 0, 64, 64);
      return [t, c];
    }));
    return M.pal;
  }

  function frame() {
    const M = B.map;
    if (!M) return;
    M.raf = requestAnimationFrame(frame);
    if (!M.nodes.length || !M.w || document.hidden) return;
    const hot = M.heat > 0.02, glowing = M.nodes.some((o) => o.glow > 0.02);
    if (hot) settleMap(M);
    if (M.spin && !M.drag && !M.sel && !M.hover) M.yaw += 0.0012;
    else if (!hot && !glowing && !M.dirty) return;
    M.dirty = false;
    draw(M);
  }

  function draw(M) {
    const x = M.cv.getContext('2d'), p = colors(M), { w, h: H, k } = M;
    x.setTransform(k, 0, 0, k, 0, 0); x.clearRect(0, 0, w, H);
    const cy = Math.cos(M.yaw), sy = Math.sin(M.yaw), cp = Math.cos(M.pitch), sp = Math.sin(M.pitch), F = M.span * 2.4, size = (Math.min(w, H) * 0.5 / M.span) * M.zoom, dot = Math.max(0.75, Math.min(3, Math.sqrt(size * 1.6)));
    const lit = M.sel || M.hover, near = lit ? new Set([lit, ...lit.near.map((q) => q[0])]) : null;
    const on = (o) => (near ? near.has(o) : M.find ? o.low.includes(M.find) : M.loose ? !o.near.length : true);
    for (const o of M.nodes) {
      const a = o.x * cy - o.z * sy, z = o.x * sy + o.z * cy, b = o.y * cp - z * sp, c = o.y * sp + z * cp, f = F / (F + c);
      o.sx = w / 2 + M.px + a * f * size; o.sy = H / 2 + M.py + b * f * size; o.f = f; o.on = on(o);
      if (o.glow > 0) o.glow *= 0.985;
    }
    // Ligações em três faixas de profundidade: três traços em vez de milhares.
    const bands = [new Path2D(), new Path2D(), new Path2D()], strong = new Path2D();
    for (const [a, b, wt] of M.links) {
      if (near ? (a === lit || b === lit) : a.glow > 0.1 && b.glow > 0.1) { strong.moveTo(a.sx, a.sy); strong.lineTo(b.sx, b.sy); continue; }
      const f = (a.f + b.f) / 2 * (0.7 + wt * 0.4), t = bands[f > 1.12 ? 2 : f > 0.92 ? 1 : 0];
      t.moveTo(a.sx, a.sy); t.lineTo(b.sx, b.sy);
    }
    const dim = near || M.find || M.loose ? 0.25 : 1;
    x.strokeStyle = p.line; x.lineWidth = 0.7;
    bands.forEach((t, i) => { x.globalAlpha = [0.18, 0.34, 0.6][i] * dim; x.stroke(t); });
    x.globalAlpha = 0.9; x.strokeStyle = p.mem; x.lineWidth = 1.2; x.stroke(strong);
    if (!p.light) x.globalCompositeOperation = 'lighter';
    for (const o of M.nodes) {
      const r = o.r * o.f * dot * (1 + o.glow * 1.6) * 3.4;
      x.globalAlpha = Math.max(0.05, Math.min(1, (o.f - 0.55) * 1.7)) * (o.on ? 1 : 0.12);
      x.drawImage(M.sprite[o.t], o.sx - r, o.sy - r, r * 2, r * 2);
    }
    x.globalCompositeOperation = 'source-over';
    x.textAlign = 'center'; x.fillStyle = p.text;
    const names = near ? [...near].slice(0, 40) : M.find || M.loose ? M.nodes.filter((o) => o.on).slice(0, 40) : M.tags;
    const taken = [];
    for (const o of names) {
      x.globalAlpha = near || M.find || M.loose ? 0.95 : Math.max(0, Math.min(0.85, (o.f - 0.86) * 3.2));
      if (x.globalAlpha < 0.05) continue;
      x.font = `${o === lit ? 600 : 500} ${Math.round(10.5 + Math.min(3, o.f * 1.5))}px "Segoe UI Variable Text", "Segoe UI", sans-serif`;
      const t = o.name.length > 34 ? `${o.name.slice(0, 33)}…` : o.name, half = x.measureText(t).width / 2 + 4, y = o.sy - o.r * o.f * dot - 5;
      // Nome que cairia em cima de outro espera a vez: girando ou aproximando, ele aparece.
      if (taken.some((q) => Math.abs(q[1] - y) < 14 && Math.abs(q[0] - o.sx) < q[2] + half)) continue;
      taken.push([o.sx, y, half]);
      x.fillText(t, o.sx, y);
    }
    x.globalAlpha = 1;
  }

  function wireMap(M) {
    const { cv, tip } = M;
    const at = (e) => {
      const r = cv.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top;
      let best = null, bd = 196;
      for (const o of M.nodes) { const q = (o.sx - x) ** 2 + (o.sy - y) ** 2; if (o.on && q < bd) { bd = q; best = o; } }
      return best;
    };
    cv.addEventListener('pointerdown', (e) => { M.drag = { x: e.clientX, y: e.clientY, moved: 0, pan: e.button === 2 || e.shiftKey }; cv.setPointerCapture(e.pointerId); });
    cv.addEventListener('contextmenu', (e) => e.preventDefault());
    cv.addEventListener('pointermove', (e) => {
      M.dirty = true;
      if (M.drag) {
        const dx = e.clientX - M.drag.x, dy = e.clientY - M.drag.y;
        M.drag.x = e.clientX; M.drag.y = e.clientY; M.drag.moved += Math.abs(dx) + Math.abs(dy);
        if (M.drag.pan) { M.px += dx; M.py += dy; } else { M.yaw -= dx * 0.006; M.pitch = Math.max(-1.5, Math.min(1.5, M.pitch - dy * 0.006)); }
        return;
      }
      const o = at(e);
      if (o !== M.hover) { M.hover = o; cv.style.cursor = o ? 'pointer' : ''; tip.textContent = o ? o.name : ''; tip.classList.toggle('on', !!o && !M.sel && o.name.length > 34); }
      if (o) { const r = cv.getBoundingClientRect(); tip.style.transform = `translate(${Math.min(e.clientX - r.left + 14, M.w - 270)}px, ${e.clientY - r.top + 14}px)`; }
    });
    cv.addEventListener('pointerup', (e) => { const g = M.drag; M.drag = null; if (g && g.moved < 5) { M.sel = at(e); tip.classList.remove('on'); fillSide(); M.dirty = true; } });
    cv.addEventListener('pointercancel', () => { M.drag = null; });
    cv.addEventListener('pointerleave', () => { M.hover = null; tip.classList.remove('on'); M.dirty = true; });
    cv.addEventListener('wheel', (e) => { e.preventDefault(); M.zoom = Math.max(0.35, Math.min(9, M.zoom * Math.exp(-e.deltaY * 0.0012))); M.dirty = true; }, { passive: false });
  }

  function fillSide() {
    const M = B.map;
    if (!M) return;
    const o = M.sel;
    M.side.classList.toggle('on', !!o);
    if (!o) return;
    const pick = (q) => { M.sel = q; fillSide(); M.dirty = true; };
    if (o.t !== 'ent' && !B.src[o.id]) aiSend('brainSource', { agentId: M.agentId, id: o.id });
    const cites = [...o.near].sort((a, b) => b[1] - a[1]).slice(0, 60);
    const src = o.t !== 'ent' && B.src[o.id];
    M.side.replaceChildren(
      h('small', null, o.t === 'mem' ? d.catLabel(o.cat) : o.t === 'doc' ? 'Documento' : `Citado em ${s(o.n, 'lugar', 'lugares')}`),
      h('b', null, o.name), src ? h('pre', null, src) : null,
      o.t === 'doc' ? UI.button('Abrir documento', { size: 'sm', icon: ICONS.arrowUpRight, onClick: () => { closeMap(); d.openDoc(o.id); } }) : null,
      h('small', null, cites.length ? `Ligado a ${s(o.near.length, 'ponto', 'pontos')}` : 'Ponto solto: ainda não se liga a nada'),
      h('div.br-near', null, ...cites.map(([q]) => h('button', { onclick: () => pick(q) }, h(`i.${q.t}`), h('span', null, q.name)))));
    M.side.scrollTop = 0;
  }

  /* ───────── eventos ───────── */

  function recv(ev, v) {
    switch (ev) {
      case 'brain': B.data = v; fillHead(); break;
      case 'brainInstall':
        B.inst = v.done ? null : v;
        if (v.done) { if (v.error) { Sound.play('error'); toast(v.error); } else { Sound.play('star'); toast('Busca por sentido ativada'); } }
        fillHead(); break;
      case 'brainHits': if (v.q === B.q || !B.hits) { B.hits = v; fillHits(); } break;
      case 'brainSource': B.src[v.id] = v.text; if (B.hits && B.slot?.isConnected) fillHits(); if (B.map?.sel?.id === v.id) fillSide(); break;
      case 'brainHistory': if (B.hist && B.host?.agentId === v.agentId) { B.hist = v.list; fillHead(); } break;
      case 'brainSleep': B.asleep = v.on; if (!v.on && v.report && B.host) toast(v.report[0]); fillHead(); break;
      case 'brainGraph': loadMap(v); break;
      case 'brainUsed':
        Object.assign(B.used, v.turns);
        for (const mid of Object.keys(v.turns)) {
          document.querySelectorAll(`.br-slot[data-br-mid="${CSS.escape(mid)}"]`).forEach((el) => fillChip(el, mid));
          // Com o mapa aberto, dá para ver o cérebro lembrando.
          if (B.map) { const ids = new Set(v.turns[mid].map((x) => x.id)); for (const o of B.map.nodes) if (ids.has(o.id)) { o.glow = 1; for (const [q] of o.near) q.glow = Math.max(q.glow, 0.5); } }
        }
        break;
      default: return false;
    }
    return true;
  }

  return { head, search, marks, chip, recv, openMap, close: () => { clearTimeout(B.timer); B.host = null; B.slot = null; B.hits = null; B.hist = null; B.set = false; B.open = ''; B.q = ''; B.key = ''; B.src = {}; } };
};

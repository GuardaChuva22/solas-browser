/* Abas: tela dividida, grupos e prévia ao passar o mouse. */

const isWebUrl = (u) => /^(https?|file|chrome-extension):/i.test(u || '');

/* ── tela dividida ──
 * ws.splits = [{ l, r, k }]: duas abas do mesmo espaço lado a lado; k é a fatia da esquerda.
 * Aparece quando uma das duas está na frente. O motor desenha as páginas; aqui ficam a divisória e as regras. */
const Split = {
  of(id) { const t = S.tabs[id]; return (t && wsOf(t)?.splits || []).find((s) => s.l === id || s.r === id) || null; },
  other(id) { const s = this.of(id); return s ? (s.l === id ? s.r : s.l) : null; },
  /** Par que pode ir para a tela agora com esta aba na frente. */
  live(t) {
    const s = t && this.of(t.id), o = s && S.tabs[s.l === t.id ? s.r : s.l];
    if (!o || !isWebUrl(t.url) || !isWebUrl(o.url) || rt(t).crashed || rt(o).crashed) return null;
    return { ...s, o };
  },
  can: (t) => !!t && isWebUrl(t.url) && !rt(t).managed && !t.aiPrivate,
  /** Põe `b` ao lado de `a` (à direita, ou à esquerda com `left`). */
  make(a, b, { left = false, k = 0.5 } = {}) {
    const ta = S.tabs[a], tb = S.tabs[b];
    if (!ta || !tb || a === b || ta.ws !== tb.ws || !this.can(ta) || !this.can(tb)) { toast('Só dá para dividir a tela entre duas páginas do mesmo espaço'); Sound.play('error'); return; }
    const ws = wsOf(ta);
    this.drop(a); this.drop(b);
    const [l, r] = left ? [b, a] : [a, b];
    ws.splits = [...(ws.splits || []), { l, r, k }];
    if (!!ta.pinned === !!tb.pinned) {
      // Vizinhas na faixa, e no mesmo grupo.
      if (ta.group) tb.group = ta.group; else delete tb.group;
      ws.tabs = ws.tabs.filter((x) => x !== b);
      ws.tabs.splice(ws.tabs.indexOf(a) + (left ? 0 : 1), 0, b);
    }
    Sound.play('whoosh');
    if (ws.id === S.activeWs && ws.active !== a && ws.active !== b) activate_(b); else { syncStage(); render(); }
    save('session');
  },
  drop(id) {
    const t = S.tabs[id], ws = t && wsOf(t);
    if (!ws?.splits?.length) return false;
    const n = ws.splits.length;
    ws.splits = ws.splits.filter((s) => s.l !== id && s.r !== id);
    return ws.splits.length !== n;
  },
  undo(id) { if (this.drop(id)) { Sound.play('shut'); syncStage(); render(); save('session'); } },
  swap(id) { const s = this.of(id); if (!s) return; [s.l, s.r, s.k] = [s.r, s.l, 1 - s.k]; const ws = wsOf(S.tabs[id]); const i = ws.tabs.indexOf(s.l), j = ws.tabs.indexOf(s.r); if (Math.abs(i - j) === 1) [ws.tabs[i], ws.tabs[j]] = [ws.tabs[j], ws.tabs[i]]; Sound.play('switch'); syncStage(); render(); save('session'); },
  /** Atalho: separa se já está dividida, senão pergunta com qual página dividir. */
  toggle() { const t = activeTab(); if (!t) return; if (this.of(t.id)) this.undo(t.id); else this.pick(t); },
  pick(t) {
    if (!this.can(t)) { toast('Abra uma página para dividir a tela'); return; }
    const ws = wsOf(t), list = h('div.sp-list', { role: 'listbox' });
    const choose = (id) => { Pop.hide({ instant: true }); this.make(t.id, id); activate_(id); };
    const open = (url) => { Pop.hide({ instant: true }); const n = newTab(url, { after: t.id, activate: false, silent: true }); this.make(t.id, n.id); activate_(n.id); };
    let acts = [], sel = 0;
    const paint = () => [...list.querySelectorAll('.sp-it')].forEach((x, i) => x.classList.toggle('sel', i === sel));
    const row = (fav, a, b, run) => { const i = acts.push(run) - 1; const el = h('div.sp-it', { role: 'option' }, fav, h('span.sp-n', null, a), h('span.sp-h', null, b)); el.addEventListener('click', run); el.addEventListener('mousemove', () => { if (sel !== i) { sel = i; paint(); } }); return el; };
    const draw = () => {
      const q = f.input.value.trim(), ql = q.toLowerCase();
      const hit = (x) => !ql || (x.t || '').toLowerCase().includes(ql) || x.u.toLowerCase().includes(ql);
      acts = []; sel = 0;
      const tabs = ws.mru.concat(ws.tabs).filter((x, i, all) => x !== t.id && all.indexOf(x) === i && S.tabs[x] && this.can(S.tabs[x])).map((id) => ({ id, t: S.tabs[id].title, u: S.tabs[id].url, f: S.tabs[id].fav })).filter(hit).slice(0, 8);
      const open_ = new Set(tabs.map((x) => x.u));
      const favs = bookmarks.filter((b) => !open_.has(b.u) && hit(b)).slice(0, ql ? 6 : 5);
      const out = [];
      if (q) out.push(row(h('span.sp-ic', null, svg(isSearchUrl(resolveInput(q)) ? I.search : ICONS.globe)), q, isSearchUrl(resolveInput(q)) ? 'Pesquisar' : 'Abrir', () => open(resolveInput(q))));
      if (tabs.length) out.push(h('div.hist-day', null, 'Abas abertas'), ...tabs.map((x) => row(favEl(x.f, x.u, x.t), x.t || hostOf(x.u), hostOf(x.u), () => choose(x.id))));
      if (favs.length) out.push(h('div.hist-day', null, 'Favoritos'), ...favs.map((x) => row(favEl(x.f, x.u, x.t), x.t || hostOf(x.u), hostOf(x.u), () => open(x.u))));
      if (!out.length) out.push(UI.empty('Digite um endereço ou uma pesquisa para abrir ao lado.'));
      list.replaceChildren(...out); paint();
    };
    const f = UI.field({ placeholder: 'Escolha uma aba ou digite um endereço', icon: I.search, autofocus: true, onInput: draw });
    f.input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') { e.preventDefault(); acts[sel]?.(); }
      if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && acts.length) { e.preventDefault(); sel = (sel + (e.key === 'ArrowDown' ? 1 : -1) + acts.length) % acts.length; paint(); list.querySelector('.sp-it.sel')?.scrollIntoView({ block: 'nearest' }); }
    });
    draw();
    sheet('Dividir a tela', [f, list], { width: 520 });
    setTimeout(() => f.input.focus(), 60);
  },
  menu(at) {
    const t = activeTab(), o = t && this.other(t.id); if (!o) return;
    menu([
      { label: 'Trocar os lados', icon: ICONS.arrowRightLeft, run: () => this.swap(t.id) },
      { label: 'Dividir ao meio', icon: ICONS.columns, run: () => this.ratio(0.5, true) },
      { label: 'Escolher outra página…', icon: I.search, run: () => { this.undo(t.id); this.pick(t); } },
      '-',
      { label: 'Separar as abas', icon: ICONS.square, run: () => this.undo(t.id) },
      { label: 'Fechar a outra página', icon: I.x, run: () => closeTabAnimated(o) },
    ], at);
  },
  ratio(k, done) {
    const t = activeTab(), s = t && this.of(t.id); if (!s) return;
    s.k = clamp(k, 0.15, 0.85);
    $('#stage').style.setProperty('--sk', s.k);
    if (!this.raf) this.raf = requestAnimationFrame(() => { this.raf = 0; send({ t: 'splitRatio', k: s.k }); });
    if (done) save('session');
  },
  /** Desenha (ou tira) a divisória conforme o par na tela. */
  frame(pair, t) {
    const st = $('#stage');
    body.classList.toggle('split', !!pair);
    if (!pair) { this.el?.remove(); this.el = null; return; }
    if (!this.el) {
      const bar = h('div.sp-bar', { role: 'separator', 'aria-orientation': 'vertical', 'aria-label': 'Divisória da tela. Arraste para mudar o tamanho; clique para ver as opções', tabindex: '0' });
      this.el = h('div.sp-frame', null, h('i.sp-ring.l'), h('i.sp-ring.r'), h('i.sp-mask'), bar);
      bar.addEventListener('pointerdown', (e) => {
        if (e.button !== 0) return;
        const r = st.getBoundingClientRect(), x0 = e.clientX; let moved = false;
        bar.setPointerCapture(e.pointerId); body.classList.add('sp-drag');
        const move = (ev) => {
          if (!moved && Math.abs(ev.clientX - x0) < 3) return;
          moved = true;
          let k = (ev.clientX - r.left - 4) / (r.width - 8);
          for (const snap of [1 / 3, 0.5, 2 / 3]) if (Math.abs(k - snap) < 0.012) k = snap;
          this.ratio(k);
        };
        const up = (ev) => { bar.removeEventListener('pointermove', move); bar.removeEventListener('pointerup', up); bar.removeEventListener('pointercancel', up); body.classList.remove('sp-drag'); if (moved) save('session'); else if (ev.type === 'pointerup') this.menu({ x: ev.clientX + 6, y: ev.clientY }); };
        bar.addEventListener('pointermove', move); bar.addEventListener('pointerup', up); bar.addEventListener('pointercancel', up);
      });
      bar.addEventListener('contextmenu', (e) => { e.preventDefault(); this.menu({ x: e.clientX, y: e.clientY }); });
      bar.addEventListener('keydown', (e) => {
        const d = { ArrowLeft: -0.02, ArrowRight: 0.02 }[e.key];
        if (d) { e.preventDefault(); this.ratio((this.of(activeTab().id)?.k || 0.5) + d, true); }
        if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); const r = bar.getBoundingClientRect(); this.menu({ x: r.right + 4, y: r.top + r.height / 2 }); }
      });
      st.append(this.el);
    }
    st.style.setProperty('--sk', pair.k);
    this.el.classList.toggle('on-r', pair.r === t.id);
  },
  /* Arrastar uma aba da faixa para a página: solta na metade esquerda ou direita. */
  drag(id, x, y) {
    const r = $('#stage').getBoundingClientRect();
    const t = S.tabs[id], ws = wsOf(t);
    const mate = [this.other(id), ...ws.mru].find((i) => i && i !== id && this.can(S.tabs[i]));
    const on = mate && this.can(t) && x > r.left && x < r.right && y > r.top + 12 && y < r.bottom;
    if (!on) { this.hint?.remove(); this.hint = null; return null; }
    const left = x < r.left + r.width / 2;
    if (!this.hint) { this.hint = h('div.sp-drop', null, h('div', null, svg(ICONS.columns), h('b'), h('span'))); $('#stage').append(this.hint); }
    this.hint.classList.toggle('left', left);
    this.hint.querySelector('b').textContent = left ? 'Soltar à esquerda' : 'Soltar à direita';
    this.hint.querySelector('span').textContent = `ao lado de ${S.tabs[mate].title || hostOf(S.tabs[mate].url)}`;
    return { mate, left };
  },
  dropAt(id, d) { this.hint?.remove(); this.hint = null; this.make(d.mate, id, { left: d.left }); },
};

/* ── grupos ── ws.groups = [{ id, name, color, shut }], tab.group = id. */
const GROUP_COLORS = { gray: 'Cinza', blue: 'Azul', red: 'Vermelho', yellow: 'Amarelo', green: 'Verde', pink: 'Rosa', purple: 'Roxo', cyan: 'Ciano', orange: 'Laranja' };
const Groups = {
  of(t) { return t?.group && wsOf(t)?.groups?.find((g) => g.id === t.group) || null; },
  tabs(ws, g) { return ws.tabs.filter((i) => S.tabs[i]?.group === g.id); },
  /** Mantém as abas de cada grupo juntas e tira grupos vazios e pares desfeitos. */
  tidy(ws) {
    if (ws.splits?.length) ws.splits = ws.splits.filter((s) => s.l !== s.r && ws.tabs.includes(s.l) && ws.tabs.includes(s.r));
    if (!ws.groups?.length) { for (const i of ws.tabs) if (S.tabs[i]?.group) delete S.tabs[i].group; return; }
    const known = new Set(ws.groups.map((g) => g.id));
    for (const i of ws.tabs) { const t = S.tabs[i]; if (t?.group && (t.pinned || !known.has(t.group))) delete t.group; }
    const used = new Set(ws.tabs.map((i) => S.tabs[i]?.group).filter(Boolean));
    if (used.size !== ws.groups.length) ws.groups = ws.groups.filter((g) => used.has(g.id));
    const out = [], seen = new Set();
    for (const i of ws.tabs) {
      const g = S.tabs[i]?.group;
      if (!g) out.push(i); else if (!seen.has(g)) { seen.add(g); out.push(...ws.tabs.filter((x) => S.tabs[x]?.group === g)); }
    }
    ws.tabs = out;
  },
  create(ids, { name = '', color, edit = true } = {}) {
    const ws = wsOf(S.tabs[ids[0]]);
    const used = new Set((ws.groups || []).map((g) => g.color));
    const g = { id: 'g' + Date.now().toString(36) + Math.random().toString(36).slice(2, 5), name, color: color || Object.keys(GROUP_COLORS).slice(1).find((c) => !used.has(c)) || 'blue', shut: false };
    ws.groups = [...(ws.groups || []), g];
    for (const i of ids) { const t = S.tabs[i]; if (t.pinned) t.pinned = false; t.group = g.id; }
    Sound.play('pop'); render(); save('session');
    if (edit) requestAnimationFrame(() => { const el = groupEls.get(g.id); if (el) this.menu(ws, g, el, true); });
    return g;
  },
  add(id, gid) { const t = S.tabs[id]; t.pinned = false; t.group = gid; const o = Split.other(id); if (o) S.tabs[o].group = gid; Sound.play('tick'); render(); save('session'); },
  remove(id) { const t = S.tabs[id], ws = wsOf(t), g = this.of(t); if (!g) return; delete t.group; const rest = this.tabs(ws, g); if (rest.length) { ws.tabs = ws.tabs.filter((x) => x !== id); ws.tabs.splice(ws.tabs.indexOf(rest[rest.length - 1]) + 1, 0, id); } Sound.play('tick'); render(); save('session'); },
  toggle(g) { g.shut = !g.shut; Sound.play('toggle'); render(); save('session'); },
  /** Um grupo por site com duas abas ou mais. */
  bySite() {
    const ws = curWs(), sites = new Map();
    for (const i of ws.tabs) { const t = S.tabs[i]; if (!t.pinned && !t.group && /^https?:/.test(t.url)) { const k = hostOf(t.url).split('.').slice(-2 - (/\.(com|org|net|gov|edu)\.[a-z]{2}$/.test(hostOf(t.url)) ? 1 : 0)).join('.'); sites.set(k, [...(sites.get(k) || []), i]); } }
    const many = [...sites].filter(([, l]) => l.length > 1);
    if (!many.length) { toast('Não há duas abas do mesmo site fora de grupos'); return; }
    for (const [k, l] of many) this.create(l, { name: k.split('.')[0].replace(/^./, (c) => c.toUpperCase()), edit: false });
    toast(many.length === 1 ? '1 grupo criado' : `${many.length} grupos criados`);
  },
  menu(ws, g, at, fresh = false) {
    const name = UI.field({ value: g.name, placeholder: 'Nome do grupo', onInput: (v) => { g.name = (typeof v === 'string' ? v : name.input.value).slice(0, 40); renderTabs(); save('session'); }, onEnter: () => Pop.hide() });
    const dots = h('div.tg-colors', { role: 'radiogroup', 'aria-label': 'Cor do grupo' });
    const paint = () => dots.replaceChildren(...Object.entries(GROUP_COLORS).map(([c, label]) => {
      const b = h('button.tg-dot', { type: 'button', role: 'radio', 'aria-checked': String(g.color === c), 'aria-label': label, dataset: { gc: c } });
      b.addEventListener('click', () => { g.color = c; Sound.play('tick'); paint(); renderTabs(); save('session'); });
      return b;
    }));
    paint();
    const head = h('div.tg-edit', null, name, dots);
    menu([
      { el: head }, '-',
      { label: 'Nova aba no grupo', icon: I.plus, run: () => { const l = this.tabs(ws, g); newTab('', { after: l[l.length - 1], ws: ws.id }); openOmni(''); } },
      { label: g.shut ? 'Abrir o grupo' : 'Recolher o grupo', icon: ICONS.chevronDown, run: () => this.toggle(g) },
      S.ws.length > 1 && { label: 'Mover para outro espaço…', icon: I.move, run: () => menu(S.ws.filter((w) => w.id !== ws.id).map((w) => ({ label: `${w.icon}  ${w.name}`, run: () => this.move(ws, g, w) })), at) },
      { label: 'Desfazer o grupo', icon: ICONS.undo, run: () => { for (const i of this.tabs(ws, g)) delete S.tabs[i].group; render(); save('session'); } },
      { label: 'Fechar o grupo', icon: I.trash, danger: true, run: () => { for (const i of this.tabs(ws, g)) closeTab(i, { sound: false }); Sound.play('close'); toast('Grupo fechado. Ctrl+Shift+T reabre as abas'); } },
    ], at);
    if (fresh) setTimeout(() => { name.input.focus(); name.input.select(); }, 60);
  },
  move(from, g, to) {
    const ids = this.tabs(from, g);
    to.groups = [...(to.groups || []), { ...g }];
    for (const i of ids) { moveTabToWs(i, to.id, { quiet: true }); S.tabs[i].group = g.id; }
    toast(`Grupo movido para ${to.icon} ${to.name}`);
    render(); save('session');
  },
  /** Depois de arrastar: decide pelo lugar onde a aba caiu. */
  settle(id, el) {
    const t = S.tabs[id]; if (t.pinned) return;
    const near = (n, step) => { while (n && !(n.dataset?.id && S.tabs[n.dataset.id]) || n?.classList.contains('leaving')) n = n[step]; return n && S.tabs[n.dataset.id]; };
    const p = near(el.previousSibling, 'previousSibling'), n = near(el.nextSibling, 'nextSibling');
    const head = el.previousElementSibling?.classList.contains('tgrp') ? el.previousElementSibling : null;
    let g = null;
    if (p?.group && p.group === n?.group) g = p.group;
    else if (t.group && (p?.group === t.group || n?.group === t.group)) g = t.group;
    else if (head && n?.group) {
      // Logo depois do rótulo: entra se passou do meio dele.
      const v = settings.orientation === 'side', a = head.getBoundingClientRect(), b = el.getBoundingClientRect();
      g = (v ? b.top + b.height / 2 > a.top + a.height / 2 : b.left + b.width / 2 > a.left + a.width / 2) ? n.group : null;
    } else if (t.group && this.tabs(wsOf(t), { id: t.group }).length === 1) g = t.group;
    if (g) t.group = g; else delete t.group;
    const s = Split.of(id);
    if (s) { const o = S.tabs[Split.other(id)]; if (g) o.group = g; else delete o.group; }
  },
};
const groupEls = new Map();
function groupEl(ws, g, vertical) {
  let el = groupEls.get(g.id);
  if (!el) {
    el = h('button.tgrp', { type: 'button' }, h('i'), h('span'), h('em'));
    el.addEventListener('click', () => { const w = curWs(), x = w.groups?.find((y) => y.id === g.id); if (x) Groups.toggle(x); });
    el.addEventListener('contextmenu', (e) => { e.preventDefault(); const w = curWs(), x = w.groups?.find((y) => y.id === g.id); if (x) Groups.menu(w, x, el); });
    groupEls.set(g.id, el);
  }
  const n = Groups.tabs(ws, g).length;
  el.classList.toggle('v', vertical);
  el.classList.toggle('shut', !!g.shut);
  el.classList.toggle('noname', !g.name);
  el.dataset.gc = g.color;
  el.querySelector('span').textContent = g.name;
  el.querySelector('em').textContent = g.shut ? n : '';
  el.setAttribute('aria-expanded', String(!g.shut));
  el.setAttribute('aria-label', `Grupo ${g.name || GROUP_COLORS[g.color]}, ${n} ${n === 1 ? 'aba' : 'abas'}. Botão direito abre as opções`);
  return el;
}

/* ── prévia ao passar o mouse ── */
const Thumbs = {
  map: new Map(), asked: new Map(),
  /** Foto da aba que está na tela; no máximo uma a cada 4 s por aba. */
  grab(t) {
    if (!settings.tabCards || !t || t.aiPrivate || !isWebUrl(t.url) || rt(t).loading || rt(t).crashed || Pop.cur || body.classList.contains('unfocused')) return;
    const at = this.asked.get(t.id) || 0;
    if (Date.now() - at < 4000) return;
    this.asked.set(t.id, Date.now());
    send({ t: 'thumb', id: t.id });
  },
  async put(id, b64) {
    const t = S.tabs[id]; if (!t) return;
    const url = t.url;
    try {
      const img = await createImageBitmap(await (await fetch('data:image/jpeg;base64,' + b64)).blob(), { resizeWidth: 560, resizeQuality: 'high' });
      const c = new OffscreenCanvas(img.width, Math.min(img.height, Math.round(img.width * 0.62)));
      c.getContext('2d').drawImage(img, 0, 0); img.close();
      const blob = await c.convertToBlob({ type: 'image/jpeg', quality: 0.82 });
      if (!S.tabs[id] || S.tabs[id].url !== url) return;
      this.forget(id);
      this.map.set(id, { src: URL.createObjectURL(blob), url });
      while (this.map.size > 80) this.forget(this.map.keys().next().value);
      if (TabCard.id === id) TabCard.fill(S.tabs[id]);
    } catch { /* sem foto: o cartão mostra só o texto */ }
  },
  get(t) { const x = this.map.get(t.id); return x && x.url === t.url ? x.src : null; },
  forget(id) { const x = this.map.get(id); if (x) { URL.revokeObjectURL(x.src); this.map.delete(id); } },
};
const TabCard = {
  id: null, el: null, timer: 0, warm: 0,
  over(el, vertical) {
    const t = S.tabs[el.dataset.id]; if (!t) return;
    if (!settings.tabCards) { if (t.pinned || (vertical && settings.vcollapsed) || el.querySelector('.t-title').scrollWidth > el.querySelector('.t-title').clientWidth) Tip.show(el, t.title || 'Nova aba', vertical ? 'side' : 'below'); return; }
    clearTimeout(this.timer);
    Thumbs.grab(activeTab());
    this.timer = setTimeout(() => this.show(el, t, vertical), this.el || Date.now() - this.warm < 350 ? 30 : 480);
  },
  show(el, t, vertical) {
    if (!el.isConnected || !S.tabs[t.id] || Pop.cur || $('#omni.editing, .tab.dragging, .vtab.dragging')) return;
    if (!this.el) { this.el = h('div.tab-card.glass', { 'aria-hidden': 'true' }); $('#layers').append(this.el); }
    this.id = t.id;
    this.fill(t);
    const r = el.getBoundingClientRect(), w = 264;
    const c = this.el.getBoundingClientRect();
    this.el.style.left = (vertical ? r.right + 8 : clamp(r.left, 8, innerWidth - w - 8)) + 'px';
    this.el.style.top = (vertical ? clamp(r.top, 8, innerHeight - c.height - 8) : r.bottom + 8) + 'px';
    requestAnimationFrame(() => this.el?.classList.add('in'));
    BlurSync.kick(240);
  },
  fill(t) {
    if (!this.el) return;
    const r = rt(t), src = Thumbs.get(t), g = Groups.of(t), mate = Split.other(t.id);
    const tags = [r.zz && 'Dormindo', r.muted ? 'Sem som' : r.audio && 'Tocando som', g?.name && `Grupo ${g.name}`, mate && 'Tela dividida', r.managed && 'IA no controle'].filter(Boolean);
    this.el.replaceChildren(...[src && h('img.tc-img', { src, alt: '' }), h('div.tc-t', null, t.url ? t.title || hostOf(t.url) : 'Nova aba'), t.url && h('div.tc-h', null, isInternalUrl(t.url) ? 'Página do Solas' : hostOf(t.url)), tags.length ? h('div.tc-g', null, tags.join(' · ')) : null].filter(Boolean));
  },
  hide() {
    Tip.hide(); clearTimeout(this.timer);
    if (!this.el) return;
    const el = this.el; this.el = null; this.id = null; this.warm = Date.now();
    el.classList.remove('in'); setTimeout(() => { el.remove(); BlurSync.kick(60); }, 130);
  },
};

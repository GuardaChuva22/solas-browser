'use strict';
/* ═══════════════════════════ Solas — Downloads: página ═══════════════════════════
 * solas://downloads: categorias, lista ou grade, detalhes, prévia, torrents e ajustes.
 * Os dados e as ordens vêm de DownloadsUI.core.
 */

const DlPage = (() => {
  const D = DownloadsUI.core;
  const { txt, fmtSize, fmtSpeed, fmtTime, fmtPct, act, tor } = D;
  const st = {
    cat: 'all', q: '', sort: 'recent', view: 'list',
    sel: new Set(), anchor: null, tab: 'geral',
  };
  let R = null; // peças vivas da página
  const rows = new Map(); // id → linha/cartão

  const CATS = [
    ['all', 'Tudo', 'download', () => true],
    ['open', 'Em andamento', 'zap', D.isOpen],
    ['torrent', 'Torrents', 'magnet', D.isTor],
    null,
    ['videos', 'Vídeos', 'film'], ['images', 'Imagens', 'image'], ['audio', 'Músicas', 'music'], ['docs', 'Documentos', 'fileText'],
    ['archives', 'Compactados', 'archive'], ['programs', 'Programas', 'box'], ['other', 'Outros', 'layers'],
  ].map((c) => c && { id: c[0], n: c[1], icon: c[2], test: c[3] || ((it) => D.category(it) === c[0]) });
  const SORTS = [['recent', 'Mais recentes'], ['name', 'Nome'], ['size', 'Tamanho'], ['type', 'Tipo']];

  const fold = (s) => String(s || '').normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const stamp = (it) => it.doneAt || it.ts || 0;
  const plural = (n, a, b) => `${n} ${n === 1 ? a : b}`;

  function visible() {
    const cat = CATS.find((c) => c?.id === st.cat), q = fold(st.q).split(/\s+/).filter(Boolean);
    const list = D.all().filter((it) => cat.test(it) && (!q.length || q.every((w) => fold(`${it.name} ${D.hostLabel(it.url)}`).includes(w))));
    const by = {
      recent: (a, b) => D.isOpen(b) - D.isOpen(a) || stamp(b) - stamp(a),
      name: (a, b) => a.name.localeCompare(b.name, 'pt-BR', { numeric: true }),
      size: (a, b) => (b.total || b.received) - (a.total || a.received),
      type: (a, b) => D.extOf(a.name).localeCompare(D.extOf(b.name)) || stamp(b) - stamp(a),
    };
    return list.sort(by[st.sort] || by.recent);
  }
  function section(it) {
    if (st.sort !== 'recent') return '';
    if (D.isOpen(it)) return 'Em andamento';
    const d = new Date(stamp(it) || Date.now()), now = new Date(), y = new Date(now);
    y.setDate(now.getDate() - 1);
    if (d.toDateString() === now.toDateString()) return 'Hoje';
    if (d.toDateString() === y.toDateString()) return 'Ontem';
    return d.toLocaleDateString('pt-BR', { day: 'numeric', month: 'long', year: d.getFullYear() === now.getFullYear() ? undefined : 'numeric' });
  }

  /* ───────── moldura ───────── */

  /** Botão só com ícone dentro de um segmentado. */
  const face = (icon, label) => h('span.dlp-face', { title: label, role: 'img', 'aria-label': label }, svg(icon));

  function build(root) {
    const search = UI.field({ placeholder: 'Buscar por nome ou site', icon: ICONS.search, onInput: (v) => { st.q = v; draw(true); } });
    const nav = h('nav.dlp-nav', { 'aria-label': 'Categorias' });
    const list = h('div.dlp-list', { role: 'listbox', 'aria-multiselectable': 'true', 'aria-label': 'Downloads', tabindex: '0' });
    const main = h('div.dlp-main', null,
      h('div.dlp-top', null, search,
        UI.select(SORTS, st.sort, (v) => { st.sort = v; settings.dlSort = v; save('settings'); draw(true); }, { width: 158, label: 'Ordenar' }),
        UI.seg([['list', face(ICONS.list, 'Lista')], ['grid', face(ICONS.layoutGrid, 'Grade')]], st.view, (v) => { st.view = v; settings.dlView = v; save('settings'); rows.clear(); draw(true); }),
        UI.button('Adicionar', { variant: 'primary', icon: ICONS.plus, onClick: () => addSheet() })));
    const live = liveStrip();
    const bulk = h('div.glass.dlp-bulk', { role: 'toolbar', 'aria-label': 'Itens selecionados', hidden: true });
    const scroll = h('div.dlp-scroll', null, live.el, list);
    main.append(scroll, bulk);
    const foot = h('div.dlp-foot');
    const side = h('aside.dlp-side', null, h('div.dlp-title', null, 'Downloads'), nav, foot);
    const det = h('aside.dlp-det', { 'aria-label': 'Detalhes', hidden: true });
    const drop = h('div.dlp-drop', { 'aria-hidden': 'true' }, h('div', null, svg(ICONS.magnet), h('b', null, 'Solte para baixar'), h('span', null, 'Arquivo .torrent, link ou magnet')));
    root.replaceChildren(h('div.dlp', null, side, main, det, drop));
    R = { root, nav, list, scroll, live, bulk, foot, det, search, navs: new Map() };

    for (const c of CATS) {
      if (!c) { nav.append(h('div.dlp-sep')); continue; }
      const n = h('span.dlp-n');
      const b = h('button', { type: 'button', onclick: () => { Sound.play('click'); st.cat = c.id; clearSel(); draw(true); scroll.scrollTop = 0; } }, svg(ICONS[c.icon] || ICONS.download), h('span', null, c.n), n);
      R.navs.set(c.id, { b, n });
      nav.append(b);
    }

    scroll.addEventListener('mousedown', (e) => { if (!e.target.closest('.dlx, button, input, .dlp-live')) { clearSel(); draw(true); list.focus({ preventScroll: true }); } });
    root.addEventListener('dragover', (e) => {
      const t = [...(e.dataTransfer?.types || [])];
      if (D.dragging() || !t.some((x) => x === 'Files' || x === 'text/uri-list' || x === 'text/plain')) return;
      e.preventDefault(); e.dataTransfer.dropEffect = 'copy'; root.classList.add('drop');
    });
    root.addEventListener('dragleave', (e) => { if (!root.contains(e.relatedTarget)) root.classList.remove('drop'); });
    root.addEventListener('drop', (e) => {
      root.classList.remove('drop');
      if (D.dragging()) return;
      e.preventDefault();
      const files = [...e.dataTransfer.files];
      if (files.length) {
        const ok = files.filter((f) => /\.torrent$/i.test(f.name));
        if (ok.length) ok.forEach(D.addFile); else toast('Aqui só entram arquivos .torrent, links e magnets');
        return;
      }
      const text = e.dataTransfer.getData('text/uri-list') || e.dataTransfer.getData('text/plain');
      if (!takeLinks(text)) toast('Isto não é um link para baixar');
    });
  }

  /** Um ou vários links colados de uma vez. Devolve quantos entraram. */
  function takeLinks(text) {
    const l = [...new Set(String(text || '').split(/[\r\n]+|\s+(?=https?:|magnet:)/i).map((s) => s.trim()).filter((s) => s && !s.startsWith('#')))].slice(0, 50);
    return l.filter((s) => D.add(s)).length;
  }

  /* ───────── faixa ao vivo: velocidade do último minuto ───────── */

  function liveStrip() {
    const speed = h('b.dlp-speed'), sub = h('span.dlp-speed-sub'), up = h('span.dlp-up');
    const NS = 'http://www.w3.org/2000/svg', mk = (t, a) => { const e = document.createElementNS(NS, t); for (const k in a) e.setAttribute(k, a[k]); return e; };
    const chart = mk('svg', { viewBox: '0 0 300 56', preserveAspectRatio: 'none', role: 'img' });
    const area = mk('path', { class: 'a' }), line = mk('path', { class: 'l' });
    chart.append(area, line);
    const cross = h('i.dlp-cross', { hidden: true }), tip = h('span.dlp-tip', { hidden: true });
    const box = h('div.dlp-chart', null, chart, cross, tip);
    let at = null;
    const hover = () => {
      const n = D.hist.length;
      cross.hidden = tip.hidden = at == null || !n;
      if (cross.hidden) return;
      const w = box.clientWidth, ago = Math.round((1 - at / w) * 59), v = D.hist[n - 1 - ago];
      cross.style.left = tip.style.left = `${at}px`;
      tip.classList.toggle('left', at > w - 120);
      tip.textContent = v == null ? '' : `${fmtSpeed(v) || '0 KB/s'} ${ago ? `· há ${ago} s` : '· agora'}`;
      tip.hidden = v == null;
    };
    box.addEventListener('pointermove', (e) => { at = e.clientX - box.getBoundingClientRect().left; hover(); });
    box.addEventListener('pointerleave', () => { at = null; hover(); });
    const btn = h('div.dlp-live-act');
    const el = h('div.dlp-live', null, h('div.dlp-live-t', null, speed, sub), box, h('div.dlp-live-r', null, up, btn));
    let mode = '';
    return {
      el,
      upd() {
        const open = D.all().filter(D.isOpen), run = open.filter((x) => D.phase(x) === 'run'), s = D.totalSpeed();
        el.hidden = !open.length;
        if (el.hidden) return;
        txt(speed, fmtSpeed(s) || '0 KB/s');
        const left = open.reduce((n, x) => n + Math.max(0, x.total - x.received), 0);
        const eta = s > 1024 ? fmtTime(left / s) : '';
        txt(sub, [run.length && `${run.length} baixando`, open.length > run.length && `${open.length - run.length} em espera`, eta && `faltam ${eta}`].filter(Boolean).join(' · '));
        txt(up, D.net.up >= 1024 ? `↑ ${fmtSpeed(D.net.up)}` : '');
        up.hidden = D.net.up < 1024;
        const h0 = D.hist, max = Math.max(1, ...h0), n = h0.length, X = (i) => 300 - (n - 1 - i) * (300 / 59), Y = (v) => 54 - (v / max) * 48;
        if (n > 1) {
          const d = h0.map((v, i) => `${i ? 'L' : 'M'}${X(i).toFixed(1)} ${Y(v).toFixed(1)}`).join('');
          line.setAttribute('d', d); area.setAttribute('d', `${d}L300 56L${X(0).toFixed(1)} 56Z`);
        } else { line.setAttribute('d', ''); area.setAttribute('d', ''); }
        chart.setAttribute('aria-label', `Velocidade no último minuto. Agora ${fmtSpeed(s) || '0 KB/s'}, pico de ${fmtSpeed(max) || '0 KB/s'}.`);
        hover();
        const m = run.length ? 'pause' : open.length ? 'play' : '';
        if (m !== mode) {
          mode = m;
          btn.replaceChildren(...(m ? [UI.button(m === 'pause' ? 'Pausar tudo' : 'Retomar tudo', { size: 'sm', icon: ICONS[m], onClick: () => { const l = D.all().filter(D.isOpen); m === 'pause' ? act.pause(l) : act.resume(l); } })] : []));
        }
      },
    };
  }

  /* ───────── lista e grade ───────── */

  function card(it) {
    const th = D.thumb(it, 384), name = h('div.dl-name'), sub = h('div.dl-sub'), fill = h('i'), bar = h('div.dl-bar', null, fill);
    const el = h('div.dl-card', { dataset: { id: it.id } }, h('div.dl-card-th', null, th, bar), name, sub);
    const upd = (x) => {
      const p = D.phase(x), v = D.pct(x);
      txt(name, x.name); txt(sub, D.status(x, true));
      el.dataset.p = p; el.dataset.s = x.state; el.classList.toggle('missing', D.missing(x)); el.title = x.path || x.name;
      bar.hidden = !D.isOpen(x); bar.classList.toggle('indet', v == null && p === 'run');
      fill.style.width = v == null ? '' : `${v}%`;
      D.paint(th, x, 384);
    };
    upd(it);
    return { id: it.id, el, upd };
  }

  function make(it) {
    const x = st.view === 'grid' ? card(it) : D.row(it, { cls: '.lg' });
    const id = it.id;
    x.el.classList.add('dlx');
    x.el.setAttribute('role', 'option');
    x.el.addEventListener('mousedown', (e) => {
      if (e.button || e.target.closest('button')) return;
      // Já selecionado: espera o soltar, senão arrastar vários viraria arrastar um.
      if (!st.sel.has(id) || e.ctrlKey || e.shiftKey) pick(id, e);
      else x.el._late = true;
    });
    x.el.addEventListener('click', (e) => { if (x.el._late && !e.target.closest('button')) { x.el._late = false; pick(id, e); } });
    x.el.addEventListener('dblclick', (e) => { if (!e.target.closest('button')) openIt(D.find(id)); });
    x.el.addEventListener('contextmenu', (e) => { e.preventDefault(); if (!st.sel.has(id)) pick(id, {}); itemMenu(chosen(), { x: e.clientX, y: e.clientY }); });
    D.draggable(x.el, () => { x.el._late = false; if (!st.sel.has(id)) pick(id, {}); return chosen().filter(D.ready).map((y) => y.path); });
    return x;
  }

  function openIt(it) {
    if (!it) return;
    if (D.ready(it)) act.open(it);
    else if (D.phase(it) === 'pause' || D.phase(it) === 'fail') act.resume([it]);
    else if (D.isTor(it)) { st.tab = 'arquivos'; draw(true); }
  }

  let order = []; // ids na ordem da tela
  function pick(id, e) {
    if (e.shiftKey && st.anchor && order.includes(st.anchor)) {
      const [a, b] = [order.indexOf(st.anchor), order.indexOf(id)].sort((x, y) => x - y);
      if (!e.ctrlKey) st.sel.clear();
      order.slice(a, b + 1).forEach((x) => st.sel.add(x));
    } else if (e.ctrlKey) {
      st.sel.has(id) ? st.sel.delete(id) : st.sel.add(id);
      st.anchor = id;
    } else { st.sel.clear(); st.sel.add(id); st.anchor = id; }
    marks();
  }
  function clearSel() { st.sel.clear(); st.anchor = null; }
  const chosen = () => order.filter((id) => st.sel.has(id)).map(D.find).filter(Boolean);
  function marks() {
    for (const [id, r] of rows) { const on = st.sel.has(id); r.el.classList.toggle('sel', on); r.el.setAttribute('aria-selected', String(on)); }
    drawBulk(); drawDetail();
  }

  function draw(full) {
    if (!R || !body.classList.contains('downloads-view')) return;
    R.live.upd();
    drawFoot();
    if (!full) {
      for (const [id, r] of rows) { const it = D.find(id); it && D.isOpen(it) && r.upd(it); }
      updDetail();
      return;
    }
    for (const [id, { b, n }] of R.navs) {
      const c = CATS.find((x) => x?.id === id), k = D.all().filter(c.test).length;
      b.classList.toggle('on', st.cat === id); b.setAttribute('aria-current', String(st.cat === id));
      txt(n, k ? String(k) : '');
    }
    const list = visible(), kids = [];
    let last = null;
    order = list.map((x) => x.id);
    for (const id of [...st.sel]) if (!order.includes(id)) st.sel.delete(id);
    for (const it of list) {
      const s = section(it);
      if (s !== last) { last = s; if (s) kids.push(h('div.dlp-day', { role: 'presentation' }, s)); }
      let r = rows.get(it.id);
      if (!r) { r = make(it); rows.set(it.id, r); } else r.upd(it);
      kids.push(r.el);
    }
    const now = new Set(order);
    for (const id of [...rows.keys()]) if (!now.has(id)) rows.delete(id);
    R.list.classList.toggle('grid', st.view === 'grid');
    R.list.replaceChildren(...(kids.length ? kids : [emptyState()]));
    marks();
  }

  function emptyState() {
    const any = D.all().length;
    if (any) return h('div.dlp-empty', null, svg(ICONS.search), h('h3', null, st.q ? 'Nada com esse nome' : 'Nada por aqui'), h('p', null, st.q ? 'Tente outra palavra ou outra categoria.' : st.cat === 'open' ? 'Nada baixando agora.' : 'Esta categoria ainda está vazia.'));
    return h('div.dlp-empty', null, svg(ICONS.download), h('h3', null, 'Tudo o que você baixar aparece aqui'),
      h('p', null, 'Arraste um .torrent para cá, cole um link ou um magnet. Depois de pronto, dá para arrastar o arquivo direto para um site.'),
      UI.button('Adicionar link ou torrent', { variant: 'primary', icon: ICONS.plus, onClick: () => addSheet() }));
  }

  function drawFoot() {
    const lim = D.net.cfg, sig = [D.info.free, D.net.alt, lim?.altOn, D.net.nodes > 0].join();
    if (R.footSig === sig) return;
    R.footSig = sig;
    const slow = UI.toggle(!!lim?.altOn, (v) => tor('cfg', { cfg: { altOn: v } }), { label: 'Modo econômico' });
    R.foot.replaceChildren(...[
      !BOOT.incognito && h('div.dlp-slow', { title: 'Segura a velocidade dos torrents para sobrar internet. Os valores ficam nos ajustes.' }, svg(ICONS.gauge), h('span', null, 'Modo econômico'), slow),
      h('button.dlp-disk', { type: 'button', title: 'Abrir a pasta', onclick: () => { Sound.play('click'); send({ t: 'dlFolder' }); } }, svg(ICONS.hardDrive), h('span', null, D.info.free != null ? `${fmtSize(D.info.free)} livres` : 'Abrir a pasta')),
      h('button.dlp-disk', { type: 'button', onclick: () => { Sound.play('click'); settingsSheet(); } }, svg(ICONS.settings), h('span', null, 'Ajustes')),
      h('button.dlp-disk', { type: 'button', onclick: () => { Sound.play('click'); act.clear(); } }, svg(ICONS.eraser || ICONS.trash), h('span', null, 'Limpar concluídos')),
    ].filter(Boolean));
  }

  function drawBulk() {
    const l = chosen();
    R.bulk.hidden = l.length < 2;
    if (R.bulk.hidden) return;
    const size = l.reduce((n, x) => n + Math.max(x.total, x.received), 0), done = l.filter(D.ready);
    R.bulk.replaceChildren(...[
      h('b', null, `${l.length} selecionados`), h('span', null, fmtSize(size)),
      l.some((x) => D.phase(x) === 'run') && UI.button('Pausar', { size: 'sm', icon: ICONS.pause, onClick: () => act.pause(l) }),
      l.some((x) => ['pause', 'fail'].includes(D.phase(x))) && UI.button('Retomar', { size: 'sm', icon: ICONS.play, onClick: () => act.resume(l) }),
      done.length && UI.button('Copiar arquivos', { size: 'sm', icon: ICONS.copy, onClick: () => act.copyFiles(done) }),
      UI.button('Tirar da lista', { size: 'sm', icon: ICONS.x, onClick: () => act.forget(l) }),
      done.length && UI.button('Lixeira', { size: 'sm', variant: 'danger', icon: ICONS.trash, onClick: () => act.trash(l) }),
    ].filter(Boolean));
  }

  /* ───────── detalhes ───────── */

  let detId = null, detUpd = null, detSig = '', detTimer = 0;
  function drawDetail() {
    const l = chosen(), it = l.length === 1 ? l[0] : null;
    R.det.hidden = !it;
    clearInterval(detTimer);
    if (!it) { detId = null; detUpd = null; return; }
    if (D.isTor(it) && it.state !== 'meta') {
      const ask = () => { if (body.classList.contains('downloads-view') && document.visibilityState === 'visible') tor('detail', { id: it.id }); };
      if (detId !== it.id) ask();
      detTimer = setInterval(ask, 1600);
    }
    const sig = [it.id, it.state, st.tab, !!it.det, it.name, it.path, it.total, D.missing(it), it.hash, it.keep].join('|');
    if (sig === detSig && detId === it.id) { updDetail(); return; }
    detSig = sig; detId = it.id;
    detUpd = [];
    const th = D.thumb(it, 512), status = h('div.dld-st');
    detUpd.push((x) => { txt(status, D.status(x)); D.paint(th, x, 512); });
    const can = D.ready(it), p = D.phase(it);
    const head = h('div.dld-th', { title: can ? 'Ver (Espaço)' : null, onclick: () => can && quick(it.id) }, th);
    if (can) D.draggable(head, () => [it.path]);
    const acts = h('div.dld-acts', null, ...[
      can && UI.button('Abrir', { variant: 'primary', icon: ICONS.externalLink, onClick: () => act.open(it) }),
      p === 'run' || p === 'wait' ? UI.button('Pausar', { icon: ICONS.pause, onClick: () => act.pause([it]) }) : null,
      p === 'pause' || p === 'fail' ? UI.button('Retomar', { variant: 'primary', icon: ICONS.play, onClick: () => act.resume([it]) }) : null,
      (can || D.isTor(it)) && UI.button('Pasta', { icon: ICONS.folder, onClick: () => act.reveal(it) }),
      UI.iconButton(ICONS.ellipsis, { label: 'Mais', size: '', onClick: (e) => itemMenu([it], e.currentTarget) }),
    ].filter(Boolean));
    const close = UI.iconButton(ICONS.x, { label: 'Fechar detalhes', onClick: () => { clearSel(); draw(true); } });
    close.classList.add('dld-x');
    R.det.replaceChildren(close, head, h('div.dld-name', null, it.name), status, acts, D.isTor(it) ? torrentBody(it) : fileBody(it));
    updDetail();
  }
  function updDetail() { const it = detId && D.find(detId); if (it && detUpd) detUpd.forEach((f) => f(it)); }

  const field = (k, v) => h('div.dld-f', null, h('span', null, k), typeof v === 'string' ? h('b', { title: v }, v) : v);
  const link = (label, fn) => h('button.dld-link', { type: 'button', onclick: () => { Sound.play('click'); fn(); } }, label);
  const folderOf = (p) => String(p || '').replace(/[\\/][^\\/]*$/, '');

  function fileBody(it) {
    const host = D.hostLabel(it.url), conns = h('span'), segs = h('div.dld-segs', { 'aria-hidden': 'true' });
    const accel = h('div.dld-box', null, h('div.dld-box-h', null, svg(ICONS.zap), h('b', null, 'Acelerado'), conns), segs);
    detUpd.push((x) => {
      accel.hidden = !(x.segs?.length && D.isOpen(x));
      if (accel.hidden) return;
      txt(conns, x.conns ? plural(x.conns, 'conexão', 'conexões') : '');
      const s = x.segs.slice().sort((a, b) => a[0] - b[0]);
      while (segs.children.length < s.length) segs.append(h('i', null, h('u')));
      while (segs.children.length > s.length) segs.lastChild.remove();
      s.forEach(([a, p, z], i) => { const el = segs.children[i]; el.style.flexGrow = z - a; el.firstChild.style.width = `${((p - a) / Math.max(1, z - a)) * 100}%`; });
    });
    const hash = h('span.dld-hash');
    const showHash = () => {
      if (it.hash) hash.replaceChildren(h('code', { title: it.hash }, it.hash), UI.iconButton(ICONS.copy, { label: 'Copiar', onClick: () => { navigator.clipboard?.writeText(it.hash); toast('SHA-256 copiado'); } }));
      else hash.replaceChildren(link(it.hashing || 'Calcular', () => { it.hashing = 'Calculando…'; showHash(); send({ t: 'dlHash', id: it.id, path: it.path }); }));
    };
    showHash(); it._showHash = showHash;
    return h('div.dld-b', null, accel, ...[
      field('Tamanho', fmtSize(Math.max(it.total, it.received))),
      host && field('Veio de', link(host, () => newTab(new URL(it.url.replace(/^blob:/, '')).origin))),
      it.path && field('Pasta', folderOf(it.path)),
      field('Quando', new Date(it.ts).toLocaleString('pt-BR', { dateStyle: 'medium', timeStyle: 'short' })),
      D.ready(it) && field('SHA-256', hash),
    ].filter(Boolean));
  }

  function torrentBody(it) {
    const tabs = [['geral', 'Geral'], ['arquivos', 'Arquivos'], ['pares', 'Pares']];
    const box = h('div.dld-b');
    if (it.state === 'meta') return h('div.dld-b', null, UI.note('Pedindo a lista de arquivos para quem compartilha. O download começa sozinho assim que ela chegar.'));
    if (st.tab === 'arquivos') {
      const tree = fileTree(it.det?.files || [], {
        play: (i) => tor('play', { id: it.id, file: i }), progress: true,
        onChange: (only) => { if (!only.length) { toast('Deixe pelo menos um arquivo marcado'); return false; } tor('only', { id: it.id, only }); },
      });
      if (!it.det) box.append(UI.note('Carregando…')); else box.append(tree.el);
      detUpd.push((x) => x.det && tree.update(x.det.files));
    } else if (st.tab === 'pares') {
      const list = h('div.dld-peers');
      detUpd.push((x) => {
        const l = (x.det?.peers || []).slice().sort((a, b) => b[5] - a[5] || b[3] - a[3]).slice(0, 80);
        list.replaceChildren(...(l.length ? l.map((p) => h('div.dld-peer', null, h('b', null, p[1] || 'Programa desconhecido'), h('span', null, [p[0].replace(/:\d+$/, ''), p[2]].filter(Boolean).join(' · ')),
          h('em', null, [p[5] >= 1024 && `↓ ${fmtSpeed(p[5])}`, p[6] >= 1024 && `↑ ${fmtSpeed(p[6])}`].filter(Boolean).join('  ') || fmtSize(p[3])))) : [UI.note(D.isOpen(x) ? 'Procurando pessoas com este arquivo…' : 'Ninguém conectado agora.')]));
      });
      box.append(list);
    } else {
      const map = h('div.dld-map', { role: 'img' }), sent = h('b'), peers = h('b'), pieces = h('b');
      detUpd.push((x) => {
        txt(sent, `${fmtSize(x.sent)} · proporção ${(x.ratio || 0).toFixed(2).replace('.', ',')}`);
        txt(peers, x.peers ? `${plural(x.peers, 'conectado', 'conectados')} de ${x.seen}` : x.seen ? `nenhum agora, ${x.seen} vistos` : 'nenhum agora');
        if (!x.det) return;
        const m = x.det.map || '';
        if (map._m !== m) { map._m = m; map.replaceChildren(...[...m].map((c) => h('i', { style: `--v:${+c / 9}` }))); map.setAttribute('aria-label', `${fmtPct(D.pct(x) || 0)} das peças no disco`); }
        txt(pieces, `${x.det.pieces} de ${fmtSize(x.det.pieceLen)}`);
      });
      box.append(...[map,
        field('Pares', peers), field('Enviado', sent), field('Peças', pieces),
        field('Pasta', it.folder || ''),
        it.det?.private && field('Tipo', 'Privado: só o rastreador dele'),
        field('Magnet', link('Copiar link', () => act.copyLink(it))),
        h('div.dld-f', null, h('span', null, 'Compartilhar sempre'), UI.toggle(!!it.keep, (v) => tor('keep', { ids: [it.id], on: v }), { label: 'Compartilhar sempre' })),
      ].filter(Boolean));
    }
    return h('div.dld-tor', null, UI.seg(tabs, st.tab, (v) => { st.tab = v; drawDetail(); }, { size: 'sm' }), box);
  }

  /* ───────── árvore de arquivos de um torrent ───────── */

  /** `files` = [[índice, caminho, tamanho, baixado, marcado]…]. Pastas montadas só ao abrir. */
  function fileTree(files, { onChange = null, play = null, progress = false } = {}) {
    let rowsF = files;
    const on = new Set(files.filter((f) => f[4] !== false).map((f) => f[0]));
    const root = { dirs: new Map(), files: [] };
    for (const f of files) {
      const parts = f[1].split('/');
      let d = root;
      for (const p of parts.slice(0, -1)) { if (!d.dirs.has(p)) d.dirs.set(p, { name: p, dirs: new Map(), files: [] }); d = d.dirs.get(p); }
      d.files.push([parts.at(-1), f]);
    }
    const flat = (d) => [...d.files.map((x) => x[1]), ...[...d.dirs.values()].flatMap(flat)];
    const live = new Map(), dirs = [];
    const el = h('div.dlt', { role: 'tree' });
    const box = (label, fn) => h('button.dlt-c', { type: 'button', role: 'checkbox', 'aria-label': label, onclick: (e) => { e.stopPropagation(); Sound.play('tick'); fn(); } }, svg(ICONS.check));
    const mark = (c, n, tot) => { c.setAttribute('aria-checked', n === 0 ? 'false' : n === tot ? 'true' : 'mixed'); };
    const sync = () => {
      for (const [i, c] of live) mark(c.box, on.has(i) ? 1 : 0, 1);
      for (const d of dirs) mark(d.box, d.all.filter((f) => on.has(f[0])).length, d.all.length);
    };
    const set = (ids, v) => {
      const before = new Set(on);
      ids.forEach((i) => (v ? on.add(i) : on.delete(i)));
      if (onChange && onChange([...on].sort((a, b) => a - b)) === false) { on.clear(); before.forEach((i) => on.add(i)); }
      sync();
    };
    function fill(d, into, depth) {
      if (!depth) into.classList.toggle('flat', !d.dirs.size);
      for (const x of [...d.dirs.values()].sort((a, b) => a.name.localeCompare(b.name, 'pt-BR', { numeric: true }))) {
        const files_ = flat(x), kids = h('div.dlt-k', { hidden: true }), b = box(x.name, () => { const some = files_.every((f) => on.has(f[0])); set(files_.map((f) => f[0]), !some); });
        const head = h('div.dlt-r.dir', { style: `--d:${depth}`, role: 'treeitem', 'aria-expanded': 'false', onclick: () => open() }, h('span.dlt-a', null, svg(ICONS.chevronRight || ICONS.arrowRight)), b, svg(ICONS.folder), h('span.dlt-n', { title: x.name }, x.name), h('span.dlt-s', null, fmtSize(files_.reduce((n, f) => n + f[2], 0))));
        let made = false;
        const open = (v = kids.hidden) => { if (!made) { made = true; fill(x, kids, depth + 1); } kids.hidden = !v; head.setAttribute('aria-expanded', String(v)); sync(); };
        dirs.push({ box: b, all: files_ });
        into.append(head, kids);
        if (depth === 0 && d.dirs.size === 1 && !d.files.length) open(true);
      }
      for (const [name, f] of d.files.sort((a, b) => a[0].localeCompare(b[0], 'pt-BR', { numeric: true }))) {
        const b = box(name, () => set([f[0]], !on.has(f[0]))), size = h('span.dlt-s'), ic = D.thumb({ name, id: `f${f[0]}`, state: 'interrupted', path: '' }, 48);
        const media = play && /^(videos|audio)$/.test(D.category({ name }));
        const r = h('div.dlt-r', { style: `--d:${depth}`, role: 'treeitem', onclick: () => b.click() }, b, ic, h('span.dlt-n', { title: name }, name), size,
          media ? UI.iconButton(ICONS.playSolid || ICONS.play, { label: 'Assistir agora', onClick: (e) => { e.stopPropagation(); play(f[0]); } }) : null);
        live.set(f[0], { box: b, size, r });
        paintFile(f);
        into.append(r);
      }
    }
    function paintFile(f) {
      const l = live.get(f[0]);
      if (!l) return;
      const p = f[2] ? (f[3] / f[2]) * 100 : 100;
      txt(l.size, progress && f[3] < f[2] && f[4] !== false ? `${fmtPct(p)} de ${fmtSize(f[2])}` : fmtSize(f[2]));
      if (progress) l.r.style.setProperty('--p', `${f[4] === false ? 0 : p}%`);
    }
    fill(root, el, 0); sync();
    return {
      el, picked: () => [...on].sort((a, b) => a - b), size: () => rowsF.reduce((n, f) => n + (on.has(f[0]) ? f[2] : 0), 0), set, all: files.map((f) => f[0]),
      update(next) { rowsF = next; next.forEach(paintFile); },
    };
  }

  /* ───────── adicionar ───────── */

  function addSheet(text = '') {
    const area = h('textarea.dl-paste', { rows: 4, placeholder: 'https://…  ou  magnet:?xt=…\nUm por linha para baixar vários de uma vez', spellcheck: 'false', 'aria-label': 'Links' });
    area.value = text;
    const go_ = () => { const n = takeLinks(area.value); if (!n) { toast('Cole um link, um magnet ou o caminho de um .torrent'); Sound.play('error'); return; } if (Pop.cur?.el === el) Pop.hide({ silent: true }); };
    area.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); go_(); } });
    const el = sheet('Adicionar download', [area,
      UI.note('Magnet e .torrent mostram os arquivos antes de baixar. Links de arquivo começam na hora.'),
      UI.actions(UI.button('Escolher .torrent…', { icon: ICONS.magnet, onClick: () => { Pop.hide({ instant: true, silent: true }); send({ t: 'torPick' }); } }), UI.button('Baixar', { variant: 'primary', icon: ICONS.download, onClick: go_ }))], { width: 540 });
    setTimeout(() => area.focus(), 60);
    // Um link recém-copiado já entra no campo, pronto para confirmar.
    if (!text) navigator.clipboard?.readText?.().then((t) => { if (!area.value && t && t.length < 8000 && (D.isMagnet(t) || DownloadsUI.isTorrentRef(t.trim()))) { area.value = t.trim(); area.select(); } }).catch(() => {});
  }

  /* janela de um torrent: aparece na hora, e a lista de arquivos entra quando chegar */
  const adding = new Map(); // key → { el, … }
  const waitq = [];
  function torrentSheet(m) {
    if (Pop.cur && adding.size) { waitq.push(m); return; }
    let folder = '', tree = null, paused = false, sent = false;
    const title = h('h3.dla-name', null, m.name), sub = h('p.dla-sub', null, 'Procurando a lista de arquivos com quem compartilha…'), bodyEl = h('div.dla-body', null, h('div.dla-wait', null, h('i'), h('i'), h('i')));
    const where = h('button.dla-dir', { type: 'button', title: 'Trocar a pasta', onclick: () => { Sound.play('click'); send({ t: 'dlPickFolder', from: folder, why: m.key }); } });
    const space = h('span.dla-space');
    const ok = UI.button('Baixar', { variant: 'primary', icon: ICONS.download, onClick: () => start() });
    const el = sheet('Novo torrent', [h('div.dla-h', null, h('span.dl-th', null, svg(ICONS.magnet)), h('div', null, title, sub)), bodyEl,
      h('div.dla-foot', null, h('div.dla-where', null, svg(ICONS.folder), where, space), UI.row('Adicionar pausado', null, UI.toggle(false, (v) => { paused = v; }, { label: 'Adicionar pausado' }))),
      UI.actions(UI.button('Cancelar', { onClick: () => Pop.hide() }), ok)], {
      width: 660,
      onClose: () => {
        adding.delete(m.key);
        if (!sent) tor('drop', { key: m.key });
        const next = waitq.shift();
        if (next) setTimeout(() => torrentSheet(next), 220);
      },
    });
    const free = { v: null };
    const count = () => {
      if (!tree) return;
      const n = tree.picked().length, size = tree.size();
      txt(sub, `${n === tree.all.length ? plural(n, 'arquivo', 'arquivos') : `${n} de ${tree.all.length} arquivos`} · ${fmtSize(size)}`);
      ok.disabled = !n;
      const low = free.v != null && free.v < size;
      space.classList.toggle('low', low);
      txt(space, free.v == null ? '' : low ? `Faltam ${fmtSize(size - free.v)} de espaço` : `${fmtSize(free.v)} livres`);
    };
    const dir = (d, f) => { folder = d; free.v = f; txt(where, d); where.title = `${d}\nClique para trocar`; count(); };
    const start = () => {
      sent = true;
      const all = tree && tree.picked().length === tree.all.length;
      tor('start', { key: m.key, folder, paused, only: tree && !all ? tree.picked() : undefined });
      Sound.play('pop');
      Pop.hide({ silent: true });
      if (!body.classList.contains('downloads-view')) toast(tree ? 'Torrent adicionado' : 'Começa sozinho quando a lista chegar');
    };
    dir(D.info.dir, D.info.free);
    adding.set(m.key, {
      el, dir,
      ready(x) {
        txt(title, x.name);
        const many = x.files.length > 1, videos = x.files.filter((f) => D.category({ name: f[1] }) === 'videos').map((f) => f[0]);
        tree = fileTree(x.files.map((f) => [f[0], f[1], f[2], 0, true]), { onChange: () => { queueMicrotask(count); } });
        const quickSel = many ? h('div.dla-quick', null,
          UI.button('Todos', { size: 'sm', onClick: () => { tree.set(tree.all, true); count(); } }),
          UI.button('Nenhum', { size: 'sm', onClick: () => { tree.set(tree.all, false); count(); } }),
          videos.length && videos.length < x.files.length ? UI.button('Só os vídeos', { size: 'sm', icon: ICONS.film, onClick: () => { tree.set(tree.all, false); tree.set(videos, true); count(); } }) : null,
          x.private ? h('span.dla-tag', null, 'Privado') : null) : null;
        bodyEl.replaceChildren(...[quickSel, h('div.dla-tree', null, tree.el)].filter(Boolean));
        dir(folder || x.folder, folder && folder !== x.folder ? free.v : x.free);
        ok.focus();
        BlurSync.kick(200);
      },
    });
  }

  function recvTor(m) {
    if (m.ev === 'add') {
      const s = adding.get(m.key);
      if (m.state === 'resolving') { torrentSheet(m); return; }
      if (m.state === 'ready') {
        const w = waitq.find((x) => x.key === m.key);
        if (s) s.ready(m); else if (w) { w.later = m; } else { torrentSheet(m); adding.get(m.key)?.ready(m); }
        return;
      }
      if (s) { adding.delete(m.key); Pop.hide({ silent: true }); }
      if (m.state === 'dup') { toast('Este torrent já está na sua lista'); DownloadsUI.openManager(m.hash); return; }
      if (m.state === 'error') { Sound.play('error'); toast(m.message, 6000); }
      return;
    }
    if (m.ev === 'play') { player(m); return; }
    if (m.ev === 'removed') { draw(true); }
  }
  function recvMisc(m) {
    if (m.t === 'dlPicked') {
      if (!m.dir) return;
      if (typeof m.why === 'string' && adding.has(m.why)) { adding.get(m.why).dir(m.dir, m.free); return; }
      if (m.why === 'default') { D.setPref('dir', m.dir); D.info.dir = m.dir; D.info.free = m.free; if (SET) SET.dir(); return; }
      if (m.why?.move) { tor('move', { id: m.why.move, folder: m.dir }); toast('Mudando de pasta…'); }
      return;
    }
    if (m.t === 'dlInfo' && SET) SET.info();
    if (m.t === 'dlHash') {
      const it = D.find(m.id);
      if (!it) return;
      if (m.hash) { it.hash = m.hash; it.hashing = ''; } else it.hashing = m.error || `Calculando… ${fmtPct((m.done / m.total) * 100)}`;
      it._showHash?.();
    }
  }

  /* ───────── prévia rápida e player ───────── */

  const b64 = (p) => btoa(String.fromCharCode(...new TextEncoder().encode(p))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  const local = (p) => `/__ai-media/${b64(p)}`;
  function quick(id) {
    const it = D.find(id);
    if (!it || !D.ready(it)) return;
    const stage = h('div.dlq-s'), name = h('b'), sub = h('span');
    let at = id;
    const show = (x) => {
      at = x.id;
      txt(name, x.name); txt(sub, [fmtSize(Math.max(x.total, x.received)), D.hostLabel(x.url)].filter(Boolean).join(' · '));
      const cat = D.category(x), src = local(x.path), e = D.extOf(x.name);
      const fallback = () => stage.replaceChildren(h('div.dlq-no', null, D.thumb(x, 256), h('p', null, 'Este tipo não tem prévia aqui.'), UI.button('Abrir no programa', { variant: 'primary', icon: ICONS.externalLink, onClick: () => { Pop.hide({ silent: true }); act.open(x); } })));
      let el = null;
      if (D.isTor(x) && x.files > 1) el = null;
      else if (cat === 'images' && !/^(psd|heic|tiff?)$/.test(e)) { el = h('img', { src, alt: x.name, draggable: 'false' }); el.onerror = fallback; }
      else if (cat === 'videos' && /^(mp4|m4v|webm|mov|ogv)$/.test(e)) el = AiRich.videoCard({ src, title: x.name }, { inModal: true });
      else if (cat === 'audio' && e !== 'wma') el = AiRich.audioCard({ src, title: x.name }, {});
      else if (e === 'pdf') el = h('iframe', { src, title: x.name });
      if (el) stage.replaceChildren(el); else fallback();
      act_.replaceChildren(UI.iconButton(ICONS.folder, { label: 'Mostrar na pasta', onClick: () => act.reveal(x) }), UI.button('Abrir', { size: 'sm', icon: ICONS.externalLink, onClick: () => { Pop.hide({ silent: true }); act.open(x); } }), UI.iconButton(ICONS.x, { label: 'Fechar', onClick: () => Pop.hide() }));
    };
    const step = (d) => {
      const l = order.map(D.find).filter((x) => x && D.ready(x)), i = l.findIndex((x) => x.id === at), n = l[i + d];
      if (n) { show(n); st.sel = new Set([n.id]); st.anchor = n.id; marks(); rows.get(n.id)?.el.scrollIntoView({ block: 'nearest' }); Sound.play('tick'); }
    };
    const act_ = h('div.dlq-a');
    const el = h('div.glass.dlq', { role: 'dialog', 'aria-label': 'Prévia' }, h('div.dlq-h', null, h('div', null, name, sub), act_), stage);
    show(it);
    Pop.show(el, { mode: 'blur', onClose: () => { $$('video, audio', el).forEach((v) => v.pause()); }, onKey: (e) => {
      if (e.key === ' ' && !e.target.closest?.('button, video')) { e.preventDefault(); Pop.hide(); return true; }
      if (e.key === 'ArrowRight' || e.key === 'ArrowDown') { step(1); return true; }
      if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') { step(-1); return true; }
    } });
    Sound.play('open');
  }

  /** Toca um arquivo do torrent enquanto ele baixa. */
  function player(m) {
    const outside = () => { Pop.hide({ silent: true }); tor('play', { id: m.id, file: m.file, outside: true }); };
    const media = /^audio/.test(m.mime) ? AiRich.audioCard({ src: m.url, title: m.name }, {}) : AiRich.videoCard({ src: m.url, title: m.name }, { inModal: true });
    const v = $('video, audio', media) || media._audio, st_ = h('span');
    const upd = () => { const it = D.find(m.id); if (it) txt(st_, D.isOpen(it) ? D.status(it) : 'Completo no disco'); };
    const el = h('div.glass.dlq', { role: 'dialog', 'aria-label': m.name }, h('div.dlq-h', null, h('div', null, h('b', null, m.name), st_),
      h('div.dlq-a', null, UI.button('Abrir no meu player', { size: 'sm', icon: ICONS.externalLink, onClick: outside }), UI.iconButton(ICONS.x, { label: 'Fechar', onClick: () => Pop.hide() }))), h('div.dlq-s', null, media));
    v?.addEventListener('error', () => {
      $('.dlq-s', el).replaceChildren(h('div.dlq-no', null, svg(ICONS.film), h('p', null, 'O formato deste vídeo não toca dentro do Solas. No seu player ele toca, mesmo antes de terminar de baixar.'), UI.button('Abrir no meu player', { variant: 'primary', icon: ICONS.externalLink, onClick: outside })));
    });
    upd();
    const t = setInterval(upd, 1000);
    Pop.show(el, { mode: 'blur', onClose: () => { clearInterval(t); if (v) { v.pause(); v.removeAttribute('src'); v.load(); } } });
    v?.play?.().catch(() => {});
    Sound.play('open');
  }

  /* ───────── menu, renomear, remover ───────── */

  function itemMenu(l, at) {
    if (!l.length) return;
    const one = l.length === 1 ? l[0] : null, p = one && D.phase(one), ready = l.filter(D.ready), t = one && D.isTor(one);
    menu([
      one && D.ready(one) && { label: 'Abrir', icon: ICONS.externalLink, key: 'Enter', run: () => act.open(one) },
      one && D.ready(one) && !(t && one.files > 1) && { label: 'Abrir com…', icon: ICONS.layoutGrid, run: () => send({ t: 'dlOpenWith', path: one.path }) },
      one && D.ready(one) && { label: 'Ver', icon: ICONS.eye, key: 'Espaço', run: () => quick(one.id) },
      l.some((x) => ['pause', 'fail'].includes(D.phase(x))) && { label: 'Retomar', icon: ICONS.play, run: () => act.resume(l) },
      l.some((x) => ['run', 'wait'].includes(D.phase(x))) && { label: 'Pausar', icon: ICONS.pause, run: () => act.pause(l) },
      t && one.state === 'queued' && { label: 'Baixar este primeiro', icon: ICONS.arrowUp, run: () => tor('top', { ids: [one.id] }) },
      one?.path && { label: 'Mostrar na pasta', icon: ICONS.folder, run: () => act.reveal(one) },
      ready.length && { label: ready.length > 1 ? 'Copiar arquivos' : 'Copiar arquivo', icon: ICONS.copy, key: 'Ctrl+C', run: () => act.copyFiles(ready) },
      one && (t ? one.state !== 'meta' : D.isWeb(one.url)) && { label: t ? 'Copiar link magnet' : 'Copiar link', icon: ICONS.link || ICONS.copy, run: () => act.copyLink(one) },
      one && !t && D.ready(one) && { label: 'Renomear', icon: ICONS.pencil, key: 'F2', run: () => renameSheet(one) },
      t && one.state !== 'meta' && { label: 'Mudar de pasta…', icon: ICONS.folderPlus, run: () => send({ t: 'dlPickFolder', from: one.folder, why: { move: one.id } }) },
      t && one.state !== 'meta' && { label: 'Conferir arquivos', icon: ICONS.rotateCw, run: () => { tor('recheck', { id: one.id }); toast('Conferindo peça por peça…'); } },
      one && !t && !D.isOpen(one) && D.isWeb(one.url) && { label: 'Baixar de novo', icon: ICONS.rotateCw, run: () => act.retry(one) },
      '-',
      { label: 'Tirar da lista', icon: ICONS.x, key: 'Delete', run: () => act.forget(l) },
      ready.length && { label: 'Mandar para a Lixeira', icon: ICONS.trash, danger: true, key: 'Shift+Delete', run: () => act.trash(l) },
    ], at.nodeType ? at : at, { align: at.nodeType ? 'right' : 'left' });
  }

  function renameSheet(it) {
    const f = UI.field({ value: it.name, onEnter: () => ok(), autofocus: true });
    const ok = () => { const n = f.input.value.trim(); if (n && n !== it.name) send({ t: 'dlRename', id: it.id, path: it.path, name: n }); Pop.hide({ silent: true }); };
    sheet('Renomear arquivo', [f, UI.actions(UI.button('Cancelar', { onClick: () => Pop.hide() }), UI.button('Renomear', { variant: 'primary', onClick: ok }))], { width: 460 });
    const dot = it.name.lastIndexOf('.');
    setTimeout(() => f.input.setSelectionRange(0, dot > 0 ? dot : it.name.length), 90);
  }

  /** Torrent: pergunta se os arquivos vão junto. */
  function askRemove(l, files = false) {
    const meta = l.every((x) => x.state === 'meta');
    if (meta) { tor('remove', { ids: l.map((x) => x.id) }); return; }
    let del = files;
    const name = l.length === 1 ? l[0].name : `${l.length} torrents`;
    sheet('Remover torrent', [h('p.dla-sub', null, name),
      UI.row('Apagar também os arquivos', 'Vão para a Lixeira do Windows', UI.toggle(del, (v) => { del = v; }, { label: 'Apagar também os arquivos' })),
      UI.actions(UI.button('Cancelar', { onClick: () => Pop.hide() }), UI.button('Remover', { variant: 'danger', icon: ICONS.trash, onClick: () => { tor('remove', { ids: l.map((x) => x.id), files: del }); Pop.hide({ silent: true }); Sound.play('shut'); } }))], { width: 460 });
  }

  /* ───────── ajustes ───────── */

  let SET = null;
  const KB = [[0, 'Sem limite'], [256, '256 KB/s'], [512, '512 KB/s'], [1024, '1 MB/s'], [2048, '2 MB/s'], [5120, '5 MB/s'], [10240, '10 MB/s'], [20480, '20 MB/s'], [51200, '50 MB/s'], [102400, '100 MB/s']];
  function settingsSheet() {
    const p = D.prefs(), c = Object.assign({ down: 0, up: 0, altDown: 1024, altUp: 128, altFrom: 480, altTo: 1080, maxActive: 5, seed: 'ratio', ratio: 1, port: 0 }, D.net.cfg);
    const cfg = (k) => (v) => { c[k] = v; tor('cfg', { cfg: { [k]: v } }); };
    const speed = (cur, fn, zero = true) => { const l = KB.filter((x) => zero || x[0]); if (!l.some((x) => x[0] === cur)) l.push([cur, `${cur} KB/s`]); return UI.select(l, cur, fn, { width: 150 }); };
    const hour = (cur, fn) => UI.select(Array.from({ length: 48 }, (_, i) => [i * 30, `${String(i >> 1).padStart(2, '0')}:${i % 2 ? '30' : '00'}`]), Math.round(cur / 30) * 30 % 1440, fn, { width: 96 });
    const count = (opts, cur, fn) => UI.select(opts.map((n) => [n, n ? String(n) : 'Todos']), cur, fn, { width: 96 });
    const dirRow = h('div'), handler = h('div'), conns = h('div'), sched = h('div');
    const drawConns = () => {
      const q = D.prefs();
      conns.replaceChildren(...(q.accel ? [
        UI.row('Conexões por arquivo', 'Se o servidor reclamar, o Solas diminui sozinho', count([2, 4, 6, 8, 12, 16], q.conns, (v) => D.setPref('conns', v))),
        UI.row('Acelerados ao mesmo tempo', null, count([1, 2, 3, 4, 6, 10], q.max, (v) => D.setPref('max', v))),
        UI.row('Limite dos acelerados', null, speed(q.limit, (v) => D.setPref('limit', v))),
        D.info.proxy ? UI.note('Há um proxy ligado no Windows ou numa extensão. Enquanto ele estiver ativo, os downloads seguem por ele, sem aceleração.') : '',
      ] : []).filter(Boolean));
    };
    const drawSched = () => sched.replaceChildren(...(c.altSched ? [UI.row('Horário econômico', null, h('div.dls-two', null, hour(c.altFrom, cfg('altFrom')), h('span', null, 'até'), hour(c.altTo, cfg('altTo'))))] : []));
    SET = {
      dir: () => dirRow.replaceChildren(UI.row('Pasta', D.info.dir, h('div.dls-two', null,
        D.prefs().dir ? UI.button('Padrão do Windows', { size: 'sm', onClick: () => { D.setPref('dir', ''); send({ t: 'dlInfo' }); setTimeout(() => SET?.dir(), 200); } }) : null, UI.button('Trocar', { size: 'sm', onClick: () => send({ t: 'dlPickFolder', why: 'default' }) })))),
      info: () => { handler.replaceChildren(UI.row('Abrir magnets e .torrent no Solas', 'Também os clicados em outros programas', UI.toggle(D.info.handler, (v) => send({ t: 'torHandler', on: v }), { label: 'Abrir magnets e .torrent no Solas' }))); SET.dir(); },
    };
    const port = UI.field({ value: c.port ? String(c.port) : '', placeholder: 'Automática', width: 120, onEnter: (v) => setPort(v) });
    const setPort = (v) => { const n = parseInt(v, 10); if (v && !(n >= 1024 && n <= 65535)) { toast('Use uma porta entre 1024 e 65535'); return; } if ((n || 0) !== c.port) cfg('port')(n || 0); };
    port.input.addEventListener('blur', () => setPort(port.input.value));
    const proxy = UI.field({ value: c.proxy || '', placeholder: 'socks5://endereço:porta', width: 230, onEnter: (v) => cfg('proxy')(v.trim()) });
    proxy.input.addEventListener('blur', () => { if (proxy.input.value.trim() !== (c.proxy || '')) cfg('proxy')(proxy.input.value.trim()); });
    const seeds = [['stop', 'Parar ao terminar'], ['1', 'Devolver o que baixei (1:1)'], ['2', 'Devolver o dobro (2:1)'], ['forever', 'Compartilhar sempre']];
    const parts = [
      UI.section('Arquivos', dirRow,
        UI.row('Separar por tipo', 'Vídeos, Imagens, Músicas, Documentos…', UI.toggle(p.byType, (v) => D.setPref('byType', v), { label: 'Separar por tipo' })),
        UI.row('Não deixar o PC dormir', 'Só enquanto algo estiver baixando', UI.toggle(p.awake, (v) => D.setPref('awake', v), { label: 'Não deixar o PC dormir' }))),
      !BOOT.incognito && UI.section('Acelerador',
        UI.row('Baixar em várias conexões', 'Arquivos acima de 16 MB, quando o servidor permite', UI.toggle(p.accel, (v) => { D.setPref('accel', v); drawConns(); }, { label: 'Baixar em várias conexões' })), conns),
      !BOOT.incognito && UI.section('Torrent',
        UI.row('Velocidade para baixar', null, speed(c.down, cfg('down'))),
        UI.row('Velocidade para enviar', 'Perto do máximo da sua internet, tudo fica lento', speed(c.up, cfg('up'))),
        UI.row('Modo econômico', 'Baixar e enviar quando ele estiver ligado', h('div.dls-two', null, speed(c.altDown, cfg('altDown'), false), speed(c.altUp, cfg('altUp'), false))),
        UI.row('Ligar o econômico por horário', null, UI.toggle(!!c.altSched, (v) => { cfg('altSched')(v); drawSched(); }, { label: 'Ligar o econômico por horário' })), sched,
        UI.row('Baixando ao mesmo tempo', 'Os outros esperam na fila', count([1, 2, 3, 5, 8, 12, 0], c.maxActive, cfg('maxActive'))),
        UI.row('Depois de terminar', null, UI.select(seeds, c.seed === 'ratio' ? String(c.ratio >= 2 ? 2 : 1) : c.seed, (v) => { const n = Number(v); tor('cfg', { cfg: n ? { seed: 'ratio', ratio: n } : { seed: v } }); Object.assign(c, n ? { seed: 'ratio', ratio: n } : { seed: v }); }, { width: 230 })),
        UI.row('Procurar mais gente', 'Soma rastreadores públicos aos torrents públicos', UI.toggle(c.extraTrackers !== false, cfg('extraTrackers'), { label: 'Procurar mais gente' })),
        UI.row('Abrir .torrent ao terminar de baixar', null, UI.toggle(p.openTorrent, (v) => D.setPref('openTorrent', v), { label: 'Abrir .torrent ao terminar de baixar' })),
        handler),
      !BOOT.incognito && UI.section('Conexão do torrent',
        UI.row('Abrir a porta no roteador', 'UPnP: mais gente consegue conectar em você', UI.toggle(c.upnp !== false, cfg('upnp'), { label: 'Abrir a porta no roteador' })),
        UI.row('Porta', null, port),
        UI.row('Proxy SOCKS5', 'As conexões para fora passam por ele', proxy)),
    ].filter(Boolean);
    sheet('Ajustes de downloads', [h('div.dls', null, ...parts)], { width: 600, onClose: () => { SET = null; } });
    drawConns(); drawSched(); SET.info();
    send({ t: 'dlInfo' });
  }

  /* ───────── teclado ───────── */

  addEventListener('keydown', (e) => {
    if (!R || !body.classList.contains('downloads-view') || Pop.cur || UI._dd || e.defaultPrevented || e.altKey) return;
    if (e.target.closest?.('input, textarea, [contenteditable="true"]')) {
      if (e.key === 'ArrowDown' && R.search.contains(e.target)) { e.preventDefault(); R.list.focus(); move(1, e); }
      return;
    }
    const l = chosen(), mod = e.ctrlKey;
    const cols = st.view === 'grid' && R.list.querySelector('.dl-card') ? getComputedStyle(R.list).gridTemplateColumns.split(' ').length : 1;
    const k = e.key;
    const run = (fn) => { e.preventDefault(); e.stopImmediatePropagation(); fn(); };
    if (k === 'ArrowDown') run(() => move(cols, e));
    else if (k === 'ArrowUp') run(() => move(-cols, e));
    else if (k === 'ArrowRight' && cols > 1) run(() => move(1, e));
    else if (k === 'ArrowLeft' && cols > 1) run(() => move(-1, e));
    else if (mod && k.toLowerCase() === 'a') run(() => { order.forEach((id) => st.sel.add(id)); marks(); });
    else if (mod && k.toLowerCase() === 'c' && l.length && !String(getSelection())) run(() => act.copyFiles(l));
    else if (mod && k.toLowerCase() === 'v') run(() => navigator.clipboard?.readText().then((t) => { if (!takeLinks(t)) addSheet(t.slice(0, 2000)); }).catch(() => addSheet()));
    else if (mod) return;
    else if (e.target.closest?.('button')) return;
    else if (k === 'Enter' && l.length) run(() => l.slice(0, 10).forEach(openIt));
    else if (k === ' ' && l.length === 1) run(() => (D.ready(l[0]) ? quick(l[0].id) : D.phase(l[0]) === 'run' ? act.pause(l) : act.resume(l)));
    else if (k === 'Delete' && l.length) run(() => (e.shiftKey ? act.trash(l) : act.forget(l)));
    else if (k === 'F2' && l.length === 1 && D.ready(l[0]) && !D.isTor(l[0])) run(() => renameSheet(l[0]));
    else if (k === 'Escape' && st.sel.size) run(() => { clearSel(); marks(); });
  }, true);
  function move(d, e) {
    if (!order.length) return;
    const i = order.indexOf(st.last || st.anchor), n = clamp(i < 0 ? 0 : i + d, 0, order.length - 1);
    const from = st.anchor;
    pick(order[n], { shiftKey: e.shiftKey });
    if (e.shiftKey) st.anchor = from || order[n];
    st.last = order[n];
    rows.get(order[n])?.el.scrollIntoView({ block: 'nearest' });
  }

  /* ───────── entrada ───────── */

  function render() {
    const root = $('#downloads-page');
    if (!root) return;
    if (!R) { st.sort = settings.dlSort || st.sort; st.view = settings.dlView || st.view; build(root); D.ears.add(draw); }
    D.check(undefined, true);
    send({ t: 'dlInfo' });
    draw(true);
  }
  function select(id) { st.cat = 'all'; st.q = ''; if (R) { R.search.input.value = ''; } st.sel = new Set([id]); st.anchor = id; }

  return { render, select, recvTor, recvMisc, askRemove, itemMenu, addSheet, settings: settingsSheet };
})();

'use strict';
/* ═══════════════════════════ Solas — Downloads ═══════════════════════════
 * Botão na barra superior (ao lado do shield), popover de downloads recentes
 * e página completa do Gerenciador de Downloads (solas://downloads).
 * Só componentes do Design Kit (UI.*) — depende de app.js (send, Pop, Sound, toast…).
 */

const DownloadsUI = (() => {
  const URL_PAGE = 'solas://downloads';
  const RING_CIRC = 2 * Math.PI * 13; // r=13 no SVG do botão

  let items = loadInitial();
  const existsMap = new Map(); // id → boolean (verificado no disco)
  let unreadDone = false;

  // Referências vivas quando o popover ou a página estão abertos
  let popListEl = null;
  let popSubEl = null;
  let pageBuilt = false;
  let pageListEl = null;
  let pageSubEl = null;
  let pageClearBtn = null;
  let pageQuery = '';
  let pageFilter = 'all';

  function loadInitial() {
    const raw = Array.isArray(BOOT.downloads) ? BOOT.downloads : [];
    return raw.slice(0, 500).map((d) => {
      const it = Object.assign({
        id: '',
        name: 'arquivo',
        path: '',
        url: '',
        mime: '',
        received: 0,
        total: 0,
        state: 'completed',
        reason: '',
        canResume: false,
        ts: Date.now(),
        source: 'browser',
      }, d);
      // Downloads que estavam ativos quando o navegador fechou não seguem mais vivos
      if (it.state === 'in_progress' || it.state === 'paused') {
        it.state = 'interrupted';
        it.reason = 'Interrompido';
        it.canResume = false;
      }
      return it;
    });
  }

  /* ── formatação e classificação ── */

  function fmtSize(bytes) {
    const b = Number(bytes) || 0;
    if (b <= 0) return '0 B';
    if (b < 1024) return `${b} B`;
    if (b < 1048576) return `${(b / 1024).toFixed(b < 10240 ? 1 : 0).replace('.', ',')} KB`;
    if (b < 1073741824) return `${(b / 1048576).toFixed(1).replace('.', ',')} MB`;
    return `${(b / 1073741824).toFixed(2).replace('.', ',')} GB`;
  }

  function extOf(name) {
    const m = String(name || '').toLowerCase().match(/\.([a-z0-9]{1,8})$/);
    return m ? m[1] : '';
  }

  function categoryOf(it) {
    const ext = extOf(it.name);
    const mime = String(it.mime || '').toLowerCase();
    if (mime.startsWith('image/') || /^(png|jpe?g|gif|webp|svg|avif|bmp|ico|heic)$/.test(ext)) return 'images';
    if (mime.startsWith('video/') || /^(mp4|mkv|webm|mov|avi|m4v|flv|wmv)$/.test(ext)) return 'videos';
    if (mime.startsWith('audio/') || /^(mp3|wav|ogg|flac|aac|m4a|opus)$/.test(ext)) return 'audio';
    if (/^(pdf|docx?|xlsx?|pptx?|txt|md|csv|rtf|odt|epub|json|xml|html?)$/.test(ext) || mime.includes('pdf') || mime.startsWith('text/')) return 'docs';
    if (/^(zip|rar|7z|tar|gz|bz2|xz|iso)$/.test(ext)) return 'archives';
    return 'other';
  }

  function iconFor(it) {
    const cat = categoryOf(it);
    if (cat === 'images') return ICONS.image;
    if (cat === 'videos') return ICONS.film;
    if (cat === 'audio') return ICONS.music;
    if (cat === 'docs') return ICONS.fileText;
    if (cat === 'archives') return ICONS.archive;
    return ICONS.download;
  }

  function relTime(ts) {
    if (!ts) return '';
    const diff = Date.now() - ts;
    if (diff < 60_000) return 'agora';
    if (diff < 3_600_000) return `há ${Math.floor(diff / 60_000)} min`;
    const d = new Date(ts);
    const now = new Date();
    if (d.toDateString() === now.toDateString()) {
      return d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
    }
    const yest = new Date(now);
    yest.setDate(now.getDate() - 1);
    if (d.toDateString() === yest.toDateString()) return 'ontem';
    return d.toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit' });
  }

  function dayHeading(ts) {
    const d = new Date(ts || Date.now());
    const now = new Date();
    if (d.toDateString() === now.toDateString()) return 'Hoje';
    const yest = new Date(now);
    yest.setDate(now.getDate() - 1);
    if (d.toDateString() === yest.toDateString()) return 'Ontem';
    return d.toLocaleDateString('pt-BR', { weekday: 'long', day: 'numeric', month: 'long' });
  }

  function hostLabel(url) {
    if (!url) return '';
    try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return ''; }
  }

  function pctOf(it) {
    if (!it.total || it.total <= 0) return null;
    return Math.max(0, Math.min(100, Math.round((it.received / it.total) * 100)));
  }

  function statusText(it, compact = false) {
    const pct = pctOf(it);
    if (it.state === 'in_progress') {
      if (pct != null) return `${pct}% · ${fmtSize(it.received)} de ${fmtSize(it.total)}`;
      return it.received > 0 ? `Baixando · ${fmtSize(it.received)}` : 'Iniciando download…';
    }
    if (it.state === 'paused') {
      return pct != null ? `Pausado · ${pct}% (${fmtSize(it.received)})` : `Pausado · ${fmtSize(it.received)}`;
    }
    if (it.state === 'cancelled') return 'Cancelado';
    if (it.state === 'interrupted') return it.reason || 'Interrompido';
    // completed
    if (existsMap.get(it.id) === false) return 'Arquivo movido ou excluído';
    const sz = it.total || it.received;
    const parts = [];
    if (sz > 0) parts.push(fmtSize(sz));
    const rt = relTime(it.ts);
    if (rt && compact) parts.push(rt);
    return parts.length ? parts.join(' · ') : 'Concluído';
  }

  /* ── persistência e ações ── */

  function persist(delay = 500) {
    if (typeof save === 'function') save('downloads', delay);
  }

  function serialize() {
    return items.slice(0, 500);
  }

  function checkFiles(list) {
    const check = list
      .filter((it) => it.state === 'completed' && it.path)
      .map((it) => ({ id: it.id, path: it.path }));
    if (check.length) send({ t: 'bdlCheckFiles', items: check });
  }

  function openItem(it) {
    if (!it || it.state !== 'completed' || !it.path) return;
    if (existsMap.get(it.id) === false) {
      toast('Este arquivo foi movido ou excluído do disco');
      Sound.play('error');
      return;
    }
    send({ t: 'openPath', path: it.path });
    Sound.play('click');
  }

  function revealItem(it) {
    if (!it || !it.path) return;
    send({ t: 'revealPath', path: it.path });
    Sound.play('click');
  }

  function retryItem(it) {
    if (!it || !it.url) return;
    Pop.hide({ instant: true });
    if (typeof newTab === 'function') newTab(it.url, { activate: false });
    toast('Reiniciando download…');
  }

  function removeItem(id) {
    items = items.filter((x) => x.id !== id);
    existsMap.delete(id);
    persist(200);
    syncAll();
    Sound.play('tick');
  }

  function clearCompleted() {
    const before = items.length;
    items = items.filter((x) => x.state === 'in_progress' || x.state === 'paused');
    if (items.length === before) {
      toast('Nenhum download concluído para limpar');
      return;
    }
    persist(0);
    syncAll();
    toast('Lista de downloads limpa');
    Sound.play('close');
  }

  /* ── botão na barra superior ── */

  function renderButton() {
    const btn = $('#b-downloads');
    if (!btn) return;
    const active = items.filter((x) => x.state === 'in_progress' || x.state === 'paused');
    const running = active.filter((x) => x.state === 'in_progress');
    const badge = $('#dl-count');
    const dot = $('#dl-dot');
    const fg = $('#dl-ring-fg');

    btn.classList.toggle('downloading', running.length > 0);
    btn.classList.toggle('paused', running.length === 0 && active.length > 0);

    if (badge) {
      badge.textContent = active.length > 99 ? '99+' : String(active.length);
      badge.classList.toggle('show', active.length > 0);
    }
    if (dot) {
      dot.classList.toggle('show', unreadDone && active.length === 0);
    }
    if (fg) {
      if (active.length > 0) {
        let recv = 0;
        let tot = 0;
        for (const it of active) {
          if (it.total > 0) { recv += it.received; tot += it.total; }
        }
        const frac = tot > 0 ? Math.max(0.05, Math.min(1, recv / tot)) : 0.25;
        fg.style.strokeDasharray = String(RING_CIRC);
        fg.style.strokeDashoffset = String(RING_CIRC * (1 - frac));
      } else {
        fg.style.strokeDashoffset = String(RING_CIRC);
      }
    }
  }

  /* ── popover de downloads recentes ── */

  function buildPopRow(it) {
    const missing = it.state === 'completed' && existsMap.get(it.id) === false;
    const active = it.state === 'in_progress' || it.state === 'paused';
    const pct = pctOf(it);

    const acts = [];
    if (it.state === 'in_progress') {
      acts.push(UI.iconButton(ICONS.pause, { label: 'Pausar', size: 'sm', onClick: (e) => { e.stopPropagation(); send({ t: 'bdlPause', id: it.id }); } }));
      acts.push(UI.iconButton(ICONS.x, { label: 'Cancelar', size: 'sm', onClick: (e) => { e.stopPropagation(); send({ t: 'bdlCancel', id: it.id }); } }));
    } else if (it.state === 'paused') {
      acts.push(UI.iconButton(ICONS.play, { label: 'Retomar', size: 'sm', onClick: (e) => { e.stopPropagation(); send({ t: 'bdlResume', id: it.id }); } }));
      acts.push(UI.iconButton(ICONS.x, { label: 'Cancelar', size: 'sm', onClick: (e) => { e.stopPropagation(); send({ t: 'bdlCancel', id: it.id }); } }));
    } else if (it.state === 'completed') {
      if (!missing && it.path) {
        acts.push(UI.iconButton(ICONS.folder, { label: 'Mostrar na pasta', size: 'sm', onClick: (e) => { e.stopPropagation(); revealItem(it); } }));
      }
      acts.push(UI.iconButton(ICONS.x, { label: 'Remover da lista', size: 'sm', onClick: (e) => { e.stopPropagation(); removeItem(it.id); } }));
    } else {
      if (it.url) {
        acts.push(UI.iconButton(ICONS.rotateCw, { label: 'Baixar novamente', size: 'sm', onClick: (e) => { e.stopPropagation(); retryItem(it); } }));
      }
      acts.push(UI.iconButton(ICONS.x, { label: 'Remover da lista', size: 'sm', onClick: (e) => { e.stopPropagation(); removeItem(it.id); } }));
    }

    const prog = active
      ? h('div.dl-bar' + (pct == null && it.state === 'in_progress' ? '.indet' : '') + (it.state === 'paused' ? '.paused' : ''), null,
          h('i', { style: pct != null ? `width:${pct}%` : '' }))
      : null;

    const row = h('div.dl-row' + (missing ? '.missing' : '') + (it.state === 'completed' && !missing ? '.clickable' : ''),
      {
        title: it.name,
        onclick: () => {
          if (it.state === 'completed' && !missing) {
            Pop.hide({ instant: true });
            openItem(it);
          }
        },
      },
      h('div.dl-ico' + (active ? '.active' : '') + (it.state === 'interrupted' || it.state === 'cancelled' ? '.err' : ''), null, svg(iconFor(it))),
      h('div.dl-info', null,
        h('div.dl-name', null, it.name),
        h('div.dl-sub', null, statusText(it, true)),
        prog),
      h('div.dl-acts', null, ...acts));
    return row;
  }

  function drawPopover() {
    if (!popListEl) return;
    const active = items.filter((x) => x.state === 'in_progress' || x.state === 'paused').length;
    if (popSubEl) {
      popSubEl.textContent = active > 0
        ? `${active} em andamento`
        : items.length
          ? `${items.length} ${items.length === 1 ? 'arquivo recente' : 'arquivos recentes'}`
          : 'Nenhum download ainda';
    }
    const recent = items.slice(0, 8);
    if (!recent.length) {
      popListEl.replaceChildren(UI.empty('Nenhum download recente.'));
      return;
    }
    popListEl.replaceChildren(...recent.map(buildPopRow));
  }

  function openPopover() {
    unreadDone = false;
    renderButton();
    checkFiles(items.slice(0, 12));

    popSubEl = h('span.dl-pop-sub');
    popListEl = h('div.dl-pop-list');
    drawPopover();

    const openMgrBtn = UI.button('Abrir Gerenciador de Downloads', {
      icon: ICONS.externalLink,
      onClick: () => {
        Pop.hide({ instant: true });
        openManager();
      },
    });
    openMgrBtn.classList.add('dl-open-mgr');

    const el = h('div.glass.dl-panel', { role: 'dialog', 'aria-label': 'Downloads recentes' },
      h('div.dl-pop-head', null,
        h('div.dl-pop-title', null,
          h('h3', null, 'Downloads'),
          popSubEl),
        h('div.dl-pop-head-acts', null,
          UI.iconButton(ICONS.folder, { label: 'Abrir pasta de Downloads', size: 'sm', onClick: () => { Pop.hide({ instant: true }); send({ t: 'dlFolder' }); } }))),
      popListEl,
      h('div.dl-pop-foot', null, openMgrBtn));

    Pop.show(el, {
      mode: 'dim',
      anchor: $('#b-downloads'),
      align: 'right',
      onClose: () => {
        popListEl = null;
        popSubEl = null;
      },
    });
    Sound.play('open');
  }

  /* ── página completa: Gerenciador de Downloads (solas://downloads) ── */

  function openManager() {
    const ws = curWs();
    const existing = ws.tabs.find((id) => S.tabs[id] && S.tabs[id].url === URL_PAGE);
    if (existing) {
      activate_(existing, { sound: true });
      return;
    }
    const t = activeTab();
    if (t && !t.url) {
      go(URL_PAGE, t);
    } else {
      newTab(URL_PAGE, { activate: true });
    }
  }

  function matchesFilter(it) {
    if (pageFilter === 'active') return it.state === 'in_progress' || it.state === 'paused';
    if (pageFilter === 'completed') return it.state === 'completed';
    if (pageFilter === 'images') return categoryOf(it) === 'images';
    if (pageFilter === 'videos') return categoryOf(it) === 'videos';
    if (pageFilter === 'docs') return categoryOf(it) === 'docs';
    if (pageFilter === 'other') {
      const c = categoryOf(it);
      return c !== 'images' && c !== 'videos' && c !== 'docs';
    }
    return true;
  }

  function buildPageCard(it) {
    const missing = it.state === 'completed' && existsMap.get(it.id) === false;
    const active = it.state === 'in_progress' || it.state === 'paused';
    const pct = pctOf(it);
    const host = hostLabel(it.url);
    const timeStr = it.ts ? new Date(it.ts).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' }) : '';

    const acts = [];
    if (it.state === 'in_progress') {
      acts.push(UI.button('Pausar', { size: 'sm', icon: ICONS.pause, onClick: () => send({ t: 'bdlPause', id: it.id }) }));
      acts.push(UI.iconButton(ICONS.x, { label: 'Cancelar', size: 'sm', onClick: () => send({ t: 'bdlCancel', id: it.id }) }));
    } else if (it.state === 'paused') {
      acts.push(UI.button('Retomar', { size: 'sm', variant: 'primary', icon: ICONS.play, onClick: () => send({ t: 'bdlResume', id: it.id }) }));
      acts.push(UI.iconButton(ICONS.x, { label: 'Cancelar', size: 'sm', onClick: () => send({ t: 'bdlCancel', id: it.id }) }));
    } else if (it.state === 'completed') {
      if (!missing && it.path) {
        acts.push(UI.button('Abrir', { size: 'sm', onClick: () => openItem(it) }));
        acts.push(UI.iconButton(ICONS.folder, { label: 'Mostrar na pasta', size: 'sm', onClick: () => revealItem(it) }));
      }
      if (it.url) {
        acts.push(UI.iconButton(ICONS.copy, {
          label: 'Copiar link',
          size: 'sm',
          onClick: () => {
            navigator.clipboard?.writeText(it.url).catch(() => {});
            toast('Link copiado');
            Sound.play('tick');
          },
        }));
      }
      acts.push(UI.iconButton(ICONS.trash, { label: 'Remover da lista', size: 'sm', onClick: () => removeItem(it.id) }));
    } else {
      if (it.url) {
        acts.push(UI.button('Baixar novamente', { size: 'sm', icon: ICONS.rotateCw, onClick: () => retryItem(it) }));
      }
      acts.push(UI.iconButton(ICONS.trash, { label: 'Remover da lista', size: 'sm', onClick: () => removeItem(it.id) }));
    }

    const prog = active
      ? h('div.dl-bar.lg' + (pct == null && it.state === 'in_progress' ? '.indet' : '') + (it.state === 'paused' ? '.paused' : ''), null,
          h('i', { style: pct != null ? `width:${pct}%` : '' }))
      : null;

    const metaParts = [h('span.dlp-status' + (active ? '.active' : '') + (missing || it.state === 'interrupted' || it.state === 'cancelled' ? '.err' : ''), null, statusText(it, false))];
    if (host) metaParts.push(h('span.dlp-sep', null, '·'), h('span.dlp-host', { title: it.url }, host));
    if (timeStr) metaParts.push(h('span.dlp-sep', null, '·'), h('span.dlp-time', null, timeStr));
    if (it.source === 'media') metaParts.push(UI.badge('Vídeo', 'accent'));

    return h('div.dlp-card' + (missing ? '.missing' : ''), null,
      h('div.dlp-ico' + (active ? '.active' : '') + (it.state === 'interrupted' || it.state === 'cancelled' ? '.err' : ''), null, svg(iconFor(it))),
      h('div.dlp-main', null,
        h('button.dlp-name', {
          type: 'button',
          disabled: it.state !== 'completed' || missing,
          title: it.path || it.name,
          onclick: () => openItem(it),
        }, it.name),
        h('div.dlp-meta', null, ...metaParts),
        prog),
      h('div.dlp-acts', null, ...acts));
  }

  function drawPageList() {
    if (!pageListEl) return;
    const activeCount = items.filter((x) => x.state === 'in_progress' || x.state === 'paused').length;
    const doneCount = items.filter((x) => x.state !== 'in_progress' && x.state !== 'paused').length;
    if (pageSubEl) {
      const parts = [`${items.length} ${items.length === 1 ? 'item' : 'itens'}`];
      if (activeCount > 0) parts.push(`${activeCount} em andamento`);
      pageSubEl.textContent = parts.join(' · ');
    }
    if (pageClearBtn) pageClearBtn.disabled = doneCount === 0;

    const q = pageQuery.trim().toLowerCase();
    const vis = items.filter((it) => {
      if (!matchesFilter(it)) return false;
      if (!q) return true;
      return (it.name || '').toLowerCase().includes(q)
        || (it.url || '').toLowerCase().includes(q)
        || (it.path || '').toLowerCase().includes(q);
    });

    if (!vis.length) {
      pageListEl.replaceChildren(
        h('div.dlp-empty', null,
          h('div.dlp-empty-ico', null, svg(ICONS.download)),
          h('h3', null, items.length ? 'Nenhum download encontrado' : 'Nenhum download por aqui'),
          h('p', null, items.length
            ? 'Tente ajustar o filtro ou o termo de busca.'
            : 'Os arquivos baixados em qualquer aba do Solas aparecerão aqui.')));
      return;
    }

    const out = [];
    let curDay = '';
    for (const it of vis) {
      const day = dayHeading(it.ts);
      if (day !== curDay) {
        curDay = day;
        out.push(h('div.dlp-day', null, day));
      }
      out.push(buildPageCard(it));
    }
    pageListEl.replaceChildren(...out);
  }

  function renderPage() {
    const root = $('#downloads-page');
    if (!root) return;
    unreadDone = false;
    renderButton();
    checkFiles(items.slice(0, 120));

    if (!pageBuilt) {
      pageBuilt = true;
      pageSubEl = h('p.dlp-sub');
      pageClearBtn = UI.button('Limpar lista', {
        variant: 'danger',
        icon: ICONS.trash,
        onClick: clearCompleted,
      });
      const searchField = UI.field({
        placeholder: 'Buscar nos downloads…',
        value: pageQuery,
        icon: ICONS.search,
        onInput: (v) => { pageQuery = v; drawPageList(); },
      });
      searchField.classList.add('dlp-search');

      const seg = UI.seg([
        ['all', 'Todos'],
        ['active', 'Em andamento'],
        ['completed', 'Concluídos'],
        ['images', 'Imagens'],
        ['videos', 'Vídeos'],
        ['docs', 'Documentos'],
        ['other', 'Outros'],
      ], pageFilter, (v) => { pageFilter = v; drawPageList(); }, { size: 'sm' });

      pageListEl = h('div.dlp-list');

      const wrap = h('div.dlp-wrap', null,
        h('header.dlp-head', null,
          h('div.dlp-head-left', null,
            h('div.dlp-head-ico', null, svg(ICONS.download)),
            h('div', null,
              h('h1', null, 'Downloads'),
              pageSubEl)),
          h('div.dlp-head-acts', null,
            UI.button('Abrir pasta', { icon: ICONS.folder, onClick: () => send({ t: 'dlFolder' }) }),
            pageClearBtn)),
        h('div.dlp-toolbar', null, searchField, seg),
        pageListEl);

      root.replaceChildren(wrap);
    }

    drawPageList();
  }

  /* ── eventos vindos do Rust ── */

  function syncAll() {
    renderButton();
    if (popListEl) drawPopover();
    if (body.classList.contains('downloads-view')) drawPageList();
  }

  function recv(m) {
    switch (m.ev) {
      case 'start': {
        const it = {
          id: m.id,
          name: m.name || 'arquivo',
          path: m.path || '',
          url: m.url || '',
          mime: m.mime || '',
          received: Number(m.received) || 0,
          total: Number(m.total) || 0,
          state: 'in_progress',
          reason: '',
          canResume: false,
          ts: m.ts || Date.now(),
          source: m.source || 'browser',
        };
        items.unshift(it);
        if (items.length > 500) items.length = 500;
        persist(500);
        syncAll();
        Sound.play('pop');
        toast(`Baixando ${it.name}`);
        break;
      }
      case 'progress': {
        const it = items.find((x) => x.id === m.id);
        if (!it) return;
        it.received = Number(m.received) || it.received;
        if (m.total > 0) it.total = Number(m.total);
        syncAll();
        break;
      }
      case 'state': {
        const it = items.find((x) => x.id === m.id);
        if (!it) return;
        const prev = it.state;
        it.state = m.state || it.state;
        it.received = Number(m.received) || it.received;
        if (m.total > 0) it.total = Number(m.total);
        it.reason = m.reason || '';
        it.canResume = !!m.canResume;
        if (it.state === 'completed') {
          existsMap.set(it.id, true);
          if (prev !== 'completed') {
            if (!popListEl && !body.classList.contains('downloads-view')) unreadDone = true;
            Sound.play('star');
            toast(`Download concluído: ${it.name}`);
          }
        } else if (it.state === 'interrupted' && prev !== 'interrupted') {
          Sound.play('error');
        }
        persist(300);
        syncAll();
        break;
      }
      case 'done': {
        // Download externo concluído (ex.: downloader de vídeo do Solas)
        const it = {
          id: m.id,
          name: m.name || 'arquivo',
          path: m.path || '',
          url: m.url || '',
          mime: m.mime || '',
          received: Number(m.received) || 0,
          total: Number(m.total) || 0,
          state: 'completed',
          reason: '',
          canResume: false,
          ts: m.ts || Date.now(),
          source: m.source || 'media',
        };
        items.unshift(it);
        if (items.length > 500) items.length = 500;
        existsMap.set(it.id, true);
        if (!popListEl && !body.classList.contains('downloads-view')) unreadDone = true;
        persist(300);
        syncAll();
        break;
      }
      case 'exists': {
        if (m.map && typeof m.map === 'object') {
          for (const [id, ok] of Object.entries(m.map)) existsMap.set(id, !!ok);
          syncAll();
        }
        break;
      }
    }
  }

  function init() {
    renderButton();
  }

  return {
    URL_PAGE,
    init,
    recv,
    serialize,
    openPopover,
    openManager,
    renderPage,
    renderButton,
  };
})();

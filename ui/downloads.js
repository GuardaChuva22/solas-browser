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
  const speedMap = new Map();  // id → { bytes, at, bps }
  let unreadDone = false;

  // Referências vivas quando o popover ou a página estão abertos
  let popEl = null;
  let popListEl = null;
  let popSubEl = null;
  let popClearBtn = null;
  let pageBuilt = false;
  let pageListEl = null;
  let pageSubEl = null;
  let pageClearBtn = null;
  let pageSearchEl = null;
  let pageQuery = '';
  let pageFilter = 'all';

  function loadInitial() {
    const raw = Array.isArray(BOOT.downloads) ? BOOT.downloads : [];
    const seen = new Set();
    const out = [];
    for (const d of raw) {
      if (!d || typeof d !== 'object') continue;
      const id = String(d.id || `dl_legacy_${out.length}`);
      if (seen.has(id)) continue;
      seen.add(id);
      const it = Object.assign({
        id,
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
      // Itens salvos como ativos de uma sessão anterior aguardam reconciliação rápida com o disco no init()
      if (it.state === 'in_progress' || it.state === 'paused') {
        it._bootStale = true;
      }
      out.push(it);
      if (out.length >= 500) break;
    }
    return out;
  }

  /* ── formatação e classificação ── */

  function isActiveItem(it) {
    return !!(it && !it._bootStale && (it.state === 'in_progress' || it.state === 'paused'));
  }

  function isRetryableUrl(url) {
    return /^https?:\/\//i.test(String(url || '').trim());
  }

  function fmtSize(bytes) {
    const b = Number(bytes) || 0;
    if (b <= 0) return '0 B';
    if (b < 1024) return `${Math.round(b)} B`;
    if (b < 1048576) return `${(b / 1024).toFixed(b < 10240 ? 1 : 0).replace('.', ',')} KB`;
    if (b < 1073741824) return `${(b / 1048576).toFixed(1).replace('.', ',')} MB`;
    return `${(b / 1073741824).toFixed(2).replace('.', ',')} GB`;
  }

  function fmtSpeed(bps) {
    if (!bps || bps < 1024) return '';
    return `${fmtSize(bps)}/s`;
  }

  function fmtEta(remBytes, bps) {
    if (!bps || bps < 1024 || remBytes <= 0) return '';
    const sec = Math.ceil(remBytes / bps);
    if (sec < 60) return `~${sec} s`;
    const min = Math.floor(sec / 60);
    const s = sec % 60;
    if (min < 60) return s > 0 ? `~${min} min ${s} s` : `~${min} min`;
    const h = Math.floor(min / 60);
    return `~${h} h ${min % 60} min`;
  }

  function updateSpeed(id, received) {
    const now = performance.now();
    const cur = speedMap.get(id);
    if (!cur) {
      speedMap.set(id, { bytes: received, at: now, bps: 0 });
      return;
    }
    const dt = (now - cur.at) / 1000;
    const db = received - cur.bytes;
    if (dt >= 0.25 && db >= 0) {
      const inst = db / dt;
      cur.bps = cur.bps > 0 ? (cur.bps * 0.65 + inst * 0.35) : inst;
      cur.bytes = received;
      cur.at = now;
    }
  }

  function totalLiveSpeed() {
    let sum = 0;
    const now = performance.now();
    for (const it of items) {
      if (it.state !== 'in_progress' || it._bootStale) continue;
      const sp = speedMap.get(it.id);
      if (sp && now - sp.at < 4000 && sp.bps > 0) sum += sp.bps;
    }
    return sum;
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
    if (/^blob:/i.test(url)) {
      try {
        const inner = new URL(url.slice(5));
        if (inner.hostname) return inner.hostname.replace(/^www\./, '');
      } catch { /* ignore */ }
      return '';
    }
    try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return ''; }
  }

  function pctOf(it) {
    if (!it.total || it.total <= 0) return null;
    return Math.max(0, Math.min(100, Math.round((it.received / it.total) * 100)));
  }

  function statusText(it, compact = false) {
    if (it._bootStale) return 'Verificando…';
    const pct = pctOf(it);
    if (it.state === 'in_progress') {
      const sp = speedMap.get(it.id);
      const bps = sp && (performance.now() - sp.at < 4000) ? sp.bps : 0;
      const spd = fmtSpeed(bps);
      if (pct != null) {
        const parts = [`${pct}%`, `${fmtSize(it.received)} de ${fmtSize(it.total)}`];
        if (spd) parts.push(spd);
        if (!compact && bps > 0 && it.total > it.received) {
          const eta = fmtEta(it.total - it.received, bps);
          if (eta) parts.push(eta);
        }
        return parts.join(' · ');
      }
      if (it.received > 0) return spd ? `Baixando · ${fmtSize(it.received)} · ${spd}` : `Baixando · ${fmtSize(it.received)}`;
      return 'Iniciando download…';
    }
    if (it.state === 'paused') {
      if (pct != null) return `Pausado · ${pct}% (${fmtSize(it.received)} de ${fmtSize(it.total)})`;
      return it.received > 0 ? `Pausado · ${fmtSize(it.received)}` : 'Pausado';
    }
    if (it.state === 'cancelled') return 'Cancelado';
    if (it.state === 'interrupted') return it.reason || 'Interrompido';
    // completed
    if (existsMap.get(it.id) === false) return 'Arquivo movido ou excluído';
    const sz = Math.max(Number(it.total) || 0, Number(it.received) || 0);
    const parts = [];
    if (!compact) parts.push('Concluído');
    if (sz > 0) parts.push(fmtSize(sz));
    const rt = relTime(it.ts);
    if (rt && compact) parts.push(rt);
    return parts.length ? parts.join(' · ') : 'Concluído';
  }

  /* ── persistência e sincronização com o motor ── */

  function persist(delay = 0) {
    if (typeof save === 'function') save('downloads', delay);
  }

  function serialize() {
    return items.slice(0, 500).map((it) => ({
      id: it.id,
      name: it.name,
      path: it.path,
      url: it.url,
      mime: it.mime,
      received: Number(it.received) || 0,
      total: Number(it.total) || 0,
      state: it.state,
      reason: it.reason || '',
      canResume: !!it.canResume,
      ts: it.ts || Date.now(),
      source: it.source || 'browser',
    }));
  }

  function syncWithEngine(list = items.slice(0, 150), fullSync = false) {
    const payload = list
      .filter((it) => it && (it.state === 'completed' || it.state === 'in_progress' || it.state === 'paused'))
      .map((it) => ({
        id: it.id,
        path: it.path || '',
        state: it.state,
        received: Number(it.received) || 0,
        total: Number(it.total) || 0,
      }));
    send({ t: fullSync ? 'bdlSync' : 'bdlCheckFiles', items: payload });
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
    if (!it || !isRetryableUrl(it.url)) return;
    Pop.hide({ instant: true, silent: true });
    if (typeof newTab === 'function') newTab(it.url, { activate: false });
    toast('Reiniciando download…');
  }

  function removeItem(id) {
    const it = items.find((x) => x.id === id);
    if (it && isActiveItem(it)) send({ t: 'bdlCancel', id });
    items = items.filter((x) => x.id !== id);
    existsMap.delete(id);
    speedMap.delete(id);
    persist(0);
    syncAll();
    Sound.play('tick');
  }

  function clearCompleted() {
    const before = items.length;
    items = items.filter((x) => isActiveItem(x));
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
    const active = items.filter(isActiveItem);
    const running = active.filter((x) => x.state === 'in_progress');
    const badge = $('#dl-count');
    const dot = $('#dl-dot');
    const fg = $('#dl-ring-fg');

    btn.classList.toggle('downloading', running.length > 0);
    btn.classList.toggle('paused', running.length === 0 && active.length > 0);
    btn.classList.toggle('on', !!popEl);

    if (running.length > 0) {
      const spd = fmtSpeed(totalLiveSpeed());
      btn.setAttribute('aria-label', `Downloads · ${running.length} em andamento${spd ? ` (${spd})` : ''}`);
    } else if (active.length > 0) {
      btn.setAttribute('aria-label', `Downloads · ${active.length} pausado${active.length > 1 ? 's' : ''}`);
    } else {
      btn.setAttribute('aria-label', 'Downloads (Ctrl+J)');
    }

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
        const frac = tot > 0 ? Math.max(0.06, Math.min(1, recv / tot)) : 0.28;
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
    const active = isActiveItem(it);
    const pct = pctOf(it);

    const acts = [];
    if (active && it.state === 'in_progress') {
      acts.push(UI.iconButton(ICONS.pause, { label: 'Pausar', size: 'sm', onClick: (e) => { e.stopPropagation(); send({ t: 'bdlPause', id: it.id }); } }));
      acts.push(UI.iconButton(ICONS.x, { label: 'Cancelar', size: 'sm', onClick: (e) => { e.stopPropagation(); send({ t: 'bdlCancel', id: it.id }); } }));
    } else if (active && it.state === 'paused') {
      acts.push(UI.iconButton(ICONS.play, { label: 'Retomar', size: 'sm', onClick: (e) => { e.stopPropagation(); send({ t: 'bdlResume', id: it.id }); } }));
      acts.push(UI.iconButton(ICONS.x, { label: 'Cancelar', size: 'sm', onClick: (e) => { e.stopPropagation(); send({ t: 'bdlCancel', id: it.id }); } }));
    } else if (it.state === 'completed') {
      if (!missing && it.path) {
        acts.push(UI.iconButton(ICONS.folder, { label: 'Mostrar na pasta', size: 'sm', onClick: (e) => { e.stopPropagation(); revealItem(it); } }));
      } else if (isRetryableUrl(it.url)) {
        acts.push(UI.iconButton(ICONS.rotateCw, { label: 'Baixar novamente', size: 'sm', onClick: (e) => { e.stopPropagation(); retryItem(it); } }));
      }
      acts.push(UI.iconButton(ICONS.x, { label: 'Remover da lista', size: 'sm', onClick: (e) => { e.stopPropagation(); removeItem(it.id); } }));
    } else {
      if (isRetryableUrl(it.url)) {
        acts.push(UI.iconButton(ICONS.rotateCw, { label: 'Baixar novamente', size: 'sm', onClick: (e) => { e.stopPropagation(); retryItem(it); } }));
      }
      acts.push(UI.iconButton(ICONS.x, { label: 'Remover da lista', size: 'sm', onClick: (e) => { e.stopPropagation(); removeItem(it.id); } }));
    }

    const prog = active
      ? h('div.dl-bar' + (pct == null && it.state === 'in_progress' ? '.indet' : '') + (it.state === 'paused' ? '.paused' : ''), null,
          h('i', { style: pct != null ? `width:${pct}%` : '' }))
      : null;

    const isErr = it.state === 'interrupted' || it.state === 'cancelled';
    return h('div.dl-row' + (missing ? '.missing' : '') + (it.state === 'completed' && !missing ? '.clickable' : ''),
      {
        title: it.path || it.name,
        onclick: () => {
          if (it.state === 'completed' && !missing) {
            Pop.hide({ instant: true, silent: true });
            openItem(it);
          }
        },
      },
      h('div.dl-ico' + (active ? '.active' : '') + (isErr ? '.err' : ''), null, svg(iconFor(it))),
      h('div.dl-info', null,
        h('div.dl-name', null, it.name),
        h('div.dl-sub' + (active ? '.active' : '') + (isErr || missing ? '.err' : ''), null, statusText(it, true)),
        prog),
      h('div.dl-acts', null, ...acts));
  }

  function drawPopover() {
    if (!popListEl) return;
    const active = items.filter(isActiveItem);
    const done = items.filter((x) => !isActiveItem(x));
    if (popSubEl) {
      if (active.length > 0) {
        const spd = fmtSpeed(totalLiveSpeed());
        popSubEl.textContent = `${active.length} em andamento${spd ? ` · ${spd}` : ''}`;
      } else if (items.length) {
        popSubEl.textContent = `${items.length} ${items.length === 1 ? 'arquivo recente' : 'arquivos recentes'}`;
      } else {
        popSubEl.textContent = 'Nenhum download ainda';
      }
    }
    if (popClearBtn) popClearBtn.disabled = done.length === 0;

    // Prioriza downloads ativos no topo do popover, seguidos dos mais recentes
    const recent = [...active, ...done].slice(0, 8);
    if (!recent.length) {
      popListEl.replaceChildren(UI.empty('Nenhum download recente.'));
    } else {
      popListEl.replaceChildren(...recent.map(buildPopRow));
    }
    if (popEl && popEl.isConnected) {
      placeAt(popEl, $('#b-downloads'), 'right');
      BlurSync.kick(140);
    }
  }

  function openPopover() {
    if (typeof Tip !== 'undefined') Tip.hide();
    // Toggle: se o popover de downloads já está aberto, fecha em vez de reabrir
    if (popEl && Pop.cur && Pop.cur.el === popEl) {
      Pop.hide();
      return;
    }
    unreadDone = false;
    syncWithEngine(items.slice(0, 20), true);

    popSubEl = h('span.dl-pop-sub');
    popListEl = h('div.dl-pop-list');
    popClearBtn = UI.iconButton(ICONS.trash, {
      label: 'Limpar concluídos',
      size: 'sm',
      onClick: clearCompleted,
    });

    const openMgrBtn = UI.button('Abrir Gerenciador de Downloads', {
      icon: ICONS.externalLink,
      onClick: () => {
        Pop.hide({ instant: true, silent: true, focusPage: false });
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
          popClearBtn,
          UI.iconButton(ICONS.folder, { label: 'Abrir pasta de Downloads', size: 'sm', onClick: () => { Pop.hide({ instant: true, silent: true }); send({ t: 'dlFolder' }); } }))),
      popListEl,
      h('div.dl-pop-foot', null, openMgrBtn));

    popEl = el;
    drawPopover();
    renderButton();

    Pop.show(el, {
      mode: 'dim',
      anchor: $('#b-downloads'),
      align: 'right',
      onClose: () => {
        popEl = null;
        popListEl = null;
        popSubEl = null;
        popClearBtn = null;
        renderButton();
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
      renderPage();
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
    if (pageFilter === 'active') return isActiveItem(it);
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
    const active = isActiveItem(it);
    const pct = pctOf(it);
    const host = hostLabel(it.url);
    const timeStr = it.ts ? new Date(it.ts).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' }) : '';
    const isErr = it.state === 'interrupted' || it.state === 'cancelled';

    const acts = [];
    if (active && it.state === 'in_progress') {
      acts.push(UI.button('Pausar', { size: 'sm', icon: ICONS.pause, onClick: () => send({ t: 'bdlPause', id: it.id }) }));
      acts.push(UI.iconButton(ICONS.x, { label: 'Cancelar', size: 'sm', onClick: () => send({ t: 'bdlCancel', id: it.id }) }));
    } else if (active && it.state === 'paused') {
      acts.push(UI.button('Retomar', { size: 'sm', variant: 'primary', icon: ICONS.play, onClick: () => send({ t: 'bdlResume', id: it.id }) }));
      acts.push(UI.iconButton(ICONS.x, { label: 'Cancelar', size: 'sm', onClick: () => send({ t: 'bdlCancel', id: it.id }) }));
    } else if (it.state === 'completed') {
      if (!missing && it.path) {
        acts.push(UI.button('Abrir', { size: 'sm', onClick: () => openItem(it) }));
        acts.push(UI.iconButton(ICONS.folder, { label: 'Mostrar na pasta', size: 'sm', onClick: () => revealItem(it) }));
      } else if (isRetryableUrl(it.url)) {
        acts.push(UI.button('Baixar novamente', { size: 'sm', icon: ICONS.rotateCw, onClick: () => retryItem(it) }));
      }
      if (isRetryableUrl(it.url)) {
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
      if (isRetryableUrl(it.url)) {
        acts.push(UI.button('Baixar novamente', { size: 'sm', icon: ICONS.rotateCw, onClick: () => retryItem(it) }));
      }
      acts.push(UI.iconButton(ICONS.trash, { label: 'Remover da lista', size: 'sm', onClick: () => removeItem(it.id) }));
    }

    const prog = active
      ? h('div.dl-bar.lg' + (pct == null && it.state === 'in_progress' ? '.indet' : '') + (it.state === 'paused' ? '.paused' : ''), null,
          h('i', { style: pct != null ? `width:${pct}%` : '' }))
      : null;

    const metaParts = [h('span.dlp-status' + (active ? '.active' : '') + (missing || isErr ? '.err' : ''), null, statusText(it, false))];
    if (host) metaParts.push(h('span.dlp-sep', null, '·'), h('span.dlp-host', { title: it.url }, host));
    if (timeStr) metaParts.push(h('span.dlp-sep', null, '·'), h('span.dlp-time', null, timeStr));
    if (it.source === 'media') metaParts.push(UI.badge('Vídeo', 'accent'));

    return h('div.dlp-card' + (missing ? '.missing' : '') + (active ? '.active' : ''), null,
      h('div.dlp-ico' + (active ? '.active' : '') + (isErr ? '.err' : ''), null, svg(iconFor(it))),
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
    const active = items.filter(isActiveItem);
    const done = items.filter((x) => !isActiveItem(x));
    if (pageSubEl) {
      const parts = [`${items.length} ${items.length === 1 ? 'item' : 'itens'}`];
      if (active.length > 0) {
        const spd = fmtSpeed(totalLiveSpeed());
        parts.push(`${active.length} em andamento${spd ? ` (${spd})` : ''}`);
      }
      const totalBytes = items.reduce((acc, it) => acc + (it.state === 'completed' ? Math.max(Number(it.total) || 0, Number(it.received) || 0) : 0), 0);
      if (totalBytes > 0) parts.push(fmtSize(totalBytes));
      pageSubEl.textContent = parts.join(' · ');
    }
    if (pageClearBtn) pageClearBtn.disabled = done.length === 0;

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
    const visActive = vis.filter(isActiveItem);
    const visRest = vis.filter((x) => !isActiveItem(x));

    if (visActive.length) {
      out.push(h('div.dlp-day', null, 'Em andamento'));
      for (const it of visActive) out.push(buildPageCard(it));
    }

    let curDay = '';
    for (const it of visRest) {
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
    syncWithEngine(items.slice(0, 150), true);

    if (!pageBuilt) {
      pageBuilt = true;
      pageSubEl = h('p.dlp-sub');
      pageClearBtn = UI.button('Limpar lista', {
        variant: 'danger',
        icon: ICONS.trash,
        onClick: clearCompleted,
      });
      pageSearchEl = UI.field({
        placeholder: 'Buscar nos downloads…',
        value: pageQuery,
        icon: ICONS.search,
        onInput: (v) => { pageQuery = v; drawPageList(); },
      });
      pageSearchEl.classList.add('dlp-search');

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
            UI.iconButton(ICONS.rotateCw, {
              label: 'Atualizar e verificar arquivos no disco',
              onClick: () => {
                syncWithEngine(items.slice(0, 200), true);
                toast('Verificando downloads…');
              },
            }),
            UI.button('Abrir pasta', { icon: ICONS.folder, onClick: () => send({ t: 'dlFolder' }) }),
            pageClearBtn)),
        h('div.dlp-toolbar', null, pageSearchEl, seg),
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
        const idx = items.findIndex((x) => x.id === m.id);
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
        if (idx >= 0) items[idx] = it;
        else items.unshift(it);
        if (items.length > 500) items.length = 500;
        speedMap.set(it.id, { bytes: it.received, at: performance.now(), bps: 0 });
        persist(0);
        syncAll();
        Sound.play('pop');
        toast(`Baixando ${it.name}`);
        break;
      }
      case 'progress': {
        const it = items.find((x) => x.id === m.id);
        if (!it) return;
        delete it._bootStale;
        const recv = Number(m.received);
        if (Number.isFinite(recv) && recv >= 0) {
          it.received = recv;
          updateSpeed(it.id, recv);
        }
        if (Number(m.total) > 0) it.total = Number(m.total);
        if (m.path) it.path = m.path;
        if (m.name) it.name = m.name;
        syncAll();
        break;
      }
      case 'state': {
        const it = items.find((x) => x.id === m.id);
        if (!it) return;
        delete it._bootStale;
        const prev = it.state;
        it.state = m.state || it.state;
        if (m.received != null && Number.isFinite(Number(m.received))) it.received = Math.max(0, Number(m.received));
        if (Number(m.total) > 0) it.total = Number(m.total);
        if (m.path) it.path = m.path;
        if (m.name) it.name = m.name;
        it.reason = m.reason || '';
        it.canResume = !!m.canResume;
        if (it.state !== 'in_progress') speedMap.delete(it.id);

        if (it.state === 'completed') {
          if (it.total <= 0 && it.received > 0) it.total = it.received;
          existsMap.set(it.id, true);
          if (prev !== 'completed') {
            if (!popListEl && !body.classList.contains('downloads-view')) unreadDone = true;
            Sound.play('star');
            toast(`Download concluído: ${it.name}`);
          }
        } else if (it.state === 'interrupted' && prev !== 'interrupted') {
          Sound.play('error');
        }
        persist(0);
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
        persist(0);
        syncAll();
        break;
      }
      case 'live': {
        if (!Array.isArray(m.items)) return;
        let changed = false;
        for (const live of m.items) {
          const idx = items.findIndex((x) => x.id === live.id);
          if (idx >= 0) {
            delete items[idx]._bootStale;
            Object.assign(items[idx], live);
          } else {
            items.unshift(live);
          }
          changed = true;
        }
        if (changed) {
          if (items.length > 500) items.length = 500;
          persist(0);
          syncAll();
        }
        break;
      }
      case 'reconcile': {
        let dirty = false;
        if (m.exists && typeof m.exists === 'object') {
          for (const [id, ok] of Object.entries(m.exists)) existsMap.set(id, !!ok);
        }
        if (Array.isArray(m.updates)) {
          for (const u of m.updates) {
            const it = items.find((x) => x.id === u.id);
            if (!it) continue;
            delete it._bootStale;
            if (u.state) it.state = u.state;
            if (Number(u.received) > 0) it.received = Number(u.received);
            if (Number(u.total) > 0) it.total = Number(u.total);
            if (u.reason != null) it.reason = u.reason;
            if (u.canResume != null) it.canResume = !!u.canResume;
            if (it.state !== 'in_progress') speedMap.delete(it.id);
            dirty = true;
          }
        }
        // Limpa qualquer flag _bootStale restante
        for (const it of items) {
          if (it._bootStale) {
            delete it._bootStale;
            if (it.state === 'in_progress' || it.state === 'paused') {
              it.state = 'interrupted';
              it.reason = 'Interrompido';
              it.canResume = false;
              dirty = true;
            }
          }
        }
        if (dirty) persist(0);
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
    // Reconcilia imediatamente com o motor/disco (cura itens travados de sessões anteriores)
    syncWithEngine(items.slice(0, 150), true);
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

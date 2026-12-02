'use strict';
/* ═══════════════════════════ Solas — Cliente WhatsApp Nativo (UI) ═══════════════════════════
 * Rework de robustez:
 * - Zero reconstrução de feed ao baixar mídia, reagir, responder, abrir emoji ou reabrir gaveta
 * - Scroll totalmente travado (ancorado no fim ou na posição exata de leitura)
 * - Zero "nullnull" (appendAll filtra null/false/undefined em 100% dos nós)
 * - Seleção de texto nativa + duplo clique para responder + botão direito nas mensagens
 * - Nomes reais e avatares ao vivo de participantes de grupo (patch in-place)
 * - Player PTT com waveform real, 1x/1.5x/2x, vídeo inline e reupload automático
 */

const WhatsappUI = (() => {
  const WI = {
    wa: ICONS.whatsapp,
    search: ICONS.search,
    dock: ICONS.panelLeft,
    x: ICONS.x,
    plus: ICONS.plus,
    dots: ICONS.ellipsisVertical,
    send: ICONS.send,
    clip: ICONS.paperclip,
    mic: ICONS.mic,
    micFill: ICONS.mic,
    emoji: ICONS.smile,
    react: ICONS.smilePlus,
    chev: ICONS.chevronDown,
    trash: ICONS.trash,
    back: ICONS.arrowLeft,
    file: ICONS.fileText,
    info: ICONS.info,
    down: ICONS.chevronDown,
    download: ICONS.download,
    play: ICONS.playSolid,
    pause: ICONS.pauseSolid,
    pinFill: ICONS.pin,
    pinOff: ICONS.pinOff,
    muteFill: ICONS.volumeX,
    bell: ICONS.bell,
    bellOff: ICONS.bellOff,
    archive: ICONS.archive,
    mailOpen: ICONS.mailOpen,
    check: ICONS.check,
    checkCheck: ICONS.checkCheck,
    clock: ICONS.clock,
    star: ICONS.star,
    starSolid: ICONS.starSolid,
    ban: ICONS.ban,
    reply: ICONS.reply,
    forward: ICONS.forward,
    edit: ICONS.pencil,
    copy: ICONS.copy,
    palette: ICONS.palette,
    refresh: ICONS.rotateCw,
    logOut: ICONS.logOut,
  };

  const QUICK_RX = ['👍', '❤️', '😂', '😮', '😢', '🙏'];
  const EMOJI_CATS = [
    ['Frequentes', ['👍', '❤️', '😂', '🔥', '😍', '🙏', '😭', '🎉', '👀', '😎', '🤔', '👏', '🚀', '💯', '✨', '👌']],
    ['Rostos', ['😀', '😃', '😄', '😁', '😅', '🤣', '😊', '🙂', '😉', '🥰', '😘', '😋', '😜', '🤪', '🥳', '😏', '😒', '😔', '😢', '😤', '😡', '🤯', '😳', '🥺', '😱', '😴', '🫠', '😈', '🤡', '👻', '🤖', '🫡']],
    ['Gestos & Símbolos', ['👋', '✌️', '🤞', '🤙', '👎', '👊', '🙌', '🤝', '💪', '🫶', '✅', '❌', '⚠️', '💬', '📌', '🔒', '⭐', '☕', '🍕', '🎵', '📷', '📎', '💻', '📱']],
  ];
  const AV_COLORS = ['#008069', '#2563eb', '#7c3aed', '#db2777', '#d97706', '#0891b2', '#059669', '#4f46e5'];
  const SPEEDS = [1, 1.5, 2];

  const WA = {
    open: false,
    booted: false,
    shellBuilt: false,
    hasSaved: !!BOOT.waSaved,
    phase: BOOT.waSaved ? 'ready' : 'pair',
    connState: 'disconnected',
    connDetail: '',
    pairTab: 'qr',
    qrSvg: '',
    pairCode: '',
    pairError: '',
    pairBusy: false,

    me: { jid: '', name: '' },
    chats: [],
    chatMap: new Map(),
    messages: new Map(),
    avatars: new Map(),      // jid -> url (compartilhado entre DMs e participantes de grupo!)
    mediaUrls: new Map(),
    mediaLoading: new Set(),
    mediaFailed: new Set(),
    autoplayAudioId: null,
    autoplayVideoId: null,
    typing: new Map(),
    presence: new Map(),
    chatInfo: new Map(),

    activeJid: null,
    renderedFeedJid: null,
    atBottom: true,
    scrollPos: new Map(),    // jid -> { top, atBottom }

    filter: '',
    filterTab: 'all',
    inChatSearch: false,
    inChatQuery: '',
    infoOpen: false,

    replyTo: null,
    editingMsg: null,
    pendingAttach: null,
    emojiOpen: false,
    recording: null,

    modalEl: null,
    ctxEl: null,
  };

  let drawerEl = null, scrimEl = null, lightboxEl = null;
  let refs = {};
  let activeAudio = null;
  let typingSendTimer = 0, typingCleanTimer = 0, avatarBatchDone = false;

  function waSend(op, extra = {}) { send({ t: 'whatsapp', op, ...extra }); }

  // Safe DOM append: NEVER inserts "null" or "false" text nodes!
  function appendAll(el, ...items) {
    for (const it of items.flat()) {
      if (it == null || it === false) continue;
      el.append(it.nodeType ? it : document.createTextNode(String(it)));
    }
    return el;
  }

  function svgEl(icon) {
    return svg(icon);
  }
  function tickSvg(status) {
    return svgEl(status >= 2 ? WI.checkCheck : (status === 1 ? WI.check : WI.clock));
  }

  function hashColor(str) {
    let n = 0;
    for (let i = 0; i < str.length; i++) n = (n * 31 + str.charCodeAt(i)) | 0;
    return AV_COLORS[Math.abs(n) % AV_COLORS.length];
  }

  function initials(name) {
    const clean = (name || '?').replace(/^\+/, '').replace(/^Usuário\s*·\s*/i, '').trim();
    const parts = clean.split(/\s+/).filter(Boolean);
    if (!parts.length) return '?';
    if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
    return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase();
  }

  function fmtChatTime(ts) {
    if (!ts) return '';
    const d = new Date(ts * 1000), now = new Date();
    if (d.toDateString() === now.toDateString()) return d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
    const y = new Date(now); y.setDate(now.getDate() - 1);
    if (d.toDateString() === y.toDateString()) return 'Ontem';
    return d.toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit' });
  }

  function fmtMsgTime(ts) {
    if (!ts) return '';
    return new Date(ts * 1000).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
  }

  function fmtDayLabel(ts) {
    const d = new Date(ts * 1000), now = new Date();
    if (d.toDateString() === now.toDateString()) return 'Hoje';
    const y = new Date(now); y.setDate(now.getDate() - 1);
    if (d.toDateString() === y.toDateString()) return 'Ontem';
    return d.toLocaleDateString('pt-BR', { day: '2-digit', month: 'long', year: 'numeric' });
  }

  function fmtDur(sec) {
    sec = Math.max(0, Math.floor(sec || 0));
    const m = Math.floor(sec / 60), s = sec % 60;
    return `${m}:${s < 10 ? '0' : ''}${s}`;
  }

  function fmtBytes(n) {
    if (!n) return '';
    if (n < 1024) return n + ' B';
    if (n < 1048576) return (n / 1024).toFixed(1) + ' KB';
    return (n / 1048576).toFixed(1) + ' MB';
  }

  function fmtPresence(jid, chat) {
    const tp = WA.typing.get(jid);
    if (tp && tp.until > Date.now()) {
      const act = tp.state === 'recording' ? 'gravando áudio…' : 'digitando…';
      return { text: chat?.isGroup && tp.name ? `${tp.name} está ${act}` : act, live: true };
    }
    if (chat?.isGroup) {
      const info = WA.chatInfo.get(jid);
      const n = info?.participants?.length || chat.participantCount || 0;
      return { text: n > 0 ? `${n} participantes` : 'Clique para dados do grupo', live: false };
    }
    const pr = WA.presence.get(jid);
    if (pr?.online) return { text: 'online', live: true };
    if (pr?.lastSeen) return { text: `visto por último ${fmtChatTime(pr.lastSeen)}`, live: false };
    const bare = (jid || '').split('@')[0];
    return { text: jid.endsWith('@s.whatsapp.net') ? '+' + bare : '', live: false };
  }

  function isDocked() { return !!settings.waDocked; }
  function currentWidth() { return clamp(settings.waWidth || 900, 420, Math.min(1200, innerWidth - leftOffset() - 16)); }
  function leftOffset() {
    const rail = settings.railHidden ? 0 : 52;
    if (settings.orientation === 'side') return rail + (settings.vcollapsed ? 52 : 236);
    return rail || 8;
  }
  function topOffset() { return settings.orientation === 'side' ? 48 : 88; }

  function syncLayoutVars() {
    if (!drawerEl) return;
    const w = currentWidth(), l = leftOffset(), t = topOffset();
    drawerEl.style.setProperty('--wa-w', w + 'px');
    drawerEl.style.setProperty('--wa-left', (isDocked() ? l : l + 4) + 'px');
    drawerEl.style.setProperty('--wa-top', (isDocked() ? t : t + 4) + 'px');
    drawerEl.dataset.waTheme = settings.waTheme || 'glass';
    drawerEl.classList.toggle('docked', isDocked());
    drawerEl.classList.toggle('narrow', w < 740);
    drawerEl.classList.toggle('tiny', w < 540);
    drawerEl.classList.toggle('has-chat', !!WA.activeJid);
  }

  function ensureDom() {
    if (drawerEl) return;
    drawerEl = $('#wa-drawer');
    scrimEl = $('#wa-scrim');
    lightboxEl = $('#wa-lightbox');
    if (scrimEl) scrimEl.addEventListener('click', () => close());
    if (lightboxEl) lightboxEl.addEventListener('click', (e) => { if (e.target === lightboxEl) closeLightbox(); });
  }

  function attachResizeHandle() {
    const rz = h('div.wa-resize', { title: 'Arraste para redimensionar' });
    rz.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      rz.setPointerCapture(e.pointerId);
      drawerEl.classList.add('resizing');
      const startX = e.clientX, startW = drawerEl.getBoundingClientRect().width;
      const mv = (ev) => {
        const maxW = Math.max(420, innerWidth - leftOffset() - (isDocked() ? 240 : 16));
        settings.waWidth = Math.round(clamp(startW + (ev.clientX - startX), 420, Math.min(1200, maxW)));
        syncLayoutVars();
        if (isDocked()) layout(); else BlurSync.kick(80);
      };
      const up = () => {
        drawerEl.classList.remove('resizing');
        rz.removeEventListener('pointermove', mv);
        rz.removeEventListener('pointerup', up);
        rz.removeEventListener('pointercancel', up);
        save('settings'); BlurSync.kick(120);
      };
      rz.addEventListener('pointermove', mv);
      rz.addEventListener('pointerup', up);
      rz.addEventListener('pointercancel', up);
    });
    return rz;
  }

  function renderRailButton() {
    const btn = $('#b-whatsapp');
    if (!btn) return;
    btn.classList.toggle('open', WA.open);
    btn.classList.toggle('connected', WA.connState === 'connected');
    btn.classList.toggle('connecting', WA.connState === 'connecting');
    let total = 0;
    for (const c of WA.chats) if (!c.archived && !c.muted) total += (c.unread || 0);
    const badge = $('#wa-rail-badge');
    if (badge) {
      badge.textContent = total > 99 ? '99+' : (total > 0 ? String(total) : '');
      badge.classList.toggle('show', total > 0);
    }
  }

  function requestBatchAvatars() {
    if (WA.connState !== 'connected' || avatarBatchDone) return;
    const missing = WA.chats.filter((c) => !c.avatar && !WA.avatars.get(c.jid) && !c.archived).slice(0, 24);
    if (!missing.length) return;
    avatarBatchDone = true;
    waSend('batchAvatars', { items: missing.map((c) => ({ jid: c.jid, isGroup: !!c.isGroup })) });
  }

  /* ───────────────────────────── controle rígido de scroll ───────────────────────────── */

  function saveCurrentScroll() {
    if (!WA.activeJid || !refs.feed) return;
    const f = refs.feed;
    const atBottom = (f.scrollHeight - f.scrollTop - f.clientHeight) < 80;
    WA.atBottom = atBottom;
    WA.scrollPos.set(WA.activeJid, { top: f.scrollTop, atBottom });
  }

  function pinBottomIfNeeded() {
    if (!refs.feed) return;
    if (WA.atBottom) {
      refs.feed.scrollTop = refs.feed.scrollHeight;
      refs.jumpBtn?.classList.remove('show');
    }
  }

  function restoreScrollForActiveChat() {
    if (!refs.feed || !WA.activeJid) return;
    const saved = WA.scrollPos.get(WA.activeJid);
    if (!saved || saved.atBottom) {
      WA.atBottom = true;
      refs.feed.scrollTop = refs.feed.scrollHeight;
      requestAnimationFrame(() => { if (refs.feed && WA.atBottom) refs.feed.scrollTop = refs.feed.scrollHeight; });
    } else {
      WA.atBottom = false;
      refs.feed.scrollTop = saved.top;
    }
  }

  function open() {
    ensureDom();
    if (WA.open) return;
    if (typeof Pop !== 'undefined' && Pop.cur) Pop.hide({ instant: true, silent: true });
    if (typeof DiscordUI !== 'undefined' && DiscordUI.isOpen()) DiscordUI.close({ silent: true });
    if (typeof AiUI !== 'undefined' && AiUI.isOpen()) AiUI.close({ silent: true });
    WA.open = true;
    syncLayoutVars();
    drawerEl.classList.add('open');
    scrimEl.classList.toggle('on', !isDocked());
    Sound.play('open');
    if (isDocked()) layout(); else Overlay.sync();
    BlurSync.kick(320);

    // Só constrói a casca se ainda não estiver montada (preserva scroll e estado intactos!)
    if (!WA.shellBuilt || (WA.phase === 'pair' && refs.body) || (WA.phase === 'ready' && !refs.body)) {
      renderAll();
    } else {
      renderFilters();
      renderChatList();
      restoreScrollForActiveChat();
    }
    renderRailButton();

    if (!WA.booted) { WA.booted = true; waSend('connect'); }
    else if (WA.connState === 'disconnected') waSend('connect');
    else requestBatchAvatars();

    if (WA.phase === 'ready' && WA.activeJid) {
      const c = WA.chatMap.get(WA.activeJid);
      if (c && c.unread > 0) { c.unread = 0; waSend('markRead', { jid: WA.activeJid }); renderChatList(); renderRailButton(); }
      setTimeout(() => refs.ta?.focus(), 80);
    }
  }

  function close({ silent = false } = {}) {
    if (!WA.open) return;
    saveCurrentScroll();
    WA.open = false;
    stopRecording(false);
    if (activeAudio) { activeAudio.pause(); activeAudio = null; }
    closeModal(); closeCtx(); closeLightbox();
    if (WA.emojiOpen) { WA.emojiOpen = false; renderComposerSlot(); }
    drawerEl.classList.remove('open');
    scrimEl.classList.remove('on');
    if (!silent) Sound.play('shut');
    if (isDocked()) layout(); else Overlay.sync();
    BlurSync.kick(260);
    renderRailButton();
  }

  function toggle() { WA.open ? close() : open(); }

  function setDocked(val) {
    saveCurrentScroll();
    settings.waDocked = !!val;
    save('settings');
    syncLayoutVars();
    if (WA.open) {
      scrimEl.classList.toggle('on', !isDocked());
      layout();
      Overlay.sync({ focusPage: false });
      BlurSync.kick(280);
    }
    Sound.play('whoosh');
    if (refs.dockBtn) refs.dockBtn.classList.toggle('active', isDocked());
  }

  /* ───────────────────────────── montagem da casca (shell) ───────────────────────────── */

  function renderAll() {
    if (!drawerEl) return;
    syncLayoutVars();
    drawerEl.innerHTML = '';
    refs = {};
    WA.shellBuilt = true;
    WA.renderedFeedJid = null;

    if (WA.phase === 'ready') {
      const body = h('div.wa-body');
      const side = buildSidebar();
      const chat = buildChatShell();
      const infoSlot = h('div', { style: 'display:contents' });
      refs.body = body;
      refs.infoSlot = infoSlot;
      body.append(side, chat, infoSlot);
      drawerEl.append(body);
      renderInfoSlot();
    } else {
      drawerEl.append(
        h('div.wa-pair-hdr', null,
          h('div.wa-brand', null, svgEl(WI.wa, true), h('span', null, 'WhatsApp')),
          h('div.grow'),
          h('button.wa-ib' + (isDocked() ? '.active' : ''), { title: isDocked() ? 'Modo flutuante' : 'Encaixar', onclick: () => setDocked(!isDocked()) }, svgEl(WI.dock)),
          h('button.wa-ib', { title: 'Fechar (Esc)', onclick: () => close() }, svgEl(WI.x)),
        ),
        buildPairView(),
      );
    }
    drawerEl.append(attachResizeHandle());
    renderRailButton();
  }

  function buildPairView() {
    const wrap = h('div.wa-pair');
    const card = h('div.wa-pair-card', null,
      h('h3.wa-pair-title', null, 'Conectar WhatsApp ao Solas'),
      h('p.wa-pair-sub', null, 'Pareie como dispositivo conectado — cliente nativo em Rust, leve e criptografado ponta a ponta.'),
      h('div.wa-pair-tabs', null,
        h('button', { class: WA.pairTab === 'qr' ? 'on' : '', onclick: () => { WA.pairTab = 'qr'; WA.pairError = ''; renderAll(); } }, 'QR Code'),
        h('button', { class: WA.pairTab === 'phone' ? 'on' : '', onclick: () => { WA.pairTab = 'phone'; WA.pairError = ''; renderAll(); } }, 'Código por telefone'),
      ),
    );
    if (WA.pairTab === 'qr') {
      const qrBox = h('div.wa-qr-box');
      if (WA.qrSvg) qrBox.innerHTML = WA.qrSvg;
      else qrBox.append(h('div.wa-qr-loading', null, h('div.wa-spin'), h('span', null, 'Gerando QR Code…')));
      card.append(qrBox, h('p.wa-hint', null, 'No celular: WhatsApp → Dispositivos conectados → Conectar dispositivo e aponte a câmera.'));
    } else {
      const inp = h('input.wa-input', { placeholder: 'Ex: 5511999998888 (DDI + DDD + número)', spellcheck: false });
      const go = () => {
        const phone = inp.value.replace(/\D/g, '');
        if (phone.length < 10) { WA.pairError = 'Informe DDI + DDD + número (ex: 5511999998888).'; renderAll(); return; }
        WA.pairError = ''; WA.pairBusy = true; waSend('pairCode', { phone }); renderAll();
      };
      inp.addEventListener('keydown', (e) => { if (e.key === 'Enter') go(); });
      card.append(h('div.wa-field-row', null, inp, h('button.wa-btn.primary', { onclick: go }, WA.pairBusy ? 'Gerando…' : 'Gerar código')));
      if (WA.pairCode) {
        const fmt = WA.pairCode.length === 8 ? WA.pairCode.slice(0, 4) + '-' + WA.pairCode.slice(4) : WA.pairCode;
        card.append(h('div.wa-code-display', null, fmt), h('p.wa-hint', null, 'No celular: Dispositivos conectados → Conectar com número de telefone e digite o código acima.'));
      } else {
        card.append(h('p.wa-hint', null, 'Digite apenas números com código do país (Brasil: 55).'));
      }
    }
    if (WA.pairError) card.append(h('div.wa-err', null, WA.pairError));
    wrap.append(card);
    return wrap;
  }

  /* ───────────────────────────── coluna esquerda: conversas ───────────────────────────── */

  function buildSidebar() {
    const side = h('aside.wa-side');
    const dot = h('span.wa-conn-dot', {
      class: 'wa-conn-dot ' + WA.connState,
      title: WA.connState === 'connected' ? (WA.me.name || 'Conectado') : (WA.connDetail || 'Desconectado'),
    });
    refs.connDot = dot;

    const hdr = h('div.wa-side-hdr', null,
      h('div.wa-side-title', null, 'Conversas', dot),
      h('div.grow'),
      h('button.wa-ib', { title: 'Nova conversa', onclick: () => openNewChatModal() }, svgEl(WI.plus)),
      h('button.wa-ib', { title: 'Menu do WhatsApp', onclick: (e) => openMainMenu(e) }, svgEl(WI.dots)),
    );

    const sInp = h('input', {
      placeholder: 'Pesquisar ou começar uma nova conversa',
      value: WA.filter,
      oninput: (e) => { WA.filter = e.target.value; renderChatList(); },
    });
    refs.searchInput = sInp;

    const filters = h('div.wa-filters');
    refs.filters = filters;
    const list = h('div.wa-chat-list');
    refs.chatList = list;

    side.append(hdr, h('div.wa-search-wrap', null, h('div.wa-search-box', null, svgEl(WI.search), sInp)), filters, list);
    renderFilters();
    renderChatList();
    return side;
  }

  function renderFilters() {
    if (!refs.filters) return;
    refs.filters.innerHTML = '';
    const pinnedCnt = WA.chats.filter((c) => c.pinned && !c.archived).length;
    const unreadCnt = WA.chats.filter((c) => c.unread > 0 && !c.archived).length;
    const archCnt = WA.chats.filter((c) => c.archived).length;
    const tabs = [
      ['all', 'Todas', 0, false],
      ['pinned', 'Fixadas', pinnedCnt, true],
      ['unread', 'Não lidas', unreadCnt, false],
      ['groups', 'Grupos', 0, false],
      ['archived', 'Arquivadas', archCnt, false],
    ];
    for (const [id, label, cnt, isPin] of tabs) {
      if (id === 'archived' && cnt === 0 && WA.filterTab !== 'archived') continue;
      refs.filters.append(h('button.wa-fchip' + (WA.filterTab === id ? '.on' : ''), {
        onclick: () => { WA.filterTab = id; renderFilters(); renderChatList(); },
      }, isPin ? svgEl(WI.pinFill, true) : null, label, cnt > 0 ? h('span.cnt', null, String(cnt)) : null));
    }
  }

  function avatarUrlFor(jid, hint = '') {
    return hint || WA.avatars.get(jid) || WA.chatMap.get(jid)?.avatar || '';
  }

  function avatarNode(jid, name, size = '', hintUrl = '') {
    const av = h('div.wa-av' + (size ? '.' + size : ''), { 'data-av-jid': jid || '' });
    av.style.background = hashColor(jid || name || '?');
    const url = avatarUrlFor(jid, hintUrl);
    if (url) {
      const img = h('img', { src: url, alt: '', loading: 'lazy' });
      img.onerror = () => { av.innerHTML = ''; av.textContent = initials(name || jid); };
      av.append(img);
    } else {
      av.textContent = initials(name || jid);
    }
    return av;
  }

  function patchAvatarsInDom(jid, url) {
    if (!drawerEl || !jid) return;
    const nodes = drawerEl.querySelectorAll(`.wa-av[data-av-jid="${CSS.escape(jid)}"]`);
    for (const av of nodes) {
      if (url) {
        const cur = av.querySelector('img');
        if (cur && cur.src === url) continue;
        av.innerHTML = '';
        const img = h('img', { src: url, alt: '', loading: 'lazy' });
        av.append(img);
      } else {
        av.innerHTML = '';
        const c = WA.chatMap.get(jid);
        av.textContent = initials(c?.name || jid);
      }
    }
  }

  function renderChatList() {
    if (!refs.chatList) return;
    refs.chatList.innerHTML = '';
    const q = WA.filter.trim().toLowerCase();
    const list = WA.chats.filter((c) => {
      if (WA.filterTab === 'archived') { if (!c.archived) return false; }
      else if (c.archived && !q) return false;
      if (WA.filterTab === 'pinned' && !c.pinned) return false;
      if (WA.filterTab === 'unread' && !(c.unread > 0)) return false;
      if (WA.filterTab === 'groups' && !c.isGroup) return false;
      if (!q) return true;
      return (c.name || '').toLowerCase().includes(q) || (c.jid || '').toLowerCase().includes(q);
    });

    if (!list.length) {
      refs.chatList.append(h('div.wa-chat-empty', null,
        h('span.wa-hint', null, WA.chats.length ? 'Nenhuma conversa neste filtro' : 'Sincronizando conversas…'),
      ));
      return;
    }

    const frag = document.createDocumentFragment();
    for (const c of list) {
      const tp = WA.typing.get(c.jid);
      const typingText = tp && tp.until > Date.now()
        ? (tp.state === 'recording' ? 'gravando áudio…' : 'digitando…')
        : null;
      const cls = 'wa-chat-item' + (WA.activeJid === c.jid ? ' on' : '') + (c.unread > 0 ? ' unread' : '');
      const prevEl = h('span.wa-ci-prev' + (typingText ? '.typing' : ''));
      if (typingText) {
        prevEl.textContent = typingText;
      } else {
        if (c.lastFromMe && c.lastPreview) prevEl.append(h('span.pv-tick', null, svgEl(WI.checkCheck)));
        prevEl.append(document.createTextNode(c.lastPreview || ''));
      }
      const icons = h('span.wa-ci-icons', null,
        c.muted ? svgEl(WI.muteFill, true) : null,
        c.pinned ? svgEl(WI.pinFill, true) : null,
      );
      frag.append(h('div', {
        class: cls,
        onclick: () => selectChat(c.jid),
        oncontextmenu: (e) => { e.preventDefault(); openChatContextMenu(e, c); },
      },
        avatarNode(c.jid, c.name, '', c.avatar),
        h('div.wa-ci-meta', null,
          h('div.wa-ci-top', null,
            h('span.wa-ci-name', null, c.name || c.jid),
            h('span.wa-ci-time' + (c.unread > 0 ? '.unread' : ''), null, fmtChatTime(c.lastTs)),
          ),
          h('div.wa-ci-bot', null,
            prevEl, icons,
            c.unread > 0 ? h('span.wa-ci-unread' + (c.muted ? '.muted' : ''), null, c.unread > 99 ? '99+' : String(c.unread)) : null,
          ),
        ),
      ));
    }
    refs.chatList.append(frag);
  }

  /* ───────────────────────────── coluna direita: slots independentes (zero wipe!) ───────────────────────────── */

  function buildChatShell() {
    const pane = h('section.wa-chat');
    pane.addEventListener('dragover', (e) => { if (!WA.activeJid) return; e.preventDefault(); pane.classList.add('dragover'); });
    pane.addEventListener('dragleave', () => pane.classList.remove('dragover'));
    pane.addEventListener('drop', (e) => {
      pane.classList.remove('dragover');
      if (!WA.activeJid) return;
      const f = e.dataTransfer?.files?.[0];
      if (f) { e.preventDefault(); stageAttachedFile(f); }
    });
    refs.chatPane = pane;
    mountChatForActiveJid();
    return pane;
  }

  function mountChatForActiveJid() {
    if (!refs.chatPane) return;
    refs.chatPane.innerHTML = '';
    syncLayoutVars();

    const chat = WA.activeJid ? WA.chatMap.get(WA.activeJid) : null;
    if (!chat) {
      WA.renderedFeedJid = null;
      refs.feed = null;
      const dockBtn = h('button.wa-ib' + (isDocked() ? '.active' : ''), { title: isDocked() ? 'Modo flutuante' : 'Encaixar ao lado', onclick: () => setDocked(!isDocked()) }, svgEl(WI.dock));
      refs.dockBtn = dockBtn;
      refs.chatPane.append(
        h('div.wa-chat-empty-hdr', null, dockBtn, h('button.wa-ib', { title: 'Fechar (Esc)', onclick: () => close() }, svgEl(WI.x))),
        h('div.wa-chat-empty', null,
          h('div.wa-empty-ico', null, svgEl(WI.wa, true)),
          h('strong', { style: 'font-size:17px' }, 'WhatsApp no Solas'),
          h('span.wa-hint', { style: 'max-width:300px' }, 'Envie e receba mensagens, áudios com waveform, fotos e vídeos com criptografia ponta a ponta em Rust.'),
        ),
      );
      return;
    }

    const pr = fmtPresence(chat.jid, chat);
    const searchBtn = h('button.wa-ib' + (WA.inChatSearch ? '.active' : ''), {
      title: 'Buscar nesta conversa (Ctrl+F)',
      onclick: () => toggleInChatSearch(),
    }, svgEl(WI.search));
    const infoBtn = h('button.wa-ib' + (WA.infoOpen ? '.active' : ''), {
      title: 'Dados da conversa',
      onclick: () => toggleInfoPane(),
    }, svgEl(WI.info));
    const dockBtn = h('button.wa-ib' + (isDocked() ? '.active' : ''), {
      title: isDocked() ? 'Modo flutuante' : 'Encaixar ao lado',
      onclick: () => setDocked(!isDocked()),
    }, svgEl(WI.dock));
    refs.searchBtn = searchBtn;
    refs.infoBtn = infoBtn;
    refs.dockBtn = dockBtn;

    const hdr = h('div.wa-chat-hdr', null,
      h('button.wa-ib.wa-back-btn', {
        title: 'Voltar para conversas',
        onclick: () => { saveCurrentScroll(); WA.activeJid = null; WA.infoOpen = false; mountChatForActiveJid(); renderInfoSlot(); renderChatList(); },
      }, svgEl(WI.back)),
      h('div.wa-ch-click', { onclick: () => toggleInfoPane() },
        avatarNode(chat.jid, chat.name, 'sm', chat.avatar),
        h('div.wa-ch-info', null,
          h('div.wa-ch-title', null, chat.name || chat.jid),
          h('div.wa-ch-sub' + (pr.live ? '.live' : ''), null, pr.text),
        ),
      ),
      searchBtn, infoBtn,
      h('span.wa-hdr-sep'),
      dockBtn,
      h('button.wa-ib', { title: 'Fechar (Esc)', onclick: () => close() }, svgEl(WI.x)),
    );
    refs.chatHdrTitle = hdr.querySelector('.wa-ch-title');
    refs.chatHdrSub = hdr.querySelector('.wa-ch-sub');

    const inSearchSlot = h('div');
    refs.inSearchSlot = inSearchSlot;

    const feedWrap = h('div.wa-feed-wrap');
    const feed = h('div.wa-feed');
    const jumpBtn = h('button.wa-jump-bottom', {
      title: 'Ir para o final',
      onclick: () => {
        WA.atBottom = true;
        feed.scrollTop = feed.scrollHeight;
        jumpBtn.classList.remove('show');
      },
    }, svgEl(WI.down));
    feed.addEventListener('scroll', () => {
      const dist = feed.scrollHeight - feed.scrollTop - feed.clientHeight;
      WA.atBottom = dist < 80;
      if (WA.activeJid) WA.scrollPos.set(WA.activeJid, { top: feed.scrollTop, atBottom: WA.atBottom });
      jumpBtn.classList.toggle('show', dist > 220);
    }, { passive: true });
    feedWrap.append(feed, jumpBtn);
    refs.feed = feed;
    refs.jumpBtn = jumpBtn;

    const replySlot = h('div');
    const attachSlot = h('div');
    const composerSlot = h('div');
    refs.replySlot = replySlot;
    refs.attachSlot = attachSlot;
    refs.composerSlot = composerSlot;

    refs.chatPane.append(hdr, inSearchSlot, feedWrap, replySlot, attachSlot, composerSlot);
    renderInSearchSlot();
    renderReplySlot();
    renderAttachSlot();
    renderComposerSlot();
    renderFullFeed();
  }

  function toggleInChatSearch() {
    WA.inChatSearch = !WA.inChatSearch;
    if (!WA.inChatSearch) WA.inChatQuery = '';
    refs.searchBtn?.classList.toggle('active', WA.inChatSearch);
    renderInSearchSlot();
    renderFullFeed();
    if (WA.inChatSearch) setTimeout(() => refs.inSearchInput?.focus(), 20);
  }

  function renderInSearchSlot() {
    if (!refs.inSearchSlot) return;
    refs.inSearchSlot.innerHTML = '';
    if (!WA.inChatSearch) { refs.inSearchInput = null; refs.inSearchCount = null; return; }
    const inp = h('input', {
      placeholder: 'Buscar mensagens nesta conversa…',
      value: WA.inChatQuery,
      oninput: (e) => { WA.inChatQuery = e.target.value; renderFullFeed(); },
    });
    const cnt = h('span', null, '');
    refs.inSearchInput = inp;
    refs.inSearchCount = cnt;
    refs.inSearchSlot.append(h('div.wa-insearch', null, inp, cnt,
      h('button.wa-ib', { onclick: () => toggleInChatSearch() }, svgEl(WI.x)),
    ));
  }

  function renderReplySlot() {
    if (!refs.replySlot) return;
    refs.replySlot.innerHTML = '';
    if (WA.editingMsg) {
      refs.replySlot.append(h('div.wa-reply-bar.edit', null,
        h('strong', null, 'Editando mensagem'),
        h('span.grow', null, WA.editingMsg.text),
        h('button.wa-ib', { onclick: () => { WA.editingMsg = null; renderReplySlot(); if (refs.ta) { refs.ta.value = ''; syncComposerBtn(); } } }, svgEl(WI.x)),
      ));
    } else if (WA.replyTo) {
      refs.replySlot.append(h('div.wa-reply-bar', null,
        h('strong', null, WA.replyTo.senderName || 'Mensagem'),
        h('span.grow', null, WA.replyTo.text || 'Mídia'),
        h('button.wa-ib', { onclick: () => { WA.replyTo = null; renderReplySlot(); } }, svgEl(WI.x)),
      ));
    }
    pinBottomIfNeeded();
  }

  function renderAttachSlot() {
    if (!refs.attachSlot) return;
    refs.attachSlot.innerHTML = '';
    if (!WA.pendingAttach) return;
    const pa = WA.pendingAttach;
    refs.attachSlot.append(h('div.wa-attach-bar', null,
      pa.previewUrl ? h('img.wa-attach-thumb', { src: pa.previewUrl }) : h('div.wa-attach-thumb', { style: 'display:flex;align-items:center;justify-content:center' }, svgEl(WI.file)),
      h('div.wa-attach-info', null,
        h('div.wa-attach-name', null, pa.filename),
        h('div.wa-attach-sub', null, `${pa.kind.toUpperCase()} · ${fmtBytes(pa.size)} · digite uma legenda opcional e envie`),
      ),
      h('button.wa-ib', { title: 'Remover anexo', onclick: () => { WA.pendingAttach = null; renderAttachSlot(); syncComposerBtn(); } }, svgEl(WI.x)),
    ));
    pinBottomIfNeeded();
  }

  function syncComposerBtn() {
    if (!refs.actionBtn || !refs.ta) return;
    const hasContent = !!refs.ta.value.trim() || !!WA.pendingAttach || !!WA.editingMsg;
    refs.actionBtn.innerHTML = '';
    if (hasContent) {
      refs.actionBtn.title = 'Enviar (Enter)';
      refs.actionBtn.append(svgEl(WI.send));
      refs.actionBtn.onclick = () => submitComposer();
    } else {
      refs.actionBtn.title = 'Gravar mensagem de voz';
      refs.actionBtn.append(svgEl(WI.mic));
      refs.actionBtn.onclick = () => startRecording();
    }
  }

  function renderComposerSlot() {
    if (!refs.composerSlot) return;
    const prevVal = refs.ta ? refs.ta.value : '';
    refs.composerSlot.innerHTML = '';
    const comp = h('div.wa-composer');

    if (WA.recording) {
      const elapsed = Math.floor((Date.now() - WA.recording.startTs) / 1000);
      const timerSpan = h('span', null, fmtDur(elapsed));
      refs.recTimer = timerSpan;
      refs.ta = null; refs.actionBtn = null;
      comp.append(
        h('button.wa-ib.danger', { title: 'Cancelar gravação', onclick: () => stopRecording(false) }, svgEl(WI.trash)),
        h('div.wa-rec-bar', null, h('span.wa-rec-dot'), h('span', null, 'Gravando mensagem de voz…'), h('div.grow'), timerSpan),
        h('button.wa-action-btn', { title: 'Enviar áudio', onclick: () => stopRecording(true) }, svgEl(WI.send)),
      );
      refs.composerSlot.append(comp);
      return;
    }

    const fileInput = h('input', {
      type: 'file', hidden: true,
      onchange: (e) => { const f = e.target.files?.[0]; if (f) stageAttachedFile(f); e.target.value = ''; },
    });

    const ta = h('textarea.wa-ta', {
      rows: 1,
      placeholder: WA.editingMsg ? 'Edite a mensagem…' : (WA.pendingAttach ? 'Adicionar legenda…' : 'Digite uma mensagem'),
    });
    ta.value = WA.editingMsg ? WA.editingMsg.text : prevVal;
    const actionBtn = h('button.wa-action-btn');
    refs.ta = ta;
    refs.actionBtn = actionBtn;
    syncComposerBtn();

    ta.addEventListener('input', () => {
      ta.style.height = 'auto';
      ta.style.height = Math.min(124, Math.max(38, ta.scrollHeight)) + 'px';
      syncComposerBtn();
      notifyTyping();
    });
    ta.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); submitComposer(); }
    });
    ta.addEventListener('paste', (e) => {
      const items = e.clipboardData?.items;
      if (!items) return;
      for (const it of items) {
        if (it.kind === 'file') { const f = it.getAsFile(); if (f) { e.preventDefault(); stageAttachedFile(f); return; } }
      }
    });

    if (WA.emojiOpen) {
      const pop = h('div.wa-emoji-pop');
      for (const [cat, list] of EMOJI_CATS) {
        pop.append(h('div.wa-emoji-cat', null, cat));
        const grid = h('div.wa-emoji-grid');
        for (const em of list) {
          grid.append(h('button', {
            onclick: () => {
              const pos = ta.selectionStart ?? ta.value.length;
              ta.value = ta.value.slice(0, pos) + em + ta.value.slice(pos);
              ta.focus(); ta.selectionStart = ta.selectionEnd = pos + em.length;
              syncComposerBtn();
            },
          }, em));
        }
        pop.append(grid);
      }
      refs.emojiPop = pop;
      comp.append(pop);
    } else {
      refs.emojiPop = null;
    }

    comp.append(
      fileInput,
      h('button.wa-ib' + (WA.emojiOpen ? '.active' : ''), {
        title: 'Emojis',
        onclick: () => { WA.emojiOpen = !WA.emojiOpen; renderComposerSlot(); setTimeout(() => refs.ta?.focus(), 10); },
      }, svgEl(WI.emoji)),
      h('button.wa-ib', { title: 'Anexar foto, vídeo ou arquivo', onclick: () => fileInput.click() }, svgEl(WI.clip)),
      ta,
      actionBtn,
    );
    refs.composerSlot.append(comp);
  }

  /* ───────────────────────────── painel lateral de info ───────────────────────────── */

  function toggleInfoPane() {
    if (!WA.activeJid) return;
    WA.infoOpen = !WA.infoOpen;
    refs.infoBtn?.classList.toggle('active', WA.infoOpen);
    if (WA.infoOpen) waSend('getChatInfo', { jid: WA.activeJid });
    renderInfoSlot();
  }

  function renderInfoSlot() {
    if (!refs.infoSlot) return;
    refs.infoSlot.innerHTML = '';
    if (!WA.infoOpen || !WA.activeJid) return;
    const chat = WA.chatMap.get(WA.activeJid);
    if (!chat) return;
    const info = WA.chatInfo.get(chat.jid);
    const msgs = WA.messages.get(chat.jid) || [];
    const mediaMsgs = msgs.filter((m) => m.media && (m.kind === 'image' || m.kind === 'video' || m.kind === 'document')).slice(-18).reverse();
    const starredMsgs = msgs.filter((m) => m.starred && !m.deleted).slice(-12).reverse();

    const pane = h('aside.wa-info-pane', null,
      h('div.wa-info-hdr', null,
        h('span', null, chat.isGroup ? 'Dados do grupo' : 'Dados do contato'),
        h('div.grow'),
        h('button.wa-ib', { onclick: () => toggleInfoPane() }, svgEl(WI.x)),
      ),
      h('div.wa-info-hero', null,
        avatarNode(chat.jid, chat.name, 'lg', chat.avatar),
        h('div.wa-info-name', null, chat.name || chat.jid),
        h('div.wa-info-sub', null, chat.isGroup ? `${info?.participants?.length || chat.participantCount || 0} participantes` : (chat.jid.endsWith('@s.whatsapp.net') ? '+' + chat.jid.split('@')[0] : '')),
        h('div.wa-info-acts', null,
          h('button.wa-btn', { onclick: () => waSend('pinChat', { jid: chat.jid, pinned: !chat.pinned }) }, chat.pinned ? 'Desafixar' : 'Fixar'),
          h('button.wa-btn', { onclick: () => waSend('muteChat', { jid: chat.jid, muted: !chat.muted }) }, chat.muted ? 'Ativar som' : 'Silenciar'),
          h('button.wa-btn', { onclick: () => waSend('archiveChat', { jid: chat.jid, archived: !chat.archived }) }, chat.archived ? 'Desarquivar' : 'Arquivar'),
        ),
      ),
    );

    const desc = info?.description || chat.description;
    if (desc) pane.append(h('div.wa-info-sec', null, h('h5', null, 'Descrição'), h('div.wa-info-desc', null, desc)));

    if (mediaMsgs.length) {
      const grid = h('div.wa-media-grid');
      for (const m of mediaMsgs) {
        const loaded = WA.mediaUrls.get(m.id);
        const src = loaded || m.media?.thumb;
        const cell = h('div.wa-mg-item', {
          title: m.media?.filename || m.kind,
          onclick: () => {
            if (loaded && m.kind === 'image') openLightbox(loaded, m.media?.filename || 'imagem.jpg');
            else requestMedia(m, m.kind === 'document', false);
          },
        });
        if (src && m.kind !== 'document') cell.append(h('img', { src }));
        else cell.append(svgEl(m.kind === 'video' ? WI.play : WI.file));
        grid.append(cell);
      }
      pane.append(h('div.wa-info-sec', null, h('h5', null, `Mídia e docs (${mediaMsgs.length})`), grid));
    }

    if (starredMsgs.length) {
      const sSec = h('div.wa-info-sec', null, h('h5', null, `Favoritas (${starredMsgs.length})`));
      for (const sm of starredMsgs) {
        sSec.append(h('div.wa-star-item', { onclick: () => jumpToQuoted(sm.id) },
          h('span.wa-star-ico', null, svgEl(WI.starSolid)),
          h('span', null, `${sm.text || sm.kind} · ${fmtChatTime(sm.ts)}`),
        ));
      }
      pane.append(sSec);
    }

    if (chat.isGroup && info?.participants?.length) {
      const pSec = h('div.wa-info-sec', null, h('h5', null, `Participantes (${info.participants.length})`));
      for (const p of info.participants.slice(0, 80)) {
        pSec.append(h('div.wa-part-row', {
          onclick: () => { if (p.jid?.endsWith('@s.whatsapp.net')) waSend('startChat', { phone: p.jid.split('@')[0] }); },
        },
          avatarNode(p.jid, p.name, 'xs', p.avatar),
          h('span.wa-part-name', null, p.name || p.jid),
          (p.admin || p.superAdmin) ? h('span.wa-part-adm', null, p.superAdmin ? 'Criador' : 'Admin') : null,
        ));
      }
      pane.append(pSec);
    }
    refs.infoSlot.append(pane);
  }

  /* ───────────────────────────── feed de mensagens + patch in-place ───────────────────────────── */

  function renderFormattedText(parent, text, highlight = '', mentions = null) {
    const blocks = text.split(/(```[\s\S]*?```)/g);
    for (const blk of blocks) {
      if (blk.startsWith('```') && blk.endsWith('```') && blk.length >= 6) {
        parent.append(h('pre', null, blk.slice(3, -3).replace(/^\n/, '')));
        continue;
      }
      const re = /(https?:\/\/[^\s<]+|@\d{8,18}|`[^`\n]+`|\*[^*\n]+\*|_[^_\n]+_|~[^~\n]+~)/g;
      let last = 0, m;
      const appendPlain = (str) => {
        if (!str) return;
        if (!highlight) { parent.append(document.createTextNode(str)); return; }
        const low = str.toLowerCase(), hq = highlight.toLowerCase();
        let pos = 0, idx;
        while ((idx = low.indexOf(hq, pos)) !== -1) {
          if (idx > pos) parent.append(document.createTextNode(str.slice(pos, idx)));
          parent.append(h('mark.wa-mark', null, str.slice(idx, idx + highlight.length)));
          pos = idx + highlight.length;
        }
        if (pos < str.length) parent.append(document.createTextNode(str.slice(pos)));
      };
      while ((m = re.exec(blk)) !== null) {
        if (m.index > last) appendPlain(blk.slice(last, m.index));
        const tok = m[1];
        if (tok.startsWith('http://') || tok.startsWith('https://')) {
          parent.append(h('a', { href: tok, onclick: (e) => { e.preventDefault(); newTab(tok); } }, tok));
        } else if (tok.startsWith('@')) {
          const digits = tok.slice(1);
          const info = mentions && mentions[digits];
          const label = info?.name ? '@' + info.name : tok;
          const mEl = h('span.wa-mention' + (info?.isMe ? '.me' : ''), {
            onclick: (e) => {
              if (info?.jid && info.jid.endsWith('@s.whatsapp.net') && !info.isMe) {
                e.stopPropagation();
                waSend('startChat', { phone: info.jid.split('@')[0] });
              }
            },
          }, label);
          parent.append(mEl);
        } else if (tok.startsWith('`')) parent.append(h('code', null, tok.slice(1, -1)));
        else if (tok.startsWith('*')) parent.append(h('strong', null, tok.slice(1, -1)));
        else if (tok.startsWith('_')) parent.append(h('em', null, tok.slice(1, -1)));
        else if (tok.startsWith('~')) parent.append(h('s', null, tok.slice(1, -1)));
        last = re.lastIndex;
      }
      if (last < blk.length) appendPlain(blk.slice(last));
    }
  }

  function renderFullFeed() {
    if (!refs.feed || !WA.activeJid) return;
    WA.renderedFeedJid = WA.activeJid;
    refs.feed.innerHTML = '';

    const chat = WA.chatMap.get(WA.activeJid);
    const allMsgs = WA.messages.get(WA.activeJid) || [];
    const q = WA.inChatSearch ? WA.inChatQuery.trim() : '';
    const msgs = q ? allMsgs.filter((m) => (m.text || '').toLowerCase().includes(q.toLowerCase())) : allMsgs;
    if (refs.inSearchCount) refs.inSearchCount.textContent = q ? `${msgs.length} resultado(s)` : '';

    if (!msgs.length) {
      refs.feed.append(h('div.wa-chat-empty', null,
        h('span.wa-hint', null, q ? 'Nenhuma mensagem encontrada para essa busca.' : 'Nenhuma mensagem carregada nesta conversa ainda.'),
      ));
      return;
    }

    const frag = document.createDocumentFragment();
    let lastDay = '', prev = null;
    for (const m of msgs) {
      if (m.senderAvatar && m.sender) WA.avatars.set(m.sender, m.senderAvatar);
      const day = m.ts ? new Date(m.ts * 1000).toDateString() : '';
      const newDay = day && day !== lastDay;
      if (newDay) { lastDay = day; frag.append(h('div.wa-day-sep', null, fmtDayLabel(m.ts))); }
      const grouped = !newDay && prev && prev.fromMe === m.fromMe && prev.sender === m.sender && Math.abs((m.ts || 0) - (prev.ts || 0)) < 240;
      frag.append(buildMsgLine(m, chat, !grouped, q));
      prev = m;
    }
    refs.feed.append(frag);
    restoreScrollForActiveChat();

    // Auto-download silencioso das últimas 8 imagens/figurinhas (sem nunca reconstruir o feed!)
    if (!q) {
      let autoCount = 0;
      for (let i = msgs.length - 1; i >= 0 && autoCount < 8; i--) {
        const m = msgs[i];
        if (!m.media || !m.media.canDownload || WA.mediaUrls.has(m.id) || WA.mediaLoading.has(m.id) || WA.mediaFailed.has(m.id)) continue;
        if (m.kind === 'sticker' || (m.kind === 'image' && (!m.media.size || m.media.size < 2_500_000))) {
          autoCount++;
          WA.mediaLoading.add(m.id);
          waSend('downloadMedia', { jid: m.chat, msgId: m.id, save: false, silent: true });
        }
      }
    }
  }

  /// Atualiza UM ÚNICO nó de mensagem in-place sem jamais resetar o scroll do feed!
  function patchSingleMessage(jid, msgId) {
    if (!refs.feed || WA.activeJid !== jid) return;
    const oldEl = refs.feed.querySelector(`.wa-msg-line[data-mid="${CSS.escape(msgId)}"]`);
    if (!oldEl) return;
    const list = WA.messages.get(jid) || [];
    const m = list.find((x) => x.id === msgId);
    if (!m) return;

    const f = refs.feed;
    const wasBottom = WA.atBottom || (f.scrollHeight - f.scrollTop - f.clientHeight) < 80;
    const prevTop = f.scrollTop;
    const prevHeight = f.scrollHeight;
    const oldRect = oldEl.getBoundingClientRect();
    const feedRect = f.getBoundingClientRect();
    const isAboveViewport = oldRect.bottom < feedRect.top + 10;

    const isHead = oldEl.classList.contains('head');
    const q = WA.inChatSearch ? WA.inChatQuery.trim() : '';
    const freshEl = buildMsgLine(m, WA.chatMap.get(jid), isHead, q);
    oldEl.replaceWith(freshEl);

    if (wasBottom) {
      WA.atBottom = true;
      f.scrollTop = f.scrollHeight;
    } else if (isAboveViewport) {
      f.scrollTop = prevTop + (f.scrollHeight - prevHeight);
    } else {
      f.scrollTop = prevTop;
    }
  }

  /// Anexa UMA nova mensagem ao final do feed sem destruir as mensagens existentes!
  function appendSingleMessage(m) {
    if (!refs.feed || WA.activeJid !== m.chat) return;
    if (WA.inChatSearch && WA.inChatQuery.trim()) { renderFullFeed(); return; }
    // Se já existe na tela, só atualiza in-place
    if (refs.feed.querySelector(`.wa-msg-line[data-mid="${CSS.escape(m.id)}"]`)) {
      patchSingleMessage(m.chat, m.id);
      return;
    }
    // Remove placeholder vazio se existir
    refs.feed.querySelector('.wa-chat-empty')?.remove();

    const list = WA.messages.get(m.chat) || [];
    const idx = list.findIndex((x) => x.id === m.id);
    const prev = idx > 0 ? list[idx - 1] : null;
    const day = m.ts ? new Date(m.ts * 1000).toDateString() : '';
    const prevDay = prev?.ts ? new Date(prev.ts * 1000).toDateString() : '';
    const newDay = day && day !== prevDay;
    if (newDay) refs.feed.append(h('div.wa-day-sep', null, fmtDayLabel(m.ts)));
    const grouped = !newDay && prev && prev.fromMe === m.fromMe && prev.sender === m.sender && Math.abs((m.ts || 0) - (prev.ts || 0)) < 240;

    const shouldStick = WA.atBottom || m.fromMe;
    refs.feed.append(buildMsgLine(m, WA.chatMap.get(m.chat), !grouped, ''));
    if (shouldStick) {
      WA.atBottom = true;
      refs.feed.scrollTop = refs.feed.scrollHeight;
    }
  }

  function jumpToQuoted(msgId) {
    if (!refs.feed) return;
    const el = refs.feed.querySelector(`.wa-msg-line[data-mid="${CSS.escape(msgId)}"] .wa-msg-row`);
    if (!el) { toast('Mensagem fora do histórico carregado'); return; }
    el.scrollIntoView({ behavior: 'smooth', block: 'center' });
    el.classList.add('flash');
    setTimeout(() => el.classList.remove('flash'), 1400);
  }

  function startReply(m) {
    WA.editingMsg = null;
    WA.replyTo = { id: m.id, sender: m.sender, senderName: m.fromMe ? 'Você' : (m.senderName || 'Contato'), text: m.text || m.kind };
    renderReplySlot();
    setTimeout(() => refs.ta?.focus(), 20);
  }

  function buildMetaContent(m) {
    const frag = document.createDocumentFragment();
    if (m.starred && !m.deleted) frag.append(h('span.wa-star-ico', null, svgEl(WI.starSolid)));
    if (m.edited && !m.deleted) frag.append(h('span', null, 'Editada '));
    frag.append(h('span', null, fmtMsgTime(m.ts)));
    if (m.fromMe) {
      frag.append(h('span.wa-ticks' + (m.status >= 3 ? '.read' : ''), null, tickSvg(m.status)));
    }
    return frag;
  }

  function buildMsgLine(m, chat, isHead, highlight = '') {
    const isGroup = !!chat?.isGroup;
    const hasRx = !!(m.reactions && m.reactions.length);
    const line = h('div.wa-msg-line' + (m.fromMe ? '.me' : '') + (isHead ? '.head' : '.cont') + (hasRx ? '.has-rx' : ''), {
      'data-mid': m.id,
    });

    if (isGroup && !m.fromMe) {
      const avSlot = h('div.wa-grp-av');
      if (isHead) avSlot.append(avatarNode(m.sender, m.senderName, 'xs', m.senderAvatar));
      line.append(avSlot);
    }

    const row = h('div.wa-msg-row');
    const isSticker = m.kind === 'sticker' && !m.deleted;
    const isMediaOnly = !m.deleted && !m.text && (m.kind === 'image' || m.kind === 'video') && !m.quote && !(isGroup && !m.fromMe && isHead);
    const isAudio = m.kind === 'audio' && !m.deleted && !!m.media;

    const bubble = h('div.wa-bubble' + (m.deleted ? '.deleted' : '') + (isMediaOnly ? '.media-only' : '') + (isSticker ? '.sticker-bubble' : ''));

    // Duplo clique na bolha entra em modo Resposta (igual WhatsApp Desktop!)
    if (!m.deleted) {
      bubble.addEventListener('dblclick', (e) => {
        if (e.target.closest('a, button, input, video, audio, .wa-wave, .wa-media-img, .wa-doc-card')) return;
        window.getSelection()?.removeAllRanges();
        startReply(m);
      });
      // Botão direito na bolha abre menu da mensagem (se não houver texto selecionado)
      bubble.addEventListener('contextmenu', (e) => {
        const sel = window.getSelection()?.toString();
        if (sel && sel.trim().length > 0) return; // deixa copiar texto selecionado normalmente
        e.preventDefault();
        openMessageMenuAt(e.clientX, e.clientY, m, false);
      });
    }

    if (!m.fromMe && isGroup && isHead && m.senderName && !isSticker) {
      const sn = h('div.wa-sender', { 'data-sender': m.sender }, m.senderName);
      sn.style.color = hashColor(m.sender || m.senderName);
      bubble.append(sn);
    }

    if (m.deleted) {
      bubble.append(h('div.wa-body-txt', null,
        h('div.wa-text.wa-del-txt', null, svgEl(WI.ban), h('span', null, 'Mensagem apagada')),
        h('span.wa-meta-spacer'),
        h('span.wa-meta', null, buildMetaContent(m)),
      ));
    } else if (isAudio) {
      if (m.quote?.text) bubble.append(buildQuoteNode(m.quote));
      bubble.append(buildPttPlayer(m, chat));
    } else {
      if (m.quote?.text) bubble.append(buildQuoteNode(m.quote));
      if (m.media) bubble.append(buildMediaNode(m, isMediaOnly));
      if (m.text) {
        const body = h('div.wa-body-txt');
        const tx = h('div.wa-text');
        renderFormattedText(tx, m.text, highlight, m.mentions);
        body.append(tx, h('span.wa-meta-spacer' + ((m.edited || m.starred) ? '.wide' : '')), h('span.wa-meta', null, buildMetaContent(m)));
        bubble.append(body);
      } else if (!isMediaOnly) {
        bubble.append(h('div.wa-meta.static', null, buildMetaContent(m)));
      }
    }

    if (!m.deleted) {
      const tools = h('div.wa-bubble-tools', null,
        h('button.wa-bt', { title: 'Reagir', onclick: (e) => { e.stopPropagation(); const r = e.currentTarget.getBoundingClientRect(); openMessageMenuAt(r.left, r.bottom + 4, m, true); } }, svgEl(WI.react)),
        h('button.wa-bt', { title: 'Opções da mensagem', onclick: (e) => { e.stopPropagation(); const r = e.currentTarget.getBoundingClientRect(); openMessageMenuAt(r.left, r.bottom + 4, m, false); } }, svgEl(WI.chev)),
      );
      bubble.append(tools);
    }

    if (hasRx) {
      const counts = new Map();
      for (const r of m.reactions) counts.set(r.emoji, (counts.get(r.emoji) || 0) + 1);
      const rxRow = h('div.wa-rx-row');
      for (const [emoji, count] of counts) {
        rxRow.append(h('button.wa-rx-pill', {
          onclick: () => waSend('react', { jid: m.chat, msgId: m.id, sender: m.sender, fromMe: m.fromMe, emoji }),
        }, count > 1 ? `${emoji} ${count}` : emoji));
      }
      bubble.append(rxRow);
    }

    row.append(bubble);
    line.append(row);
    return line;
  }

  function buildQuoteNode(q) {
    const qEl = h('div.wa-quote', { title: 'Ir para a mensagem citada', onclick: () => jumpToQuoted(q.id) });
    if (q.senderName) {
      const au = h('div.wa-quote-author', { 'data-sender': q.sender || '' }, q.senderName);
      au.style.color = hashColor(q.sender || q.senderName);
      qEl.append(au);
    }
    qEl.append(h('div.wa-quote-txt', null, q.text));
    return qEl;
  }

  /* ───────── Player PTT com waveform real ───────── */

  function sampleWaveform(raw, msgId, bars = 36) {
    if (Array.isArray(raw) && raw.length >= 4) {
      const out = [];
      for (let i = 0; i < bars; i++) {
        const idx = Math.floor((i / bars) * raw.length);
        out.push(Math.max(12, Math.min(100, raw[idx] || 15)));
      }
      return out;
    }
    let seed = 0;
    for (let i = 0; i < msgId.length; i++) seed = (seed * 33 + msgId.charCodeAt(i)) | 0;
    const out = [];
    for (let i = 0; i < bars; i++) {
      seed = (seed * 1664525 + 1013904223) | 0;
      const env = Math.sin((i / (bars - 1)) * Math.PI);
      const val = 18 + Math.abs(seed % 70) * (0.45 + 0.55 * env);
      out.push(Math.round(Math.min(96, Math.max(14, val))));
    }
    return out;
  }

  function buildPttPlayer(m, chat) {
    const md = m.media;
    const dataUrl = WA.mediaUrls.get(m.id);
    const loading = WA.mediaLoading.has(m.id);
    const bars = sampleWaveform(md.waveform, m.id, 36);

    const playBtn = h('button.wa-ptt-play', { title: 'Reproduzir áudio' });
    const setPlayIcon = (state) => {
      playBtn.innerHTML = '';
      if (state === 'loading') playBtn.append(h('div.wa-spin.sm'));
      else if (state === 'pause') playBtn.append(svgEl(WI.pause, true));
      else playBtn.append(svgEl(WI.play, true));
    };
    setPlayIcon(loading ? 'loading' : 'play');

    const waveEl = h('div.wa-wave');
    const barEls = [];
    for (const v of bars) {
      const b = h('span.wa-wbar');
      b.style.height = Math.max(4, Math.round((v / 100) * 24)) + 'px';
      waveEl.append(b);
      barEls.push(b);
    }
    const dotEl = h('span.wa-wdot');
    dotEl.style.left = '0%';
    waveEl.append(dotEl);

    const timeEl = h('span', null, fmtDur(md.duration));
    const foot = h('div.wa-ptt-foot', null, timeEl, h('span.wa-ptt-meta', null, buildMetaContent(m)));

    const rightBox = h('div.wa-ptt-right');
    const avJid = m.fromMe ? (WA.me.jid || 'me') : m.sender;
    const avName = m.fromMe ? (WA.me.name || 'Você') : (m.senderName || chat?.name);
    const avHint = m.fromMe ? '' : m.senderAvatar;
    const renderAvatarMode = () => {
      rightBox.innerHTML = '';
      rightBox.append(avatarNode(avJid, avName, 'md', avHint), h('span.wa-ptt-mic', null, svgEl(WI.micFill, true)));
    };
    let speedIdx = 0, audio = null;
    const renderSpeedMode = () => {
      rightBox.innerHTML = '';
      const sp = h('button.wa-ptt-speed', {
        title: 'Alterar velocidade',
        onclick: (e) => {
          e.stopPropagation();
          speedIdx = (speedIdx + 1) % SPEEDS.length;
          if (audio) audio.playbackRate = SPEEDS[speedIdx];
          sp.textContent = SPEEDS[speedIdx] + '×';
        },
      }, SPEEDS[speedIdx] + '×');
      rightBox.append(sp);
    };
    renderAvatarMode();

    const paintProgress = (pct) => {
      pct = Math.max(0, Math.min(1, pct));
      dotEl.style.left = (pct * 100).toFixed(1) + '%';
      const cut = Math.floor(pct * barEls.length);
      for (let i = 0; i < barEls.length; i++) barEls[i].classList.toggle('played', i <= cut && pct > 0);
    };

    const initAudio = (url, startPlaying) => {
      if (!audio) {
        audio = new Audio(url);
        audio.playbackRate = SPEEDS[speedIdx];
        audio.onplay = () => {
          if (activeAudio && activeAudio !== audio) activeAudio.pause();
          activeAudio = audio;
          setPlayIcon('pause'); renderSpeedMode();
        };
        audio.onpause = () => { setPlayIcon('play'); renderAvatarMode(); };
        audio.onended = () => { setPlayIcon('play'); renderAvatarMode(); paintProgress(0); timeEl.textContent = fmtDur(audio.duration || md.duration); };
        audio.ontimeupdate = () => {
          const d = (isFinite(audio.duration) && audio.duration > 0) ? audio.duration : (md.duration || 1);
          paintProgress(audio.currentTime / d);
          timeEl.textContent = fmtDur(audio.currentTime);
        };
        audio.onloadedmetadata = () => {
          if (isFinite(audio.duration) && audio.duration > 0 && audio.paused) timeEl.textContent = fmtDur(audio.duration);
        };
      }
      if (startPlaying) {
        if (audio.paused) audio.play().catch(() => toast('Não foi possível reproduzir este áudio'));
        else audio.pause();
      }
    };

    const triggerPlay = () => {
      const url = WA.mediaUrls.get(m.id);
      if (url) { initAudio(url, true); return; }
      WA.autoplayAudioId = m.id;
      setPlayIcon('loading');
      requestMedia(m, false, false);
    };

    playBtn.onclick = triggerPlay;
    waveEl.onclick = (e) => {
      const rect = waveEl.getBoundingClientRect();
      const pct = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
      if (!audio && WA.mediaUrls.get(m.id)) initAudio(WA.mediaUrls.get(m.id), false);
      if (audio) {
        const d = (isFinite(audio.duration) && audio.duration > 0) ? audio.duration : (md.duration || 0);
        if (d > 0) { audio.currentTime = pct * d; paintProgress(pct); timeEl.textContent = fmtDur(audio.currentTime); }
      } else {
        triggerPlay();
      }
    };

    if (dataUrl && WA.autoplayAudioId === m.id) {
      WA.autoplayAudioId = null;
      setTimeout(() => initAudio(dataUrl, true), 20);
    }

    return h('div.wa-ptt', null, playBtn, h('div.wa-ptt-mid', null, waveEl, foot), rightBox);
  }

  function buildMediaNode(m, overlayMeta) {
    const md = m.media;
    const dataUrl = WA.mediaUrls.get(m.id);
    const loading = WA.mediaLoading.has(m.id);
    const failed = WA.mediaFailed.has(m.id);

    if (md.kind === 'image' || md.kind === 'sticker') {
      const box = h('div.wa-media-box' + (md.kind === 'sticker' ? '.wa-media-stk' : ''));
      if (dataUrl) {
        const img = h('img.wa-media-img' + (md.kind === 'sticker' ? '.wa-media-stk' : ''), {
          src: dataUrl,
          onclick: () => openLightbox(dataUrl, md.filename || 'imagem.jpg'),
        });
        img.onload = () => pinBottomIfNeeded();
        box.append(img);
      } else if (md.thumb) {
        const img = h('img.wa-media-img' + (loading ? '.soft' : ''), {
          src: md.thumb,
          onclick: () => requestMedia(m, false, false),
        });
        img.onload = () => pinBottomIfNeeded();
        box.append(img);
        if (loading) box.append(h('div.wa-media-center-btn', null, h('div.wa-spin')));
        else if (failed) box.append(h('button.wa-media-center-btn', { title: 'Tentar baixar novamente', onclick: () => requestMedia(m, false, false) }, svgEl(WI.download)));
      } else {
        box.append(h('div.wa-media-fallback', { onclick: () => requestMedia(m, false, false) },
          loading ? h('div.wa-spin') : h('span', null, md.kind === 'sticker' ? 'Carregar figurinha' : 'Toque para carregar imagem'),
        ));
      }
      if (overlayMeta) box.append(h('span.wa-meta.overlay', null, buildMetaContent(m)));
      return box;
    }

    if (md.kind === 'video') {
      const box = h('div.wa-media-box');
      if (dataUrl) {
        const auto = WA.autoplayVideoId === m.id;
        if (auto) WA.autoplayVideoId = null;
        const vid = h('video.wa-media-vid', { controls: true, autoplay: auto, src: dataUrl });
        vid.onloadedmetadata = () => pinBottomIfNeeded();
        box.append(vid);
      } else {
        if (md.thumb) {
          const img = h('img.wa-media-img' + (loading ? '.soft' : ''), { src: md.thumb, onclick: () => { WA.autoplayVideoId = m.id; requestMedia(m, false, false); } });
          img.onload = () => pinBottomIfNeeded();
          box.append(img);
        } else {
          box.append(h('div.wa-media-fallback', { onclick: () => { WA.autoplayVideoId = m.id; requestMedia(m, false, false); } }, 'Vídeo'));
        }
        box.append(h('button.wa-media-center-btn', {
          title: 'Reproduzir vídeo',
          onclick: () => { WA.autoplayVideoId = m.id; requestMedia(m, false, false); },
        }, loading ? h('div.wa-spin') : svgEl(WI.play, true)));
        const infoTxt = [md.duration ? fmtDur(md.duration) : '', fmtBytes(md.size)].filter(Boolean).join(' · ');
        if (infoTxt) box.append(h('span.wa-vid-pill', null, infoTxt));
        if (overlayMeta) box.append(h('span.wa-meta.overlay', null, buildMetaContent(m)));
      }
      return box;
    }

    return h('div.wa-doc-card', { onclick: () => requestMedia(m, true, false) },
      h('div.wa-doc-ico', null, loading ? h('div.wa-spin.sm') : svgEl(WI.file)),
      h('div', { style: 'min-width:0;flex:1' },
        h('div.wa-doc-name', null, md.filename || 'Documento'),
        h('div.wa-doc-size', null, loading ? 'Baixando…' : [fmtBytes(md.size), 'Clique para salvar'].filter(Boolean).join(' · ')),
      ),
    );
  }

  function requestMedia(m, saveToDownloads, silent = false) {
    if (WA.mediaLoading.has(m.id)) return;
    WA.mediaFailed.delete(m.id);
    WA.mediaLoading.add(m.id);
    patchSingleMessage(m.chat, m.id);
    waSend('downloadMedia', { jid: m.chat, msgId: m.id, save: !!saveToDownloads, silent: !!silent });
  }

  /* ───────────────────────────── ações & gravação PTT ───────────────────────────── */

  function selectChat(jid) {
    if (WA.activeJid === jid && WA.renderedFeedJid === jid) return;
    saveCurrentScroll();
    WA.activeJid = jid;
    WA.replyTo = null;
    WA.editingMsg = null;
    WA.pendingAttach = null;
    WA.inChatSearch = false;
    WA.inChatQuery = '';
    WA.emojiOpen = false;
    WA.atBottom = true;
    WA.scrollPos.set(jid, { top: 0, atBottom: true });

    const chat = WA.chatMap.get(jid);
    if (chat && chat.unread > 0) { chat.unread = 0; waSend('markRead', { jid }); }
    waSend('getMessages', { jid, limit: 150 });
    if (WA.infoOpen) waSend('getChatInfo', { jid });

    renderChatList();
    renderFilters();
    renderRailButton();
    mountChatForActiveJid();
    renderInfoSlot();
    setTimeout(() => refs.ta?.focus(), 50);
  }

  function submitComposer() {
    if (!WA.activeJid) return;
    const text = refs.ta?.value.trim() || '';

    if (WA.editingMsg) {
      if (!text) return;
      waSend('editMessage', { jid: WA.activeJid, msgId: WA.editingMsg.id, text });
      WA.editingMsg = null;
      if (refs.ta) { refs.ta.value = ''; refs.ta.style.height = '38px'; }
      renderReplySlot(); syncComposerBtn();
      setTimeout(() => refs.ta?.focus(), 20);
      return;
    }
    if (WA.pendingAttach) {
      const pa = WA.pendingAttach; WA.pendingAttach = null;
      waSend('sendMedia', {
        jid: WA.activeJid, kind: pa.kind, mime: pa.mime, filename: pa.filename,
        dataB64: pa.dataB64, caption: text, ptt: false, duration: 0, waveform: [],
      });
      if (refs.ta) { refs.ta.value = ''; refs.ta.style.height = '38px'; }
      renderAttachSlot(); syncComposerBtn();
      toast('Enviando mídia…');
      setTimeout(() => refs.ta?.focus(), 20);
      return;
    }
    if (!text) return;
    const payload = { jid: WA.activeJid, text };
    if (WA.replyTo) {
      payload.replyToId = WA.replyTo.id;
      payload.replyToSender = WA.replyTo.sender;
      payload.replyToText = WA.replyTo.text;
    }
    waSend('sendText', payload);
    WA.replyTo = null;
    if (refs.ta) { refs.ta.value = ''; refs.ta.style.height = '38px'; }
    if (WA.emojiOpen) { WA.emojiOpen = false; renderComposerSlot(); }
    else syncComposerBtn();
    renderReplySlot();
    clearTimeout(typingSendTimer); typingSendTimer = 0;
    waSend('typing', { jid: WA.activeJid, state: 'paused' });
    setTimeout(() => refs.ta?.focus(), 20);
  }

  function notifyTyping() {
    if (!WA.activeJid) return;
    if (!typingSendTimer) waSend('typing', { jid: WA.activeJid, state: 'composing' });
    clearTimeout(typingSendTimer);
    typingSendTimer = setTimeout(() => { typingSendTimer = 0; if (WA.activeJid) waSend('typing', { jid: WA.activeJid, state: 'paused' }); }, 3500);
  }

  function stageAttachedFile(file) {
    if (!WA.activeJid) return;
    if (file.size > 20 * 1024 * 1024) { toast('Arquivo muito grande (máx. 20 MB)'); return; }
    const reader = new FileReader();
    reader.onload = () => {
      const res = String(reader.result || '');
      const idx = res.indexOf(',');
      if (idx < 0) return;
      const mime = file.type || 'application/octet-stream';
      let kind = 'document';
      if (mime.startsWith('image/')) kind = 'image';
      else if (mime.startsWith('video/')) kind = 'video';
      else if (mime.startsWith('audio/')) kind = 'audio';
      WA.pendingAttach = {
        kind, mime, filename: file.name || 'anexo', size: file.size,
        dataB64: res.slice(idx + 1), previewUrl: kind === 'image' ? res : '',
      };
      renderAttachSlot();
      syncComposerBtn();
      setTimeout(() => refs.ta?.focus(), 20);
    };
    reader.readAsDataURL(file);
  }

  async function startRecording() {
    if (!WA.activeJid || WA.recording) return;
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      const mime = MediaRecorder.isTypeSupported('audio/ogg; codecs=opus')
        ? 'audio/ogg; codecs=opus'
        : (MediaRecorder.isTypeSupported('audio/webm; codecs=opus') ? 'audio/webm; codecs=opus' : '');
      const mr = mime ? new MediaRecorder(stream, { mimeType: mime }) : new MediaRecorder(stream);
      const chunks = [];
      mr.ondataavailable = (e) => { if (e.data && e.data.size > 0) chunks.push(e.data); };

      let actx = null, analyser = null, freqBuf = null;
      const samples = [];
      try {
        actx = new AudioContext();
        const src = actx.createMediaStreamSource(stream);
        analyser = actx.createAnalyser(); analyser.fftSize = 256;
        src.connect(analyser);
        freqBuf = new Uint8Array(analyser.frequencyBinCount);
      } catch (_) {}

      mr.start();
      const startTs = Date.now();
      const timer = setInterval(() => {
        if (refs.recTimer) refs.recTimer.textContent = fmtDur((Date.now() - startTs) / 1000);
        if (analyser && freqBuf) {
          analyser.getByteTimeDomainData(freqBuf);
          let peak = 0;
          for (let i = 0; i < freqBuf.length; i++) peak = Math.max(peak, Math.abs(freqBuf[i] - 128));
          samples.push(Math.min(100, Math.max(8, Math.round((peak / 96) * 100))));
        }
      }, 120);
      WA.recording = { mr, stream, chunks, startTs, timer, actx, samples, mime: mr.mimeType || mime || 'audio/ogg; codecs=opus', jid: WA.activeJid };
      renderComposerSlot();
    } catch (_) {
      toast('Microfone indisponível ou sem permissão');
    }
  }

  function stopRecording(sendNow) {
    const rec = WA.recording;
    if (!rec) return;
    WA.recording = null;
    clearInterval(rec.timer);
    if (rec.actx) rec.actx.close().catch(() => {});
    const dur = Math.max(1, Math.round((Date.now() - rec.startTs) / 1000));
    const waveform = sampleWaveform(rec.samples, 'rec', 64);
    rec.mr.onstop = () => {
      for (const tr of rec.stream.getTracks()) tr.stop();
      if (!sendNow || !rec.chunks.length) return;
      const blob = new Blob(rec.chunks, { type: rec.mime });
      const reader = new FileReader();
      reader.onload = () => {
        const res = String(reader.result || '');
        const idx = res.indexOf(',');
        if (idx < 0) return;
        waSend('sendMedia', {
          jid: rec.jid, kind: 'audio', mime: rec.mime, filename: 'voice.ogg',
          dataB64: res.slice(idx + 1), caption: '', ptt: true, duration: dur, waveform,
        });
      };
      reader.readAsDataURL(blob);
    };
    if (rec.mr.state !== 'inactive') rec.mr.stop();
    else for (const tr of rec.stream.getTracks()) tr.stop();
    if (WA.open) renderComposerSlot();
  }

  /* ───────────────────────────── menus de contexto & modais (ZERO nullnull!) ───────────────────────────── */

  function closeCtx() { if (WA.ctxEl) { WA.ctxEl.remove(); WA.ctxEl = null; } }

  function placeCtx(menu, x, y) {
    document.body.append(menu);
    const r = menu.getBoundingClientRect();
    menu.style.left = Math.max(8, Math.min(x, innerWidth - r.width - 8)) + 'px';
    menu.style.top = Math.max(8, Math.min(y, innerHeight - r.height - 8)) + 'px';
    WA.ctxEl = menu;
  }

  function openMainMenu(e) {
    closeCtx();
    const isClassic = (settings.waTheme || 'glass') === 'classic';
    const menu = h('div.wa-ctx', null,
      h('button', { onclick: () => { closeCtx(); settings.waTheme = isClassic ? 'glass' : 'classic'; save('settings'); syncLayoutVars(); } }, svgEl(WI.palette), h('span', null, isClassic ? 'Usar estilo Vidro Solas' : 'Usar estilo WhatsApp Clássico')),
      h('button', { onclick: () => { closeCtx(); setDocked(!isDocked()); } }, svgEl(WI.dock), h('span', null, isDocked() ? 'Modo flutuante (vidro)' : 'Encaixar ao lado da página')),
      h('button', { onclick: () => { closeCtx(); avatarBatchDone = false; waSend('connect'); toast('Reconectando…'); } }, svgEl(WI.refresh), h('span', null, 'Reconectar')),
      h('button.danger', { onclick: () => { closeCtx(); openConfirmLogout(); } }, svgEl(WI.logOut), h('span', null, 'Desconectar conta')),
    );
    const r = e.currentTarget.getBoundingClientRect();
    placeCtx(menu, r.left, r.bottom + 4);
  }

  function openChatContextMenu(e, chat) {
    closeCtx();
    const menu = h('div.wa-ctx', null,
      h('button', { onclick: () => { closeCtx(); waSend('pinChat', { jid: chat.jid, pinned: !chat.pinned }); } }, svgEl(chat.pinned ? WI.pinOff : WI.pinFill), h('span', null, chat.pinned ? 'Desafixar conversa' : 'Fixar conversa')),
      h('button', { onclick: () => { closeCtx(); waSend('muteChat', { jid: chat.jid, muted: !chat.muted }); } }, svgEl(chat.muted ? WI.bell : WI.bellOff), h('span', null, chat.muted ? 'Ativar notificações' : 'Silenciar conversa')),
      h('button', { onclick: () => { closeCtx(); waSend('archiveChat', { jid: chat.jid, archived: !chat.archived }); } }, svgEl(WI.archive), h('span', null, chat.archived ? 'Desarquivar' : 'Arquivar conversa')),
      h('button', { onclick: () => { closeCtx(); if (chat.unread > 0) waSend('markRead', { jid: chat.jid }); else waSend('markUnread', { jid: chat.jid }); } }, svgEl(chat.unread > 0 ? WI.checkCheck : WI.mailOpen), h('span', null, chat.unread > 0 ? 'Marcar como lida' : 'Marcar como não lida')),
      h('button', { onclick: () => { closeCtx(); selectChat(chat.jid); WA.infoOpen = true; waSend('getChatInfo', { jid: chat.jid }); renderInfoSlot(); } }, svgEl(WI.info), h('span', null, 'Dados da conversa')),
    );
    placeCtx(menu, e.clientX, e.clientY);
  }

  function openMessageMenuAt(x, y, m, rxOnly) {
    closeCtx();
    const rxRow = h('div.wa-ctx-rx');
    for (const emoji of QUICK_RX) {
      rxRow.append(h('button', {
        onclick: () => { closeCtx(); waSend('react', { jid: m.chat, msgId: m.id, sender: m.sender, fromMe: m.fromMe, emoji }); },
      }, emoji));
    }
    const menu = h('div.wa-ctx', null, rxRow);
    if (!rxOnly) {
      const canEdit = m.fromMe && m.kind === 'text' && m.text && (Date.now() / 1000 - m.ts < 900);
      appendAll(
        menu,
        h('button', { onclick: () => { closeCtx(); startReply(m); } }, svgEl(WI.reply), h('span', null, 'Responder')),
        h('button', { onclick: () => { closeCtx(); waSend('starMessage', { jid: m.chat, msgId: m.id, sender: m.sender, fromMe: m.fromMe, starred: !m.starred }); } }, svgEl(m.starred ? WI.starSolid : WI.star), h('span', null, m.starred ? 'Remover estrela' : 'Favoritar mensagem')),
        h('button', { onclick: () => { closeCtx(); openForwardModal(m); } }, svgEl(WI.forward), h('span', null, 'Encaminhar')),
        canEdit ? h('button', { onclick: () => { closeCtx(); WA.replyTo = null; WA.editingMsg = { id: m.id, text: m.text }; renderReplySlot(); if (refs.ta) { refs.ta.value = m.text; refs.ta.focus(); syncComposerBtn(); } } }, svgEl(WI.edit), h('span', null, 'Editar mensagem')) : null,
        m.text ? h('button', { onclick: () => { closeCtx(); navigator.clipboard?.writeText(m.text); toast('Texto copiado'); } }, svgEl(WI.copy), h('span', null, 'Copiar texto')) : null,
        m.media ? h('button', { onclick: () => { closeCtx(); requestMedia(m, true, false); } }, svgEl(WI.download), h('span', null, 'Salvar mídia em Downloads')) : null,
        m.fromMe ? h('button.danger', { onclick: () => { closeCtx(); waSend('revoke', { jid: m.chat, msgId: m.id }); } }, svgEl(WI.trash), h('span', null, 'Apagar para todos')) : null,
      );
    }
    placeCtx(menu, x, y);
  }

  function closeModal() { if (WA.modalEl) { WA.modalEl.remove(); WA.modalEl = null; } }

  function openNewChatModal() {
    closeModal();
    const inp = h('input.wa-input', { placeholder: 'Ex: 5511999998888 (DDI + DDD + número)' });
    const go = () => {
      const phone = inp.value.replace(/\D/g, '');
      if (phone.length < 8) { toast('Número inválido'); return; }
      waSend('startChat', { phone }); closeModal();
    };
    inp.addEventListener('keydown', (e) => { if (e.key === 'Enter') go(); });
    const wrap = h('div.wa-modal-wrap', { onclick: (e) => { if (e.target === wrap) closeModal(); } },
      h('div.wa-modal', null,
        h('h4', null, 'Nova conversa'),
        h('span.wa-hint', null, 'Digite o número com DDI e DDD (ex: 5511988887777).'),
        inp,
        h('div.wa-field-row', null, h('button.wa-btn', { onclick: closeModal }, 'Cancelar'), h('button.wa-btn.primary', { onclick: go }, 'Abrir chat')),
      ),
    );
    WA.modalEl = wrap; drawerEl.append(wrap);
    setTimeout(() => inp.focus(), 30);
  }

  function openForwardModal(m) {
    closeModal();
    let q = '';
    const listEl = h('div.wa-fwd-list');
    const draw = () => {
      listEl.innerHTML = '';
      const filtered = WA.chats.filter((c) => !q || (c.name || c.jid).toLowerCase().includes(q.toLowerCase())).slice(0, 30);
      for (const c of filtered) {
        listEl.append(h('div.wa-chat-item', {
          onclick: () => { waSend('forward', { fromJid: m.chat, msgId: m.id, toJid: c.jid }); closeModal(); },
        }, avatarNode(c.jid, c.name, 'sm', c.avatar), h('span.wa-ci-name', null, c.name || c.jid)));
      }
    };
    const inp = h('input.wa-input', { placeholder: 'Filtrar conversa de destino…', oninput: (e) => { q = e.target.value; draw(); } });
    draw();
    const wrap = h('div.wa-modal-wrap', { onclick: (e) => { if (e.target === wrap) closeModal(); } },
      h('div.wa-modal', null, h('h4', null, 'Encaminhar mensagem'), inp, listEl, h('button.wa-btn', { onclick: closeModal }, 'Cancelar')),
    );
    WA.modalEl = wrap; drawerEl.append(wrap);
    setTimeout(() => inp.focus(), 30);
  }

  function openConfirmLogout() {
    closeModal();
    const wrap = h('div.wa-modal-wrap', { onclick: (e) => { if (e.target === wrap) closeModal(); } },
      h('div.wa-modal', null,
        h('h4', null, 'Desconectar WhatsApp?'),
        h('span.wa-hint', null, 'Isso desvincula este dispositivo e apaga o cache local de conversas do Solas.'),
        h('div.wa-field-row', null,
          h('button.wa-btn', { onclick: closeModal }, 'Cancelar'),
          h('button.wa-btn.primary', { style: 'background:var(--wa-red)', onclick: () => { closeModal(); waSend('logout'); } }, 'Desconectar'),
        ),
      ),
    );
    WA.modalEl = wrap; drawerEl.append(wrap);
  }

  function openLightbox(url, filename = 'imagem.jpg') {
    if (!lightboxEl) return;
    lightboxEl.innerHTML = '';
    lightboxEl.append(
      h('img', { src: url }),
      h('div.wa-lb-bar', null,
        h('a.wa-btn.primary', { href: url, download: filename, style: 'text-decoration:none;display:inline-flex;align-items:center' }, 'Salvar imagem'),
        h('button.wa-btn', { onclick: closeLightbox }, 'Fechar'),
      ),
    );
    lightboxEl.classList.add('on');
    Overlay.sync({ focusPage: false });
  }

  function closeLightbox() {
    if (!lightboxEl || !lightboxEl.classList.contains('on')) return;
    lightboxEl.classList.remove('on');
    lightboxEl.innerHTML = '';
    Overlay.sync({ focusPage: false });
  }

  /* ───────────────────────────── eventos vindos do Rust ───────────────────────────── */

  function sortChats() {
    WA.chats = Array.from(WA.chatMap.values()).sort((a, b) =>
      (b.pinned ? 1 : 0) - (a.pinned ? 1 : 0) ||
      (b.pinTs || 0) - (a.pinTs || 0) ||
      (b.lastTs || 0) - (a.lastTs || 0),
    );
  }

  function upsertChat(c) {
    if (!c || !c.jid) return;
    if (c.avatar) WA.avatars.set(c.jid, c.avatar);
    const prev = WA.chatMap.get(c.jid);
    WA.chatMap.set(c.jid, prev ? { ...prev, ...c } : c);
    sortChats();
  }

  function replaceChatsList(list) {
    if (!Array.isArray(list)) return;
    const valid = new Set();
    for (const c of list) {
      if (!c?.jid) continue;
      valid.add(c.jid);
      upsertChat(c);
    }
    // Remove chats @lid que foram mesclados/deduplicados pelo Rust!
    for (const jid of Array.from(WA.chatMap.keys())) {
      if (!valid.has(jid)) WA.chatMap.delete(jid);
    }
    sortChats();
  }

  function refreshHeaderSub() {
    if (!WA.activeJid || !refs.chatHdrSub) return;
    const chat = WA.chatMap.get(WA.activeJid);
    if (refs.chatHdrTitle && chat) refs.chatHdrTitle.textContent = chat.name || chat.jid;
    const pr = fmtPresence(WA.activeJid, chat);
    refs.chatHdrSub.textContent = pr.text;
    refs.chatHdrSub.classList.toggle('live', pr.live);
  }

  function patchMessageNamesAndAvatars(jid, freshMsgs) {
    if (!Array.isArray(freshMsgs)) return;
    WA.messages.set(jid, freshMsgs);
    for (const m of freshMsgs) if (m.senderAvatar && m.sender) WA.avatars.set(m.sender, m.senderAvatar);
    if (!refs.feed || WA.activeJid !== jid) return;

    // Atualiza nomes e avatares in-place sem reconstruir o feed nem mexer no scroll!
    const byId = new Map(freshMsgs.map((m) => [m.id, m]));
    for (const line of refs.feed.querySelectorAll('.wa-msg-line[data-mid]')) {
      const m = byId.get(line.getAttribute('data-mid'));
      if (!m) continue;
      const sn = line.querySelector('.wa-sender');
      if (sn && m.senderName && sn.textContent !== m.senderName) {
        sn.textContent = m.senderName;
        sn.dataset.sender = m.sender;
        sn.style.color = hashColor(m.sender || m.senderName);
      }
      const qa = line.querySelector('.wa-quote-author');
      if (qa && m.quote?.senderName && qa.textContent !== m.quote.senderName) {
        qa.textContent = m.quote.senderName;
      }
      if (m.text && m.mentions && Object.keys(m.mentions).length) {
        const tx = line.querySelector('.wa-text');
        if (tx) {
          const q = WA.inChatSearch ? WA.inChatQuery.trim() : '';
          tx.innerHTML = '';
          renderFormattedText(tx, m.text, q, m.mentions);
        }
      }
      const grpAv = line.querySelector('.wa-grp-av .wa-av');
      if (grpAv) {
        grpAv.dataset.avJid = m.sender;
        const url = avatarUrlFor(m.sender, m.senderAvatar);
        if (url) {
          if (!grpAv.querySelector('img')) { grpAv.innerHTML = ''; grpAv.append(h('img', { src: url, alt: '', loading: 'lazy' })); }
        } else {
          grpAv.textContent = initials(m.senderName);
        }
      }
    }
  }

  /* ── Área de IA: confirmação de envio pedida por um agente (src/whatsapp/bridge.rs) ── */
  let aiConfirmId = '';
  function aiConfirm(d) {
    let answered = false;
    const reply = (ok) => {
      if (answered) return;
      answered = true;
      aiConfirmId = '';
      waSend('aiConfirmReply', { id: d.id, ok });
    };
    aiConfirmId = d.id;
    const to = d.phone && d.phone !== d.to ? `${d.to} · ${d.phone}` : d.to;
    const kids = [
      UI.note(`Um agente da Área de IA quer mandar esta mensagem do seu WhatsApp para ${to}.`),
    ];
    if (d.quote) kids.push(h('div.wa-ai-quote', { style: 'margin:8px 0 0;padding:6px 10px;border-left:3px solid #25D366;color:var(--text3);font-size:12.5px' }, `Respondendo: ${d.quote}`));
    kids.push(
      h('div.wa-ai-text', { style: 'margin:10px 0 4px;padding:10px 12px;border-radius:10px;background:var(--fill, rgba(127,127,127,.12));white-space:pre-wrap;word-break:break-word;max-height:260px;overflow:auto;user-select:text' }, d.text),
      h('small', { style: 'color:var(--text3);display:block;margin:6px 2px 0' }, `Se você não responder em ${d.secs || 120} s, nada é enviado.`),
      h('div.dlg-actions', null,
        UI.button('Cancelar', { onClick: () => { reply(false); Pop.hide(); } }),
        UI.button('Enviar', { variant: 'primary', icon: ICONS.send || null, onClick: () => { reply(true); Pop.hide(); toast(`Enviando para ${d.to}…`); } })),
    );
    sheet('Enviar no WhatsApp?', kids, { width: 460, onClose: () => reply(false) });
  }

  function recv(ev, d) {
    switch (ev) {
      case 'aiConfirm': aiConfirm(d); break;
      case 'aiConfirmClose': if (aiConfirmId && aiConfirmId === d.id) { aiConfirmId = ''; Pop.hide(); } break;
      case 'aiReadOnly': WA.aiReadOnly = !!d.on; if (typeof window.onWaAiReadOnly === 'function') window.onWaAiReadOnly(WA.aiReadOnly); break;
      case 'status': {
        WA.connState = d.state || 'disconnected';
        WA.connDetail = d.detail || '';
        if (refs.connDot) {
          refs.connDot.className = 'wa-conn-dot ' + WA.connState;
          refs.connDot.title = WA.connState === 'connected' ? (WA.me.name || 'Conectado') : (WA.connDetail || 'Desconectado');
        }
        renderRailButton();
        if (WA.connState === 'connected' && WA.open) requestBatchAvatars();
        break;
      }
      case 'qr': { WA.phase = 'pair'; WA.qrSvg = d.svg || ''; WA.pairError = ''; if (WA.open) renderAll(); break; }
      case 'pairCode': { WA.phase = 'pair'; WA.pairTab = 'phone'; WA.pairCode = d.code || ''; WA.pairBusy = false; WA.pairError = ''; if (WA.open) renderAll(); break; }
      case 'pairError': { WA.pairBusy = false; WA.pairError = d.msg || 'Erro no pareamento'; if (WA.open) renderAll(); break; }
      case 'snapshot':
      case 'ready': {
        const wasPair = WA.phase !== 'ready';
        WA.phase = 'ready'; WA.hasSaved = true; WA.qrSvg = ''; WA.pairCode = '';
        if (d.me) WA.me = d.me;
        replaceChatsList(d.chats);
        if (WA.open) {
          if (wasPair || !refs.body) renderAll();
          else { renderFilters(); renderChatList(); }
          requestBatchAvatars();
        }
        renderRailButton();
        break;
      }
      case 'chatsSync': {
        replaceChatsList(d.chats);
        if (WA.open && WA.phase === 'ready') {
          renderFilters(); renderChatList(); requestBatchAvatars();
        }
        renderRailButton();
        break;
      }
      case 'chatUpsert': {
        upsertChat(d);
        if (WA.open && WA.phase === 'ready') {
          renderFilters(); renderChatList();
          if (WA.activeJid === d.jid) { refreshHeaderSub(); if (WA.infoOpen) renderInfoSlot(); }
        }
        renderRailButton();
        break;
      }
      case 'avatarUpdate': {
        if (d?.jid) {
          if (d.url) WA.avatars.set(d.jid, d.url);
          else WA.avatars.delete(d.jid);
          patchAvatarsInDom(d.jid, d.url || '');
        }
        break;
      }
      case 'chatInfo': {
        if (d?.jid) {
          WA.chatInfo.set(d.jid, d);
          if (Array.isArray(d.participants)) {
            for (const p of d.participants) if (p.avatar && p.jid) WA.avatars.set(p.jid, p.avatar);
          }
          if (WA.open && WA.activeJid === d.jid) { refreshHeaderSub(); if (WA.infoOpen) renderInfoSlot(); }
        }
        break;
      }
      case 'presence': {
        if (d?.jid) {
          WA.presence.set(d.jid, { online: !!d.online, lastSeen: d.lastSeen || 0 });
          if (WA.open && WA.activeJid === d.jid) refreshHeaderSub();
        }
        break;
      }
      case 'chatRead': {
        const c = WA.chatMap.get(d.jid); if (c) c.unread = 0;
        if (WA.open) { renderFilters(); renderChatList(); }
        renderRailButton();
        break;
      }
      case 'selectChat': { if (d.jid) selectChat(d.jid); break; }
      case 'messages': {
        const fresh = Array.isArray(d.messages) ? d.messages : [];
        const prev = WA.messages.get(d.jid) || [];
        const sameTail = WA.renderedFeedJid === d.jid && prev.length === fresh.length && prev.length > 0 && prev[prev.length - 1].id === fresh[fresh.length - 1].id;
        WA.messages.set(d.jid, fresh);
        if (WA.open && WA.activeJid === d.jid) {
          if (sameTail) patchMessageNamesAndAvatars(d.jid, fresh);
          else renderFullFeed();
        }
        break;
      }
      case 'messagesPatch': {
        patchMessageNamesAndAvatars(d.jid, d.messages);
        break;
      }
      case 'message': {
        const msg = d.msg; if (!msg) break;
        if (msg.senderAvatar && msg.sender) WA.avatars.set(msg.sender, msg.senderAvatar);
        if (d.chat) upsertChat(d.chat);
        const list = WA.messages.get(msg.chat) || [];
        const idx = list.findIndex((x) => x.id === msg.id);
        if (idx >= 0) list[idx] = msg;
        else { list.push(msg); list.sort((a, b) => (a.ts || 0) - (b.ts || 0)); }
        WA.messages.set(msg.chat, list);

        const viewingThis = WA.open && WA.activeJid === msg.chat;
        if (viewingThis && !msg.fromMe) {
          const c = WA.chatMap.get(msg.chat); if (c) c.unread = 0;
          waSend('markRead', { jid: msg.chat });
        } else if (d.live && !msg.fromMe) {
          const chat = WA.chatMap.get(msg.chat);
          if (!chat?.muted) {
            const title = chat?.name || msg.senderName || 'WhatsApp';
            const body = msg.text || (msg.media ? `Nova mídia (${msg.kind})` : 'Nova mensagem');
            send({ t: 'whatsappNotify', title: `WhatsApp · ${title}`, sub: body.slice(0, 90) });
          }
        }
        if (WA.open && WA.phase === 'ready') {
          renderFilters(); renderChatList();
          if (viewingThis) appendSingleMessage(msg);
        }
        renderRailButton();
        break;
      }
      case 'msgUpdate': {
        if (!d?.chat) break;
        const list = WA.messages.get(d.chat);
        if (list) {
          const idx = list.findIndex((x) => x.id === d.id);
          if (idx >= 0) list[idx] = d;
          if (WA.open && WA.activeJid === d.chat) {
            patchSingleMessage(d.chat, d.id);
            if (WA.infoOpen) renderInfoSlot();
          }
        }
        break;
      }
      case 'receipt': {
        const list = WA.messages.get(d.jid);
        if (list && Array.isArray(d.ids)) {
          const set = new Set(d.ids);
          for (const m of list) {
            if (set.has(m.id) && d.status > (m.status || 0)) {
              m.status = d.status;
              if (WA.open && WA.activeJid === d.jid && refs.feed) {
                const tickEl = refs.feed.querySelector(`.wa-msg-line[data-mid="${CSS.escape(m.id)}"] .wa-ticks`);
                if (tickEl) {
                  tickEl.replaceChildren(tickSvg(m.status));
                  tickEl.classList.toggle('read', m.status >= 3);
                }
              }
            }
          }
        }
        break;
      }
      case 'typing': {
        if (d.state === 'paused') WA.typing.delete(d.jid);
        else WA.typing.set(d.jid, { name: d.name, state: d.state, until: Date.now() + 8000 });
        if (WA.open && WA.phase === 'ready') {
          renderChatList();
          if (WA.activeJid === d.jid) refreshHeaderSub();
        }
        break;
      }
      case 'mediaReady': {
        WA.mediaLoading.delete(d.msgId);
        WA.mediaFailed.delete(d.msgId);
        if (d.dataUrl) WA.mediaUrls.set(d.msgId, d.dataUrl);
        if (WA.open && WA.activeJid === d.jid) patchSingleMessage(d.jid, d.msgId);
        break;
      }
      case 'mediaFailed': {
        WA.mediaLoading.delete(d.msgId);
        WA.mediaFailed.add(d.msgId);
        if (WA.autoplayAudioId === d.msgId) WA.autoplayAudioId = null;
        if (WA.autoplayVideoId === d.msgId) WA.autoplayVideoId = null;
        if (WA.open && WA.activeJid === d.jid) patchSingleMessage(d.jid, d.msgId);
        break;
      }
      case 'savedFile': {
        WA.mediaLoading.delete(d.msgId);
        if (WA.open && WA.activeJid) patchSingleMessage(WA.activeJid, d.msgId);
        toast(`Salvo em Downloads: ${d.filename || 'arquivo'}`);
        break;
      }
      case 'infoToast': { toast(d.msg || ''); break; }
      case 'loggedOut': {
        WA.phase = 'pair'; WA.hasSaved = false; WA.connState = 'disconnected'; WA.shellBuilt = false;
        WA.chats = []; WA.chatMap.clear(); WA.messages.clear(); WA.avatars.clear(); WA.activeJid = null;
        WA.qrSvg = ''; WA.pairCode = ''; WA.infoOpen = false;
        toast(d.reason || 'Desconectado do WhatsApp');
        if (WA.open) renderAll();
        renderRailButton();
        break;
      }
      case 'error': { toast(d.msg || 'Erro no WhatsApp'); break; }
    }
  }

  function handleEscape() {
    if (lightboxEl?.classList.contains('on')) { closeLightbox(); return true; }
    if (WA.ctxEl) { closeCtx(); return true; }
    if (WA.modalEl) { closeModal(); return true; }
    if (WA.emojiOpen) { WA.emojiOpen = false; renderComposerSlot(); return true; }
    if (WA.inChatSearch) { toggleInChatSearch(); return true; }
    if (WA.infoOpen) { toggleInfoPane(); return true; }
    if (WA.open && !isDocked()) { close(); return true; }
    return false;
  }

  function openSearch() {
    if (!WA.open || WA.phase !== 'ready') return false;
    if (WA.activeJid) { if (!WA.inChatSearch) toggleInChatSearch(); else refs.inSearchInput?.focus(); }
    else { refs.searchInput?.focus(); refs.searchInput?.select(); }
    return true;
  }

  function init() {
    ensureDom();
    const btn = $('#b-whatsapp');
    if (btn) btn.addEventListener('click', toggle);

    document.addEventListener('mousedown', (e) => {
      if (WA.ctxEl && !WA.ctxEl.contains(e.target)) closeCtx();
      if (WA.emojiOpen && refs.emojiPop && !refs.emojiPop.contains(e.target) && !e.target.closest('.wa-composer .wa-ib')) {
        WA.emojiOpen = false;
        renderComposerSlot();
      }
    });

    clearInterval(typingCleanTimer);
    typingCleanTimer = setInterval(() => {
      const now = Date.now();
      let changed = false;
      for (const [k, v] of WA.typing) if (v.until <= now) { WA.typing.delete(k); changed = true; }
      if (changed && WA.open && WA.phase === 'ready') { renderChatList(); refreshHeaderSub(); }
    }, 3000);

    addEventListener('resize', () => {
      if (!drawerEl) return;
      syncLayoutVars();
      if (WA.open && isDocked()) layout();
    });

    if (WA.hasSaved && settings.waAutoConnect !== false) {
      WA.booted = true;
      setTimeout(() => waSend('init', { autoConnect: true }), 650);
    }
    renderRailButton();
  }

  return {
    init, toggle, open, close, recv, syncLayoutVars, handleEscape, openSearch,
    isOpen: () => WA.open,
    aiReadOnly: () => !!WA.aiReadOnly,
    isFloatingOpen: () => WA.open && !isDocked(),
    isDockedOpen: () => WA.open && isDocked(),
    isLightboxOpen: () => !!lightboxEl?.classList.contains('on'),
    dockedWidth: () => (WA.open && isDocked() ? currentWidth() + 8 : 0),
    iconSvg: WI.wa,
  };
})();

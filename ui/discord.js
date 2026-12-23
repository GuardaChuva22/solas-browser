'use strict';
/* ═══════════════════════════ Solas — Cliente Discord Nativo (UI) ═══════════════════════════
 * Camada de interface do cliente Discord em Rust embutido no Solas.
 * Toda a rede (Gateway WebSocket + zlib-stream + REST v9 + DPAPI) roda em Rust;
 * esta UI apenas renderiza o estado normalizado em 60/120 fps dentro da moldura de vidro.
 */

const DiscordUI = (() => {
  /* ───────────────────────────── ícones SVG (Lucide + Simple Icons) ───────────────────────────── */
  const DI = {
    clyde: ICONS.discord,
    hash: ICONS.hash,
    mega: ICONS.megaphone,
    vol: ICONS.volume2,
    forum: ICONS.messagesSquare,
    at: ICONS.atSign,
    friends: ICONS.users,
    pin: ICONS.pin,
    search: ICONS.search,
    members: ICONS.users,
    dock: ICONS.panelLeft,
    x: ICONS.x,
    plus: ICONS.plus,
    chev: ICONS.chevronDown,
    send: ICONS.send,
    emoji: ICONS.smile,
    react: ICONS.smilePlus,
    reply: ICONS.reply,
    forward: ICONS.forward,
    edit: ICONS.pencil,
    trash: ICONS.trash,
    copy: ICONS.copy,
    file: ICONS.fileText,
    clip: ICONS.paperclip,
    download: ICONS.download,
    cog: ICONS.settings,
    refresh: ICONS.rotateCw,
    lock: ICONS.lock,
    eye: ICONS.eye,
    eyeOff: ICONS.eyeOff,
    menu: ICONS.menu,
    micoff: ICONS.micOff,
    deaf: ICONS.headphoneOff,
    ext: ICONS.externalLink,
    folder: ICONS.folder,
    exit: ICONS.logOut,
    play: ICONS.playSolid,
    pause: ICONS.pauseSolid,
    phone: ICONS.phone,
    arrowDown: ICONS.arrowDown,
  };

  const EMOJI_CATS = [
    ['Frequentes', ['👍', '❤️', '😂', '🔥', '😍', '🙏', '😭', '🎉', '👀', '💀', '💯', '✨', '😎', '🤔', '👏', '🚀']],
    ['Rostos', ['😀', '😃', '😄', '😁', '😆', '😅', '🤣', '😊', '🙂', '😉', '😌', '🥰', '😘', '😋', '😜', '🤪', '🤨', '🧐', '🤓', '🥳', '😏', '😒', '😔', '😢', '😤', '😡', '🤯', '😳', '🥺', '😱', '😴', '🫠', '😈', '🤡', '👻', '🤖']],
    ['Gestos', ['👋', '🤚', '👌', '✌️', '🤞', '🤟', '🤘', '🤙', '👈', '👉', '👆', '👇', '☝️', '👎', '✊', '👊', '🙌', '🤝', '💪', '🫡', '🫶', '🧠', '👑', '⚡']],
    ['Corações & Símbolos', ['❤️', '🧡', '💛', '💚', '💙', '💜', '🖤', '🤍', '💔', '❤️‍🔥', '💕', '💖', '✅', '❌', '⚠️', '❓', '❗', '💬', '🔊', '🔇', '🔔', '⭐', '🌟', '💫']],
    ['Animais & Comida', ['🐶', '🐱', '🦊', '🐻', '🐼', '🐸', '🐵', '🦁', '🐧', '🦅', '🦋', '🐉', '☕', '🍕', '🍔', '🍟', '🌮', '🍣', '🍩', '🎂', '🍺', '🍻', '🥂', '🧃']],
    ['Objetos & Jogos', ['💻', '🖥️', '📱', '🎮', '🕹️', '🎧', '🎤', '🎵', '🎬', '📷', '📌', '📎', '🔒', '🔑', '💡', '🛠️', '📦', '🏆', '🎯', '💎', '🌙', '☀️', '🌈', '🔥']],
  ];

  const STATUS_LABEL = { online: 'Online', idle: 'Ausente', dnd: 'Não perturbar', invisible: 'Invisível', offline: 'Offline' };
  const STATUS_COLOR = { online: '#23a55a', idle: '#f0b232', dnd: '#f23f43', invisible: '#80848e', offline: '#80848e' };

  /* ───────────────────────────── estado ───────────────────────────── */
  const DC = {
    open: false,
    booted: false,
    phase: 'login',       // 'login' | 'connecting' | 'ready'
    connState: 'disconnected',
    connDetail: '',
    ping: null,
    hasSaved: !!BOOT.dcSaved,
    loginTab: 'token',
    loginBusy: false,
    loginError: '',
    mfaTicket: '',
    isBotToken: false,

    me: null,
    myStatus: 'online',
    guilds: [],
    guildMap: new Map(),
    guildFolders: [],
    guildSettings: new Map(), // guildId (ou 'null' para DMs) -> { muted, message_notifications, channel_overrides }
    myGuildNicks: new Map(),  // guildId -> nick
    notes: new Map(),         // userId -> note
    profileCache: new Map(),  // `${userId}:${guildId || ''}` -> profile payload
    guildMembers: new Map(), // guildId -> Map<userId, { nick, roles, avatar }>
    dms: [],
    dmMap: new Map(),
    dmLimit: 60,
    users: new Map(),
    presences: new Map(),
    relationships: new Map(),
    readStates: new Map(),
    voiceStates: new Map(),
    memberLists: new Map(),
    messages: new Map(),
    hasMore: new Map(),
    loadingMsgs: new Set(),
    typing: new Map(), // channelId -> Map<userId, { name, until }>
    stats: null,

    // navegação
    view: 'home',          // 'home' | guildId
    homeMode: 'friends',   // 'friends' | 'dm'
    friendTab: 'online',
    friendFilter: '',
    channelId: null,
    lastGuildCh: new Map(),
    collapsedCats: new Set(),
    openFolders: new Set(),
    rightPanel: null,      // null | 'members' | 'pins' | 'search'
    pins: new Map(),
    searchQuery: '',
    searchResults: null,
    searchBusy: false,

    // composer
    replyTo: null,         // { id, authorName, content, ping }
    editingId: null,
    pendingFiles: [],
    emojiTarget: null,     // null | { kind: 'composer' } | { kind: 'react', channelId, messageId }
    ac: null,              // autocomplete state
    modal: null,           // active modal/popout element
    unreadAtOpen: null,    // last_message_id snapshot when entering channel
    atBottom: true,
    sideOpenTiny: false,

    // voz nativa em Rust (Gateway v8 + DAVE v1 E2EE + WASAPI + Opus)
    voice: {
      state: 'disconnected',
      guildId: null,
      channelId: null,
      detail: '',
      ping: null,
      e2ee: false,
      privacyCode: null,
      selfMute: false,
      selfDeaf: false,
      speaking: new Set(),
      userVolumes: new Map(),
      mutedUsers: new Set(),
      audioDevices: null,
      micTesting: false,
    },
    viewVoiceStage: null,  // channelId quando o Palco de Chamada está aberto
    inlineInvites: new Map(),
    gifResults: null,
  };

  let drawerEl = null, scrimEl = null, lightboxEl = null;
  let refs = {}; // DOM references inside ready shell
  let typingTimer = 0;
  let justDraggedAt = 0; // evita abrir mini-perfil no clique residual pós-drag

  const dcSend = (a, extra = {}) => send({ t: 'discord', a, ...extra });

  /* ───────────────────────────── Efeitos Sonoros Autênticos do Discord ───────────────────────────── */
  const DC_SOUND_NAMES = ['mute', 'unmute', 'deafen', 'undeafen', 'join', 'leave', 'moved', 'disconnect', 'message', 'ring', 'ptt_start', 'ptt_stop'];
  const DiscordSound = {
    ctx: null,
    master: null,
    bufs: {},
    loading: null,
    last: {},
    init() {
      if (this.ctx) return this.ctx;
      try {
        const AC = window.AudioContext || window.webkitAudioContext;
        if (!AC) return null;
        this.ctx = new AC();
        this.master = this.ctx.createGain();
        this.master.gain.value = settings.dcSoundVol ?? 0.85;
        this.master.connect(this.ctx.destination);
      } catch { this.ctx = null; }
      return this.ctx;
    },
    preload() {
      if (this.loading) return this.loading;
      const c = this.init();
      if (!c) return Promise.resolve();
      this.loading = Promise.all(DC_SOUND_NAMES.map(async (name) => {
        try {
          const r = await fetch(`sounds/discord/${name}.mp3`);
          if (!r.ok) return;
          this.bufs[name] = await c.decodeAudioData(await r.arrayBuffer());
        } catch {}
      }));
      return this.loading;
    },
    play(name) {
      if (settings.dcSounds === false) return;
      if (!DC_SOUND_NAMES.includes(name)) return;
      const now = performance.now();
      if (now - (this.last[name] || 0) < 55) return;
      this.last[name] = now;
      const c = this.init();
      if (!c) return;
      if (c.state === 'suspended') c.resume().catch(() => {});
      const fire = () => {
        const b = this.bufs[name];
        if (!b) return;
        this.master.gain.value = clamp(settings.dcSoundVol ?? 0.85, 0, 1);
        const s = c.createBufferSource();
        s.buffer = b;
        s.connect(this.master);
        s.start();
      };
      if (this.bufs[name]) fire();
      else this.preload().then(fire);
    },
  };

  function getDiscordKeybinds() {
    if (!Array.isArray(settings.dcKeybinds)) {
      settings.dcKeybinds = [
        { id: 'kb-mute', action: 'toggle_mute', combo: 'Ctrl+Shift+M', enabled: true },
        { id: 'kb-deaf', action: 'toggle_deaf', combo: 'Ctrl+Shift+K', enabled: true },
      ];
    }
    return settings.dcKeybinds;
  }

  function syncDiscordKeybinds() {
    const list = getDiscordKeybinds().slice();
    // Se modo Push-to-Talk estiver ativo sem atalho dedicado na lista, inclui dcPttKey como PTT global
    const hasPtt = list.some((k) => k.enabled && k.action === 'push_to_talk' && k.combo);
    if (settings.dcPttMode && !hasPtt && settings.dcPttKey) {
      list.push({ id: '__ptt_fallback', action: 'push_to_talk', combo: settings.dcPttKey, enabled: true });
    }
    send({ t: 'discordKeybinds', keybinds: list });
  }

  /* ───────────────────────────── helpers CDN & formatação ───────────────────────────── */
  function avatarUrl(u, size = 64) {
    if (!u || !u.id) return '';
    if (u.avatar) {
      const ext = u.avatar.startsWith('a_') ? 'gif' : 'webp';
      return `https://cdn.discordapp.com/avatars/${u.id}/${u.avatar}.${ext}?size=${size}`;
    }
    let idx = 0;
    try {
      idx = u.discriminator && u.discriminator !== '0'
        ? Number(u.discriminator) % 5
        : (/^\d+$/.test(String(u.id)) ? Number((BigInt(u.id) >> 22n) % 6n) : 0);
    } catch { idx = 0; }
    return `https://cdn.discordapp.com/embed/avatars/${isNaN(idx) ? 0 : idx}.png`;
  }
  function guildIconUrl(g, size = 128) {
    if (!g || !g.icon) return '';
    const ext = g.icon.startsWith('a_') ? 'gif' : 'webp';
    return `https://cdn.discordapp.com/icons/${g.id}/${g.icon}.${ext}?size=${size}`;
  }
  function bannerUrl(uid, hash, size = 1024) {
    if (!uid || !hash) return '';
    const ext = hash.startsWith('a_') ? 'gif' : 'webp';
    return `https://cdn.discordapp.com/banners/${uid}/${hash}.${ext}?size=${size}`;
  }
  function emojiCdnUrl(id, animated, size = 64) {
    return `https://cdn.discordapp.com/emojis/${id}.${animated ? 'gif' : 'webp'}?size=${size}&quality=lossless`;
  }
  function stickerCdnUrl(id, fmt) {
    if (fmt === 3) return ''; // Lottie não suportado como img simples
    return `https://media.discordapp.net/stickers/${id}.${fmt === 4 ? 'gif' : 'png'}?size=160`;
  }

  function displayName(u, member = null) {
    if (member && member.nick) return member.nick;
    if (!u) return 'Desconhecido';
    return u.global_name || u.username || 'Desconhecido';
  }
  function guildInitials(name) {
    return (name || '?').trim().split(/\s+/).slice(0, 3).map((w) => w[0] || '').join('').toUpperCase() || '?';
  }
  function userPresence(uid) {
    if (DC.me && uid === DC.me.id) return { status: DC.myStatus || 'online', activities: [] };
    return DC.presences.get(uid) || { status: 'offline', activities: [] };
  }
  function activityText(pres) {
    if (!pres || !pres.activities || !pres.activities.length) return '';
    const custom = pres.activities.find((a) => a.type === 4);
    if (custom && (custom.state || custom.emoji?.name)) {
      return `${custom.emoji && !custom.emoji.id ? custom.emoji.name + ' ' : ''}${custom.state || ''}`.trim();
    }
    const a = pres.activities[0];
    const verbs = { 0: 'Jogando', 1: 'Transmitindo', 2: 'Ouvindo', 3: 'Assistindo', 5: 'Competindo em' };
    return `${verbs[a.type] || ''} ${a.name || ''}`.trim();
  }
  function dmPeer(dm) {
    const ids = dm.recipient_ids || [];
    const otherId = ids.find((id) => !DC.me || id !== DC.me.id) || ids[0];
    return otherId ? DC.users.get(otherId) : null;
  }
  function dmTitle(dm) {
    if (dm.name) return dm.name;
    if (dm.type === 3) {
      const names = (dm.recipient_ids || []).map((id) => displayName(DC.users.get(id))).filter(Boolean);
      return names.join(', ') || 'Grupo';
    }
    return displayName(dmPeer(dm));
  }
  function snowflakeCmp(a, b) {
    if (!a && !b) return 0;
    if (!a) return -1;
    if (!b) return 1;
    if (a.length !== b.length) return a.length - b.length;
    return a < b ? -1 : a > b ? 1 : 0;
  }
  function fmtTime(iso, full = false) {
    if (!iso) return '';
    const d = new Date(iso);
    if (isNaN(d)) return '';
    const hhmm = d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
    if (!full) return hhmm;
    const now = new Date();
    const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
    const that = new Date(d.getFullYear(), d.getMonth(), d.getDate());
    const diffDays = Math.round((today - that) / 86400000);
    if (diffDays === 0) return `Hoje às ${hhmm}`;
    if (diffDays === 1) return `Ontem às ${hhmm}`;
    return `${d.toLocaleDateString('pt-BR')} ${hhmm}`;
  }
  function fmtDateSep(iso) {
    const d = new Date(iso);
    return isNaN(d) ? '' : d.toLocaleDateString('pt-BR', { day: 'numeric', month: 'long', year: 'numeric' });
  }
  function fmtFileSize(n) {
    if (!n) return '0 B';
    if (n < 1024) return n + ' B';
    if (n < 1048576) return (n / 1024).toFixed(1) + ' KB';
    return (n / 1048576).toFixed(2) + ' MB';
  }
  function roleColorHex(guild, roleIds) {
    if (!guild || !guild.roles || !roleIds || !roleIds.length) return '';
    let best = null;
    for (const rid of roleIds) {
      const r = guild.roles[rid];
      if (r && r.color && (!best || (r.position || 0) > (best.position || 0))) best = r;
    }
    return best ? '#' + best.color.toString(16).padStart(6, '0') : '';
  }

  function avatarEl(u, { size = '', status = null, clickProfile = false, guildId = null, member = null } = {}) {
    const wrap = h('span.dc-av-wrap' + (size ? '.' + size : ''));
    const name = displayName(u, member);
    const fb = () => h('span.dc-av-fb', { style: `--c:${letterColor(name)}` }, (name[0] || '?').toUpperCase());
    const px = size === 'xl' ? 128 : 64;
    let url = '';
    if (guildId && member?.avatar && u?.id) {
      const ext = member.avatar.startsWith('a_') ? 'gif' : 'webp';
      url = `https://cdn.discordapp.com/guilds/${guildId}/users/${u.id}/avatars/${member.avatar}.${ext}?size=${px}`;
    } else {
      url = avatarUrl(u, px);
    }
    if (url) {
      const img = h('img.dc-av', { src: url, alt: '', loading: 'lazy', decoding: 'async', draggable: 'false' });
      img.onerror = () => {
        const globalU = avatarUrl(u, px);
        if (globalU && img.src !== globalU) { img.src = globalU; return; }
        img.replaceWith(fb());
      };
      wrap.append(img);
    } else wrap.append(fb());
    if (u?.avatar_decoration && settings.dcShowDecos !== false && size !== 'sm') {
      const deco = h('img.dc-av-deco', {
        src: `https://cdn.discordapp.com/avatar-decoration-presets/${u.avatar_decoration}.png?size=128&passthrough=true`,
        alt: '', loading: 'lazy', decoding: 'async',
      });
      deco.onerror = () => deco.remove();
      wrap.append(deco);
    }
    if (status) wrap.append(h('span.dc-st.' + status, u?.id ? { dataset: { stUid: u.id } } : null));
    if (clickProfile && u && u.id) {
      wrap.style.cursor = 'pointer';
      wrap.addEventListener('click', (e) => { e.stopPropagation(); DiscordExtra.openMiniProfile(u.id, guildId, wrap); });
    }
    return wrap;
  }

  let activeAudio = null;
  let presenceTimer = 0;
  function schedulePresencePaint() {
    if (presenceTimer) return;
    presenceTimer = setTimeout(() => {
      presenceTimer = 0;
      if (!DC.open || DC.phase !== 'ready') return;
      if (DC.view === 'home' && DC.homeMode === 'friends') renderFriendsView();
      else if (DC.view !== 'home' && DC.rightPanel === 'members') renderRightPanel();
    }, 300);
  }

  /* ───────────────────────────── contagem de não lidas, silenciados & menções ───────────────────────────── */
  function isGuildMuted(gid) {
    return !!DC.guildSettings.get(gid)?.muted;
  }
  function isChannelMuted(gid, cid) {
    const gs = DC.guildSettings.get(gid || 'null');
    return !!gs?.channel_overrides?.[cid]?.muted;
  }
  function isChannelUnread(ch) {
    if (!ch || !ch.last_message_id || ch.can_view === false) return false;
    const rs = DC.readStates.get(ch.id);
    if (!rs || !rs.last_message_id) return false;
    return snowflakeCmp(ch.last_message_id, rs.last_message_id) > 0;
  }
  function channelMentions(cid) {
    return DC.readStates.get(cid)?.mention_count || 0;
  }
  function guildBadgeInfo(g) {
    const gMuted = isGuildMuted(g.id);
    let mentions = 0, unread = false;
    for (const ch of g.channels || []) {
      if ((ch.type !== 0 && ch.type !== 5) || ch.can_view === false) continue;
      const m = channelMentions(ch.id);
      mentions += m;
      if (m > 0 || (!gMuted && !isChannelMuted(g.id, ch.id) && isChannelUnread(ch))) unread = true;
    }
    return { mentions, unread };
  }
  function totalBadgeInfo() {
    let mentions = 0, unread = false;
    for (const dm of DC.dms) {
      const m = channelMentions(dm.id);
      mentions += m;
      if (m > 0 || (!isChannelMuted('null', dm.id) && isChannelUnread(dm))) unread = true;
    }
    for (const g of DC.guilds) {
      const info = guildBadgeInfo(g);
      mentions += info.mentions;
      if (info.unread) unread = true;
    }
    return { mentions, unread };
  }
  function markChannelsRead(items) {
    if (!items || !items.length) return;
    for (const it of items) {
      if (it.channel_id && it.message_id) {
        DC.readStates.set(it.channel_id, { last_message_id: it.message_id, mention_count: 0 });
      }
    }
    if (items.length === 1) {
      dcSend('ack', { channelId: items[0].channel_id, messageId: items[0].message_id });
    } else {
      dcSend('bulkAck', { items });
    }
    renderGuildRail();
    renderSidebar();
    renderRailButton();
  }

  function renderRailButton() {
    const btn = $('#b-discord');
    if (!btn) return;
    btn.classList.toggle('open', DC.open);
    btn.classList.toggle('connected', DC.connState === 'connected');
    btn.classList.toggle('connecting', DC.connState === 'connecting' || DC.connState === 'reconnecting');
    const badge = $('#dc-rail-badge');
    if (badge) {
      const { mentions, unread } = totalBadgeInfo();
      if (mentions > 0) {
        badge.textContent = mentions > 99 ? '99+' : String(mentions);
        badge.classList.add('show');
        badge.classList.remove('dot-only');
      } else if (unread) {
        badge.textContent = '';
        badge.classList.add('show', 'dot-only');
      } else {
        badge.classList.remove('show', 'dot-only');
      }
    }
    const voiceNote = DC.voice.state === 'connected' ? ` · Em voz${DC.voice.ping != null ? ` (${DC.voice.ping} ms)` : ''}` : '';
    const label = DC.me
      ? `Discord · ${displayName(DC.me)}${voiceNote || (DC.ping != null ? ` (${DC.ping} ms)` : '')}`
      : 'Discord (Cliente nativo em Rust)';
    btn.setAttribute('aria-label', label);
  }

  /* ───────────────────────────── parser Markdown Discord (XSS-safe) ───────────────────────────── */
  function fmtDiscordTimestamp(unixSec, style) {
    const d = new Date(unixSec * 1000);
    if (isNaN(d)) return '';
    if (style === 'R') {
      const diff = Math.round((d.getTime() - Date.now()) / 1000);
      const abs = Math.abs(diff);
      const rtf = new Intl.RelativeTimeFormat('pt-BR', { numeric: 'auto' });
      if (abs < 60) return rtf.format(diff, 'second');
      if (abs < 3600) return rtf.format(Math.round(diff / 60), 'minute');
      if (abs < 86400) return rtf.format(Math.round(diff / 3600), 'hour');
      if (abs < 2592000) return rtf.format(Math.round(diff / 86400), 'day');
      return rtf.format(Math.round(diff / 2592000), 'month');
    }
    const map = {
      t: { hour: '2-digit', minute: '2-digit' },
      T: { hour: '2-digit', minute: '2-digit', second: '2-digit' },
      d: { day: '2-digit', month: '2-digit', year: 'numeric' },
      D: { day: 'numeric', month: 'long', year: 'numeric' },
      f: { day: 'numeric', month: 'long', year: 'numeric', hour: '2-digit', minute: '2-digit' },
      F: { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', hour: '2-digit', minute: '2-digit' },
    };
    return d.toLocaleString('pt-BR', map[style] || map.f);
  }

  function renderMarkdownHtml(raw, guild = null, mentions = []) {
    if (!raw) return '';
    const mentionUsers = new Map((mentions || []).map((u) => [u.id, u]));
    const blocks = [];
    // 1. Extrai blocos de código antes de qualquer formatação
    let s = String(raw).replace(/```([a-zA-Z0-9_+-]*)\n?([\s\S]*?)```/g, (_, lang, code) => {
      const idx = blocks.length;
      const cleanCode = code.replace(/\n$/, '');
      blocks.push(
        `<div class="dc-codeblock"><div class="dc-codeblock-head"><span>${escapeHtml(lang || 'texto')}</span>`
        + `<button type="button" class="dc-codeblock-copy" data-copy-code="${idx}">Copiar</button></div>`
        + `<pre data-code-idx="${idx}">${escapeHtml(cleanCode)}</pre></div>`
      );
      return `\u0000BLK${idx}\u0000`;
    });

    // Verifica se a mensagem contém somente emojis customizados (modo jumbo)
    const strippedEmojis = s.replace(/<a?:[a-zA-Z0-9_]+:\d+>/g, '').trim();
    const isJumbo = strippedEmojis.length === 0 && /<a?:[a-zA-Z0-9_]+:\d+>/.test(s);

    // 2. Escapa HTML (proteção total contra XSS)
    s = escapeHtml(s);

    // 3. Código inline `...`
    const inlines = [];
    s = s.replace(/`([^`\n]+)`/g, (_, code) => {
      const idx = inlines.length;
      inlines.push(`<code>${code}</code>`);
      return `\u0000INL${idx}\u0000`;
    });

    // 4. Links Markdown [texto](https://...) (protegidos em placeholder para evitar aninhamento)
    const anchors = [];
    s = s.replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, (_, label, url) => {
      const idx = anchors.length;
      anchors.push(`<a class="dc-link" data-url="${url}" href="${url}">${label}</a>`);
      return `\u0000LNK${idx}\u0000`;
    });

    // 5. URLs soltas
    s = s.replace(/(^|[\s(])(https?:\/\/[^\s<>"')]+)/g, (_, pre, url) =>
      `${pre}<a class="dc-link" data-url="${url}" href="${url}">${url}</a>`
    );
    s = s.replace(/\u0000LNK(\d+)\u0000/g, (_, i) => anchors[+i] || '');

    // 6. Emojis customizados <:nome:id> / <a:nome:id>
    s = s.replace(/&lt;(a?):([a-zA-Z0-9_]+):(\d+)&gt;/g, (_, anim, name, id) =>
      `<img class="dc-emoji${isJumbo ? ' jumbo' : ''}" src="${emojiCdnUrl(id, !!anim, isJumbo ? 128 : 64)}" alt=":${name}:" title=":${name}:" loading="lazy">`
    );

    // 7. Timestamps Discord <t:unix:style>
    s = s.replace(/&lt;t:(\d+)(?::([tTdDfFR]))?&gt;/g, (_, unix, st) =>
      `<span class="dc-ts" title="${escapeHtml(fmtDiscordTimestamp(+unix, 'F'))}">${escapeHtml(fmtDiscordTimestamp(+unix, st || 'f'))}</span>`
    );

    // 8. Menções <@id>, <#id>, <@&id>
    s = s.replace(/&lt;@!?(\d+)&gt;/g, (_, uid) => {
      const u = mentionUsers.get(uid) || DC.users.get(uid);
      const name = u ? displayName(u) : uid;
      return `<span class="dc-mention" data-uid="${uid}">@${escapeHtml(name)}</span>`;
    });
    s = s.replace(/&lt;#(\d+)&gt;/g, (_, cid) => {
      let cname = cid;
      if (guild) {
        const ch = (guild.channels || []).find((c) => c.id === cid);
        if (ch) cname = ch.name;
      }
      return `<span class="dc-mention" data-cid="${cid}">#${escapeHtml(cname)}</span>`;
    });
    s = s.replace(/&lt;@&amp;(\d+)&gt;/g, (_, rid) => {
      const r = guild?.roles?.[rid];
      const name = r ? r.name : rid;
      const col = r && r.color ? '#' + r.color.toString(16).padStart(6, '0') : '';
      const style = col ? ` style="color:${col};background:color-mix(in srgb,${col} 18%,transparent)"` : '';
      return `<span class="dc-mention"${style}>@${escapeHtml(name)}</span>`;
    });
    s = s.replace(/(^|\s)(@everyone|@here)\b/g, '$1<span class="dc-mention">$2</span>');

    // 9. Formatação inline (bold, italic, underline, strike, spoiler)
    s = s.replace(/\|\|(.+?)\|\|/gs, '<span class="dc-spoiler" tabindex="0">$1</span>');
    s = s.replace(/\*\*\*(.+?)\*\*\*/gs, '<strong><em>$1</em></strong>');
    s = s.replace(/\*\*(.+?)\*\*/gs, '<strong>$1</strong>');
    s = s.replace(/__(.+?)__/gs, '<u>$1</u>');
    s = s.replace(/~~(.+?)~~/gs, '<s>$1</s>');
    s = s.replace(/(^|[^\w\\])\*([^*\n]+)\*(?!\w)/g, '$1<em>$2</em>');
    s = s.replace(/(^|[^\w\\])_([^_\n]+)_(?!\w)/g, '$1<em>$2</em>');

    // 10. Blocos por linha (citações simples e multilinha >>>, cabeçalhos, subtexto)
    const lines = s.split('\n');
    const out = [];
    for (let i = 0; i < lines.length; i++) {
      const ln = lines[i];
      if (ln.startsWith('&gt;&gt;&gt; ')) {
        out.push(`<div class="dc-quote">${[ln.slice(13), ...lines.slice(i + 1)].join('<br>')}</div>`);
        break;
      }
      if (ln.startsWith('&gt; ')) out.push(`<div class="dc-quote">${ln.slice(5)}</div>`);
      else if (ln.startsWith('### ')) out.push(`<span class="dc-h3">${ln.slice(4)}</span>`);
      else if (ln.startsWith('## ')) out.push(`<span class="dc-h2">${ln.slice(3)}</span>`);
      else if (ln.startsWith('# ')) out.push(`<span class="dc-h1">${ln.slice(2)}</span>`);
      else if (ln.startsWith('-# ')) out.push(`<span class="dc-subtext">${ln.slice(3)}</span>`);
      else out.push(ln + '<br>');
    }
    s = out.join('').replace(/(<br>)+$/, '');

    // 11. Restaura código inline e blocos
    s = s.replace(/\u0000INL(\d+)\u0000/g, (_, i) => inlines[+i] || '');
    s = s.replace(/\u0000BLK(\d+)\u0000(<br>)?/g, (_, i) => blocks[+i] || '');
    return s;
  }

  /* ───────────────────────────── montagem e layout da gaveta ───────────────────────────── */
  function ensureDom() {
    if (drawerEl) return;
    scrimEl = $('#dc-scrim');
    drawerEl = $('#dc-drawer');
    lightboxEl = $('#dc-lightbox');

    scrimEl.addEventListener('mousedown', () => close());
    lightboxEl.addEventListener('click', (e) => {
      if (e.target === lightboxEl) closeLightbox();
    });

    // Delegação global de cliques internos (links, menções, spoilers, copiar código)
    drawerEl.addEventListener('click', (e) => {
      const link = e.target.closest('a.dc-link');
      if (link) {
        e.preventDefault();
        const url = link.dataset.url || link.href;
        if (url && /^https?:\/\//i.test(url)) {
          if (typeof newTab === 'function') {
            newTab(url, { activate: true });
            if (!isDocked()) close();
          }
        }
        return;
      }
      const sp = e.target.closest('.dc-spoiler');
      if (sp) { sp.classList.toggle('revealed'); return; }
      const cp = e.target.closest('.dc-codeblock-copy');
      if (cp) {
        const pre = cp.closest('.dc-codeblock')?.querySelector('pre');
        if (pre) {
          navigator.clipboard.writeText(pre.textContent || '');
          cp.textContent = 'Copiado!';
          Sound.play('tick');
          setTimeout(() => { cp.textContent = 'Copiar'; }, 1400);
        }
        return;
      }
      const mu = e.target.closest('.dc-mention[data-uid]');
      if (mu) { DiscordExtra.openMiniProfile(mu.dataset.uid, DC.view !== 'home' ? DC.view : null, mu); return; }
      const mc = e.target.closest('.dc-mention[data-cid]');
      if (mc) { selectChannel(mc.dataset.cid); return; }
    });

    // Drag & drop de arquivos na gaveta para anexar
    drawerEl.addEventListener('dragover', (e) => {
      if (DC.phase === 'ready' && DC.channelId && e.dataTransfer?.types?.includes('Files')) {
        e.preventDefault();
      }
    });
    drawerEl.addEventListener('drop', (e) => {
      if (DC.phase !== 'ready' || !DC.channelId) return;
      const files = [...(e.dataTransfer?.files || [])];
      if (files.length) { e.preventDefault(); stageFiles(files); }
    });

    syncLayoutVars();
    renderAll();
  }

  function isDocked() { return !!settings.dcDocked; }
  function currentWidth() {
    const maxW = Math.max(380, innerWidth - leftOffset() - (isDocked() ? 260 : 16));
    return clamp(settings.dcWidth || 820, 380, Math.min(1120, maxW));
  }
  function leftOffset() {
    const rail = settings.railHidden ? 0 : 52;
    if (settings.orientation === 'side') return rail + (settings.vcollapsed ? 52 : 236);
    return rail || 8;
  }
  function topOffset() {
    if (settings.orientation === 'side') return 48;
    return 88;
  }

  function syncLayoutVars() {
    if (!drawerEl) return;
    const w = currentWidth();
    const l = leftOffset();
    const t = topOffset();
    drawerEl.style.setProperty('--dc-w', w + 'px');
    drawerEl.style.setProperty('--dc-left', (isDocked() ? l : l + 4) + 'px');
    drawerEl.style.setProperty('--dc-top', (isDocked() ? t : t + 4) + 'px');
    drawerEl.style.setProperty('--dc-fs', (settings.dcFontSize || 14) + 'px');
    drawerEl.style.setProperty('--dc-msg-gap', (settings.dcMsgGap ?? 12) + 'px');
    drawerEl.dataset.dcTheme = settings.dcTheme || 'glass';
    drawerEl.classList.toggle('docked', isDocked());
    drawerEl.classList.toggle('compact', !!settings.dcCompact);
    drawerEl.classList.toggle('narrow', w < 740);
    drawerEl.classList.toggle('tiny', w < 540);
    if (w >= 540) { DC.sideOpenTiny = false; drawerEl.classList.remove('side-open'); }
  }

  function attachResizeHandle() {
    const rz = h('div.dc-resize', { title: 'Arraste para redimensionar' });
    rz.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      rz.setPointerCapture(e.pointerId);
      drawerEl.classList.add('resizing');
      const startX = e.clientX;
      const startW = drawerEl.getBoundingClientRect().width;
      const mv = (ev) => {
        const maxW = Math.max(380, innerWidth - leftOffset() - (isDocked() ? 240 : 16));
        settings.dcWidth = Math.round(clamp(startW + (ev.clientX - startX), 380, Math.min(1120, maxW)));
        syncLayoutVars();
        if (isDocked()) layout();
        else BlurSync.kick(80);
      };
      const up = () => {
        drawerEl.classList.remove('resizing');
        rz.removeEventListener('pointermove', mv);
        rz.removeEventListener('pointerup', up);
        rz.removeEventListener('pointercancel', up);
        save('settings');
        BlurSync.kick(120);
      };
      rz.addEventListener('pointermove', mv);
      rz.addEventListener('pointerup', up);
      rz.addEventListener('pointercancel', up);
    });
    return rz;
  }

  function open() {
    ensureDom();
    if (DC.open) return;
    if (typeof Pop !== 'undefined' && Pop.cur) Pop.hide({ instant: true, silent: true });
    if (typeof WhatsappUI !== 'undefined' && WhatsappUI.isOpen()) WhatsappUI.close({ silent: true });
    if (typeof AiUI !== 'undefined' && AiUI.isOpen()) AiUI.close({ silent: true });
    DC.open = true;
    syncLayoutVars();
    drawerEl.classList.add('open');
    scrimEl.classList.toggle('on', !isDocked());
    Sound.play('open');
    if (isDocked()) layout();
    else Overlay.sync();
    BlurSync.kick(320);
    renderRailButton();
    if (!DC.booted) {
      DC.booted = true;
      dcSend('init', { autoConnect: settings.dcAutoConnect !== false });
    }
    if (DC.phase === 'ready') {
      if (!refs.main) renderAll();
      if (!DC.channelId && DC.relationships.size === 0) {
        if (DC.dms.length) selectChannel(DC.dms[0].id, { silent: true });
        else if (DC.guilds.length) selectGuild(DC.guilds[0].id);
      }
      if (DC.channelId) {
        markCurrentChannelRead();
        setTimeout(() => refs.textarea?.focus(), 80);
      }
    }
  }

  function close({ silent = false } = {}) {
    if (!DC.open) return;
    DC.open = false;
    DiscordExtra.closeAll();
    closeModal();
    closeEmojiPicker();
    closeGifPicker();
    drawerEl.classList.remove('open');
    scrimEl.classList.remove('on');
    if (!silent) Sound.play('shut');
    if (isDocked()) layout();
    else Overlay.sync();
    BlurSync.kick(260);
    renderRailButton();
  }

  function toggle() {
    if (DC.open) close();
    else open();
  }

  function setDocked(val) {
    settings.dcDocked = !!val;
    save('settings');
    syncLayoutVars();
    if (DC.open) {
      scrimEl.classList.toggle('on', !isDocked());
      layout();
      Overlay.sync({ focusPage: false });
      BlurSync.kick(280);
    }
    Sound.play('whoosh');
    renderHeader();
  }

  /* ───────────────────────────── renderização geral ───────────────────────────── */
  function renderAll() {
    if (!drawerEl) return;
    syncLayoutVars();
    refs = {};
    if (DC.phase === 'ready' && DC.me) {
      buildReadyShell();
    } else if (DC.phase === 'connecting') {
      buildConnectingView();
    } else {
      buildLoginView();
    }
    drawerEl.append(attachResizeHandle());
    renderRailButton();
  }

  function buildConnectingView() {
    drawerEl.replaceChildren(
      h('div.dc-connecting-state', null,
        h('div.dc-login-top', null,
          h('button.dc-hbtn', { title: isDocked() ? 'Modo flutuante' : 'Encaixar ao lado', onclick: () => setDocked(!isDocked()) }, svg(DI.dock)),
          h('button.dc-hbtn', { title: 'Fechar', onclick: () => close() }, svg(DI.x))),
        h('div.dc-spinner'),
        h('div', { style: 'font:600 14px/1.2 var(--font-d);color:var(--dc-text)' }, DC.connDetail || 'Conectando ao Discord…'),
        h('div', { style: 'font-size:12px;color:var(--dc-text3)' }, 'Gateway nativo Rust · zlib-stream'),
        h('button.btn.sm', { style: 'margin-top:8px', onclick: () => { dcSend('logout'); } }, 'Usar outra conta'))
    );
  }

  function buildLoginView() {
    // A gaveta também é montada oculta durante a partida do navegador.
    const focusLogin = (input) => {
      if (!DC.open) return;
      setTimeout(() => { if (DC.open && input.isConnected) input.focus(); }, 40);
    };
    let tokenVal = '', emailVal = '', passVal = '', mfaCode = '';
    let showSecret = false;

    const card = h('div.dc-login-card');
    const paint = () => {
      const kids = [
        h('div.dc-login-hero', null,
          h('div.dc-login-logo', null, svg(DI.clyde)),
          h('div', null,
            h('h2', null, 'Discord no Solas'),
            h('p', null, 'Cliente ultraleve nativo em Rust · sem Discord Web'))),
      ];

      if (DC.loginError) kids.push(h('div.dc-login-err', null, DC.loginError));

      if (DC.mfaTicket) {
        const codeIn = h('input', { placeholder: '000 000', value: mfaCode, maxlength: 8, autocomplete: 'one-time-code' });
        codeIn.addEventListener('input', () => { mfaCode = codeIn.value; });
        codeIn.addEventListener('keydown', (e) => { if (e.key === 'Enter') submitMfa(); });
        const submitMfa = () => {
          if (!mfaCode.trim() || DC.loginBusy) return;
          DC.loginBusy = true; DC.loginError = ''; paint();
          dcSend('loginMfa', { ticket: DC.mfaTicket, code: mfaCode.trim() });
        };
        kids.push(
          h('div.dc-field-group', null,
            h('label', null, 'Código de autenticação 2FA (6 dígitos)'),
            h('div.dc-input-box', null, codeIn)),
          h('button.dc-btn-blurple', { disabled: DC.loginBusy, onclick: submitMfa }, DC.loginBusy ? 'Verificando…' : 'Confirmar código'),
          h('button.btn.ghost.sm', { style: 'width:100%;margin-top:8px', onclick: () => { DC.mfaTicket = ''; DC.loginError = ''; paint(); } }, 'Voltar'),
        );
        focusLogin(codeIn);
      } else {
        kids.push(
          h('div.dc-login-tabs', null,
            h('button' + (DC.loginTab === 'token' ? '.on' : ''), { onclick: () => { DC.loginTab = 'token'; DC.loginError = ''; Sound.play('tick'); paint(); } }, 'Token (instantâneo)'),
            h('button' + (DC.loginTab === 'email' ? '.on' : ''), { onclick: () => { DC.loginTab = 'email'; DC.loginError = ''; Sound.play('tick'); paint(); } }, 'E-mail e senha')),
        );

        if (DC.loginTab === 'token') {
          const inp = h('input', {
            type: showSecret ? 'text' : 'password',
            placeholder: 'Cole seu token do Discord aqui…',
            value: tokenVal,
            spellcheck: 'false',
            autocomplete: 'off',
          });
          inp.addEventListener('input', () => { tokenVal = inp.value; });
          const submitTok = () => {
            if (!tokenVal.trim() || DC.loginBusy) return;
            DC.loginBusy = true; DC.loginError = ''; paint();
            dcSend('loginToken', { token: tokenVal.trim(), bot: DC.isBotToken });
          };
          inp.addEventListener('keydown', (e) => { if (e.key === 'Enter') submitTok(); });

          kids.push(
            h('div.dc-field-group', null,
              h('label', null, 'Token de sessão'),
              h('div.dc-input-box', null,
                inp,
                h('button.dc-hbtn', { title: showSecret ? 'Ocultar' : 'Mostrar', onclick: () => { showSecret = !showSecret; paint(); } }, svg(showSecret ? DI.eyeOff : DI.eye)))),
            h('div.dc-check-row', null,
              h('span', null, 'Entrar como Bot (opcional)'),
              UI.toggle(DC.isBotToken, (v) => { DC.isBotToken = v; })),
            h('button.dc-btn-blurple', { disabled: DC.loginBusy, onclick: submitTok }, DC.loginBusy ? 'Validando e conectando…' : 'Conectar ao Discord'),
          );

          if (DC.hasSaved) {
            kids.push(h('button.btn', { style: 'width:100%;margin-top:8px', onclick: () => { DC.phase = 'connecting'; renderAll(); dcSend('connectSaved'); } }, 'Reconectar sessão salva'));
          }

          kids.push(
            h('details.dc-help-box', null,
              h('summary', null, h('span', null, 'Como pegar meu token em 10 segundos'), svg(DI.chev)),
              h('div.dc-help-body', null,
                h('ol', null,
                  h('li', null, 'Abra ', h('a.dc-link', { href: 'https://discord.com/app', dataset: { url: 'https://discord.com/app' } }, 'discord.com/app'), ' numa aba do Solas e faça login.'),
                  h('li', null, 'Pressione ', h('kbd', null, 'F12'), ' → aba ', h('b', null, 'Network / Rede'), ' e filtre por ', h('code', null, '/api/v9/'), '.'),
                  h('li', null, 'Clique em qualquer requisição → ', h('b', null, 'Headers'), ' → copie o valor de ', h('code', null, 'Authorization'), ' e cole acima.')))),
          );
          focusLogin(inp);
        } else {
          const emIn = h('input', { type: 'email', placeholder: 'voce@exemplo.com', value: emailVal, autocomplete: 'username' });
          const pwIn = h('input', { type: showSecret ? 'text' : 'password', placeholder: 'Sua senha', value: passVal, autocomplete: 'current-password' });
          emIn.addEventListener('input', () => { emailVal = emIn.value; });
          pwIn.addEventListener('input', () => { passVal = pwIn.value; });
          const submitEmail = () => {
            if (!emailVal.trim() || !passVal || DC.loginBusy) return;
            DC.loginBusy = true; DC.loginError = ''; paint();
            dcSend('loginEmail', { email: emailVal.trim(), password: passVal });
          };
          pwIn.addEventListener('keydown', (e) => { if (e.key === 'Enter') submitEmail(); });
          kids.push(
            h('div.dc-field-group', null, h('label', null, 'E-mail ou telefone'), h('div.dc-input-box', null, emIn)),
            h('div.dc-field-group', null,
              h('label', null, 'Senha'),
              h('div.dc-input-box', null,
                pwIn,
                h('button.dc-hbtn', { title: showSecret ? 'Ocultar' : 'Mostrar', onclick: () => { showSecret = !showSecret; paint(); } }, svg(showSecret ? DI.eyeOff : DI.eye)))),
            h('button.dc-btn-blurple', { disabled: DC.loginBusy, onclick: submitEmail }, DC.loginBusy ? 'Entrando…' : 'Entrar'),
          );
          focusLogin(emIn);
        }
      }

      kids.push(
        h('div.dc-sec-badge', null,
          svg(DI.lock),
          h('span', null, 'Token criptografado localmente com Windows DPAPI · nunca exposto à UI')),
      );
      card.replaceChildren(...kids);
    };

    paint();
    drawerEl.replaceChildren(
      h('div.dc-login-wrap', null,
        h('div.dc-login-top', null,
          h('button.dc-hbtn', { title: isDocked() ? 'Modo flutuante' : 'Encaixar ao lado', onclick: () => setDocked(!isDocked()) }, svg(DI.dock)),
          h('button.dc-hbtn', { title: 'Fechar (Esc)', onclick: () => close() }, svg(DI.x))),
        card),
    );
  }

  /* ───────────────────────────── shell conectado (4 colunas) ───────────────────────────── */
  function buildReadyShell() {
    refs.guilds = h('nav.dc-guilds', { 'aria-label': 'Servidores' });
    refs.sideHead = h('div.dc-side-head');
    refs.sideList = h('div.dc-side-list');
    refs.voiceBar = h('div.dc-voice-bar', { hidden: true });
    refs.userbar = h('div.dc-userbar');
    refs.side = h('aside.dc-side', null, refs.sideHead, refs.sideList, refs.voiceBar, refs.userbar);

    refs.head = h('header.dc-head');
    refs.connBanner = h('div.dc-conn-banner', { hidden: true });
    refs.content = h('div.dc-feed-wrap');
    refs.main = h('section.dc-main', null, refs.head, refs.connBanner, refs.content);

    refs.right = h('aside.dc-right', { hidden: true });

    const shell = h('div.dc-shell', null, refs.guilds, refs.side, refs.main, refs.right);
    drawerEl.replaceChildren(shell);

    renderGuildRail();
    renderSidebar();
    renderVoiceBar();
    renderUserBar();
    renderMainArea();
    renderRightPanel();
    renderConnBanner();
  }

  function renderConnBanner() {
    if (!refs.connBanner) return;
    if (DC.connState === 'connected') {
      refs.connBanner.hidden = true;
      return;
    }
    refs.connBanner.hidden = false;
    refs.connBanner.replaceChildren(
      h('div.dc-spinner', { style: 'width:13px;height:13px;border-width:2px' }),
      h('span', null, DC.connDetail || 'Reconectando ao Discord…'),
      h('button', { onclick: () => { Sound.play('click'); dcSend('reconnect'); } }, 'Reconectar'),
    );
  }

  /* ── Coluna 1: Rail de Servidores & Pastas ── */
  function renderGuildRail() {
    if (!refs.guilds) return;
    const kids = [];

    // Botão Home / DMs
    let dmMentions = 0, dmUnread = false;
    for (const dm of DC.dms) {
      const m = channelMentions(dm.id);
      dmMentions += m;
      if (m > 0 || isChannelUnread(dm)) dmUnread = true;
    }
    const homeBtn = h('button.dc-gitem.home' + (DC.view === 'home' ? '.active' : '') + (dmUnread ? '.unread' : ''), {
      'aria-label': 'Mensagens diretas',
      onclick: () => selectHome(),
      onmouseenter: () => Tip.show(homeBtn, 'Mensagens diretas', 'side'),
      onmouseleave: () => Tip.hide(),
    }, svg(DI.clyde), dmMentions > 0 ? h('span.dc-gbadge', null, dmMentions > 99 ? '99+' : String(dmMentions)) : null);
    kids.push(homeBtn, h('div.dc-gsep'));

    const makeGuildBtn = (g) => {
      const info = guildBadgeInfo(g);
      const active = DC.view === g.id;
      const muted = isGuildMuted(g.id);
      const url = guildIconUrl(g, 128);
      const vList = DC.voiceStates.get(g.id) || [];
      const hasVoice = vList.length > 0;
      const meInVoice = (DC.voice.state !== 'disconnected' && DC.voice.guildId === g.id)
        || (DC.me && vList.some((vs) => vs.user_id === DC.me.id));
      const tipTxt = g.name
        + (hasVoice ? ` · ${vList.length} em voz` : '')
        + (muted ? ' · Silenciado' : '');
      const btn = h('button.dc-gitem' + (active ? '.active' : '') + (info.unread ? '.unread' : '') + (muted ? '.muted' : ''), {
        'aria-label': tipTxt,
        onclick: () => selectGuild(g.id),
        oncontextmenu: (e) => { e.preventDefault(); DiscordExtra.guildContextMenu(g, { x: e.clientX, y: e.clientY }); },
        onmouseenter: () => Tip.show(btn, tipTxt, 'side'),
        onmouseleave: () => Tip.hide(),
      });
      if (url) {
        const img = h('img', { src: url, alt: '', loading: 'lazy', decoding: 'async', draggable: 'false' });
        img.onerror = () => img.replaceWith(document.createTextNode(guildInitials(g.name)));
        btn.append(img);
      } else {
        btn.style.background = active ? '' : letterColor(g.name);
        btn.style.color = '#fff';
        btn.append(guildInitials(g.name));
      }
      if (hasVoice || meInVoice) {
        btn.append(h('span.dc-gvoice' + (meInVoice ? '.me' : ''), null, svg(DI.vol)));
      }
      if (info.mentions > 0) btn.append(h('span.dc-gbadge', null, info.mentions > 99 ? '99+' : String(info.mentions)));
      return btn;
    };

    // Ordem fiel ao Discord: servidores novos (sem posição nas pastas) no topo, seguidos exatamente pelas pastas e avulsos do Protobuf
    const folderedIds = new Set();
    if (Array.isArray(DC.guildFolders) && DC.guildFolders.length) {
      for (const f of DC.guildFolders) {
        for (const id of f.guild_ids || []) if (DC.guildMap.has(id)) folderedIds.add(id);
      }
    }
    for (const g of DC.guilds) {
      if (!folderedIds.has(g.id)) kids.push(makeGuildBtn(g));
    }

    if (Array.isArray(DC.guildFolders) && DC.guildFolders.length) {
      const seen = new Set();
      for (const f of DC.guildFolders) {
        const ids = (f.guild_ids || []).filter((id) => DC.guildMap.has(id) && !seen.has(id));
        if (!ids.length) continue;
        ids.forEach((id) => seen.add(id));
        // No Discord, entrada com id == null (ou 0) é servidor avulso na ordem; qualquer id válido é uma pasta real
        const isRealFolder = f.id != null && f.id !== 0 && f.id !== '';
        if (!isRealFolder) {
          for (const id of ids) kids.push(makeGuildBtn(DC.guildMap.get(id)));
          continue;
        }
        const fid = String(f.id);
        const isOpen = DC.openFolders.has(fid);
        const fColor = f.color ? '#' + Number(f.color).toString(16).padStart(6, '0') : '#5865f2';
        let fMentions = 0, fUnread = false, hasActive = false, fVoice = false, fMeVoice = false;
        for (const id of ids) {
          const info = guildBadgeInfo(DC.guildMap.get(id));
          fMentions += info.mentions;
          if (info.unread) fUnread = true;
          if (DC.view === id) hasActive = true;
          const vl = DC.voiceStates.get(id) || [];
          if (vl.length > 0) fVoice = true;
          if ((DC.voice.state !== 'disconnected' && DC.voice.guildId === id) || (DC.me && vl.some((vs) => vs.user_id === DC.me.id))) {
            fMeVoice = true;
          }
        }
        const fTip = `${f.name || 'Pasta'} · ${ids.length} servidor${ids.length === 1 ? '' : 'es'}`;
        const folderEl = h('div.dc-folder' + (isOpen ? '' : '.collapsed') + (!isOpen && fUnread ? '.unread' : '') + (!isOpen && hasActive ? '.has-active' : ''), {
          style: `--fc:${fColor}`,
        });
        const head = h('button.dc-folder-head', {
          'aria-label': fTip,
          onclick: () => {
            if (isOpen) DC.openFolders.delete(fid); else DC.openFolders.add(fid);
            Sound.play('tick');
            renderGuildRail();
          },
          oncontextmenu: (e) => { e.preventDefault(); DiscordExtra.folderContextMenu(f, ids, { x: e.clientX, y: e.clientY }); },
          onmouseenter: () => Tip.show(head, fTip, 'side'),
          onmouseleave: () => Tip.hide(),
        });
        if (isOpen) {
          head.append(svg(DI.folder));
          folderEl.append(head);
          for (const id of ids) folderEl.append(makeGuildBtn(DC.guildMap.get(id)));
        } else {
          const mini = h('div.dc-folder-mini');
          for (const id of ids.slice(0, 4)) {
            const g = DC.guildMap.get(id);
            const u = guildIconUrl(g, 32);
            mini.append(u ? h('img', { src: u, alt: '', loading: 'lazy' }) : h('span', null, guildInitials(g.name).slice(0, 2)));
          }
          head.append(mini);
          folderEl.append(head);
          if (fVoice || fMeVoice) folderEl.append(h('span.dc-gvoice' + (fMeVoice ? '.me' : ''), null, svg(DI.vol)));
          if (fMentions > 0) folderEl.append(h('span.dc-gbadge', null, fMentions > 99 ? '99+' : String(fMentions)));
        }
        kids.push(folderEl);
      }
    }

    // Botão Entrar em servidor (+)
    const addBtn = h('button.dc-gitem.add', {
      'aria-label': 'Entrar em servidor via convite',
      onclick: () => openInviteModal(),
      onmouseenter: () => Tip.show(addBtn, 'Entrar em servidor (convite)', 'side'),
      onmouseleave: () => Tip.hide(),
    }, svg(DI.plus));
    kids.push(h('div.dc-gsep'), addBtn);

    refs.guilds.replaceChildren(...kids);
  }

  /* ── Coluna 2: Canais ou DMs ── */
  function renderSidebar() {
    if (!refs.sideHead || !refs.sideList) return;
    if (DC.view === 'home') {
      refs.sideHead.classList.remove('has-banner');
      refs.sideHead.replaceChildren(
        h('button.dc-jump-btn', { onclick: () => openQuickSwitcher() },
          svg(DI.search), h('span', null, 'Ir para conversa…'), h('kbd', null, 'Ctrl P'))
      );
      const kids = [];
      kids.push(
        h('button.dc-ch' + (DC.homeMode === 'friends' ? '.active' : ''), {
          onclick: () => { DC.homeMode = 'friends'; DC.channelId = null; DC.viewVoiceStage = null; Sound.play('tick'); closeTinySide(); renderSidebar(); renderMainArea(); renderRightPanel(); },
        }, svg(DI.friends), h('span.dc-ch-name', null, 'Amigos'))
      );
      kids.push(
        h('div.dc-cat', { style: 'padding-top:14px;cursor:default' },
          h('span', { style: 'flex:1' }, 'Mensagens diretas'),
          h('button.dc-hbtn', {
            style: 'width:20px;height:20px;margin-left:auto',
            title: 'Nova DM ou Grupo',
            onclick: (e) => { e.stopPropagation(); DiscordExtra.openNewDmModal(); },
          }, svg(DI.plus)))
      );

      const shownDms = DC.dms.slice(0, DC.dmLimit);
      for (const dm of shownDms) {
        const peer = dm.type === 1 ? dmPeer(dm) : null;
        const pres = peer ? userPresence(peer.id) : null;
        const unread = isChannelUnread(dm);
        const mentions = channelMentions(dm.id);
        const active = DC.homeMode === 'dm' && DC.channelId === dm.id;
        const sub = dm.type === 3
          ? `${(dm.recipient_ids || []).length + 1} membros`
          : (activityText(pres) || (pres && pres.status !== 'offline' ? STATUS_LABEL[pres.status] : ''));
        let dmAv;
        if (peer) {
          dmAv = avatarEl(peer, { status: pres?.status || 'offline' });
        } else if (dm.icon) {
          const gUrl = `https://cdn.discordapp.com/channel-icons/${dm.id}/${dm.icon}.webp?size=64`;
          const fb = () => h('span.dc-av-fb', { style: `--c:${letterColor(dmTitle(dm))}` }, dmTitle(dm)[0]?.toUpperCase() || 'G');
          const img = h('img.dc-av', { src: gUrl, alt: '', loading: 'lazy', decoding: 'async' });
          img.onerror = () => img.replaceWith(fb());
          dmAv = h('span.dc-av-wrap', null, img);
        } else {
          dmAv = h('span.dc-av-wrap', null, h('span.dc-av-fb', { style: `--c:${letterColor(dmTitle(dm))}` }, dmTitle(dm)[0]?.toUpperCase() || 'G'));
        }
        const dmMuted = isChannelMuted('null', dm.id);
        const row = h('button.dc-dm' + (active ? '.active' : '') + (unread && !dmMuted ? '.unread' : '') + (dmMuted ? '.muted' : ''), {
          onclick: () => selectChannel(dm.id),
          oncontextmenu: (e) => { e.preventDefault(); DiscordExtra.dmContextMenu(dm, { x: e.clientX, y: e.clientY }); },
        },
          dmAv,
          h('div.dc-dm-meta', null,
            h('div.dc-dm-name', null, dmTitle(dm)),
            sub ? h('div.dc-dm-sub', null, sub) : null),
          mentions > 0 ? h('span.dc-ch-badge', null, String(mentions)) : null);
        kids.push(row);
      }
      if (DC.dms.length > DC.dmLimit) {
        kids.push(h('button.btn.ghost.sm', {
          style: 'margin:6px 4px',
          onclick: () => { DC.dmLimit += 80; renderSidebar(); },
        }, `Mostrar mais (${DC.dms.length - DC.dmLimit} restantes)`));
      }
      if (!DC.dms.length) {
        kids.push(h('div', { style: 'padding:16px 10px;font-size:12px;color:var(--dc-text3)' }, 'Nenhuma conversa ainda.'));
      }
      refs.sideList.replaceChildren(...kids);
      return;
    }

    const g = DC.guildMap.get(DC.view);
    if (!g) return;
    const gMenuBtn = h('button.dc-side-title', {
      title: `${g.name} · clique para opções do servidor`,
      style: 'text-align:left;display:flex;align-items:center;gap:4px',
      onclick: (e) => {
        const r = e.currentTarget.getBoundingClientRect();
        DiscordExtra.guildContextMenu(g, { x: r.left, y: r.bottom + 6 });
      },
      oncontextmenu: (e) => { e.preventDefault(); DiscordExtra.guildContextMenu(g, { x: e.clientX, y: e.clientY }); },
    }, h('span', { style: 'overflow:hidden;text-overflow:ellipsis;white-space:nowrap' }, g.name), svg(DI.chev));

    const headKids = [];
    if (g.banner) {
      refs.sideHead.classList.add('has-banner');
      const ext = g.banner.startsWith('a_') ? 'gif' : 'webp';
      const bImg = h('img.dc-guild-banner-img', {
        src: `https://cdn.discordapp.com/banners/${g.id}/${g.banner}.${ext}?size=512`,
        alt: '', loading: 'lazy', decoding: 'async',
      });
      bImg.onerror = () => {
        if (bImg.src.includes('.webp')) {
          bImg.src = `https://cdn.discordapp.com/banners/${g.id}/${g.banner}.png?size=512`;
        } else {
          bImg.remove();
          refs.sideHead.classList.remove('has-banner');
        }
      };
      headKids.push(bImg);
      if (g.premium_tier > 0) {
        headKids.push(h('span.dc-boost-pill', null, `Nível ${g.premium_tier}`));
      }
    } else {
      refs.sideHead.classList.remove('has-banner');
    }
    headKids.push(
      gMenuBtn,
      g.member_count ? h('span.dc-side-sub', null, `${g.member_count}`) : null,
      h('button.dc-hbtn', { title: 'Ir rápido (Ctrl+P)', onclick: () => openQuickSwitcher() }, svg(DI.search))
    );
    refs.sideHead.replaceChildren(...headKids);

    const chs = [...(g.channels || [])];
    const cats = chs.filter((c) => c.type === 4).sort((a, b) => (a.position || 0) - (b.position || 0));
    // Oculta canais privados sem permissão VIEW_CHANNEL (calculado em Rust)
    const nonCats = chs.filter((c) => c.type !== 4 && c.can_view !== false);
    const byParent = new Map();
    for (const c of nonCats) {
      const pid = c.parent_id || '__root__';
      if (!byParent.has(pid)) byParent.set(pid, []);
      byParent.get(pid).push(c);
    }
    const threadsByParent = new Map();
    for (const th of g.threads || []) {
      if (!th.parent_id) continue;
      if (!threadsByParent.has(th.parent_id)) threadsByParent.set(th.parent_id, []);
      threadsByParent.get(th.parent_id).push(th);
    }
    const sortCh = (arr) => arr.sort((a, b) => {
      const va = a.type === 2 || a.type === 13 ? 1 : 0;
      const vb = b.type === 2 || b.type === 13 ? 1 : 0;
      if (va !== vb) return va - vb;
      return (a.position || 0) - (b.position || 0);
    });

    const vStates = DC.voiceStates.get(g.id) || [];
    const canMoveVoice = DiscordExtra.hasPerm(g, DiscordExtra.PERM.MOVE_VOICE);
    const renderChannelRow = (ch) => {
      const isVoice = ch.type === 2 || ch.type === 13;
      const ico = ch.type === 5 ? DI.mega : isVoice ? DI.vol : ch.type === 15 ? DI.forum : DI.hash;
      const inThisVoice = isVoice && DC.voice.state !== 'disconnected' && DC.voice.channelId === ch.id;
      const active = DC.channelId === ch.id || inThisVoice;
      const chMuted = isChannelMuted(g.id, ch.id);
      const unread = !isVoice && !chMuted && isChannelUnread(ch);
      const mentions = channelMentions(ch.id);
      const usersHere = isVoice ? vStates.filter((vs) => vs.channel_id === ch.id) : [];
      const wrap = h('div' + (isVoice ? '.dc-voice-drop' : ''), isVoice ? { dataset: { vcId: ch.id, guildId: g.id } } : null);
      const chatBtn = isVoice ? h('span.dc-ch-chat', {
        role: 'button',
        title: 'Abrir chat de texto do canal de voz',
        onclick: (e) => {
          e.stopPropagation();
          DC.viewVoiceStage = null;
          selectChannel(ch.id);
        },
      }, svg(DI.forum)) : null;
      const limitPill = isVoice && ch.user_limit > 0
        ? h('span.dc-vc-limit' + (usersHere.length >= ch.user_limit ? '.full' : ''), null, `${usersHere.length}/${ch.user_limit}`)
        : null;
      const btn = h('button.dc-ch' + (active ? '.active' : '') + (unread ? '.unread' : '') + (chMuted ? '.muted' : ''), {
        style: inThisVoice ? 'color:var(--dc-green)' : null,
        onclick: () => {
          if (isVoice) {
            if (inThisVoice) {
              DC.view = g.id;
              DC.channelId = ch.id;
              DC.viewVoiceStage = ch.id;
              closeTinySide();
              renderSidebar();
              renderMainArea();
              renderRightPanel();
            } else {
              joinVoiceChannel(g.id, ch.id);
            }
          } else {
            selectChannel(ch.id);
          }
        },
        oncontextmenu: (e) => {
          e.preventDefault();
          DiscordExtra.channelContextMenu(g, ch, { x: e.clientX, y: e.clientY });
        },
      }, svg(ico), h('span.dc-ch-name', null, ch.name || 'canal'), chatBtn, limitPill, mentions > 0 ? h('span.dc-ch-badge', null, String(mentions)) : null);
      wrap.append(btn);

      // Tópicos (Threads) ativos aninhados abaixo do canal pai
      const ths = threadsByParent.get(ch.id);
      if (ths && ths.length && ch.type !== 15) {
        const thWrap = h('div.dc-threads');
        for (const th of ths) {
          const tActive = DC.channelId === th.id;
          thWrap.append(
            h('button.dc-thread' + (tActive ? '.active' : ''), {
              onclick: () => selectChannel(th.id),
              oncontextmenu: (e) => { e.preventDefault(); DiscordExtra.channelContextMenu(g, th, { x: e.clientX, y: e.clientY }); },
            }, h('span', null, th.name || 'tópico'))
          );
        }
        wrap.append(thWrap);
      }

      if (isVoice && usersHere.length) {
        const list = h('div.dc-voice-users');
        for (const vs of usersHere) {
          const u = DC.users.get(vs.user_id) || { id: vs.user_id, username: vs.user_id };
          const isMe = !!(DC.me && vs.user_id === DC.me.id);
          const canDrag = isMe || canMoveVoice;
          const isSpk = DC.voice.speaking.has(vs.user_id);
          const uRow = h('div.dc-vuser' + (isSpk ? '.speaking' : '') + (canDrag ? '.draggable' : ''), {
            dataset: { vuid: vs.user_id },
            title: canDrag ? 'Arraste para outro canal de voz para mover' : null,
            onclick: (e) => {
              e.stopPropagation();
              if (performance.now() - justDraggedAt < 250) return;
              DiscordExtra.openMiniProfile(u.id, g.id, uRow);
            },
            oncontextmenu: (e) => { e.preventDefault(); DiscordExtra.userContextMenu(u, g, { x: e.clientX, y: e.clientY }, vs); },
          },
            avatarEl(u, { size: 'sm' }),
            h('span.dc-vu-name', null, displayName(u)),
            vs.self_stream ? h('span.dc-live-pill', null, 'AO VIVO') : null,
            h('span.dc-vu-ico', null,
              (vs.self_mute || vs.mute) ? svg(DI.micoff) : null,
              (vs.self_deaf || vs.deaf) ? svg(DI.deaf) : null));
          if (canDrag) {
            uRow.addEventListener('pointerdown', (e) => {
              if (e.button !== 0) return;
              startVoiceUserDrag(e, g, ch, u, uRow, isMe);
            });
          }
          list.append(uRow);
        }
        wrap.append(list);
      }
      return wrap;
    };

    const kids = [];
    for (const ch of sortCh(byParent.get('__root__') || [])) kids.push(renderChannelRow(ch));
    for (const cat of cats) {
      const items = sortCh(byParent.get(cat.id) || []);
      if (!items.length && !DiscordExtra.hasPerm(g, DiscordExtra.PERM.MANAGE_CH)) continue;
      const collapsed = DC.collapsedCats.has(cat.id);
      kids.push(
        h('button.dc-cat' + (collapsed ? '.collapsed' : ''), {
          onclick: () => {
            if (collapsed) DC.collapsedCats.delete(cat.id); else DC.collapsedCats.add(cat.id);
            Sound.play('tick');
            renderSidebar();
          },
          oncontextmenu: (e) => { e.preventDefault(); DiscordExtra.channelContextMenu(g, cat, { x: e.clientX, y: e.clientY }); },
        }, svg(DI.chev), h('span', null, cat.name || 'Categoria'))
      );
      for (const ch of items) {
        if (!collapsed || ch.id === DC.channelId || isChannelUnread(ch) || channelMentions(ch.id) > 0) {
          kids.push(renderChannelRow(ch));
        }
      }
    }
    refs.sideList.replaceChildren(...kids);
  }

  /* ── Arrastar e soltar participante entre canais de voz via Pointer Events (100% confiável no WebView2) ── */
  function startVoiceUserDrag(downEv, guild, fromCh, user, rowEl, isMe) {
    const startX = downEv.clientX;
    const startY = downEv.clientY;
    let active = false;
    let ghost = null;
    let hoverWrap = null;
    let hoverBtn = null;

    const clearHover = () => {
      if (hoverBtn) hoverBtn.classList.remove('drop-target');
      hoverBtn = null;
      hoverWrap = null;
    };

    const onMove = (ev) => {
      if (!active) {
        if (Math.hypot(ev.clientX - startX, ev.clientY - startY) < 6) return;
        active = true;
        rowEl.classList.add('dragging');
        ghost = h('div.dc-drag-ghost', null,
          avatarEl(user, { size: 'sm' }),
          h('span', null, displayName(user)),
          h('small', null, '→ solte em um canal'));
        document.body.append(ghost);
      }
      ghost.style.left = `${ev.clientX}px`;
      ghost.style.top = `${ev.clientY}px`;

      const hit = document.elementsFromPoint(ev.clientX, ev.clientY)
        .find((el) => el.classList?.contains('dc-voice-drop') && el.dataset.guildId === guild.id && el.dataset.vcId !== fromCh.id);
      if (hit !== hoverWrap) {
        clearHover();
        if (hit) {
          hoverWrap = hit;
          hoverBtn = hit.querySelector('.dc-ch');
          hoverBtn?.classList.add('drop-target');
        }
      }
    };

    const finish = (ev, cancelled = false) => {
      window.removeEventListener('pointermove', onMove, true);
      window.removeEventListener('pointerup', onUp, true);
      window.removeEventListener('pointercancel', onCancel, true);
      const targetChId = !cancelled && hoverWrap ? hoverWrap.dataset.vcId : null;
      clearHover();
      rowEl.classList.remove('dragging');
      if (ghost) { ghost.remove(); ghost = null; }
      if (active) {
        justDraggedAt = performance.now();
        if (targetChId && targetChId !== fromCh.id) {
          if (isMe) {
            joinVoiceChannel(guild.id, targetChId);
          } else {
            DiscordSound.play('moved');
            dcSend('modifyVoiceMember', { guildId: guild.id, userId: user.id, channelId: targetChId });
          }
        }
      }
    };
    const onUp = (ev) => finish(ev, false);
    const onCancel = (ev) => finish(ev, true);

    window.addEventListener('pointermove', onMove, true);
    window.addEventListener('pointerup', onUp, true);
    window.addEventListener('pointercancel', onCancel, true);
  }

  function joinVoiceChannel(guildId, channelId, ring = false) {
    if (!channelId) return;
    const wasSwitching = DC.voice.state !== 'disconnected' && DC.voice.channelId && DC.voice.channelId !== channelId;
    DiscordSound.play(ring ? 'ring' : wasSwitching ? 'moved' : 'join');
    DC.voice.state = 'connecting';
    DC.voice.guildId = guildId || null;
    DC.voice.channelId = channelId;
    DC.voice.detail = 'Conectando à chamada…';
    DC.voice.e2ee = false;
    DC.voice.privacyCode = null;
    if (guildId) {
      DC.view = guildId;
      DC.lastGuildCh.set(guildId, channelId);
    } else {
      DC.view = 'home';
      DC.homeMode = 'dm';
    }
    DC.channelId = channelId;
    DC.viewVoiceStage = channelId;
    closeTinySide();
    dcSend('joinVoice', { guildId: guildId || null, channelId, ring: !!ring });
    renderVoiceBar();
    renderGuildRail();
    renderSidebar();
    renderMainArea();
    renderRightPanel();
    renderRailButton();
  }

  function leaveVoiceChannel() {
    DiscordSound.play('disconnect');
    dcSend('leaveVoice');
    DC.voice.state = 'disconnected';
    DC.voice.guildId = null;
    DC.voice.channelId = null;
    DC.voice.detail = '';
    DC.voice.ping = null;
    DC.voice.e2ee = false;
    DC.voice.privacyCode = null;
    DC.voice.speaking.clear();
    if (DC.viewVoiceStage) {
      DC.viewVoiceStage = null;
      renderMainArea();
    }
    renderVoiceBar();
    renderGuildRail();
    renderSidebar();
    renderRailButton();
  }

  function resolveChannelAndGuild(cid, gid = null) {
    if (!cid) return { ch: null, guild: null };
    if (DC.dmMap.has(cid)) return { ch: DC.dmMap.get(cid), guild: null };
    if (gid && DC.guildMap.has(gid)) {
      const g = DC.guildMap.get(gid);
      const c = (g.channels || []).find((x) => x.id === cid);
      if (c) return { ch: c, guild: g };
    }
    for (const g of DC.guilds) {
      const c = (g.channels || []).find((x) => x.id === cid);
      if (c) return { ch: c, guild: g };
    }
    return { ch: null, guild: gid ? DC.guildMap.get(gid) || null : null };
  }

  function renderVoiceBar() {
    if (!refs.voiceBar) return;
    const v = DC.voice;
    if (!v || v.state === 'disconnected' || !v.channelId) {
      refs.voiceBar.hidden = true;
      refs.voiceBar.replaceChildren();
      return;
    }
    refs.voiceBar.hidden = false;
    refs.voiceBar.className = 'dc-voice-bar' + (v.state === 'connecting' ? ' connecting' : v.state === 'error' ? ' error' : '');
    const { ch, guild } = resolveChannelAndGuild(v.channelId, v.guildId);
    const chLabel = ch ? (guild ? ch.name : dmTitle(ch)) : 'Canal de voz';
    const subLabel = v.state === 'connected'
      ? (guild ? `${chLabel} / ${guild.name}` : `Chamada · ${chLabel}`)
      : (v.detail || chLabel);
    const headTxt = v.state === 'connected'
      ? `Voz conectada${v.ping != null ? ` · ${v.ping} ms` : ''}`
      : v.state === 'error' ? 'Erro na voz' : 'Conectando voz…';

    refs.voiceBar.replaceChildren(
      h('div.dc-vb-top', null,
        h('button.dc-vb-status', {
          title: 'Abrir palco da chamada',
          onclick: () => {
            if (guild) { DC.view = guild.id; }
            else { DC.view = 'home'; DC.homeMode = 'dm'; }
            DC.channelId = v.channelId;
            DC.viewVoiceStage = v.channelId;
            renderGuildRail();
            renderSidebar();
            renderMainArea();
            renderRightPanel();
          },
        },
          h('div.dc-vb-line1', null,
            h('span', null, headTxt),
            v.state === 'connected' ? h('span.dc-e2ee-pill', {
              title: v.e2ee ? 'Criptografia DAVE v1 E2EE ativa · clique para ver código' : 'Transporte AEAD ativo · ver status DAVE E2EE',
              onclick: (e) => { e.stopPropagation(); DiscordExtra.openDaveCodeModal(); },
            }, svg(DiscordExtra.XI.shield), v.e2ee ? 'E2EE' : 'AEAD') : null),
          h('div.dc-vb-line2', { title: subLabel }, subLabel)),
        h('button.dc-hbtn', {
          title: 'Abrir chat de texto da chamada',
          onclick: () => { DC.viewVoiceStage = null; selectChannel(v.channelId); },
        }, svg(DI.forum)),
        h('button.dc-hbtn.hangup', {
          title: 'Desconectar da chamada de voz',
          onclick: () => leaveVoiceChannel(),
        }, svg(DiscordExtra.XI.hangup))),
    );
  }

  function renderUserBar() {
    if (!refs.userbar || !DC.me) return;
    const pingCls = DC.ping == null ? '' : DC.ping < 120 ? '' : DC.ping < 250 ? '.warn' : '.bad';
    const sub = DC.me.custom_status?.text || (DC.ping != null ? `${STATUS_LABEL[DC.myStatus] || 'Online'} · ${DC.ping} ms` : STATUS_LABEL[DC.myStatus] || 'Online');
    const muted = !!DC.voice.selfMute;
    const deaf = !!DC.voice.selfDeaf;
    refs.userbar.replaceChildren(
      h('button.dc-me-btn', {
        onclick: () => openStatusPopout(),
        oncontextmenu: (e) => { e.preventDefault(); DiscordExtra.openMiniProfile(DC.me.id, DC.view !== 'home' ? DC.view : null, refs.userbar); },
        title: 'Status, estatísticas e conta',
      },
        avatarEl(DC.me, { status: DC.myStatus || 'online' }),
        h('div.dc-me-info', null,
          h('div.dc-me-name', null, displayName(DC.me)),
          h('div.dc-me-sub', null,
            DC.connState === 'connected' ? h('span.dc-ping-dot' + pingCls) : null,
            h('span', { style: 'overflow:hidden;text-overflow:ellipsis' }, sub)))),
      h('button.dc-hbtn' + (muted ? '.off' : ''), {
        title: muted ? 'Reativar microfone' : 'Silenciar microfone',
        onclick: () => { DiscordSound.play(muted ? 'unmute' : 'mute'); dcSend('setVoiceMuteDeaf', { mute: !muted }); },
      }, svg(muted ? DI.micoff : DiscordExtra.XI.mic)),
      h('button.dc-hbtn' + (deaf ? '.off' : ''), {
        title: deaf ? 'Reativar áudio (desensurdecer)' : 'Ensurdecer áudio',
        onclick: () => { DiscordSound.play(deaf ? 'undeafen' : 'deafen'); dcSend('setVoiceMuteDeaf', { deaf: !deaf }); },
      }, svg(deaf ? DI.deaf : DiscordExtra.XI.headset)),
      h('button.dc-hbtn', { title: 'Configurações do Discord', onclick: () => DiscordExtra.openSettingsOverlay('account') }, svg(DI.cog)),
    );
  }

  /* ── Coluna 3: Cabeçalho, Chat ou Amigos ── */
  function currentChannel() {
    if (!DC.channelId) return null;
    if (DC.dmMap.has(DC.channelId)) return DC.dmMap.get(DC.channelId);
    for (const g of DC.guilds) {
      const c = (g.channels || []).find((x) => x.id === DC.channelId);
      if (c) return c;
      const th = (g.threads || []).find((x) => x.id === DC.channelId);
      if (th) return th;
    }
    return null;
  }

  function renderHeader() {
    if (!refs.head) return;
    const ch = currentChannel();
    const isFriends = DC.view === 'home' && DC.homeMode === 'friends';
    const isDm = ch && (ch.type === 1 || ch.type === 3);
    const isVoiceCh = ch && (ch.type === 2 || ch.type === 13);
    const inThisCall = ch && DC.voice.state !== 'disconnected' && DC.voice.channelId === ch.id;
    const onStage = ch && DC.viewVoiceStage === ch.id;
    const title = isFriends ? 'Amigos' : isDm ? dmTitle(ch) : (ch?.name || 'Discord');
    const ico = isFriends ? DI.friends : isDm ? DI.at : isVoiceCh ? DI.vol : ch?.type === 5 ? DI.mega : ch?.type === 15 ? DI.forum : DI.hash;
    const peer = isDm && ch.type === 1 ? dmPeer(ch) : null;

    const titleEl = peer
      ? h('button.dc-head-title', {
        style: 'cursor:pointer',
        title: 'Abrir perfil',
        onclick: (e) => DiscordExtra.openMiniProfile(peer.id, null, e.currentTarget),
      }, title)
      : h('span.dc-head-title', null, title);

    refs.head.replaceChildren(...[
      h('button.dc-hbtn.dc-sidebar-toggle', { title: 'Canais e servidores', onclick: () => { DC.sideOpenTiny = !DC.sideOpenTiny; drawerEl.classList.toggle('side-open', DC.sideOpenTiny); Sound.play('tick'); } }, svg(DI.menu)),
      h('span.dc-head-ico', null, svg(ico)),
      titleEl,
      peer ? h('span.dc-st.' + (userPresence(peer.id).status || 'offline'), { style: 'position:static;border:0;width:8px;height:8px' }) : null,
      ch?.topic ? h('span.dc-head-sep') : null,
      ch?.topic ? h('span.dc-head-topic', { title: ch.topic }, ch.topic) : null,
      h('div.dc-head-actions', null,
        isDm ? h('button.dc-hbtn' + (inThisCall ? '.on' : ''), {
          title: inThisCall ? (onStage ? 'Voltar para o chat da DM' : 'Mostrar palco da chamada') : 'Iniciar chamada de voz (nativa Rust)',
          onclick: () => {
            if (inThisCall) {
              DC.viewVoiceStage = onStage ? null : ch.id;
              renderMainArea();
            } else {
              joinVoiceChannel(null, ch.id, true);
            }
          },
        }, svg(DI.phone)) : null,
        isVoiceCh ? h('button.dc-hbtn' + (onStage ? '.on' : ''), {
          title: onStage ? 'Abrir chat de texto do canal de voz' : 'Ver palco da chamada',
          onclick: () => {
            if (onStage) { DC.viewVoiceStage = null; selectChannel(ch.id); }
            else { DC.viewVoiceStage = ch.id; renderMainArea(); }
          },
        }, svg(onStage ? DI.forum : DI.vol)) : null,
        ch && ch.type !== 15 && !onStage ? h('button.dc-hbtn' + (DC.rightPanel === 'pins' ? '.on' : ''), { title: 'Mensagens fixadas', onclick: () => toggleRightPanel('pins') }, svg(DI.pin)) : null,
        ch && ch.type !== 15 && !onStage ? h('button.dc-hbtn' + (DC.rightPanel === 'search' ? '.on' : ''), { title: 'Buscar mensagens (Ctrl+F)', onclick: () => toggleRightPanel('search') }, svg(DI.search)) : null,
        (ch && DC.view !== 'home') ? h('button.dc-hbtn' + (DC.rightPanel === 'members' ? '.on' : ''), { title: 'Lista de membros', onclick: () => toggleRightPanel('members') }, svg(DI.members)) : null,
        h('button.dc-hbtn', { dataset: { dcInboxBtn: '1' }, title: 'Caixa de entrada (Menções e Não lidas)', onclick: () => DiscordExtra.toggleInbox() }, svg(DiscordExtra.XI.inbox)),
        h('button.dc-hbtn' + (isDocked() ? '.on' : ''), { title: isDocked() ? 'Soltar (modo gaveta flutuante)' : 'Encaixar ao lado das páginas', onclick: () => setDocked(!isDocked()) }, svg(DI.dock)),
        h('button.dc-hbtn', { title: 'Fechar Discord (Ctrl+Shift+D)', onclick: () => close() }, svg(DI.x))),
    ].filter(Boolean));
  }

  function renderCallStage(ch, guild) {
    const bucket = guild ? guild.id : 'dm';
    const rawStates = (DC.voiceStates.get(bucket) || []).filter((vs) => vs.channel_id === ch.id);
    const participants = rawStates.slice();
    const inThis = DC.voice.state !== 'disconnected' && DC.voice.channelId === ch.id;
    if (inThis && DC.me && !participants.some((vs) => vs.user_id === DC.me.id)) {
      participants.unshift({
        user_id: DC.me.id,
        channel_id: ch.id,
        self_mute: DC.voice.selfMute,
        self_deaf: DC.voice.selfDeaf,
        mute: false,
        deaf: false,
        self_stream: false,
      });
    }

    const tiles = participants.map((vs) => {
      const u = (DC.me && vs.user_id === DC.me.id) ? DC.me : (DC.users.get(vs.user_id) || { id: vs.user_id, username: vs.user_id });
      const cachedMem = guild ? DC.guildMembers.get(guild.id)?.get(u.id) : null;
      const isSpk = DC.voice.speaking.has(u.id);
      const isLocMuted = DC.voice.mutedUsers.has(u.id);
      const tile = h('div.dc-call-tile' + (isSpk ? '.speaking' : ''), {
        dataset: { vuid: u.id },
        onclick: (e) => { e.stopPropagation(); DiscordExtra.openMiniProfile(u.id, guild?.id || null, tile); },
        oncontextmenu: (e) => { e.preventDefault(); DiscordExtra.userContextMenu(u, guild, { x: e.clientX, y: e.clientY }, vs); },
      },
        avatarEl(u, { size: 'xl', guildId: guild?.id || null, member: cachedMem }),
        h('div.dc-call-tile-name', null, displayName(u, cachedMem)),
        vs.self_stream ? h('span.dc-live-pill', null, 'AO VIVO') : null,
        h('div.dc-call-tile-badges', null,
          isLocMuted ? h('span', { title: 'Silenciado localmente' }, svg(DI.micoff)) : null,
          (vs.self_mute || vs.mute) ? h('span', { title: 'Microfone mutado' }, svg(DI.micoff)) : null,
          (vs.self_deaf || vs.deaf) ? h('span', { title: 'Ensurdecido' }, svg(DI.deaf)) : null));
      return tile;
    });

    const statusLine = h('div', {
      style: 'padding:10px 18px 0;display:flex;align-items:center;justify-content:center;gap:8px;font-size:12px;color:var(--dc-text2)',
    },
      inThis
        ? [
          h('span', { style: `color:${DC.voice.state === 'connected' ? 'var(--dc-green)' : DC.voice.state === 'error' ? 'var(--dc-red)' : 'var(--dc-yellow)'};font-weight:600` },
            DC.voice.state === 'connected' ? `Conectado${DC.voice.ping != null ? ` · ${DC.voice.ping} ms` : ''}` : (DC.voice.detail || 'Conectando…')),
          DC.voice.state === 'connected' ? h('span.dc-e2ee-pill', {
            onclick: () => DiscordExtra.openDaveCodeModal(),
          }, svg(DiscordExtra.XI.shield), DC.voice.e2ee ? 'DAVE v1 E2EE' : 'AEAD XChaCha20') : null,
          h('span', { style: 'opacity:.7' }, '· Botão direito em alguém para ajustar volume'),
        ]
        : h('span', null, 'Você não está conectado neste canal de voz.'));

    const muted = !!DC.voice.selfMute;
    const deaf = !!DC.voice.selfDeaf;
    const dock = h('div.dc-call-dock', null,
      inThis ? h('button.dc-call-btn' + (muted ? '.off' : ''), {
        title: muted ? 'Reativar microfone' : 'Silenciar microfone',
        onclick: () => { DiscordSound.play(muted ? 'unmute' : 'mute'); dcSend('setVoiceMuteDeaf', { mute: !muted }); },
      }, svg(muted ? DI.micoff : DiscordExtra.XI.mic)) : null,
      inThis ? h('button.dc-call-btn' + (deaf ? '.off' : ''), {
        title: deaf ? 'Desensurdecer' : 'Ensurdecer áudio',
        onclick: () => { DiscordSound.play(deaf ? 'undeafen' : 'deafen'); dcSend('setVoiceMuteDeaf', { deaf: !deaf }); },
      }, svg(deaf ? DI.deaf : DiscordExtra.XI.headset)) : null,
      h('button.dc-call-btn', {
        title: 'Abrir chat de texto do canal',
        onclick: () => { DC.viewVoiceStage = null; selectChannel(ch.id); },
      }, svg(DI.forum)),
      h('button.dc-call-btn', {
        title: 'Configurações de Voz e Áudio (WASAPI / Mic)',
        onclick: () => DiscordExtra.openSettingsOverlay('voice'),
      }, svg(DI.cog)),
      inThis
        ? h('button.dc-call-btn.hangup', { title: 'Desconectar da chamada', onclick: () => leaveVoiceChannel() }, svg(DiscordExtra.XI.hangup))
        : h('button.btn.primary', { onclick: () => joinVoiceChannel(guild?.id || null, ch.id, !guild) }, svg(DI.phone), 'Entrar na chamada'),
    );

    refs.content.replaceChildren(
      h('div.dc-call-stage', null,
        statusLine,
        h('div.dc-call-grid', null, tiles.length ? tiles : h('div', { style: 'color:var(--dc-text3);font-size:13px;text-align:center' }, 'Aguardando participantes…')),
        dock),
    );
  }

  function renderMainArea() {
    renderHeader();
    if (!refs.content) return;
    refs.feed = null; refs.typing = null; refs.textarea = null; refs.sendBtn = null; refs.jumpBtn = null; refs.compWrap = null;

    if (DC.view === 'home' && DC.homeMode === 'friends') {
      renderFriendsView();
      return;
    }
    const ch = currentChannel();
    if (!ch) {
      refs.content.replaceChildren(
        h('div', { style: 'flex:1;display:grid;place-items:center;color:var(--dc-text3);font-size:13px' }, 'Escolha um canal ou conversa.')
      );
      return;
    }

    // Palco de Chamada de Voz nativo em Rust
    if (DC.viewVoiceStage && DC.viewVoiceStage === ch.id) {
      const g = DC.view !== 'home' ? DC.guildMap.get(DC.view) : null;
      renderCallStage(ch, g);
      return;
    }

    // Canal de Fórum (tipo 15): exibe os tópicos ativos como cartões clicáveis
    if (ch.type === 15) {
      const g = DC.guildMap.get(DC.view);
      const posts = (g?.threads || []).filter((t) => t.parent_id === ch.id);
      const list = h('div.dc-friends-list', { style: 'padding:14px 16px' },
        h('div', { style: 'margin-bottom:12px' },
          h('div', { style: 'font:700 17px/1.2 var(--font-d);margin-bottom:4px' }, `Fórum · #${ch.name}`),
          ch.topic ? h('div', { style: 'font-size:12.5px;color:var(--dc-text2)' }, ch.topic) : null),
        ...(posts.length ? posts.map((t) =>
          h('div.dc-pin-card', { onclick: () => selectChannel(t.id) },
            h('div.dc-pin-h', null, svg(DI.forum), h('b', null, t.name || 'Tópico')),
            h('div.dc-pin-txt', null, 'Clique para abrir este tópico do fórum')))
          : [h('div', { style: 'padding:28px;text-align:center;color:var(--dc-text3);font-size:13px' }, 'Nenhum tópico ativo carregado neste fórum.')]));
      refs.content.replaceChildren(list);
      return;
    }

    refs.feed = h('div.dc-feed');
    refs.feed.addEventListener('scroll', onFeedScroll, { passive: true });

    refs.jumpBtn = h('button.dc-jump-present', { onclick: () => scrollToBottom(true) }, h('span', null, 'Ir para as mensagens mais recentes'), svg(DI.arrowDown));
    refs.typing = h('div.dc-typing');

    const fileInput = h('input', { type: 'file', multiple: true, hidden: true });
    fileInput.addEventListener('change', () => {
      if (fileInput.files?.length) stageFiles([...fileInput.files]);
      fileInput.value = '';
    });

    const isDm = ch.type === 1 || ch.type === 3;
    const readOnly = !isDm && ch.can_send === false;

    if (readOnly) {
      refs.compWrap = h('div.dc-composer-wrap', null,
        h('div.dc-readonly-bar', null, svg(DI.lock), h('span', null, 'Você não tem permissão para enviar mensagens neste canal.')));
    } else {
      refs.textarea = h('textarea', {
        rows: 1,
        placeholder: isDm ? `Conversar com ${dmTitle(ch)}` : `Enviar mensagem em #${ch.name}`,
      });
      refs.textarea.addEventListener('input', onComposerInput);
      refs.textarea.addEventListener('keydown', onComposerKeydown);
      refs.textarea.addEventListener('paste', onComposerPaste);

      refs.sendBtn = h('button.dc-cbtn.send', { title: 'Enviar (Enter)', onclick: () => submitMessage() }, svg(DI.send));
      refs.replySlot = h('div');
      refs.filesSlot = h('div');
      refs.acSlot = h('div');

      refs.compWrap = h('div.dc-composer-wrap', null,
        refs.acSlot,
        refs.replySlot,
        refs.filesSlot,
        h('div.dc-composer', null,
          fileInput,
          h('button.dc-cbtn', { title: 'Anexar arquivo ou imagem', onclick: () => fileInput.click() }, svg(DI.plus)),
          refs.textarea,
          h('button.dc-cbtn', { title: 'Enviar GIF (Tenor)', onclick: (e) => { e.stopPropagation(); toggleGifPicker(); } }, svg(DiscordExtra.XI.gif)),
          h('button.dc-cbtn', { title: 'Inserir emoji', onclick: (e) => { e.stopPropagation(); toggleEmojiPicker({ kind: 'composer' }); } }, svg(DI.emoji)),
          refs.sendBtn),
      );
    }

    refs.content.replaceChildren(refs.feed, refs.jumpBtn, refs.typing, refs.compWrap);
    if (!readOnly) renderComposerExtras();
    renderFeed({ scrollBottom: true });
    renderTyping();
  }

  /* ── View de Amigos ── */
  function renderFriendsView() {
    const allRels = [...DC.relationships.values()];
    const filter = (DC.friendFilter || '').trim().toLowerCase();
    const list = allRels.filter((r) => {
      const u = DC.users.get(r.id);
      const st = userPresence(r.id).status;
      if (DC.friendTab === 'online' && !(r.type === 1 && st !== 'offline')) return false;
      if (DC.friendTab === 'all' && r.type !== 1) return false;
      if (DC.friendTab === 'pending' && !(r.type === 3 || r.type === 4)) return false;
      if (DC.friendTab === 'blocked' && r.type !== 2) return false;
      if (filter && u) {
        const hay = `${u.username || ''} ${u.global_name || ''}`.toLowerCase();
        if (!hay.includes(filter)) return false;
      }
      return true;
    }).sort((a, b) => displayName(DC.users.get(a.id)).localeCompare(displayName(DC.users.get(b.id))));

    const onlineCount = allRels.filter((r) => r.type === 1 && userPresence(r.id).status !== 'offline').length;
    const allCount = allRels.filter((r) => r.type === 1).length;
    const pendCount = allRels.filter((r) => r.type === 3 || r.type === 4).length;

    const searchBox = UI.field({ placeholder: 'Filtrar amigos…', value: DC.friendFilter, icon: DI.search, onInput: (v) => { DC.friendFilter = v; renderFriendsView(); } });
    searchBox.style.margin = '8px 14px 4px';

    const addIn = UI.field({ placeholder: 'Adicionar amigo pelo @usuário…' });
    const submitAdd = () => {
      const uname = addIn.input.value.trim().replace(/^@/, '');
      if (!uname) return;
      dcSend('addFriend', { username: uname });
      addIn.input.value = '';
    };
    addIn.input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); submitAdd(); } });
    const addBar = h('div.dc-add-friend', null,
      addIn,
      h('button.btn.primary.sm', { onclick: submitAdd }, 'Enviar pedido'));

    const tabs = h('div.dc-friends-bar', null,
      h('button.dc-ftab' + (DC.friendTab === 'online' ? '.on' : ''), { onclick: () => { DC.friendTab = 'online'; Sound.play('tick'); renderFriendsView(); } }, `Online (${onlineCount})`),
      h('button.dc-ftab' + (DC.friendTab === 'all' ? '.on' : ''), { onclick: () => { DC.friendTab = 'all'; Sound.play('tick'); renderFriendsView(); } }, `Todos (${allCount})`),
      h('button.dc-ftab' + (DC.friendTab === 'pending' ? '.on' : ''), { onclick: () => { DC.friendTab = 'pending'; Sound.play('tick'); renderFriendsView(); } }, `Pendentes (${pendCount})`),
      h('button.dc-ftab' + (DC.friendTab === 'blocked' ? '.on' : ''), { onclick: () => { DC.friendTab = 'blocked'; Sound.play('tick'); renderFriendsView(); } }, 'Bloqueados'),
    );

    const rows = list.map((r) => {
      const u = DC.users.get(r.id) || { id: r.id, username: r.id };
      const pres = userPresence(r.id);
      const sub = r.type === 3 ? 'Pedido recebido' : r.type === 4 ? 'Pedido enviado' : r.type === 2 ? 'Bloqueado' : (activityText(pres) || STATUS_LABEL[pres.status] || 'Offline');
      const row = h('div.dc-friend-row', {
        oncontextmenu: (e) => { e.preventDefault(); DiscordExtra.userContextMenu(u, null, { x: e.clientX, y: e.clientY }); },
      },
        avatarEl(u, { status: pres.status, clickProfile: true }),
        h('div.dc-dm-meta', null,
          h('div.dc-dm-name', { style: 'font-weight:600;cursor:pointer', onclick: (e) => DiscordExtra.openMiniProfile(u.id, null, e.currentTarget) },
            displayName(u), h('span', { style: 'font-weight:400;color:var(--dc-text3);margin-left:6px;font-size:11.5px' }, `@${u.username}`)),
          h('div.dc-dm-sub', null, sub)),
        r.type === 1 ? h('button.btn.sm', { onclick: () => openDmWithUser(u.id) }, 'Mensagem') : null,
        r.type === 3 ? h('button.btn.primary.sm', { onclick: () => dcSend('acceptFriend', { userId: u.id }) }, 'Aceitar') : null,
        (r.type === 3 || r.type === 4) ? h('button.btn.sm', { onclick: () => dcSend('removeRelationship', { userId: u.id }) }, r.type === 3 ? 'Recusar' : 'Cancelar') : null,
        r.type === 2 ? h('button.btn.sm', { onclick: () => dcSend('removeRelationship', { userId: u.id }) }, 'Desbloquear') : null);
      return row;
    });

    refs.content.replaceChildren(
      tabs,
      addBar,
      searchBox,
      h('div.dc-friends-list', null, rows.length ? rows : h('div', { style: 'padding:28px;text-align:center;color:var(--dc-text3);font-size:13px' }, 'Nenhum amigo encontrado nesta aba.')),
    );
  }

  /* ── Feed de Mensagens ── */
  function isMentioningMe(msg) {
    if (!DC.me) return false;
    if (msg.mention_everyone) return true;
    return (msg.mentions || []).some((u) => u.id === DC.me.id);
  }

  /* ── Player customizado de áudio e mensagem de voz (Solas Glass) ── */
  function fmtDur(sec) {
    if (!isFinite(sec) || sec < 0) return '0:00';
    const s = Math.floor(sec);
    const m = Math.floor(s / 60);
    const r = s % 60;
    return `${m}:${r < 10 ? '0' : ''}${r}`;
  }

  function decodeWaveformBars(b64, count = 36) {
    if (b64) {
      try {
        const bin = atob(b64);
        const n = bin.length;
        if (n > 0) {
          const out = [];
          for (let i = 0; i < count; i++) {
            const idx = Math.min(n - 1, Math.floor((i / count) * n));
            out.push(Math.max(0.14, bin.charCodeAt(idx) / 255));
          }
          return out;
        }
      } catch {}
    }
    // Ondas harmônicas elegantes para arquivos de áudio comuns (mp3/wav/ogg sem waveform)
    return Array.from({ length: count }, (_, i) => {
      const v = Math.abs(Math.sin(i * 0.55) * 0.6 + Math.cos(i * 1.15) * 0.3) + 0.16;
      return clamp(v, 0.16, 1);
    });
  }

  function buildAudioPlayer(att, isVoice) {
    const src = att.url || att.proxy_url;
    const audio = new Audio();
    audio.preload = 'metadata';
    audio.src = src;

    const bars = decodeWaveformBars(att.waveform, 36);
    const barEls = bars.map((v) => h('i', { style: `height:${Math.round(v * 22 + 3)}px` }));
    const wave = h('div.dc-audio-wave', null, barEls);

    let totalSec = typeof att.duration_secs === 'number' && att.duration_secs > 0 ? att.duration_secs : 0;
    const timeEl = h('span.dc-audio-time', null, totalSec ? fmtDur(totalSec) : '0:00');
    const playBtn = h('button.dc-audio-play', { 'aria-label': 'Reproduzir áudio' }, svg(DI.play));
    const speeds = [1, 1.5, 2];
    let spIdx = 0;
    const spdBtn = h('button.dc-audio-spd', { title: 'Velocidade de reprodução' }, '1x');

    const card = h('div.dc-audio-card', null,
      playBtn,
      h('div.dc-audio-mid', null,
        !isVoice && att.filename ? h('div.dc-audio-name', { title: att.filename }, att.filename) : null,
        wave),
      h('div.dc-audio-meta', null,
        timeEl,
        spdBtn,
        !isVoice ? h('button.dc-hbtn', {
          style: 'width:24px;height:24px',
          title: 'Baixar áudio',
          onclick: (e) => { e.stopPropagation(); dcSend('downloadAttachment', { url: att.url, filename: att.filename }); },
        }, svg(DI.download)) : null));

    const paintProgress = () => {
      const dur = (isFinite(audio.duration) && audio.duration > 0) ? audio.duration : totalSec;
      const cur = audio.currentTime || 0;
      const frac = dur > 0 ? clamp(cur / dur, 0, 1) : 0;
      const lit = Math.round(frac * barEls.length);
      for (let i = 0; i < barEls.length; i++) barEls[i].classList.toggle('on', i < lit);
      timeEl.textContent = audio.paused && cur === 0 && dur > 0 ? fmtDur(dur) : `${fmtDur(cur)} / ${fmtDur(dur)}`;
    };

    const setPlayingUi = (on) => {
      card.classList.toggle('playing', on);
      playBtn.replaceChildren(svg(on ? DI.pause : DI.play));
      playBtn.setAttribute('aria-label', on ? 'Pausar áudio' : 'Reproduzir áudio');
    };

    audio.addEventListener('loadedmetadata', () => {
      if (isFinite(audio.duration) && audio.duration > 0) totalSec = audio.duration;
      paintProgress();
    });
    audio.addEventListener('timeupdate', paintProgress);
    audio.addEventListener('play', () => setPlayingUi(true));
    audio.addEventListener('pause', () => setPlayingUi(false));
    audio.addEventListener('ended', () => {
      setPlayingUi(false);
      audio.currentTime = 0;
      paintProgress();
      if (activeAudio === audio) activeAudio = null;
    });

    playBtn.addEventListener('click', () => {
      if (audio.paused) {
        if (activeAudio && activeAudio !== audio) activeAudio.pause();
        activeAudio = audio;
        audio.play().catch(() => {});
      } else {
        audio.pause();
      }
    });

    spdBtn.addEventListener('click', () => {
      spIdx = (spIdx + 1) % speeds.length;
      audio.playbackRate = speeds[spIdx];
      spdBtn.textContent = speeds[spIdx] + 'x';
      Sound.play('tick');
    });

    const seekFrom = (e) => {
      const dur = (isFinite(audio.duration) && audio.duration > 0) ? audio.duration : totalSec;
      if (!dur) return;
      const r = wave.getBoundingClientRect();
      const frac = clamp((e.clientX - r.left) / r.width, 0, 1);
      audio.currentTime = frac * dur;
      paintProgress();
    };
    wave.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      wave.setPointerCapture(e.pointerId);
      seekFrom(e);
      const mv = (ev) => seekFrom(ev);
      const up = () => { wave.removeEventListener('pointermove', mv); wave.removeEventListener('pointerup', up); };
      wave.addEventListener('pointermove', mv);
      wave.addEventListener('pointerup', up);
    });

    return card;
  }

  function mediaAspectStyle(w, h, maxW = 360, maxH = 260) {
    if (!w || !h) return '';
    const scale = Math.min(1, maxW / w, maxH / h);
    return `width:${Math.round(w * scale)}px;height:${Math.round(h * scale)}px`;
  }

  function onMediaDecoded() {
    if (DC.atBottom) scrollToBottom(false);
  }

  function buildMessageEl(msg, prevMsg, guild) {
    const author = msg.author || {};
    const isNormal = !msg.type || msg.type === 0 || msg.type === 19 || msg.type === 20 || msg.type === 21;
    const isReply = msg.type === 19 || !!msg.referenced_message || !!msg.message_reference;
    const sameAuthor = prevMsg && prevMsg.author?.id === author.id && (!prevMsg.type || prevMsg.type === 0) && (!msg.type || msg.type === 0) && !isReply;
    const within7m = sameAuthor && prevMsg.timestamp && msg.timestamp && (new Date(msg.timestamp) - new Date(prevMsg.timestamp)) < 420000;
    const grouped = !!within7m;
    const isMe = DC.me && author.id === DC.me.id;

    // Resolve nickname / cargos salvos em cache do servidor (para mensagens carregadas via REST)
    const cachedMem = guild ? DC.guildMembers.get(guild.id)?.get(author.id) : null;
    const mem = msg.member || cachedMem;

    const el = h('article.dc-msg' + (grouped ? '.grouped' : '') + (isReply ? '.has-reply' : '') + (isMentioningMe(msg) ? '.mentioned' : '') + (msg._pending ? '.pending' : ''), {
      dataset: { id: msg.id, nonce: msg.nonce || '' },
      oncontextmenu: (e) => {
        if (e.target.closest('.dc-msg-av, .dc-msg-author')) return;
        e.preventDefault();
        DiscordExtra.messageContextMenu(msg, guild, { x: e.clientX, y: e.clientY });
      },
    });

    // Mensagens do sistema
    if (!isNormal) {
      const sysIco = msg.type === 3 ? DI.phone : DI.pin;
      const sysText = msg.type === 3 ? `${displayName(author, mem)} iniciou uma chamada.`
        : msg.type === 6 ? `${displayName(author, mem)} fixou uma mensagem neste canal.`
        : msg.type === 7 ? `${displayName(author, mem)} entrou no servidor.`
        : msg.type >= 8 && msg.type <= 11 ? `${displayName(author, mem)} impulsionou o servidor!`
        : msg.type === 1 ? `${displayName(author, mem)} adicionou alguém ao grupo.`
        : msg.type === 2 ? `${displayName(author, mem)} saiu do grupo.`
        : msg.type === 4 ? `${displayName(author, mem)} mudou o nome do grupo.`
        : msg.content || `Evento do sistema`;
      el.classList.remove('grouped', 'has-reply');
      el.append(h('div.dc-sysmsg', null, svg(sysIco), h('span', null, sysText), h('span.dc-msg-time', null, fmtTime(msg.timestamp, true))));
      return el;
    }

    // Referência de resposta (Reply)
    if (isReply) {
      if (msg.referenced_message) {
        const rm = msg.referenced_message;
        const refRow = h('div.dc-reply-ref', {
          onclick: () => jumpToMessage(rm.id),
        },
          avatarEl(rm.author, { size: 'sm' }),
          h('b', null, displayName(rm.author)),
          h('span.dc-reply-txt', null, rm.content || (rm.has_attachments ? '📎 Anexo' : 'Mensagem')));
        el.append(refRow);
      } else {
        el.append(h('div.dc-reply-ref.deleted', null, h('span.dc-reply-txt', null, 'Mensagem original indisponível ou excluída')));
      }
    }

    if (grouped) {
      el.append(h('span.dc-msg-gtime', null, fmtTime(msg.timestamp, false)));
    } else {
      const avWrap = h('div.dc-msg-av', {
        oncontextmenu: (e) => { e.preventDefault(); e.stopPropagation(); DiscordExtra.userContextMenu(author, guild, { x: e.clientX, y: e.clientY }); },
      }, avatarEl(author, { size: 'lg', clickProfile: true, guildId: guild?.id, member: mem }));
      const col = roleColorHex(guild, mem?.roles);
      const authorEl = h('span.dc-msg-author', {
        style: col ? `color:${col}` : null,
        onclick: (e) => { e.stopPropagation(); DiscordExtra.openMiniProfile(author.id, guild?.id, authorEl); },
        oncontextmenu: (e) => { e.preventDefault(); e.stopPropagation(); DiscordExtra.userContextMenu(author, guild, { x: e.clientX, y: e.clientY }); },
      }, displayName(author, mem));
      el.append(
        avWrap,
        h('div.dc-msg-head', null,
          authorEl,
          author.bot ? h('span.dc-bot-tag', null, 'APP') : null,
          settings.dcShowClan !== false ? DiscordExtra.buildClanTag(author.clan) : null,
          h('span.dc-msg-time', null, fmtTime(msg.timestamp, true))),
      );
    }

    // Oculta URLs soltas quando TODOS os tokens do texto correspondem exatamente a embeds de GIF/imagem (como no Discord oficial!)
    let hideRedundantUrlText = false;
    if (msg.content && msg.embeds?.length && DC.editingId !== msg.id) {
      const mediaUrls = new Set(
        msg.embeds
          .filter((e) => (e.type === 'gifv' || e.type === 'image') && (e.url || e.thumbnail?.url))
          .map((e) => (e.url || '').trim())
      );
      if (mediaUrls.size > 0) {
        const tokens = msg.content.trim().split(/\s+/).filter(Boolean);
        if (tokens.length > 0 && tokens.every((tok) => mediaUrls.has(tok))) {
          hideRedundantUrlText = true;
        }
      }
    }

    // Edição inline ou corpo Markdown
    if (DC.editingId === msg.id) {
      const ta = h('textarea', null, msg.content || '');
      const saveEdit = () => {
        const val = ta.value.trim();
        DC.editingId = null;
        if (val && val !== msg.content) {
          dcSend('editMessage', { channelId: msg.channel_id, messageId: msg.id, content: val });
        }
        renderFeed();
      };
      ta.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); saveEdit(); }
        else if (e.key === 'Escape') { e.preventDefault(); DC.editingId = null; renderFeed(); }
      });
      el.append(
        h('div.dc-edit-box', null,
          ta,
          h('div.dc-edit-hint', null,
            h('span', null, 'Esc cancelar · Enter salvar'),
            h('button', { onclick: () => { DC.editingId = null; renderFeed(); } }, 'Cancelar'),
            h('button', { onclick: saveEdit }, 'Salvar'))),
      );
      setTimeout(() => { ta.focus(); ta.setSelectionRange(ta.value.length, ta.value.length); }, 20);
    } else if (msg.content && !hideRedundantUrlText) {
      const body = h('div.dc-body', { html: renderMarkdownHtml(msg.content, guild, msg.mentions) });
      if (msg.edited_timestamp) body.append(h('span.dc-msg-edited', { title: fmtTime(msg.edited_timestamp, true) }, '(editado)'));
      el.append(body);
    }

    // Anexos
    const isVoiceMsg = !!(msg.flags & 8192);
    if (msg.attachments?.length) {
      const atts = h('div.dc-atts');
      for (const a of msg.attachments) {
        const ct = a.content_type || '';
        const src = a.proxy_url || a.url;
        if (ct.startsWith('image/') || /\.(png|jpe?g|gif|webp|avif)(\?|$)/i.test(a.filename || '')) {
          const isSpoiler = /^SPOILER_/i.test(a.filename || '');
          const img = h('img.dc-att-img', {
            src, alt: a.filename, loading: 'lazy', decoding: 'async',
            style: mediaAspectStyle(a.width, a.height, 360, 280),
            onload: onMediaDecoded,
            onclick: (e) => {
              if (isSpoiler && !e.currentTarget.parentElement?.classList.contains('revealed')) return;
              openLightbox(a.url || src, a.filename);
            },
          });
          if (isSpoiler) {
            const spBox = h('div.dc-spoiler-media', {
              onclick: () => { if (!spBox.classList.contains('revealed')) { spBox.classList.add('revealed'); Sound.play('tick'); } },
            }, img, h('span.dc-spoiler-tag', null, 'SPOILER'));
            atts.append(spBox);
          } else {
            atts.append(img);
          }
        } else if (ct.startsWith('video/') || /\.(mp4|webm|mov)(\?|$)/i.test(a.filename || '')) {
          const isSpoiler = /^SPOILER_/i.test(a.filename || '');
          const vid = h('video.dc-att-vid', {
            src: a.url || src, controls: true, preload: 'metadata',
            style: mediaAspectStyle(a.width, a.height, 380, 280),
            onloadedmetadata: onMediaDecoded,
          });
          if (isSpoiler) {
            const spBox = h('div.dc-spoiler-media', {
              onclick: (e) => {
                if (!spBox.classList.contains('revealed')) {
                  e.preventDefault();
                  spBox.classList.add('revealed');
                  Sound.play('tick');
                }
              },
            }, vid, h('span.dc-spoiler-tag', null, 'SPOILER'));
            atts.append(spBox);
          } else {
            atts.append(vid);
          }
        } else if (isVoiceMsg || a.waveform || ct.startsWith('audio/') || /\.(mp3|ogg|wav|flac|m4a|opus)(\?|$)/i.test(a.filename || '')) {
          atts.append(buildAudioPlayer(a, isVoiceMsg || !!a.waveform));
        } else {
          atts.append(
            h('div.dc-att-file', null,
              svg(DI.file),
              h('div.dc-att-finfo', null,
                h('div.dc-att-fname', { title: a.filename, onclick: () => dcSend('downloadAttachment', { url: a.url, filename: a.filename }) }, a.filename),
                h('div.dc-att-fsize', null, fmtFileSize(a.size))),
              h('button.dc-hbtn', { title: 'Baixar para Downloads', onclick: () => dcSend('downloadAttachment', { url: a.url, filename: a.filename }) }, svg(DI.download))),
          );
        }
      }
      el.append(atts);
    }

    // Stickers
    if (msg.sticker_items?.length) {
      const stWrap = h('div.dc-stickers');
      for (const st of msg.sticker_items) {
        const u = stickerCdnUrl(st.id, st.format_type);
        if (u) {
          const img = h('img.dc-sticker', { src: u, alt: st.name, title: st.name, loading: 'lazy', onload: onMediaDecoded });
          img.onerror = () => img.remove();
          stWrap.append(img);
        }
      }
      if (stWrap.childElementCount) el.append(stWrap);
    }

    // Embeds
    if (msg.embeds?.length) {
      const emWrap = h('div.dc-embeds');
      const autoGif = settings.dcAutoGif !== false;
      const showRich = settings.dcShowEmbeds !== false;
      for (const em of msg.embeds) {
        // Embeds de GIF (Tenor / Klipy / Giphy): caixa limpa com proporção travada, loop e fallback para img
        if (em.type === 'gifv' && (em.video?.url || em.thumbnail?.url)) {
          const w = em.video?.width || em.thumbnail?.width;
          const ht = em.video?.height || em.thumbnail?.height;
          const box = h('div.dc-gif-box', { style: mediaAspectStyle(w, ht, 340, 260) });
          if (em.video?.url) {
            const vid = h('video', {
              src: em.video.url,
              poster: em.thumbnail?.url || '',
              autoplay: autoGif, loop: true, muted: true, playsinline: true,
              onloadedmetadata: onMediaDecoded,
            });
            if (!autoGif) {
              box.addEventListener('mouseenter', () => vid.play().catch(() => {}));
              box.addEventListener('mouseleave', () => vid.pause());
            }
            vid.onerror = () => {
              if (em.thumbnail?.url) vid.replaceWith(h('img', { src: em.thumbnail.url, alt: 'GIF', onload: onMediaDecoded }));
            };
            box.append(vid);
          } else {
            box.append(h('img', { src: em.thumbnail.url, alt: 'GIF', loading: 'lazy', onload: onMediaDecoded }));
          }
          box.append(h('span.dc-gif-pill', null, 'GIF'));
          emWrap.append(box);
          continue;
        }
        // Embeds puramente de imagem mostram mídia limpa
        if (em.type === 'image' && em.thumbnail?.url && !em.title && !em.description) {
          emWrap.append(h('img.dc-att-img', {
            src: em.thumbnail.url, loading: 'lazy',
            style: mediaAspectStyle(em.thumbnail.width, em.thumbnail.height, 360, 280),
            onload: onMediaDecoded,
            onclick: () => openLightbox(em.url || em.thumbnail.url, 'imagem.png'),
          }));
          continue;
        }
        if (!showRich) continue;
        const col = em.color ? '#' + em.color.toString(16).padStart(6, '0') : '';
        const card = h('div.dc-embed', { style: col ? `--ec:${col}` : null });
        const inner = h('div.dc-embed-body');
        if (em.author?.name) {
          inner.append(h('div.dc-embed-author', null,
            em.author.icon_url ? h('img', { src: em.author.icon_url, alt: '' }) : null,
            em.author.url ? h('a.dc-link', { href: em.author.url, dataset: { url: em.author.url } }, em.author.name) : em.author.name));
        }
        if (em.title) {
          inner.append(h('div.dc-embed-title', null,
            em.url ? h('a.dc-link', { href: em.url, dataset: { url: em.url } }, em.title) : em.title));
        }
        if (em.description) {
          inner.append(h('div.dc-embed-desc', { html: renderMarkdownHtml(em.description, guild, msg.mentions) }));
        }
        if (em.fields?.length) {
          const fgrid = h('div.dc-embed-fields');
          for (const f of em.fields) {
            fgrid.append(h('div.dc-embed-field' + (f.inline ? '.inline' : ''), null,
              h('div.dc-embed-fn', null, f.name),
              h('div.dc-embed-fv', { html: renderMarkdownHtml(f.value, guild, msg.mentions) })));
          }
          inner.append(fgrid);
        }
        card.append(inner);
        if (em.thumbnail?.url) {
          card.append(h('img.dc-embed-thumb', { src: em.thumbnail.url, loading: 'lazy', onclick: () => openLightbox(em.thumbnail.url, 'thumb.png') }));
        }
        if (em.image?.url) {
          card.append(h('img.dc-embed-img', { src: em.image.url, loading: 'lazy', onclick: () => openLightbox(em.image.url, 'embed.png') }));
        }
        if (em.footer?.text) {
          card.append(h('div.dc-embed-foot', null,
            em.footer.icon_url ? h('img', { src: em.footer.icon_url, alt: '' }) : null,
            h('span', null, em.footer.text + (em.timestamp ? ' · ' + fmtTime(em.timestamp, true) : ''))));
        }
        emWrap.append(card);
      }
      if (emWrap.childElementCount) el.append(emWrap);
    }

    // Mensagens encaminhadas (Discord message_snapshots)
    if (msg.snapshots?.length) {
      for (const snap of msg.snapshots) {
        const fwd = h('div.dc-fwd-card', null,
          h('div.dc-fwd-tag', null, svg(DI.forward), h('span', null, 'Mensagem encaminhada' + (snap.timestamp ? ` · ${fmtTime(snap.timestamp, true)}` : ''))),
          snap.content ? h('div.dc-body', { html: renderMarkdownHtml(snap.content, guild, []) }) : null);
        if (snap.attachments?.length) {
          const sa = h('div.dc-atts');
          for (const a of snap.attachments) {
            const u = a.proxy_url || a.url;
            if (u && ((a.content_type || '').startsWith('image/') || /\.(png|jpe?g|gif|webp)$/i.test(a.filename || ''))) {
              sa.append(h('img.dc-att-img', { src: u, alt: a.filename || '', loading: 'lazy', onclick: () => openLightbox(a.url || u, a.filename || 'img.png') }));
            } else if (a.filename) {
              sa.append(h('span.dc-role-pill', null, svg(DI.clip), ` ${a.filename}`));
            }
          }
          if (sa.childElementCount) fwd.append(sa);
        }
        el.append(fwd);
      }
    }

    // Enquetes nativas (Discord Polls)
    if (msg.poll && msg.poll.answers?.length) {
      const counts = new Map();
      let totalVotes = 0;
      for (const ac of msg.poll.results?.answer_counts || []) {
        counts.set(ac.id, ac.count || 0);
        totalVotes += ac.count || 0;
      }
      const pCard = h('div.dc-poll-card', null,
        h('div.dc-poll-q', null, msg.poll.question || 'Enquete'));
      for (const ans of msg.poll.answers) {
        const c = counts.get(ans.answer_id) || 0;
        const pct = totalVotes > 0 ? Math.round((c / totalVotes) * 100) : 0;
        const em = ans.poll_media?.emoji?.name || '';
        pCard.append(h('div.dc-poll-opt', null,
          h('div.dc-poll-bar', { style: `width:${pct}%` }),
          em ? h('span', null, em) : null,
          h('span', null, ans.poll_media?.text || ''),
          h('small', null, totalVotes > 0 ? `${c} (${pct}%)` : '0 votos')));
      }
      pCard.append(h('div', { style: 'font-size:11px;color:var(--dc-text3);margin-top:4px' },
        `${totalVotes} voto${totalVotes === 1 ? '' : 's'}${msg.poll.results?.is_finalized ? ' · Encerrada' : ''}`));
      el.append(pCard);
    }

    // Tópico vinculado à mensagem
    if (msg.thread?.id) {
      el.append(h('button.dc-role-pill', {
        style: 'margin-top:6px;cursor:pointer;padding:4px 9px',
        onclick: () => selectChannel(msg.thread.id),
      }, svg(DI.forum), h('b', null, msg.thread.name || 'Tópico'),
        msg.thread.message_count ? h('span', { style: 'color:var(--dc-text3)' }, `${msg.thread.message_count} msgs`) : null));
    }

    // Cards inline de convite de servidor (discord.gg/codigo)
    if (msg.content) {
      const invRe = /(?:https?:\/\/)?(?:www\.)?(?:discord\.gg|discord\.com\/invite|discordapp\.com\/invite)\/([a-zA-Z0-9-]{2,32})/gi;
      const seenCodes = new Set();
      let mInv;
      while ((mInv = invRe.exec(msg.content)) !== null && seenCodes.size < 2) {
        const code = mInv[1];
        if (seenCodes.has(code)) continue;
        seenCodes.add(code);
        const slot = h('div.dc-inv-slot', { dataset: { invCode: code } });
        const cached = DC.inlineInvites.get(code);
        if (cached && !cached.loading) {
          const card = buildInlineInviteCard(cached);
          if (card) slot.append(card);
        } else {
          if (!cached) {
            DC.inlineInvites.set(code, { loading: true });
            dcSend('previewInlineInvite', { code });
          }
        }
        el.append(slot);
      }
    }

    // Reações
    if (msg.reactions?.length && settings.dcShowReactions !== false) {
      const rBar = h('div.dc-reactions');
      for (const r of msg.reactions) {
        const key = r.emoji.id ? `${r.emoji.name}:${r.emoji.id}` : r.emoji.name;
        const btn = h('button.dc-react' + (r.me ? '.me' : ''), {
          title: r.emoji.name,
          onclick: () => {
            Sound.play('tick');
            dcSend('react', { channelId: msg.channel_id, messageId: msg.id, emoji: key, add: !r.me });
          },
        },
          r.emoji.id ? h('img', { src: emojiCdnUrl(r.emoji.id, r.emoji.animated, 32), alt: r.emoji.name }) : h('span', null, r.emoji.name),
          h('span', null, String(r.count)));
        rBar.append(btn);
      }
      el.append(rBar);
    }

    // Barra flutuante de ações no hover (ignora pendentes)
    if (!msg._pending) {
      const chObj = currentChannel();
      const canManage = !guild || chObj?.can_manage === true || DiscordExtra.hasPerm(guild, DiscordExtra.PERM.MANAGE_MSG);
      const actions = h('div.dc-msg-actions', null,
        h('button.dc-ma', { title: 'Reagir com 👍', onclick: () => { Sound.play('tick'); dcSend('react', { channelId: msg.channel_id, messageId: msg.id, emoji: '👍', add: true }); } }, '👍'),
        h('button.dc-ma', { title: 'Reagir com ❤️', onclick: () => { Sound.play('tick'); dcSend('react', { channelId: msg.channel_id, messageId: msg.id, emoji: '❤️', add: true }); } }, '❤️'),
        h('button.dc-ma', { title: 'Adicionar reação', onclick: (e) => { e.stopPropagation(); toggleEmojiPicker({ kind: 'react', channelId: msg.channel_id, messageId: msg.id }); } }, svg(DI.react)),
        h('button.dc-ma', { title: 'Responder', onclick: () => startReply(msg) }, svg(DI.reply)),
        isMe ? h('button.dc-ma', { title: 'Editar mensagem', onclick: () => { DC.editingId = msg.id; renderFeed(); } }, svg(DI.edit)) : null,
        h('button.dc-ma', { title: 'Copiar texto', onclick: () => { navigator.clipboard.writeText(msg.content || ''); toast('Mensagem copiada'); Sound.play('tick'); } }, svg(DI.copy)),
        canManage ? h('button.dc-ma', { title: msg.pinned ? 'Desafixar' : 'Fixar mensagem', onclick: () => { dcSend('setPin', { channelId: msg.channel_id, messageId: msg.id, pin: !msg.pinned }); Sound.play('tick'); } }, svg(DI.pin)) : null,
        (isMe || canManage) ? h('button.dc-ma.danger', {
          title: 'Excluir (Shift+Clique exclui direto)',
          onclick: (e) => {
            if (e.shiftKey) { dcSend('deleteMessage', { channelId: msg.channel_id, messageId: msg.id }); Sound.play('close'); }
            else confirmDeleteMessage(msg);
          },
        }, svg(DI.trash)) : null,
        h('button.dc-ma', {
          title: 'Mais opções',
          onclick: (e) => {
            e.stopPropagation();
            const r = e.currentTarget.getBoundingClientRect();
            DiscordExtra.messageContextMenu(msg, guild, { x: r.left, y: r.bottom + 6 });
          },
        }, svg(DiscordExtra.XI.more)),
      );
      el.append(actions);
    }

    return el;
  }

  function renderFeed({ scrollBottom = false, preserveHeight = 0 } = {}) {
    if (!refs.feed || !DC.channelId) return;
    const cid = DC.channelId;
    const ch = currentChannel();
    const guild = DC.view !== 'home' ? DC.guildMap.get(DC.view) : null;
    const msgs = DC.messages.get(cid);

    if (!msgs && DC.loadingMsgs.has(cid)) {
      refs.feed.replaceChildren(
        h('div.dc-skel', null, ...Array.from({ length: 7 }, (_, i) =>
          h('div.dc-skel-row', null,
            h('div.dc-skel-av'),
            h('div.dc-skel-lines', null,
              h('div.dc-skel-line', { style: `width:${24 + (i * 11) % 25}%` }),
              h('div.dc-skel-line', { style: `width:${55 + (i * 17) % 38}%` })))))
      );
      return;
    }

    const list = msgs || [];
    const frag = document.createDocumentFragment();
    frag.append(h('div.dc-feed-spacer'));

    if (DC.hasMore.get(cid) === false || list.length < 50) {
      const isDm = ch && (ch.type === 1 || ch.type === 3);
      frag.append(
        h('div.dc-welcome', null,
          h('div.dc-welcome-ico', null, svg(isDm ? DI.at : DI.hash)),
          h('h3', null, isDm ? dmTitle(ch) : `Bem-vindo a #${ch?.name || 'canal'}!`),
          h('p', null, isDm ? 'Este é o início da sua conversa direta.' : (ch?.topic || `Este é o início do canal #${ch?.name || ''}.`)))
      );
    } else if (DC.loadingMsgs.has(cid)) {
      frag.append(h('div.dc-load-more', null, h('div.dc-spinner', { style: 'width:15px;height:15px;border-width:2px' }), 'Carregando mensagens anteriores…'));
    }

    let prevDay = '';
    let prevMsg = null;
    let unreadInserted = false;
    for (const m of list) {
      const day = fmtDateSep(m.timestamp);
      if (day && day !== prevDay) {
        prevDay = day;
        prevMsg = null;
        frag.append(h('div.dc-date-sep', null, day));
      }
      if (!unreadInserted && DC.unreadAtOpen && snowflakeCmp(m.id, DC.unreadAtOpen) > 0 && (!DC.me || m.author?.id !== DC.me.id)) {
        unreadInserted = true;
        prevMsg = null;
        frag.append(h('div.dc-unread-sep', null, h('span', null, 'NOVAS')));
      }
      frag.append(buildMessageEl(m, prevMsg, guild));
      prevMsg = m;
    }

    refs.feed.replaceChildren(frag);
    if (preserveHeight > 0) {
      refs.feed.scrollTop = refs.feed.scrollHeight - preserveHeight;
    } else if (scrollBottom) {
      scrollToBottom(false);
    }
  }

  function appendLiveMessageDom(msg) {
    if (!refs.feed || msg.channel_id !== DC.channelId) return;
    const list = DC.messages.get(msg.channel_id) || [];
    const prev = list.length >= 2 ? list[list.length - 2] : null;
    const guild = DC.view !== 'home' ? DC.guildMap.get(DC.view) : null;
    // Remove cópia otimista se existir pelo nonce
    if (msg.nonce) {
      const old = refs.feed.querySelector(`.dc-msg.pending[data-nonce="${CSS.escape(msg.nonce)}"]`);
      if (old) old.remove();
    }
    const wasBottom = isNearBottom();
    const prevDay = prev ? fmtDateSep(prev.timestamp) : '';
    const curDay = fmtDateSep(msg.timestamp);
    if (curDay && curDay !== prevDay) {
      refs.feed.append(h('div.dc-date-sep', null, curDay));
    }
    refs.feed.append(buildMessageEl(msg, curDay === prevDay ? prev : null, guild));
    if (wasBottom) {
      scrollToBottom(false);
      markCurrentChannelRead();
    } else {
      refs.jumpBtn?.classList.add('show');
    }
  }

  function isNearBottom() {
    if (!refs.feed) return true;
    return refs.feed.scrollHeight - refs.feed.scrollTop - refs.feed.clientHeight < 90;
  }
  function scrollToBottom(smooth = false) {
    if (!refs.feed) return;
    refs.feed.scrollTo({ top: refs.feed.scrollHeight, behavior: smooth && !settings.reduceMotion ? 'smooth' : 'auto' });
    DC.atBottom = true;
    refs.jumpBtn?.classList.remove('show');
  }
  function onFeedScroll() {
    if (!refs.feed || !DC.channelId) return;
    DC.atBottom = isNearBottom();
    refs.jumpBtn?.classList.toggle('show', !DC.atBottom);
    if (DC.atBottom) markCurrentChannelRead();
    // Scroll infinito para cima
    if (refs.feed.scrollTop < 120 && DC.hasMore.get(DC.channelId) !== false && !DC.loadingMsgs.has(DC.channelId)) {
      const list = DC.messages.get(DC.channelId);
      const oldest = list && list.find((m) => !m._pending && /^\d+$/.test(String(m.id)));
      if (oldest) {
        DC.loadingMsgs.add(DC.channelId);
        dcSend('fetchMessages', { channelId: DC.channelId, before: oldest.id });
      }
    }
  }
  function jumpToMessage(mid) {
    if (!refs.feed || !mid) return;
    const el = refs.feed.querySelector(`.dc-msg[data-id="${CSS.escape(mid)}"]`);
    if (el) {
      el.scrollIntoView({ block: 'center', behavior: 'smooth' });
      el.classList.remove('flash'); void el.offsetWidth; el.classList.add('flash');
    }
  }

  function buildInlineInviteCard(d) {
    if (!d || !d.ok || !d.guild) return null;
    const g = d.guild;
    const alreadyIn = g.id && DC.guildMap.has(g.id);
    const ic = g.id && g.icon ? `https://cdn.discordapp.com/icons/${g.id}/${g.icon}.${g.icon.startsWith('a_') ? 'gif' : 'webp'}?size=128` : '';
    return h('div.dc-inv-card', null,
      ic ? h('img', { src: ic, alt: '', loading: 'lazy' })
        : h('span.dc-av-fb', { style: `--c:${letterColor(g.name || 'S')}` }, guildInitials(g.name || 'S')),
      h('div.dc-inv-meta', null,
        h('div.dc-inv-k', null, 'Convite para servidor'),
        h('div.dc-inv-name', { title: g.name }, g.name || 'Servidor'),
        h('div.dc-inv-cnt', null, `${d.online ?? 0} online · ${d.members ?? 0} membros`)),
      alreadyIn
        ? h('button.btn.sm', { onclick: () => selectGuild(g.id) }, 'Abrir')
        : h('button.btn.primary.sm', { onclick: () => { Sound.play('click'); dcSend('joinInvite', { code: d.code }); } }, 'Entrar'));
  }

  function fmtSlowmode(sec) {
    if (sec < 60) return `${sec}s`;
    if (sec < 3600) return `${Math.round(sec / 60)} min`;
    return `${Math.round(sec / 3600)} h`;
  }

  /* ── Digitando & Modo Lento ── */
  function renderTyping() {
    if (!refs.typing || !DC.channelId) return;
    const map = DC.typing.get(DC.channelId);
    const now = Date.now();
    const names = [];
    if (map) {
      for (const [uid, info] of map) {
        if (info.until <= now || (DC.me && uid === DC.me.id)) { map.delete(uid); continue; }
        names.push(info.name);
      }
    }
    const ch = currentChannel();
    const slow = ch?.rate_limit_per_user > 0
      ? h('span.dc-slow-hint', null, svg(DiscordExtra.XI.clock), `Modo lento: ${fmtSlowmode(ch.rate_limit_per_user)}`)
      : null;
    if (!names.length && !slow) { refs.typing.replaceChildren(); return; }
    const label = names.length === 1 ? `${names[0]} está digitando…`
      : names.length === 2 ? `${names[0]} e ${names[1]} estão digitando…`
      : `${names[0]}, ${names[1]} e mais ${names.length - 2} estão digitando…`;
    refs.typing.replaceChildren(...[
      names.length ? h('span.dc-dots', null, h('i'), h('i'), h('i')) : null,
      names.length ? h('span', null, label) : null,
      slow,
    ].filter(Boolean));
  }

  /* ── Composer, Reply, Anexos, Autocomplete ── */
  function startReply(msg) {
    DC.replyTo = {
      id: msg.id,
      authorName: displayName(msg.author, msg.member),
      content: msg.content || 'Anexo',
      ping: true,
    };
    Sound.play('tick');
    renderComposerExtras();
    refs.textarea?.focus();
  }

  function renderComposerExtras() {
    if (!refs.compWrap) return;
    const hasTop = !!(DC.replyTo || DC.pendingFiles.length);
    refs.compWrap.classList.toggle('has-top', hasTop);

    if (DC.replyTo) {
      refs.replySlot.replaceChildren(
        h('div.dc-reply-bar', null,
          h('span', null, 'Respondendo a ', h('b', null, DC.replyTo.authorName)),
          h('button.dc-ping-toggle' + (DC.replyTo.ping ? '.on' : ''), {
            onclick: () => { DC.replyTo.ping = !DC.replyTo.ping; Sound.play('tick'); renderComposerExtras(); },
          }, DC.replyTo.ping ? '@ Menção ligada' : '@ Menção desligada'),
          h('button.dc-hbtn', { style: 'width:22px;height:22px', onclick: () => { DC.replyTo = null; renderComposerExtras(); } }, svg(DI.x)))
      );
    } else refs.replySlot.replaceChildren();

    if (DC.pendingFiles.length) {
      refs.filesSlot.replaceChildren(
        h('div.dc-files-bar', null, DC.pendingFiles.map((f, idx) =>
          h('div.dc-file-chip', null,
            f.dataUrl ? h('img', { src: f.dataUrl, alt: '' }) : svg(DI.file),
            h('span', { title: f.name }, f.name),
            h('button', { onclick: () => { DC.pendingFiles.splice(idx, 1); renderComposerExtras(); syncSendBtn(); } }, '×'))))
      );
    } else refs.filesSlot.replaceChildren();

    syncSendBtn();
  }

  function syncSendBtn() {
    if (!refs.sendBtn) return;
    const ready = !!(refs.textarea?.value.trim() || DC.pendingFiles.length);
    refs.sendBtn.classList.toggle('ready', ready);
  }

  function stageFiles(files) {
    for (const f of files) {
      if (DC.pendingFiles.length >= 5) { toast('Máximo de 5 anexos por mensagem'); break; }
      if (f.size > 10 * 1024 * 1024) { toast(`${f.name} passa de 10 MB`); continue; }
      const reader = new FileReader();
      reader.onload = () => {
        const res = String(reader.result || '');
        const b64 = res.split(',')[1] || '';
        DC.pendingFiles.push({
          name: f.name || 'imagem.png',
          mime: f.type || 'application/octet-stream',
          size: f.size,
          dataUrl: f.type.startsWith('image/') ? res : null,
          base64: b64,
        });
        renderComposerExtras();
      };
      reader.readAsDataURL(f);
    }
  }

  function onComposerPaste(e) {
    const items = [...(e.clipboardData?.items || [])];
    const files = items.filter((i) => i.kind === 'file').map((i) => i.getAsFile()).filter(Boolean);
    if (files.length) { e.preventDefault(); stageFiles(files); Sound.play('pop'); }
  }

  function onComposerInput() {
    const ta = refs.textarea;
    if (!ta) return;
    ta.style.height = 'auto';
    ta.style.height = Math.min(ta.scrollHeight, 160) + 'px';
    syncSendBtn();
    if (ta.value.trim() && DC.channelId) dcSend('typing', { channelId: DC.channelId });
    updateAutocomplete();
  }

  function onComposerKeydown(e) {
    if (DC.ac && DC.ac.items.length) {
      if (e.key === 'ArrowDown') { e.preventDefault(); DC.ac.sel = (DC.ac.sel + 1) % DC.ac.items.length; renderAutocomplete(); return; }
      if (e.key === 'ArrowUp') { e.preventDefault(); DC.ac.sel = (DC.ac.sel - 1 + DC.ac.items.length) % DC.ac.items.length; renderAutocomplete(); return; }
      if (e.key === 'Tab' || e.key === 'Enter') { e.preventDefault(); applyAutocomplete(DC.ac.items[DC.ac.sel]); return; }
      if (e.key === 'Escape') { e.preventDefault(); DC.ac = null; renderAutocomplete(); return; }
    }
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      submitMessage();
    } else if (e.key === 'ArrowUp' && !refs.textarea.value.trim() && DC.channelId && DC.me) {
      // Seta pra cima no campo vazio edita sua última mensagem no canal
      const list = DC.messages.get(DC.channelId) || [];
      for (let i = list.length - 1; i >= 0; i--) {
        if (list[i].author?.id === DC.me.id && !list[i]._pending) {
          e.preventDefault();
          DC.editingId = list[i].id;
          renderFeed();
          break;
        }
      }
    } else if (e.key === 'Escape' && DC.replyTo) {
      e.preventDefault(); e.stopPropagation();
      DC.replyTo = null;
      renderComposerExtras();
    }
  }

  function updateAutocomplete() {
    const ta = refs.textarea;
    if (!ta) return;
    const pos = ta.selectionStart;
    const before = ta.value.slice(0, pos);
    const m = before.match(/(?:^|\s)([@#:])([^\s@#:]{0,24})$/);
    if (!m) { DC.ac = null; renderAutocomplete(); return; }
    const trigger = m[1], q = m[2].toLowerCase();
    const startIdx = pos - m[2].length - 1;
    let items = [];
    const guild = DC.view !== 'home' ? DC.guildMap.get(DC.view) : null;

    if (trigger === '@') {
      const seen = new Set();
      for (const u of DC.users.values()) {
        if (seen.has(u.id)) continue;
        const name = displayName(u);
        if (!q || name.toLowerCase().includes(q) || (u.username || '').toLowerCase().includes(q)) {
          seen.add(u.id);
          items.push({ kind: 'user', u, label: name, sub: '@' + u.username, insert: `<@${u.id}> ` });
          if (items.length >= 8) break;
        }
      }
    } else if (trigger === '#' && guild) {
      for (const c of guild.channels || []) {
        if (c.type !== 0 && c.type !== 5) continue;
        if (!q || (c.name || '').toLowerCase().includes(q)) {
          items.push({ kind: 'ch', label: '#' + c.name, sub: '', insert: `<#${c.id}> ` });
          if (items.length >= 8) break;
        }
      }
    } else if (trigger === ':' && q.length >= 1) {
      if (guild?.emojis) {
        for (const em of guild.emojis) {
          if (em.name.toLowerCase().includes(q)) {
            items.push({ kind: 'emoji', em, label: `:${em.name}:`, sub: guild.name, insert: `<${em.animated ? 'a' : ''}:${em.name}:${em.id}> ` });
            if (items.length >= 8) break;
          }
        }
      }
    }
    DC.ac = items.length ? { trigger, startIdx, items, sel: 0 } : null;
    renderAutocomplete();
  }

  function renderAutocomplete() {
    if (!refs.acSlot) return;
    if (!DC.ac || !DC.ac.items.length) { refs.acSlot.replaceChildren(); return; }
    const box = h('div.dc-ac', null, DC.ac.items.map((it, i) =>
      h('div.dc-ac-item' + (i === DC.ac.sel ? '.sel' : ''), {
        onmousedown: (e) => { e.preventDefault(); applyAutocomplete(it); },
      },
        it.kind === 'user' ? avatarEl(it.u, { size: 'sm' })
          : it.kind === 'emoji' ? h('img', { src: emojiCdnUrl(it.em.id, it.em.animated, 32), style: 'border-radius:4px' })
          : svg(DI.hash),
        h('span', null, it.label),
        it.sub ? h('small', null, it.sub) : null)));
    refs.acSlot.replaceChildren(box);
  }

  function applyAutocomplete(it) {
    if (!it || !refs.textarea || !DC.ac) return;
    const ta = refs.textarea;
    const pos = ta.selectionStart;
    ta.value = ta.value.slice(0, DC.ac.startIdx) + it.insert + ta.value.slice(pos);
    const npos = DC.ac.startIdx + it.insert.length;
    ta.setSelectionRange(npos, npos);
    DC.ac = null;
    renderAutocomplete();
    ta.focus();
  }

  function submitMessage() {
    if (!DC.channelId || !refs.textarea) return;
    const content = refs.textarea.value.trim();
    const files = DC.pendingFiles.slice();
    if (!content && !files.length) return;
    const nonce = String(Date.now()) + String(Math.floor(Math.random() * 1000));
    const reply = DC.replyTo;

    // Envio otimista instantâneo (reconciliado pelo nonce quando chegar o MESSAGE_CREATE)
    const optimistic = {
      id: 'pending-' + nonce,
      nonce,
      channel_id: DC.channelId,
      type: 0,
      content,
      timestamp: new Date().toISOString(),
      author: DC.me || { id: '0', username: 'Você' },
      attachments: [],
      embeds: [],
      reactions: [],
      _pending: true,
    };
    const list = DC.messages.get(DC.channelId) || [];
    list.push(optimistic);
    DC.messages.set(DC.channelId, list);
    appendLiveMessageDom(optimistic);

    refs.textarea.value = '';
    refs.textarea.style.height = 'auto';
    DC.replyTo = null;
    DC.pendingFiles = [];
    DC.ac = null;
    renderAutocomplete();
    renderComposerExtras();
    Sound.play('tick');

    dcSend('sendMessage', {
      channelId: DC.channelId,
      content,
      nonce,
      replyTo: reply ? reply.id : null,
      replyPing: reply ? reply.ping : true,
      files: files.map((f) => ({ name: f.name, mime: f.mime, data: f.base64 })),
    });
  }

  /* ── Coluna 4: Membros, Fixados e Busca ── */
  function toggleRightPanel(kind) {
    DC.rightPanel = DC.rightPanel === kind ? null : kind;
    Sound.play('tick');
    renderHeader();
    renderRightPanel();
    if (DC.rightPanel === 'pins' && DC.channelId) {
      dcSend('fetchPins', { channelId: DC.channelId });
    }
  }

  function renderRightPanel() {
    if (!refs.right) return;
    const narrow = drawerEl?.classList.contains('narrow');
    const show = !!DC.rightPanel && !!DC.channelId && !(DC.rightPanel === 'members' && DC.view === 'home');
    refs.right.hidden = !show;
    refs.right.classList.toggle('force-show', show && narrow);
    if (!show) return;

    if (DC.rightPanel === 'members') {
      const g = DC.guildMap.get(DC.view);
      const ml = DC.memberLists.get(DC.view);
      const head = h('div.dc-right-head', null, svg(DI.members), h('span', null, 'Membros'),
        h('button.dc-hbtn', { style: 'margin-left:auto', onclick: () => toggleRightPanel('members') }, svg(DI.x)));
      const body = h('div.dc-right-body');
      if (!ml || !ml.items?.length) {
        body.append(h('div', { style: 'padding:18px 10px;font-size:12px;color:var(--dc-text3);text-align:center' }, 'Carregando membros…'));
      } else {
        let offlineGrp = false;
        for (const it of ml.items) {
          if (it.group) {
            const gid = it.group.id;
            offlineGrp = gid === 'offline';
            const label = gid === 'online' ? 'Online' : gid === 'offline' ? 'Offline' : (g?.roles?.[gid]?.name || gid);
            body.append(h('div.dc-mgrp', null, `${label} — ${it.group.count}`));
          } else if (it.member) {
            const u = DC.users.get(it.member.user_id) || { id: it.member.user_id, username: it.member.user_id };
            const pres = userPresence(u.id);
            const col = roleColorHex(g, it.member.roles);
            const act = activityText(pres);
            const mBtn = h('button.dc-member' + (offlineGrp || pres.status === 'offline' ? '.offline' : ''), {
              onclick: (e) => { e.stopPropagation(); DiscordExtra.openMiniProfile(u.id, g?.id, mBtn); },
              oncontextmenu: (e) => { e.preventDefault(); DiscordExtra.userContextMenu(u, g, { x: e.clientX, y: e.clientY }); },
            },
              avatarEl(u, { status: pres.status, guildId: g?.id, member: it.member }),
              h('div.dc-member-info', null,
                h('div.dc-member-name', { style: col ? `color:${col}` : null },
                  h('span', { style: 'overflow:hidden;text-overflow:ellipsis' }, displayName(u, it.member)),
                  u.bot ? h('span.dc-bot-tag', null, 'APP') : null,
                  settings.dcShowClan !== false ? DiscordExtra.buildClanTag(u.clan) : null),
                act ? h('div.dc-member-act', null, act) : null));
            body.append(mBtn);
          }
        }
      }
      refs.right.replaceChildren(head, body);
      return;
    }

    if (DC.rightPanel === 'pins') {
      const pins = DC.pins.get(DC.channelId);
      const head = h('div.dc-right-head', null, svg(DI.pin), h('span', null, 'Fixadas'),
        h('button.dc-hbtn', { style: 'margin-left:auto', onclick: () => toggleRightPanel('pins') }, svg(DI.x)));
      const body = h('div.dc-right-body');
      if (!pins) body.append(h('div', { style: 'padding:20px;text-align:center;color:var(--dc-text3);font-size:12px' }, 'Carregando…'));
      else if (!pins.length) body.append(h('div', { style: 'padding:20px;text-align:center;color:var(--dc-text3);font-size:12px' }, 'Nenhuma mensagem fixada.'));
      else {
        for (const m of pins) {
          body.append(
            h('div.dc-pin-card', { onclick: () => jumpToMessage(m.id) },
              h('div.dc-pin-h', null, avatarEl(m.author, { size: 'sm' }), h('b', null, displayName(m.author)), h('small', null, fmtTime(m.timestamp, false))),
              h('div.dc-pin-txt', null, m.content || '📎 Anexo')),
          );
        }
      }
      refs.right.replaceChildren(head, body);
      return;
    }

    if (DC.rightPanel === 'search') {
      const head = h('div.dc-right-head', null, svg(DI.search), h('span', null, 'Buscar'),
        h('button.dc-hbtn', { style: 'margin-left:auto', onclick: () => toggleRightPanel('search') }, svg(DI.x)));
      const qField = UI.field({
        placeholder: 'Pesquisar mensagens…',
        value: DC.searchQuery,
        icon: DI.search,
        autofocus: true,
        onInput: (v) => { DC.searchQuery = v; },
        onEnter: (v) => {
          if (!v.trim()) return;
          DC.searchBusy = true; renderRightPanel();
          dcSend('search', { guildId: DC.view !== 'home' ? DC.view : null, channelId: DC.channelId, query: v.trim() });
        },
      });
      qField.style.margin = '8px 6px';
      const body = h('div.dc-right-body');
      if (DC.searchBusy) body.append(h('div', { style: 'padding:20px;text-align:center;color:var(--dc-text3);font-size:12px' }, 'Buscando no Discord…'));
      else if (DC.searchResults) {
        if (DC.searchResults.error) body.append(h('div', { style: 'padding:12px;font-size:12px;color:var(--danger)' }, DC.searchResults.error));
        else {
          body.append(h('div', { style: 'padding:2px 6px 8px;font-size:11px;color:var(--dc-text3)' }, `${DC.searchResults.total || 0} resultados`));
          for (const m of DC.searchResults.messages || []) {
            body.append(
              h('div.dc-pin-card', { onclick: () => { if (m.channel_id !== DC.channelId) selectChannel(m.channel_id); setTimeout(() => jumpToMessage(m.id), 350); } },
                h('div.dc-pin-h', null, avatarEl(m.author, { size: 'sm' }), h('b', null, displayName(m.author)), h('small', null, fmtTime(m.timestamp, true))),
                h('div.dc-pin-txt', null, m.content || '📎 Anexo')),
            );
          }
        }
      } else {
        body.append(h('div', { style: 'padding:18px 8px;font-size:12px;color:var(--dc-text3);text-align:center' }, 'Digite e pressione Enter para buscar.'));
      }
      refs.right.replaceChildren(head, qField, body);
    }
  }

  /* ───────────────────────────── seleção de servidor / canal ───────────────────────────── */
  function closeTinySide() {
    DC.sideOpenTiny = false;
    drawerEl?.classList.remove('side-open');
  }

  function selectHome() {
    DC.view = 'home';
    DC.viewVoiceStage = null;
    Sound.play('tick');
    if (DC.rightPanel === 'members') DC.rightPanel = null;
    if (!DC.channelId || !DC.dmMap.has(DC.channelId)) {
      DC.homeMode = 'friends';
      DC.channelId = null;
    } else {
      DC.homeMode = 'dm';
    }
    renderGuildRail();
    renderSidebar();
    renderMainArea();
    renderRightPanel();
  }

  function selectGuild(gid) {
    const g = DC.guildMap.get(gid);
    if (!g) return;
    DC.view = gid;
    DC.viewVoiceStage = null;
    Sound.play('tick');
    const saved = DC.lastGuildCh.get(gid);
    const valid = saved && (g.channels || []).some((c) => c.id === saved);
    const firstText = (g.channels || [])
      .filter((c) => (c.type === 0 || c.type === 5) && c.can_view !== false)
      .sort((a, b) => (a.position || 0) - (b.position || 0))[0];
    const target = valid ? saved : firstText?.id || null;
    if (!DC.rightPanel && !drawerEl?.classList.contains('narrow')) DC.rightPanel = 'members';
    renderGuildRail();
    if (target) selectChannel(target, { silent: true });
    else { DC.channelId = null; renderSidebar(); renderMainArea(); renderRightPanel(); }
  }

  function selectChannel(cid, { silent = false } = {}) {
    if (!cid) return;
    const isDm = DC.dmMap.has(cid);
    if (isDm) {
      DC.view = 'home';
      DC.homeMode = 'dm';
    } else {
      for (const g of DC.guilds) {
        if ((g.channels || []).some((c) => c.id === cid) || (g.threads || []).some((t) => t.id === cid)) {
          DC.view = g.id;
          DC.lastGuildCh.set(g.id, cid);
          break;
        }
      }
    }
    DC.channelId = cid;
    DC.viewVoiceStage = null;
    DC.replyTo = null;
    DC.editingId = null;
    DC.ac = null;
    DC.unreadAtOpen = DC.readStates.get(cid)?.last_message_id || null;
    if (!silent) Sound.play('tick');
    closeTinySide();

    if (DC.view !== 'home') {
      dcSend('subscribeGuild', { guildId: DC.view, channelId: cid });
    }
    const chObj = currentChannel();
    if (chObj?.type !== 15) {
      DC.loadingMsgs.add(cid);
      dcSend('fetchMessages', { channelId: cid });
    }

    renderGuildRail();
    renderSidebar();
    renderMainArea();
    renderRightPanel();
    if (chObj?.type !== 15) markCurrentChannelRead();
    setTimeout(() => refs.textarea?.focus(), 40);
  }

  function markCurrentChannelRead() {
    if (!DC.open || !DC.channelId) return;
    const list = DC.messages.get(DC.channelId);
    const ch = currentChannel();
    const lastId = (list && list.length ? list[list.length - 1].id : null) || ch?.last_message_id;
    if (!lastId || lastId.startsWith('pending-')) return;
    const rs = DC.readStates.get(DC.channelId);
    if (rs && rs.mention_count === 0 && snowflakeCmp(lastId, rs.last_message_id) <= 0) return;
    DC.readStates.set(DC.channelId, { last_message_id: lastId, mention_count: 0 });
    dcSend('ack', { channelId: DC.channelId, messageId: lastId });
    renderGuildRail();
    renderSidebar();
    renderRailButton();
  }

  function openDmWithUser(uid) {
    const existing = DC.dms.find((d) => d.type === 1 && (d.recipient_ids || []).includes(uid));
    if (existing) { selectChannel(existing.id); return; }
    dcSend('openDm', { userId: uid });
  }

  /* ───────────────────────────── popouts e modais ───────────────────────────── */
  function openModal(contentEl) {
    closeModal();
    const bg = h('div.dc-pop-bg', null, contentEl);
    bg.addEventListener('mousedown', (e) => { if (e.target === bg) closeModal(); });
    drawerEl.append(bg);
    DC.modal = bg;
    Sound.play('open');
  }
  function closeModal() {
    if (!DC.modal) return;
    DC.modal.remove();
    DC.modal = null;
  }

  function openProfilePopout(uid, guildId = null, anchor = null) {
    DiscordExtra.openMiniProfile(uid, guildId, anchor);
  }

  function openStatusPopout() {
    dcSend('stats');
    const customF = UI.field({ placeholder: 'Definir status personalizado…', value: DC.me?.custom_status?.text || '', onEnter: (v) => { dcSend('setStatus', { customStatus: v }); if (DC.me) DC.me.custom_status = v ? { text: v } : null; renderUserBar(); toast('Status atualizado'); } });
    const statsBox = h('div#dc-stats-box', { style: 'font-size:12px;color:var(--dc-text2);line-height:1.6' }, 'Carregando telemetria do motor Rust…');

    const modal = h('div.dc-modal', null,
      h('h3', null, displayName(DC.me)),
      h('p.sub', null, `@${DC.me?.username || ''} · Cliente nativo Rust (zlib-stream)`),
      h('div.dc-status-grid', null,
        ...['online', 'idle', 'dnd', 'invisible'].map((st) =>
          h('button.dc-status-opt' + (DC.myStatus === st ? '.on' : ''), {
            style: `--sc:${STATUS_COLOR[st]}`,
            onclick: () => {
              DC.myStatus = st;
              dcSend('setStatus', { status: st });
              renderUserBar();
              closeModal();
              toast(`Status: ${STATUS_LABEL[st]}`);
            },
          }, h('span.dc-st.' + st, { style: 'position:static;border:0;width:9px;height:9px' }), STATUS_LABEL[st]))),
      customF,
      h('div.dc-prof-sec', null, h('h4', null, 'Motor Rust em tempo real'), statsBox),
      h('div.dlg-actions', null,
        h('button.btn', { onclick: () => { closeModal(); DiscordExtra.openSettingsOverlay('account'); } }, svg(DI.cog), 'Configurações'),
        h('button.btn', { onclick: () => { dcSend('reconnect'); closeModal(); toast('Reconectando…'); } }, svg(DI.refresh), 'Reconectar'),
        h('button.btn.danger', { onclick: () => { closeModal(); dcSend('logout'); } }, svg(DI.exit), 'Sair')),
    );
    openModal(modal);
  }

  function openSettingsModal() {
    DiscordExtra.openSettingsOverlay('account');
  }

  function openInviteModal() {
    const prevSlot = h('div#dc-inv-prev', { style: 'margin-top:12px' });
    const f = UI.field({
      placeholder: 'discord.gg/codigo ou código do convite',
      autofocus: true,
      onEnter: (v) => { if (v.trim()) dcSend('previewInvite', { code: v.trim() }); },
    });
    const modal = h('div.dc-modal', null,
      h('h3', null, 'Entrar em um servidor'),
      h('p.sub', null, 'Cole o link ou código de convite do Discord.'),
      f,
      prevSlot,
      h('div.dlg-actions', null,
        h('button.btn', { onclick: closeModal }, 'Cancelar'),
        h('button.btn.primary', { onclick: () => { if (f.input.value.trim()) dcSend('previewInvite', { code: f.input.value.trim() }); } }, 'Visualizar convite')),
    );
    openModal(modal);
  }

  function openVoiceChannelInfo(guild, ch) {
    joinVoiceChannel(guild?.id || null, ch.id);
  }

  function confirmDeleteMessage(msg) {
    const modal = h('div.dc-modal', null,
      h('h3', null, 'Excluir mensagem?'),
      h('p.sub', null, 'Esta ação remove a mensagem permanentemente no Discord.'),
      h('div.dc-pin-card', null, h('div.dc-pin-txt', null, msg.content || '📎 Anexo')),
      h('div.dlg-actions', null,
        h('button.btn', { onclick: closeModal }, 'Cancelar'),
        h('button.btn.danger', { onclick: () => { closeModal(); dcSend('deleteMessage', { channelId: msg.channel_id, messageId: msg.id }); Sound.play('close'); } }, 'Excluir')),
    );
    openModal(modal);
  }

  function openQuickSwitcher() {
    let q = '', sel = 0;
    const listEl = h('div.dc-qs-list');
    let items = [];
    const buildItems = () => {
      const ql = q.trim().toLowerCase();
      items = [];
      for (const dm of DC.dms) {
        const title = dmTitle(dm);
        if (!ql || title.toLowerCase().includes(ql)) items.push({ kind: 'dm', id: dm.id, title, sub: 'Mensagem direta' });
      }
      for (const g of DC.guilds) {
        for (const ch of g.channels || []) {
          if ((ch.type !== 0 && ch.type !== 5 && ch.type !== 15) || ch.can_view === false) continue;
          if (!ql || (ch.name || '').toLowerCase().includes(ql) || g.name.toLowerCase().includes(ql)) {
            items.push({ kind: 'ch', id: ch.id, title: '#' + ch.name, sub: g.name });
          }
        }
        for (const th of g.threads || []) {
          if (!ql || (th.name || '').toLowerCase().includes(ql) || g.name.toLowerCase().includes(ql)) {
            items.push({ kind: 'ch', id: th.id, title: '🧵 ' + th.name, sub: g.name });
          }
        }
      }
      items = items.slice(0, 24);
      sel = clamp(sel, 0, Math.max(0, items.length - 1));
      listEl.replaceChildren(...(items.length ? items.map((it, i) =>
        h('div.dc-qs-item' + (i === sel ? '.sel' : ''), {
          onclick: () => { closeModal(); selectChannel(it.id); },
        }, svg(it.kind === 'dm' ? DI.at : DI.hash), h('span', null, it.title), h('small', null, it.sub)))
        : [h('div', { style: 'padding:18px;text-align:center;color:var(--dc-text3);font-size:12px' }, 'Nada encontrado.')]));
    };
    const f = UI.field({
      placeholder: 'Ir para servidor, canal ou DM…',
      icon: DI.search,
      autofocus: true,
      onInput: (v) => { q = v; sel = 0; buildItems(); },
    });
    f.input.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowDown' && items.length) { e.preventDefault(); sel = (sel + 1) % items.length; buildItems(); }
      else if (e.key === 'ArrowUp' && items.length) { e.preventDefault(); sel = (sel - 1 + items.length) % items.length; buildItems(); }
      else if (e.key === 'Enter' && items[sel]) { e.preventDefault(); closeModal(); selectChannel(items[sel].id); }
    });
    buildItems();
    openModal(h('div.dc-modal', null, h('h3', null, 'Acesso rápido'), f, listEl));
  }

  function channelContextMenu(guild, ch, at) {
    DiscordExtra.channelContextMenu(guild, ch, at);
  }

  /* ── Emoji Picker (todos os servidores + Unicode) ── */
  let emojiPopEl = null;
  function closeEmojiPicker() {
    if (emojiPopEl) { emojiPopEl.remove(); emojiPopEl = null; }
    DC.emojiTarget = null;
  }
  function toggleEmojiPicker(target) {
    if (emojiPopEl && DC.emojiTarget?.kind === target.kind && DC.emojiTarget?.messageId === target.messageId) {
      closeEmojiPicker(); return;
    }
    closeEmojiPicker();
    closeGifPicker();
    DC.emojiTarget = target;
    let q = '';
    const grid = h('div.dc-ep-grid');
    const curGuild = DC.view !== 'home' ? DC.guildMap.get(DC.view) : null;

    const pick = (str, custom = null) => {
      const t = DC.emojiTarget;
      closeEmojiPicker();
      Sound.play('tick');
      if (!t) return;
      if (t.kind === 'composer' && refs.textarea) {
        const insert = custom ? `<${custom.animated ? 'a' : ''}:${custom.name}:${custom.id}> ` : str + ' ';
        const pos = refs.textarea.selectionStart;
        refs.textarea.value = refs.textarea.value.slice(0, pos) + insert + refs.textarea.value.slice(pos);
        refs.textarea.focus();
        onComposerInput();
      } else if (t.kind === 'react') {
        const emojiKey = custom ? `${custom.name}:${custom.id}` : str;
        dcSend('react', { channelId: t.channelId, messageId: t.messageId, emoji: emojiKey, add: true });
      }
    };

    const draw = () => {
      const ql = q.trim().toLowerCase();
      const kids = [];
      // Servidor atual primeiro, depois emojis customizados dos demais servidores
      const orderedGuilds = [];
      if (curGuild) orderedGuilds.push(curGuild);
      for (const g of DC.guilds) {
        if (g !== curGuild && g.emojis?.length) orderedGuilds.push(g);
      }
      let customShown = 0;
      for (const g of orderedGuilds) {
        if (!g.emojis?.length) continue;
        const ems = g.emojis.filter((e) => !ql || e.name.toLowerCase().includes(ql)).slice(0, ql ? 24 : 32);
        if (!ems.length) continue;
        kids.push(h('div.dc-ep-head', null, g.name));
        for (const em of ems) {
          kids.push(h('button.dc-ep-btn', { title: `:${em.name}:`, onclick: () => pick(null, em) },
            h('img', { src: emojiCdnUrl(em.id, em.animated, 64), alt: em.name, loading: 'lazy' })));
          customShown++;
        }
        if (customShown >= 140) break;
      }
      for (const [cat, list] of EMOJI_CATS) {
        if (ql && !cat.toLowerCase().includes(ql)) continue;
        kids.push(h('div.dc-ep-head', null, cat));
        for (const em of list) kids.push(h('button.dc-ep-btn', { onclick: () => pick(em) }, em));
      }
      grid.replaceChildren(...(kids.length ? kids : [h('div', { style: 'grid-column:1/-1;padding:24px;text-align:center;color:var(--dc-text3);font-size:12px' }, 'Nenhum emoji encontrado.')]));
    };

    const sf = UI.field({ placeholder: 'Filtrar emojis em todos os servidores…', icon: DI.search, onInput: (v) => { q = v; draw(); } });
    draw();
    emojiPopEl = h('div.dc-emoji-pop', null, h('div.dc-ep-top', null, sf), grid);
    drawerEl.append(emojiPopEl);
    Sound.play('open');
  }

  /* ── GIF Picker (Tenor via Discord REST) ── */
  let gifPopEl = null, gifGridEl = null, gifTimer = 0;
  function closeGifPicker() {
    clearTimeout(gifTimer);
    if (gifPopEl) { gifPopEl.remove(); gifPopEl = null; gifGridEl = null; }
  }
  function sendQuickContent(content) {
    if (!DC.channelId || !content) return;
    const nonce = String(Date.now()) + String(Math.floor(Math.random() * 1000));
    const optimistic = {
      id: 'pending-' + nonce, nonce, channel_id: DC.channelId, type: 0, content,
      timestamp: new Date().toISOString(), author: DC.me || { id: '0', username: 'Você' },
      attachments: [], embeds: [], reactions: [], _pending: true,
    };
    const list = DC.messages.get(DC.channelId) || [];
    list.push(optimistic);
    DC.messages.set(DC.channelId, list);
    appendLiveMessageDom(optimistic);
    Sound.play('tick');
    dcSend('sendMessage', { channelId: DC.channelId, content, nonce, replyTo: null, replyPing: true, files: [] });
  }
  function renderGifGrid() {
    if (!gifGridEl) return;
    const res = DC.gifResults;
    if (!res) {
      gifGridEl.replaceChildren(h('div', { style: 'grid-column:1/-1;padding:28px;text-align:center;color:var(--dc-text3);font-size:12px' }, 'Carregando GIFs…'));
      return;
    }
    if (res.error) {
      gifGridEl.replaceChildren(h('div', { style: 'grid-column:1/-1;padding:20px;text-align:center;color:var(--danger);font-size:12px' }, res.error));
      return;
    }
    const gifs = res.gifs || [];
    if (!gifs.length) {
      gifGridEl.replaceChildren(h('div', { style: 'grid-column:1/-1;padding:28px;text-align:center;color:var(--dc-text3);font-size:12px' }, 'Nenhum GIF encontrado.'));
      return;
    }
    gifGridEl.replaceChildren(...gifs.map((g) => {
      const tile = h('button.dc-gif-tile', {
        title: g.title || 'Enviar GIF',
        onclick: () => { closeGifPicker(); sendQuickContent(g.url); },
      });
      if (g.preview && /\.(mp4|webm)(\?|$)/i.test(g.preview)) {
        tile.append(h('video', { src: g.preview, poster: g.img || '', autoplay: true, loop: true, muted: true, playsinline: true }));
      } else {
        tile.append(h('img', { src: g.img || g.preview || g.url, alt: g.title || 'GIF', loading: 'lazy' }));
      }
      return tile;
    }));
  }
  function toggleGifPicker() {
    if (gifPopEl) { closeGifPicker(); return; }
    closeEmojiPicker();
    DC.gifResults = null;
    gifGridEl = h('div.dc-gif-grid');
    const sf = UI.field({
      placeholder: 'Buscar GIFs no Tenor…',
      icon: DI.search,
      autofocus: true,
      onInput: (v) => {
        clearTimeout(gifTimer);
        gifTimer = setTimeout(() => {
          DC.gifResults = null;
          renderGifGrid();
          dcSend('searchGifs', { query: v.trim() });
        }, 260);
      },
    });
    gifPopEl = h('div.dc-gif-pop', null, h('div.dc-ep-top', null, sf), gifGridEl);
    drawerEl.append(gifPopEl);
    renderGifGrid();
    dcSend('searchGifs', { query: '' });
    Sound.play('open');
  }

  /* ── Lightbox de imagens ── */
  function openLightbox(url, filename = 'imagem.png') {
    if (!lightboxEl) return;
    lightboxEl.replaceChildren(
      h('img', { src: url, alt: filename }),
      h('div.dc-lb-bar', null,
        h('button.btn', { onclick: () => { if (typeof newTab === 'function') newTab(url, { activate: true }); closeLightbox(); } }, svg(DI.ext), 'Abrir em nova aba'),
        h('button.btn.primary', { onclick: () => { dcSend('downloadAttachment', { url, filename }); toast('Baixando para Downloads…'); } }, svg(DI.download), 'Baixar'),
        h('button.btn', { onclick: () => { navigator.clipboard.writeText(url); toast('Link copiado'); } }, svg(DI.copy), 'Copiar link'),
        h('button.btn', { onclick: closeLightbox }, 'Fechar')),
    );
    lightboxEl.classList.add('on');
    Overlay.sync({ focusPage: false });
    Sound.play('open');
  }
  function closeLightbox() {
    if (!lightboxEl?.classList.contains('on')) return;
    lightboxEl.classList.remove('on');
    Overlay.sync({ focusPage: false });
  }

  /* ───────────────────────────── eventos vindos do motor Rust ───────────────────────────── */
  function ingestUsers(obj) {
    if (!obj) return;
    if (Array.isArray(obj)) { for (const u of obj) if (u?.id) DC.users.set(u.id, u); }
    else { for (const [id, u] of Object.entries(obj)) DC.users.set(id, u); }
  }
  function ingestPresences(obj) {
    if (!obj) return;
    for (const [id, p] of Object.entries(obj)) DC.presences.set(id, p);
  }
  function sortDms() {
    DC.dms.sort((a, b) => snowflakeCmp(b.last_message_id || '0', a.last_message_id || '0'));
  }

  function recv(ev, d) {
    switch (ev) {
      case 'boot':
        DC.hasSaved = !!d.hasSaved;
        if (DC.phase === 'login' && drawerEl) renderAll();
        break;

      case 'status':
        DC.connState = d.state || 'disconnected';
        DC.connDetail = d.detail || '';
        if (DC.phase === 'login' && (DC.connState === 'connecting' || DC.connState === 'reconnecting')) {
          DC.phase = 'connecting';
          renderAll();
        } else {
          renderConnBanner();
          renderUserBar();
          renderRailButton();
        }
        break;

      case 'ping':
        DC.ping = d.ms;
        renderUserBar();
        renderRailButton();
        break;

      case 'loginResult':
        DC.loginBusy = false;
        if (d.ok) {
          DC.loginError = '';
          DC.mfaTicket = '';
          DC.phase = 'connecting';
          DC.connDetail = 'Autenticado · abrindo Gateway…';
          renderAll();
        } else if (d.mfa) {
          DC.mfaTicket = d.ticket || DC.mfaTicket;
          DC.loginError = d.error || '';
          renderAll();
        } else {
          DC.loginError = d.error || 'Falha ao autenticar.';
          Sound.play('error');
          renderAll();
        }
        break;

      case 'authError':
        DC.phase = 'login';
        DC.connState = 'disconnected';
        DC.hasSaved = false;
        DC.me = null;
        DC.loginBusy = false;
        DC.loginError = d.message || 'Sessão expirada.';
        Sound.play('error');
        renderAll();
        break;

      case 'loggedOut':
        if (activeAudio) { activeAudio.pause(); activeAudio = null; }
        DiscordExtra.closeAll();
        DC.phase = 'login';
        DC.connState = 'disconnected';
        DC.hasSaved = false;
        DC.me = null;
        DC.guilds = []; DC.guildMap.clear(); DC.guildMembers.clear(); DC.guildSettings.clear();
        DC.myGuildNicks.clear(); DC.notes.clear(); DC.profileCache.clear();
        DC.dms = []; DC.dmMap.clear();
        DC.messages.clear(); DC.readStates.clear(); DC.channelId = null; DC.viewVoiceStage = null;
        DC.voice.state = 'disconnected'; DC.voice.guildId = null; DC.voice.channelId = null;
        DC.voice.ping = null; DC.voice.e2ee = false; DC.voice.privacyCode = null; DC.voice.speaking.clear();
        Sound.play('shut');
        renderAll();
        break;

      case 'ready':
        DC.phase = 'ready';
        DC.connState = 'connected';
        // Sincroniza preferências salvas de áudio WASAPI com o motor de voz Rust
        dcSend('updateVoiceSettings', {
          inputDevice: settings.dcInputDev || '',
          outputDevice: settings.dcOutputDev || '',
          inputVolume: settings.dcInputVol ?? 1,
          outputVolume: settings.dcOutputVol ?? 1,
          vadThreshold: settings.dcVadThresh ?? 0.015,
          pttMode: !!settings.dcPttMode,
        });
        DC.me = d.me;
        DC.myStatus = d.my_status || 'online';
        DC.ping = d.ping ?? DC.ping;
        DC.guilds = d.guilds || [];
        DC.guildMap = new Map(DC.guilds.map((g) => [g.id, g]));
        DC.guildFolders = d.guild_folders || [];
        DC.guildSettings.clear();
        for (const [gid, gs] of Object.entries(d.guild_settings || {})) DC.guildSettings.set(gid, gs);
        DC.myGuildNicks.clear();
        for (const [gid, nk] of Object.entries(d.my_guild_nicks || {})) DC.myGuildNicks.set(gid, nk);
        DC.notes.clear();
        for (const [uid, nt] of Object.entries(d.notes || {})) DC.notes.set(uid, nt);
        DC.profileCache.clear();
        DC.dms = d.dms || [];
        DC.dmMap = new Map(DC.dms.map((c) => [c.id, c]));
        sortDms();
        DC.users.clear(); ingestUsers(d.users);
        DC.presences.clear(); ingestPresences(d.presences);
        DC.relationships.clear();
        for (const r of d.relationships || []) DC.relationships.set(r.id, r);
        DC.readStates.clear();
        for (const [cid, rs] of Object.entries(d.read_states || {})) DC.readStates.set(cid, rs);
        DC.voiceStates.clear();
        for (const [gid, arr] of Object.entries(d.voice_states || {})) DC.voiceStates.set(gid, arr);
        if (DC.open) {
          renderAll();
          if (!DC.channelId && DC.relationships.size === 0) {
            if (DC.dms.length) selectChannel(DC.dms[0].id, { silent: true });
            else if (DC.guilds.length) selectGuild(DC.guilds[0].id);
          }
        } else {
          renderRailButton();
        }
        break;

      case 'supplemental':
        ingestPresences(d.presences);
        if (d.voice_states) {
          for (const [gid, arr] of Object.entries(d.voice_states)) DC.voiceStates.set(gid, arr);
        }
        if (d.guild_perms) {
          for (const [gid, mp] of Object.entries(d.guild_perms)) {
            const g = DC.guildMap.get(gid);
            if (g) g.my_perms = mp;
          }
        }
        if (d.my_guild_nicks) {
          for (const [gid, nk] of Object.entries(d.my_guild_nicks)) DC.myGuildNicks.set(gid, nk);
        }
        if (d.channel_perms) {
          for (const [gid, map] of Object.entries(d.channel_perms)) {
            const g = DC.guildMap.get(gid);
            if (!g) continue;
            for (const ch of g.channels || []) {
              const p = map[ch.id];
              if (p) { ch.can_view = p.can_view; ch.can_send = p.can_send; ch.can_manage = p.can_manage; }
            }
          }
        }
        renderGuildRail();
        renderSidebar();
        if (DC.view === 'home' && DC.homeMode === 'friends') renderFriendsView();
        break;

      case 'settingsProto':
        if (Array.isArray(d.guild_folders) && d.guild_folders.length) DC.guildFolders = d.guild_folders;
        if (Array.isArray(d.guild_order) && d.guild_order.length) {
          const ordered = d.guild_order.map((id) => DC.guildMap.get(id)).filter(Boolean);
          const seen = new Set(ordered.map((g) => g.id));
          for (const g of DC.guilds) if (!seen.has(g.id)) ordered.push(g);
          DC.guilds = ordered;
        }
        if (d.my_status) DC.myStatus = d.my_status;
        if (d.custom_status !== undefined && DC.me) DC.me.custom_status = d.custom_status;
        renderGuildRail();
        renderUserBar();
        break;

      case 'messages': {
        const cid = d.channel_id;
        DC.loadingMsgs.delete(cid);
        DC.hasMore.set(cid, !!d.hasMore);
        const incoming = d.messages || [];
        for (const m of incoming) {
          if (m.author?.id) DC.users.set(m.author.id, m.author);
        }
        const prevHeight = d.prepend && refs.feed && cid === DC.channelId ? refs.feed.scrollHeight : 0;
        if (d.prepend) {
          const cur = DC.messages.get(cid) || [];
          const seen = new Set(cur.map((x) => x.id));
          DC.messages.set(cid, incoming.filter((x) => !seen.has(x.id)).concat(cur));
        } else {
          DC.messages.set(cid, incoming);
        }
        if (cid === DC.channelId) {
          renderFeed({ scrollBottom: !d.prepend && DC.atBottom, preserveHeight: prevHeight });
          if (!d.prepend) markCurrentChannelRead();
        }
        break;
      }

      case 'messageCreate': {
        const cid = d.channel_id;
        if (d.author?.id) DC.users.set(d.author.id, d.author);
        if (d.guild_id && d.member && d.author?.id) {
          let gm = DC.guildMembers.get(d.guild_id);
          if (!gm) { gm = new Map(); DC.guildMembers.set(d.guild_id, gm); }
          gm.set(d.author.id, { nick: d.member.nick, roles: d.member.roles || [], avatar: d.member.avatar });
        }
        const isMe = DC.me && d.author?.id === DC.me.id;

        // Atualiza lista em memória removendo eventual duplicata/pendente pelo nonce
        const list = DC.messages.get(cid);
        if (list) {
          const idxPending = d.nonce ? list.findIndex((x) => x._pending && x.nonce === d.nonce) : -1;
          if (idxPending >= 0) list.splice(idxPending, 1);
          if (!list.some((x) => x.id === d.id)) {
            list.push(d);
            if (list.length > 250) list.shift();
          }
        }

        // Limpa indicador digitando desse autor
        if (DC.typing.get(cid)?.delete(d.author?.id) && cid === DC.channelId) renderTyping();

        // Atualiza last_message_id do canal / tópico / DM
        const dm = DC.dmMap.get(cid);
        if (dm) { dm.last_message_id = d.id; sortDms(); }
        else if (d.guild_id) {
          const g = DC.guildMap.get(d.guild_id);
          const ch = g?.channels?.find((c) => c.id === cid) || g?.threads?.find((t) => t.id === cid);
          if (ch) ch.last_message_id = d.id;
        }

        // Atualiza estado de leitura / notificações (respeitando servidores e canais silenciados)
        const mutedNow = dm ? isChannelMuted('null', cid) : (d.guild_id && (isGuildMuted(d.guild_id) || isChannelMuted(d.guild_id, cid)));
        const viewingNow = DC.open && cid === DC.channelId && DC.atBottom && !document.hidden;
        if (isMe || viewingNow) {
          DC.readStates.set(cid, { last_message_id: d.id, mention_count: 0 });
        } else {
          const rs = DC.readStates.get(cid) || { last_message_id: '0', mention_count: 0 };
          const mentioned = isMentioningMe(d) || !!dm;
          if (mentioned) {
            rs.mention_count = (rs.mention_count || 0) + 1;
            if (!mutedNow) {
              if (settings.dcSounds !== false) DiscordSound.play('message');
              if (settings.dcToasts !== false && (!DC.open || document.hidden)) {
                const title = displayName(d.author, d.member);
                let meta = '';
                if (dm) {
                  meta = dm.name || 'Mensagem direta';
                } else if (d.guild_id) {
                  const g = DC.guildMap.get(d.guild_id);
                  const ch = g?.channels?.find((c) => c.id === cid) || g?.threads?.find((t) => t.id === cid);
                  meta = [ch?.name ? `#${ch.name}` : '', g?.name || ''].filter(Boolean).join(' · ') || 'Menção';
                }
                const attCount = Array.isArray(d.attachments) ? d.attachments.length : 0;
                const fallback = d.sticker_items?.length ? 'Enviou uma figurinha' : attCount > 1 ? `Enviou ${attCount} anexos` : attCount === 1 ? 'Enviou um anexo' : 'Nova mensagem';
                const sub = (d.content || fallback).slice(0, 140);
                const avatar = avatarUrl(d.author, 128);
                send({ t: 'discordNotify', title, meta, sub, avatar, channelId: cid });
              }
            }
          }
          DC.readStates.set(cid, rs);
        }

        if (cid === DC.channelId) appendLiveMessageDom(d);
        renderGuildRail();
        renderSidebar();
        renderRailButton();
        break;
      }

      case 'messageSent': {
        // Garante reconciliação caso o REST responda antes do Gateway
        const m = d.message;
        if (!m) break;
        const list = DC.messages.get(m.channel_id);
        if (list) {
          const idx = list.findIndex((x) => x._pending && x.nonce === d.nonce);
          if (idx >= 0) {
            if (!list.some((x) => x.id === m.id)) list[idx] = m;
            else list.splice(idx, 1);
            if (m.channel_id === DC.channelId) renderFeed();
          }
        }
        break;
      }

      case 'messageFailed': {
        const list = DC.messages.get(d.channel_id);
        if (list) {
          const idx = list.findIndex((x) => x._pending && x.nonce === d.nonce);
          if (idx >= 0) list.splice(idx, 1);
          if (d.channel_id === DC.channelId) renderFeed();
        }
        toast(d.error || 'Falha ao enviar mensagem');
        Sound.play('error');
        break;
      }

      case 'messageUpdate': {
        const list = DC.messages.get(d.channel_id);
        if (list) {
          const m = list.find((x) => x.id === d.id);
          if (m) {
            if (d.content !== undefined) m.content = d.content;
            if (d.edited_timestamp !== undefined) m.edited_timestamp = d.edited_timestamp;
            if (d.embeds !== undefined) m.embeds = d.embeds;
            if (d.pinned !== undefined) m.pinned = d.pinned;
            if (d.channel_id === DC.channelId) renderFeed();
          }
        }
        break;
      }

      case 'messageDelete': {
        const list = DC.messages.get(d.channel_id);
        if (list) {
          const idx = list.findIndex((x) => x.id === d.id);
          if (idx >= 0) {
            list.splice(idx, 1);
            if (d.channel_id === DC.channelId) renderFeed();
          }
        }
        break;
      }

      case 'messageDeleteBulk': {
        const set = new Set(d.ids || []);
        const list = DC.messages.get(d.channel_id);
        if (list) {
          DC.messages.set(d.channel_id, list.filter((x) => !set.has(x.id)));
          if (d.channel_id === DC.channelId) renderFeed();
        }
        break;
      }

      case 'reaction': {
        const list = DC.messages.get(d.channel_id);
        const m = list?.find((x) => x.id === d.message_id);
        if (!m) break;
        m.reactions ||= [];
        const isMe = DC.me && d.user_id === DC.me.id;
        const idx = m.reactions.findIndex((r) => (r.emoji.id || null) === (d.emoji.id || null) && r.emoji.name === d.emoji.name);
        if (d.add) {
          if (idx >= 0) { m.reactions[idx].count++; if (isMe) m.reactions[idx].me = true; }
          else m.reactions.push({ count: 1, me: isMe, emoji: d.emoji });
        } else if (idx >= 0) {
          m.reactions[idx].count = Math.max(0, m.reactions[idx].count - 1);
          if (isMe) m.reactions[idx].me = false;
          if (m.reactions[idx].count === 0) m.reactions.splice(idx, 1);
        }
        if (d.channel_id === DC.channelId) renderFeed();
        break;
      }

      case 'typing': {
        if (d.user?.id) DC.users.set(d.user.id, d.user);
        if (DC.me && d.user_id === DC.me.id) break;
        if (!DC.typing.has(d.channel_id)) DC.typing.set(d.channel_id, new Map());
        const u = DC.users.get(d.user_id);
        DC.typing.get(d.channel_id).set(d.user_id, { name: displayName(u), until: Date.now() + 9500 });
        if (d.channel_id === DC.channelId) renderTyping();
        break;
      }

      case 'ack':
        DC.readStates.set(d.channel_id, { last_message_id: d.message_id || '', mention_count: 0 });
        renderGuildRail();
        renderSidebar();
        renderRailButton();
        break;

      case 'presence': {
        DC.presences.set(d.user_id, d.presence);
        const st = d.presence?.status || 'offline';
        // Atualização cirúrgica dos pontos de status já renderizados (0ms, sem reconstruir 240+ DMs)
        if (drawerEl && DC.open) {
          for (const dot of drawerEl.querySelectorAll(`.dc-st[data-st-uid="${CSS.escape(d.user_id)}"]`)) {
            dot.className = 'dc-st ' + st;
          }
          schedulePresencePaint();
        }
        break;
      }

      case 'memberList':
        ingestUsers(d.users);
        ingestPresences(d.presences);
        if (d.guild_id && Array.isArray(d.items)) {
          let gm = DC.guildMembers.get(d.guild_id);
          if (!gm) { gm = new Map(); DC.guildMembers.set(d.guild_id, gm); }
          for (const it of d.items) {
            if (it.member?.user_id) gm.set(it.member.user_id, { nick: it.member.nick, roles: it.member.roles || [], avatar: it.member.avatar });
          }
        }
        DC.memberLists.set(d.guild_id, { groups: d.groups || [], items: d.items || [] });
        if (DC.view === d.guild_id && DC.rightPanel === 'members') renderRightPanel();
        break;

      case 'voiceUpdate': {
        if (d.user?.id) DC.users.set(d.user.id, d.user);
        const prevStates = DC.voiceStates.get(d.guild_id) || [];
        const nextStates = d.states || [];
        DC.voiceStates.set(d.guild_id, nextStates);

        // Sons autênticos do Discord quando alguém entra/sai da SUA call ou quando você é movido!
        if (DC.voice.state !== 'disconnected' && DC.voice.channelId) {
          const myBucket = DC.voice.guildId || 'dm';
          if (d.guild_id === myBucket) {
            const myId = DC.me?.id;
            const prevMine = prevStates.find((v) => v.user_id === myId);
            const nextMine = nextStates.find((v) => v.user_id === myId);
            if (prevMine && nextMine && prevMine.channel_id && nextMine.channel_id && prevMine.channel_id !== nextMine.channel_id) {
              DC.voice.channelId = nextMine.channel_id;
              if (DC.viewVoiceStage) DC.viewVoiceStage = nextMine.channel_id;
              DiscordSound.play('moved');
              renderVoiceBar();
            } else {
              const cid = DC.voice.channelId;
              const prevSet = new Set(prevStates.filter((v) => v.channel_id === cid && v.user_id !== myId).map((v) => v.user_id));
              const nextSet = new Set(nextStates.filter((v) => v.channel_id === cid && v.user_id !== myId).map((v) => v.user_id));
              let joined = false, left = false;
              for (const uid of nextSet) if (!prevSet.has(uid)) { joined = true; break; }
              for (const uid of prevSet) if (!nextSet.has(uid)) { left = true; break; }
              if (joined) DiscordSound.play('join');
              else if (left) DiscordSound.play('leave');
            }
          }
        }

        renderGuildRail();
        if (DC.view === d.guild_id) renderSidebar();
        if (DC.viewVoiceStage && (DC.view === d.guild_id || (DC.view === 'home' && d.guild_id === 'dm'))) {
          renderMainArea();
        }
        break;
      }

      case 'voiceConn': {
        const prevSt = DC.voice.state;
        DC.voice.state = d.state || 'disconnected';
        DC.voice.guildId = d.guild_id ?? null;
        DC.voice.channelId = d.channel_id ?? null;
        DC.voice.detail = d.detail || '';
        if (d.ping !== undefined) DC.voice.ping = d.ping;
        if (d.e2ee !== undefined) DC.voice.e2ee = !!d.e2ee;
        if (d.privacyCode !== undefined) DC.voice.privacyCode = d.privacyCode || null;
        if (d.self_mute !== undefined) DC.voice.selfMute = !!d.self_mute;
        if (d.self_deaf !== undefined) DC.voice.selfDeaf = !!d.self_deaf;
        if (DC.voice.state === 'disconnected') {
          DC.voice.ping = null;
          DC.voice.e2ee = false;
          DC.voice.privacyCode = null;
          DC.voice.speaking.clear();
          if (DC.viewVoiceStage) {
            DC.viewVoiceStage = null;
            renderMainArea();
          }
          if (prevSt !== 'disconnected') DiscordSound.play('disconnect');
        } else if (DC.voice.state === 'error') {
          toast(DC.voice.detail || 'Erro na conexão de voz');
          Sound.play('error');
        }
        renderVoiceBar();
        renderGuildRail();
        renderUserBar();
        renderSidebar();
        if (DC.viewVoiceStage) renderMainArea();
        renderRailButton();
        break;
      }

      case 'playSound':
        if (d?.name) DiscordSound.play(d.name);
        break;

      case 'hotkey':
        if (d?.action === 'toggle_discord') toggle();
        break;

      case 'voiceMuteDeaf':
        if (d.self_mute !== undefined) DC.voice.selfMute = !!d.self_mute;
        if (d.self_deaf !== undefined) DC.voice.selfDeaf = !!d.self_deaf;
        renderUserBar();
        if (DC.viewVoiceStage) renderMainArea();
        break;

      case 'voiceSpeaking': {
        const uid = d.user_id;
        if (!uid) break;
        if (d.speaking) DC.voice.speaking.add(uid);
        else DC.voice.speaking.delete(uid);
        if (drawerEl && DC.open) {
          for (const node of drawerEl.querySelectorAll(`[data-vuid="${CSS.escape(uid)}"]`)) {
            node.classList.toggle('speaking', !!d.speaking);
          }
        }
        break;
      }

      case 'gifResults':
        DC.gifResults = d;
        if (gifPopEl) renderGifGrid();
        break;

      case 'inlineInvite': {
        if (!d.code) break;
        DC.inlineInvites.set(d.code, d);
        if (refs.feed) {
          for (const slot of refs.feed.querySelectorAll(`.dc-inv-slot[data-inv-code="${CSS.escape(d.code)}"]`)) {
            const card = buildInlineInviteCard(d);
            if (card) slot.replaceChildren(card);
            else slot.replaceChildren();
          }
        }
        break;
      }

      case 'dmUpsert':
      case 'dmOpened': {
        const ch = ev === 'dmOpened' ? d.channel : d;
        if (!ch?.id) break;
        const idx = DC.dms.findIndex((x) => x.id === ch.id);
        if (idx >= 0) DC.dms[idx] = ch; else DC.dms.unshift(ch);
        DC.dmMap.set(ch.id, ch);
        sortDms();
        if (ev === 'dmOpened') {
          DiscordExtra.handleEvent(ev, d);
          selectChannel(ch.id);
        } else if (DC.view === 'home') renderSidebar();
        break;
      }

      case 'channelUpsert': {
        const g = DC.guildMap.get(d.guild_id);
        if (!g) break;
        const idx = (g.channels || []).findIndex((c) => c.id === d.channel.id);
        if (idx >= 0) g.channels[idx] = d.channel; else g.channels.push(d.channel);
        if (DC.view === d.guild_id) renderSidebar();
        break;
      }

      case 'channelDelete': {
        if (DC.dmMap.delete(d.channel_id)) DC.dms = DC.dms.filter((x) => x.id !== d.channel_id);
        if (d.guild_id) {
          const g = DC.guildMap.get(d.guild_id);
          if (g) g.channels = (g.channels || []).filter((c) => c.id !== d.channel_id);
        }
        if (DC.channelId === d.channel_id) { DC.channelId = null; renderMainArea(); }
        renderSidebar();
        break;
      }

      case 'guildUpsert':
        if (!d?.id) break;
        if (!DC.guildMap.has(d.id)) DC.guilds.push(d);
        else DC.guilds = DC.guilds.map((g) => g.id === d.id ? d : g);
        DC.guildMap.set(d.id, d);
        renderGuildRail();
        break;

      case 'guildDelete':
        DC.guildMap.delete(d.guild_id);
        DC.guilds = DC.guilds.filter((g) => g.id !== d.guild_id);
        if (DC.view === d.guild_id) selectHome();
        else renderGuildRail();
        break;

      case 'relationshipUpsert':
        if (d.user?.id) DC.users.set(d.user.id, d.user);
        if (d.rel?.id) DC.relationships.set(d.rel.id, d.rel);
        if (DC.view === 'home' && DC.homeMode === 'friends') renderFriendsView();
        DiscordExtra.handleEvent(ev, d);
        break;

      case 'relationshipDelete':
        DC.relationships.delete(d.id);
        if (DC.view === 'home' && DC.homeMode === 'friends') renderFriendsView();
        DiscordExtra.handleEvent(ev, d);
        break;

      case 'myStatus':
        DC.myStatus = d.status || DC.myStatus;
        renderUserBar();
        break;

      case 'pins':
        DC.pins.set(d.channel_id, d.messages || []);
        if (DC.channelId === d.channel_id && DC.rightPanel === 'pins') renderRightPanel();
        break;

      case 'searchResults':
        DC.searchBusy = false;
        DC.searchResults = d;
        if (DC.rightPanel === 'search') renderRightPanel();
        break;

      case 'guildSettings':
        if (d.guild_id) DC.guildSettings.set(d.guild_id, d.settings || {});
        renderGuildRail();
        renderSidebar();
        renderRailButton();
        DiscordExtra.handleEvent(ev, d);
        break;

      case 'noteUpdate':
        if (d.user_id) {
          if (d.note) DC.notes.set(d.user_id, d.note);
          else DC.notes.delete(d.user_id);
        }
        break;

      case 'threadUpsert': {
        const g = DC.guildMap.get(d.guild_id);
        if (g && d.thread?.id) {
          g.threads ||= [];
          const idx = g.threads.findIndex((t) => t.id === d.thread.id);
          if (idx >= 0) g.threads[idx] = d.thread; else g.threads.push(d.thread);
          if (DC.view === d.guild_id) renderSidebar();
        }
        break;
      }

      case 'threadDelete': {
        const g = DC.guildMap.get(d.guild_id);
        if (g && g.threads) {
          g.threads = g.threads.filter((t) => t.id !== d.channel_id);
          if (DC.channelId === d.channel_id) { DC.channelId = null; renderMainArea(); }
          if (DC.view === d.guild_id) renderSidebar();
        }
        break;
      }

      case 'memberUpdate': {
        if (d.guild_id && d.user_id) {
          let gm = DC.guildMembers.get(d.guild_id);
          if (!gm) { gm = new Map(); DC.guildMembers.set(d.guild_id, gm); }
          const prev = gm.get(d.user_id) || {};
          gm.set(d.user_id, { nick: d.nick, roles: d.roles || [], avatar: prev.avatar });
          if (DC.me && d.user_id === DC.me.id) {
            if (d.nick) DC.myGuildNicks.set(d.guild_id, d.nick);
            else DC.myGuildNicks.delete(d.guild_id);
          }
          if (DC.view === d.guild_id) {
            renderFeed();
            if (DC.rightPanel === 'members') renderRightPanel();
          }
        }
        break;
      }

      case 'profile':
      case 'mutualFriends':
      case 'bans':
      case 'unbanned':
      case 'inviteCreated':
      case 'mentions':
      case 'meUpdated':
      case 'myNickUpdated':
      case 'threadCreated':
      case 'notice':
      case 'audioDevices':
      case 'micLevel':
        DiscordExtra.handleEvent(ev, d);
        break;

      case 'invitePreview': {
        const slot = $('#dc-inv-prev');
        if (!slot) break;
        if (!d.ok) {
          slot.replaceChildren(h('div.dc-login-err', null, d.error || 'Convite inválido ou expirado.'));
          break;
        }
        const g = d.guild || {};
        const iconU = g.id && g.icon ? `https://cdn.discordapp.com/icons/${g.id}/${g.icon}.webp?size=128` : '';
        slot.replaceChildren(
          h('div.dc-pin-card', { style: 'cursor:default;display:flex;align-items:center;gap:12px' },
            iconU ? h('img', { src: iconU, style: 'width:46px;height:46px;border-radius:12px;object-fit:cover' })
              : h('span.dc-av-fb', { style: 'width:46px;height:46px;border-radius:12px;flex:none' }, guildInitials(g.name)),
            h('div', { style: 'flex:1;min-width:0' },
              h('div', { style: 'font:600 14px/1.2 var(--font-d)' }, g.name || 'Servidor'),
              h('div', { style: 'font-size:11.5px;color:var(--dc-text2);margin-top:3px' }, `${d.online || 0} online · ${d.members || 0} membros`)),
            h('button.btn.primary.sm', { onclick: () => dcSend('joinInvite', { code: d.code }) }, 'Entrar')),
        );
        break;
      }

      case 'inviteJoined':
        if (d.ok) {
          closeModal();
          toast('Você entrou no servidor!');
          Sound.play('star');
          if (d.guild_id && DC.guildMap.has(d.guild_id)) selectGuild(d.guild_id);
        } else {
          toast(d.error || 'Não foi possível entrar no servidor');
          Sound.play('error');
        }
        break;

      case 'downloaded':
        if (d.ok) { toast(`Salvo em Downloads · ${d.name}`); Sound.play('star'); }
        else { toast(d.error || 'Erro ao baixar arquivo'); Sound.play('error'); }
        break;

      case 'stats': {
        DC.stats = d;
        const box = $('#dc-stats-box');
        if (box) {
          box.replaceChildren(
            `Gateway: ${d.connected ? 'Conectado' : 'Offline'} · Latência: ${d.ping != null ? d.ping + ' ms' : '—'}`, h('br'),
            `Servidores: ${d.guilds} · DMs: ${d.dms} · Usuários em cache: ${d.users}`, h('br'),
            `Mensagens em RAM (LRU): ${d.cachedMessages}`,
          );
        }
        DiscordExtra.handleEvent(ev, d);
        break;
      }

      case 'error':
        if (d.channel_id) DC.loadingMsgs.delete(d.channel_id);
        toast(d.message || 'Erro no Discord');
        Sound.play('error');
        break;
    }
  }

  function stepChannel(dir) {
    if (DC.view === 'home') {
      if (!DC.dms.length) return;
      const idx = DC.dms.findIndex((d) => d.id === DC.channelId);
      const next = DC.dms[(idx + dir + DC.dms.length) % DC.dms.length];
      if (next) selectChannel(next.id);
      return;
    }
    const g = DC.guildMap.get(DC.view);
    if (!g) return;
    const chs = (g.channels || []).filter((c) => (c.type === 0 || c.type === 5) && c.can_view !== false)
      .sort((a, b) => (a.position || 0) - (b.position || 0));
    if (!chs.length) return;
    const idx = chs.findIndex((c) => c.id === DC.channelId);
    const next = chs[(idx + dir + chs.length) % chs.length];
    if (next) selectChannel(next.id);
  }

  function handleEscape() {
    if (lightboxEl?.classList.contains('on')) { closeLightbox(); return true; }
    if (!DC.open) return false;
    if (DiscordExtra.handleEscape()) return true;
    if (emojiPopEl) { closeEmojiPicker(); return true; }
    if (gifPopEl) { closeGifPicker(); return true; }
    if (DC.modal) { closeModal(); return true; }
    if (DC.editingId) { DC.editingId = null; renderFeed(); return true; }
    if (DC.ac) { DC.ac = null; renderAutocomplete(); return true; }
    if (DC.replyTo && drawerEl?.contains(document.activeElement)) { DC.replyTo = null; renderComposerExtras(); return true; }
    if (!isDocked()) { close(); return true; }
    return false;
  }

  function openSearch() {
    if (!DC.open || DC.phase !== 'ready' || !DC.channelId) return false;
    DC.rightPanel = 'search';
    renderHeader();
    renderRightPanel();
    Sound.play('open');
    return true;
  }

  /* ───────────────────────────── ciclo de vida e atalhos ───────────────────────────── */
  function init() {
    DiscordExtra.init({
      DC,
      DI,
      dcSend,
      refs: () => refs,
      getDrawerEl: () => drawerEl,
      isDocked,
      setDocked,
      syncLayoutVars,
      displayName,
      avatarEl,
      avatarUrl,
      guildIconUrl,
      bannerUrl,
      dmPeer,
      dmTitle,
      userPresence,
      activityText,
      roleColorHex,
      renderMarkdownHtml,
      fmtTime,
      currentChannel,
      isGuildMuted,
      isChannelMuted,
      isChannelUnread,
      channelMentions,
      markChannelsRead,
      selectChannel,
      selectGuild,
      openDmWithUser,
      jumpToMessage,
      startReply,
      confirmDeleteMessage,
      toggleEmojiPicker,
      openModal,
      closeModal,
      renderGuildRail,
      renderSidebar,
      renderUserBar,
      renderFeed,
      renderHeader,
      renderRailButton,
      DiscordSound,
      getDiscordKeybinds,
      syncDiscordKeybinds,
    });

    ensureDom();
    DiscordSound.preload();
    syncDiscordKeybinds();
    const btn = $('#b-discord');
    if (btn) btn.addEventListener('click', toggle);

    // Limpeza periódica de indicadores de digitação expirados
    clearInterval(typingTimer);
    typingTimer = setInterval(() => { if (DC.open && DC.channelId) renderTyping(); }, 2000);

    // Fecha emoji/GIF picker ao clicar fora dele
    document.addEventListener('mousedown', (e) => {
      if (emojiPopEl && !emojiPopEl.contains(e.target) && !e.target.closest('.dc-cbtn, .dc-ma')) {
        closeEmojiPicker();
      }
      if (gifPopEl && !gifPopEl.contains(e.target) && !e.target.closest('.dc-cbtn')) {
        closeGifPicker();
      }
    });

    // Push-to-Talk (PTT) quando ativado em Voz e Áudio
    let pttHeld = false;
    const isTypingTarget = (el) => el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable);
    addEventListener('keydown', (e) => {
      if (e.repeat || !settings.dcPttMode || DC.voice.state !== 'connected') return;
      if (isTypingTarget(document.activeElement)) return;
      const wanted = (settings.dcPttKey || 'v').toLowerCase();
      if (e.key.toLowerCase() === wanted && !pttHeld) {
        pttHeld = true;
        dcSend('setPtt', { active: true });
      }
    });
    addEventListener('keyup', (e) => {
      if (!pttHeld) return;
      const wanted = (settings.dcPttKey || 'v').toLowerCase();
      if (e.key.toLowerCase() === wanted) {
        pttHeld = false;
        dcSend('setPtt', { active: false });
      }
    });
    addEventListener('blur', () => {
      if (pttHeld) {
        pttHeld = false;
        dcSend('setPtt', { active: false });
      }
    });

    // Atalhos internos da gaveta Discord: Ctrl+P, Alt+↑/↓, Shift+Esc
    addEventListener('keydown', (e) => {
      if (!DC.open || DC.phase !== 'ready') return;
      const inDrawer = drawerEl.contains(document.activeElement) || !isDocked();
      if (!inDrawer) return;
      if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'p') {
        e.preventDefault(); e.stopImmediatePropagation(); openQuickSwitcher();
      } else if (e.altKey && !e.ctrlKey && !e.shiftKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) {
        e.preventDefault(); e.stopImmediatePropagation(); stepChannel(e.key === 'ArrowUp' ? -1 : 1);
      } else if (e.shiftKey && !e.ctrlKey && !e.altKey && e.key === 'Escape') {
        e.preventDefault(); e.stopImmediatePropagation();
        if (DC.view !== 'home') {
          DiscordExtra.markGuildRead(DC.guildMap.get(DC.view));
        } else if (DC.channelId) {
          markCurrentChannelRead();
          toast('Conversa marcada como lida');
        }
      }
    }, true);

    addEventListener('resize', () => {
      if (!drawerEl) return;
      syncLayoutVars();
      if (DC.open && isDocked()) layout();
    });

    // Auto-conexão silenciosa em segundo plano se já houver sessão salva no cofre DPAPI
    if (DC.hasSaved && settings.dcAutoConnect !== false) {
      DC.booted = true;
      setTimeout(() => dcSend('init', { autoConnect: true }), 400);
    }
    renderRailButton();
  }

  return {
    init,
    toggle,
    open,
    close,
    recv,
    syncLayoutVars,
    handleEscape,
    openSearch,
    openChannel: (cid) => { open(); if (cid) selectChannel(cid); },
    isOpen: () => DC.open,
    isFloatingOpen: () => DC.open && !isDocked(),
    isDockedOpen: () => DC.open && isDocked(),
    isLightboxOpen: () => !!lightboxEl?.classList.contains('on'),
    isMiniProfileOpen: () => DiscordExtra.isMiniProfileOpen(),
    dockedWidth: () => (DC.open && isDocked() ? currentWidth() + 8 : 0),
    iconSvg: DI.clyde,
  };
})();

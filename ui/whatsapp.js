'use strict';
/* ═══════════════════════════ Solas — Cliente WhatsApp V2 (UI) ═══════════════════════════
 * Rework completo de performance, robustez e Design Kit do Solas:
 * - Lista de conversas com reconciliação por chave (zero innerHTML='', zero cliques perdidos)
 * - Troca de conversa instantânea com shell persistente + sincronização de feed garantida
 * - Nomes legíveis de alta legibilidade em grupos e respostas (contatos reais da agenda)
 * - Mensagens fixadas (banner + fixar 24h/7d/30d), favoritadas (conversa + global)
 * - Dados da mensagem (quem visualizou/recebeu) clicável nos ticks + ticks corretos em grupos
 * - Visualização única (abrir + enviar), Figurinhas (picker + criar 512x512 WebP + favoritar)
 * - Menu completo do Clips: Documento, Fotos/Vídeos, Câmera, Áudio, Contato, Enquete, Pix, Evento, Figurinha
 * - QR Code isolado em <img> base64 (imune a CSS global, escaneia instantaneamente)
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
    sticker: ICONS.sticker || ICONS.sparkles,
    react: ICONS.smilePlus,
    chev: ICONS.chevronDown,
    trash: ICONS.trash,
    back: ICONS.arrowLeft,
    file: ICONS.fileText,
    image: ICONS.image,
    video: ICONS.video || ICONS.film,
    camera: ICONS.camera,
    headphones: ICONS.headphones,
    headphoneOff: ICONS.headphoneOff,
    phone: ICONS.phone,
    phoneOff: ICONS.phoneOff,
    micOff: ICONS.micOff,
    minimize: ICONS.minimize,
    user: ICONS.user,
    poll: ICONS.poll || ICONS.sliders,
    pix: ICONS.pix || ICONS.zap,
    calendar: ICONS.calendar || ICONS.calendarClock,
    mapPin: ICONS.mapPin || ICONS.compass,
    viewOnce: ICONS.viewOnce || ICONS.eye,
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
  const EMOJI_DATA = [
    { id: 'faces', icon: '😀', label: 'Rostos', items: [
      ['😀','feliz sorriso'],['😃','feliz rindo'],['😄','alegre'],['😁','sorriso'],['😆','gargalhada'],['😅','alivio suor'],
      ['🤣','rolando rir'],['😂','chorando rir'],['🙂','leve sorriso'],['🙃','invertido'],['😉','piscadinha'],['😊','corado'],
      ['😇','anjo'],['🥰','apaixonado coracoes'],['😍','olhos coracao'],['🤩','estrela'],['😘','beijo'],['😗','beijinho'],
      ['😋','delicia'],['😛','lingua'],['😜','piscando lingua'],['🤪','doido'],['🤨','desconfiado'],['🧐','monoculo'],
      ['🤓','nerd'],['😎','oculos descolado'],['🥸','disfarce'],['🥳','festa'],['😏','malicioso'],['😒','tedio'],
      ['😞','triste'],['😔','pensativo'],['😟','preocupado'],['😕','confuso'],['🙁','triste'],['☹️','triste'],
      ['😣','esforco'],['😖','frustrado'],['😫','cansado'],['😩','exausto'],['🥺','pidindo fofo'],['😢','chorando'],
      ['😭','chorando muito'],['😤','bravo'],['😠','raiva'],['😡','furioso'],['🤬','xingando'],['🤯','mente explodindo'],
      ['😳','vergonha'],['🥵','calor'],['🥶','frio'],['😱','susto'],['😨','medo'],['😰','ansioso'],
      ['😥','aliviado'],['😓','suor'],['🤗','abraco'],['🤔','pensando'],['🤭','risinho'],['🤫','silencio'],
      ['🤥','mentira'],['😶','sem palavras'],['😐','neutro'],['😑','sem expressao'],['😬','careta'],['🙄','revirando olhos'],
      ['😯','surpreso'],['😦','espanto'],['😮','uau'],['😴','dormindo'],['🤤','babando'],['😪','sono'],
      ['😵','tonto'],['🤐','boca fechada'],['🥴','tonto'],['🤢','enjoo'],['🤮','vomito'],['🤧','espirro'],
      ['😷','mascara'],['🤒','febre'],['🤕','machucado'],['🤑','dinheiro'],['🤠','cauboi'],['😈','diabinho'],
      ['👿','bravo diabo'],['🤡','palhaco'],['👻','fantasma'],['💀','caveira'],['👽','alien'],['🤖','robo'],
      ['🫠','derretendo'],['🫡','continencia'],['🫶','coracao maos'],['🥹','emocionado'],
    ]},
    { id: 'gestures', icon: '👋', label: 'Gestos & Pessoas', items: [
      ['👋','oi tchau'],['🤚','mao'],['🖐️','cinco'],['✋','pare'],['👌','ok perfeito'],['🤌','italiano'],
      ['🤏','pouquinho'],['✌️','paz vitoria'],['🤞','dedos cruzados'],['🤟','te amo'],['🤘','rock'],['🤙','beleza hangloose'],
      ['👈','esquerda'],['👉','direita'],['👆','cima'],['👇','baixo'],['☝️','atencao'],['👍','joinha curti'],
      ['👎','nao curti'],['✊','punho'],['👊','soco toca aqui'],['🤛','soco'],['🤜','soco'],['👏','palmas parabens'],
      ['🙌','comemorar viva'],['👐','maos abertas'],['🤲','maos'],['🤝','acordo aperto mao'],['🙏','por favor obrigado amem'],
      ['✍️','escrevendo'],['💅','unhas'],['🤳','selfie'],['💪','forca academia'],['👀','olhos olhando'],['👁️','olho'],
      ['🧠','cerebro ideia'],['🗣️','falando'],['👤','pessoa'],['👥','grupo pessoas'],['🫂','abraco'],
    ]},
    { id: 'hearts', icon: '❤️', label: 'Corações & Amor', items: [
      ['❤️','amor coracao vermelho'],['🧡','coracao laranja'],['💛','coracao amarelo'],['💚','coracao verde'],['💙','coracao azul'],['💜','coracao roxo'],
      ['🖤','coracao preto'],['🤍','coracao branco'],['🤎','coracao marrom'],['💔','coracao partido'],['❤️‍🔥','coracao fogo'],['❤️‍🩹','curando'],
      ['💕','dois coracoes'],['💞','coracoes'],['💓','batendo'],['💗','crescendo'],['💖','brilhando'],['💘','flecha'],
      ['💝','presente'],['💟','coracao'],['💋','beijo batom'],['💌','carta amor'],['🌹','rosa flor'],['💐','buque'],
    ]},
    { id: 'nature', icon: '🌿', label: 'Animais & Natureza', items: [
      ['🐶','cachorro cao'],['🐱','gato'],['🐭','rato'],['🐹','hamster'],['🐰','coelho'],['🦊','raposa'],
      ['🐻','urso'],['🐼','panda'],['🦁','leao'],['🐯','tigre'],['🐸','sapo'],['🐵','macaco'],
      ['🐔','galinha'],['🐧','pinguim'],['🦅','aguia'],['🦆','pato'],['🦉','coruja'],['🦋','borboleta'],
      ['🐝','abelha'],['🐢','tartaruga'],['🐍','cobra'],['🐬','golfinho'],['🐳','baleia'],['🦈','tubarao'],
      ['🌸','flor'],['🌻','girassol'],['🍀','trevo sorte'],['🌿','folha'],['🌴','palmeira'],['🌵','cacto'],
      ['☀️','sol'],['🌙','lua'],['⭐','estrela'],['🌟','brilho'],['✨','magia brilho'],['⚡','raio energia'],
      ['🔥','fogo top'],['🌈','arco iris'],['☁️','nuvem'],['🌧️','chuva'],['❄️','neve'],['🌊','onda mar'],
    ]},
    { id: 'food', icon: '🍕', label: 'Comida & Bebida', items: [
      ['🍕','pizza'],['🍔','hamburguer'],['🍟','batata frita'],['🌭','cachorro quente'],['🍿','pipoca'],['🥪','sanduiche'],
      ['🌮','taco'],['🌯','burrito'],['🍣','sushi'],['🍜','lamen macarrao'],['🍝','espaguete'],['🥗','salada'],
      ['🥩','carne churrasco'],['🍗','frango'],['🧀','queijo'],['🥚','ovo'],['🍞','pao'],['🥐','croissant'],
      ['🎂','bolo aniversario'],['🍰','fatia bolo'],['🧁','cupcake'],['🍩','rosquinha'],['🍪','biscoito'],['🍫','chocolate'],
      ['🍦','sorvete'],['🍓','morango'],['🍉','melancia'],['🍌','banana'],['🍎','maca'],['🥑','abacate'],
      ['☕','cafe'],['🍵','cha'],['🥤','refrigerante'],['🍺','cerveja'],['🍻','brinde cerveja'],['🥂','champanhe brinde'],
      ['🍷','vinho'],['🍸','drink'],['🥃','whisky'],['🧉','chimarrao'],
    ]},
    { id: 'activity', icon: '⚽', label: 'Atividades & Viagem', items: [
      ['⚽','futebol bola'],['🏀','basquete'],['🏈','futebol americano'],['⚾','beisebol'],['🎾','tenis'],['🏐','volei'],
      ['🎮','videogame jogo'],['🕹️','arcade'],['🎲','dado'],['🎯','alvo foco'],['🏆','trofeu campeao'],['🥇','ouro primeiro'],
      ['🥈','prata'],['🥉','bronze'],['🎉','festa confete'],['🎊','comemoracao'],['🎈','balao'],['🎁','presente'],
      ['🎵','musica'],['🎶','notas musica'],['🎤','microfone cantar'],['🎧','fone'],['🎸','guitarra'],['🎬','cinema filme'],
      ['🚗','carro'],['🚕','taxi'],['🏍️','moto'],['✈️','aviao viagem'],['🚀','foguete lancar'],['🏖️','praia'],
      ['🏔️','montanha'],['🏠','casa'],['🏢','escritorio trabalho'],['📍','localizacao pin'],
    ]},
    { id: 'objects', icon: '💻', label: 'Objetos & Trabalho', items: [
      ['📱','celular telefone'],['💻','notebook computador'],['🖥️','monitor pc'],['⌨️','teclado'],['🖱️','mouse'],['📷','camera foto'],
      ['🎥','video'],['📺','tv'],['🔋','bateria'],['🔌','tomada'],['💡','ideia lampada'],['🔦','lanterna'],
      ['💰','dinheiro saco'],['💵','dolar nota'],['💳','cartao'],['💎','diamante'],['📈','grafico subindo'],['📉','grafico'],
      ['📊','enquete dados'],['📅','calendario evento'],['⏰','alarme hora'],['⏱️','cronometro'],['📌','fixar pin'],['📎','clipe anexo'],
      ['📝','nota editar'],['📄','documento'],['📁','pasta'],['📚','livros'],['🔒','cadeado seguro'],['🔓','aberto'],
      ['🔑','chave'],['🛠️','ferramentas'],['⚙️','configuracoes'],['📦','pacote caixa'],['✉️','email carta'],['🔔','notificacao sino'],
    ]},
    { id: 'symbols', icon: '✅', label: 'Símbolos', items: [
      ['✅','certo ok check'],['❌','erro x nao'],['⚠️','aviso alerta'],['🚫','proibido'],['❓','duvida pergunta'],['❗','exclamacao importante'],
      ['💯','cem perfeito'],['💢','raiva'],['💬','balao mensagem'],['💭','pensamento'],['💤','sono zzz'],['🔔','sino'],
      ['🔕','silenciado'],['🔊','som'],['🔇','mudo'],['➕','mais'],['➖','menos'],['✔️','feito'],
      ['🔄','atualizar'],['➡️','seta direita'],['⬅️','seta esquerda'],['⬆️','cima'],['⬇️','baixo'],['⭐','favorita'],
      ['🟢','verde online'],['🟡','amarelo'],['🔴','vermelho'],['🔵','azul'],['🟣','roxo'],['⚪','branco'],
    ]},
  ];

  // Paleta de alta legibilidade para nomes em grupos (escuro vs claro)
  const SENDER_COLORS_DARK = ['#53bdeb', '#34d399', '#f472b6', '#fbbf24', '#a78bfa', '#fb923c', '#2dd4bf', '#f87171', '#60a5fa', '#c084fc'];
  const SENDER_COLORS_LIGHT = ['#0369a1', '#047857', '#be185d', '#b45309', '#6d28d9', '#c2410c', '#0f766e', '#b91c1c', '#1d4ed8', '#7e22ce'];
  const AV_COLORS = ['#0d7a5f', '#2563eb', '#7c3aed', '#db2777', '#d97706', '#0891b2', '#059669', '#4f46e5'];
  const SPEEDS = [1, 1.5, 2];

  const RECENT_EMOJIS_KEY = 'solas_wa_recent_emojis_v2';
  function loadRecentEmojis() {
    try {
      const arr = JSON.parse(localStorage.getItem(RECENT_EMOJIS_KEY) || '[]');
      if (Array.isArray(arr) && arr.length) return arr.slice(0, 18);
    } catch (_) {}
    return ['👍', '❤️', '😂', '🔥', '😍', '🙏', '😭', '🎉', '👀', '😎', '🤔', '👏', '🚀', '💯', '✨', '👌', '🫡', '🫶'];
  }
  function pushRecentEmoji(em) {
    const list = WA.recentEmojis.filter((x) => x !== em);
    list.unshift(em);
    WA.recentEmojis = list.slice(0, 18);
    try { localStorage.setItem(RECENT_EMOJIS_KEY, JSON.stringify(WA.recentEmojis)); } catch (_) {}
  }

  const WA = {
    open: false,
    booted: false,
    shellBuilt: false,
    hasSaved: !!BOOT.waSaved,
    phase: BOOT.waSaved ? 'ready' : 'pair',
    connState: 'disconnected',
    connDetail: '',
    pairTab: 'qr',
    qrDataUrl: '',
    qrExpired: false,
    pairCode: '',
    pairError: '',
    pairBusy: false,

    me: { jid: '', name: '' },
    chats: [],
    chatMap: new Map(),
    messages: new Map(),
    feedDirty: new Set(),     // jids que receberam mensagens enquanto fechados/fora de foco
    avatars: new Map(),
    mediaUrls: new Map(),
    mediaLoading: new Set(),
    mediaFailed: new Set(),
    autoplayAudioId: null,
    autoplayVideoId: null,
    pendingViewOnceId: null,  // msgId aguardando download para abrir visualização única
    typing: new Map(),
    presence: new Map(),
    chatInfo: new Map(),
    stickers: [],
    stickerUrls: new Map(),
    contacts: [],
    starredList: [],
    starredScope: '',         // '' = global, ou jid da conversa

    activeJid: null,
    renderedFeedJid: null,
    pinCycleIdx: 0,
    atBottom: true,
    scrollPos: new Map(),

    filter: '',
    filterTab: 'all',
    inChatSearch: false,
    inChatQuery: '',
    sidePane: null,           // null | 'info' | 'starred'

    replyTo: null,
    editingMsg: null,
    pendingAttach: null,
    pickerOpen: false,        // false | 'emoji' | 'sticker'
    emojiQuery: '',
    recentEmojis: [],
    clipOpen: false,
    recording: null,

    modalEl: null,
    modalCleanup: null,
    ctxEl: null,

    // Ligações de Voz & Vídeo (1:1 e Grupo)
    incomingCall: null,   // { callId, chatJid, callerJid, title, subtitle, avatar, isGroup, isVideo }
    activeCall: null,     // { callId, state, chatJid, title, avatar, isGroup, isVideo, muted, deafened, cameraOn, minimized, startedAt, participants, peerVideoOn, upgradeRequestFrom }
  };
  WA.recentEmojis = loadRecentEmojis();

  let drawerEl = null, scrimEl = null, lightboxEl = null;
  let refs = {};
  let activeAudio = null;
  let typingSendTimer = 0, typingCleanTimer = 0, avatarBatchDone = false;
  let chatItemNodes = new Map(); // jid -> DOM element (reconciliação sem destruir cliques!)
  let incCallEl = null, callStageEl = null, callMiniSlot = null;
  let callTimerId = 0;
  let camStream = null, vidEncoder = null, vidDecoder = null, vidLoopStop = false, forceNextKeyframe = true, decoderGotKey = false;

  const WA_SEND_OPS = new Set(['sendText', 'sendMedia', 'sendSticker']);
  function waSend(op, extra = {}) { send({ t: 'whatsapp', op, ...extra }); if (WA_SEND_OPS.has(op)) WaSound.play('sent', 0.6); }

  function appendAll(el, ...items) {
    for (const it of items.flat()) {
      if (it == null || it === false) continue;
      el.append(it.nodeType ? it : document.createTextNode(String(it)));
    }
    return el;
  }

  function svgEl(icon) { return svg(icon); }
  function tickSvg(status) { return svgEl(status >= 2 ? WI.checkCheck : (status === 1 ? WI.check : WI.clock)); }

  function hashIdx(str, len) {
    let n = 0;
    for (let i = 0; i < str.length; i++) n = (n * 31 + str.charCodeAt(i)) | 0;
    return Math.abs(n) % len;
  }
  function avColor(str) { return AV_COLORS[hashIdx(str || '?', AV_COLORS.length)]; }
  function senderColor(str) {
    const isLight = document.documentElement.classList.contains('light') || document.body.classList.contains('light');
    const pal = isLight ? SENDER_COLORS_LIGHT : SENDER_COLORS_DARK;
    return pal[hashIdx(str || '?', pal.length)];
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
  function fmtFullDateTime(ts) {
    if (!ts) return '';
    const d = new Date(ts * 1000);
    return d.toLocaleDateString('pt-BR', { day: '2-digit', month: 'short' }) + ' às ' + d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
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
  function currentWidth() { return clamp(settings.waWidth || 940, 440, Math.min(1260, innerWidth - leftOffset() - 16)); }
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
    drawerEl.classList.toggle('narrow', w < 760);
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
        const maxW = Math.max(440, innerWidth - leftOffset() - (isDocked() ? 240 : 16));
        settings.waWidth = Math.round(clamp(startW + (ev.clientX - startX), 440, Math.min(1260, maxW)));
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

    if (!WA.shellBuilt || (WA.phase === 'pair' && refs.body) || (WA.phase === 'ready' && !refs.body)) {
      renderAll();
    } else {
      renderFilters();
      renderChatList();
      // Se chegaram mensagens novas na conversa ativa enquanto a gaveta estava fechada, sincroniza agora!
      if (WA.activeJid) {
        if (WA.feedDirty.has(WA.activeJid) || WA.renderedFeedJid !== WA.activeJid) {
          WA.feedDirty.delete(WA.activeJid);
          renderFullFeed();
          waSend('getMessages', { jid: WA.activeJid, limit: 180 });
        } else {
          restoreScrollForActiveChat();
        }
      }
    }
    renderRailButton();

    if (!WA.booted) { WA.booted = true; waSend('connect'); }
    else if (WA.connState === 'disconnected') waSend('connect');
    else requestBatchAvatars();

    if (WA.phase === 'ready' && WA.activeJid) {
      const c = WA.chatMap.get(WA.activeJid);
      if (c && c.unread > 0) { c.unread = 0; waSend('markRead', { jid: WA.activeJid }); renderChatList(); renderRailButton(); }
      setTimeout(() => refs.ta?.focus(), 70);
    }
  }

  function close({ silent = false } = {}) {
    if (!WA.open) return;
    saveCurrentScroll();
    WA.open = false;
    stopRecording(false);
    if (activeAudio) { activeAudio.pause(); activeAudio = null; }
    UI.closeDropdown(true);
    closeModal(); closeCtx(); closeLightbox();
    if (WA.pickerOpen || WA.clipOpen) { WA.pickerOpen = false; WA.clipOpen = false; renderComposerPopups(); }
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
    chatItemNodes.clear();
    WA.shellBuilt = true;
    WA.renderedFeedJid = null;

    if (WA.phase === 'ready') {
      const miniSlot = h('div', { style: 'display:contents' });
      callMiniSlot = miniSlot;
      const body = h('div.wa-body');
      const side = buildSidebar();
      const chat = buildChatShell();
      const infoSlot = h('div', { style: 'display:contents' });
      refs.body = body;
      refs.infoSlot = infoSlot;
      body.append(side, chat, infoSlot);
      drawerEl.append(miniSlot, body);
      renderSidePaneSlot();
      renderCallUi();
    } else {
      drawerEl.append(
        h('div.wa-pair-hdr', null,
          h('div.wa-brand', null, svgEl(WI.wa), h('span', null, 'WhatsApp')),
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
    const seg = UI.seg([['qr', 'QR Code'], ['phone', 'Número de telefone']], WA.pairTab, (v) => {
      WA.pairTab = v; WA.pairError = ''; renderAll();
    });
    const card = h('div.wa-pair-card', null,
      h('h3.wa-pair-title', null, 'Conectar WhatsApp ao Solas'),
      h('p.wa-pair-sub', null, 'Cliente nativo em Rust — pareie como dispositivo conectado com criptografia ponta a ponta.'),
      seg,
    );
    if (WA.pairTab === 'qr') {
      const qrBox = h('div.wa-qr-box');
      if (WA.qrDataUrl && !WA.qrExpired) {
        qrBox.append(h('img.wa-qr-img', { src: WA.qrDataUrl, alt: 'QR Code WhatsApp' }));
      } else if (WA.qrExpired) {
        qrBox.append(h('div.wa-qr-loading', null,
          h('span', null, 'QR Code expirou'),
          UI.button('Gerar novo QR', { variant: 'primary', size: 'sm', icon: WI.refresh, onClick: () => { WA.qrExpired = false; WA.qrDataUrl = ''; waSend('refreshQr'); renderAll(); } }),
        ));
      } else {
        qrBox.append(h('div.wa-qr-loading', null, h('div.wa-spin'), h('span', null, 'Gerando QR Code…')));
      }
      const meta = h('div.wa-qr-meta', null,
        h('span', null, 'Escaneie em WhatsApp → Dispositivos conectados'),
        WA.qrDataUrl ? UI.button('Atualizar', { variant: 'ghost', size: 'sm', icon: WI.refresh, onClick: () => { WA.qrDataUrl = ''; WA.qrExpired = false; waSend('refreshQr'); renderAll(); } }) : null,
      );
      card.append(qrBox, meta);
    } else {
      const phoneField = UI.field({
        placeholder: 'Ex: 5511999998888 (DDI + DDD + número)',
        icon: WI.user,
        onEnter: () => go(),
      });
      const go = () => {
        const phone = phoneField.input.value.replace(/\D/g, '');
        if (phone.length < 10) { WA.pairError = 'Informe DDI + DDD + número (ex: 5511999998888).'; renderAll(); return; }
        WA.pairError = ''; WA.pairBusy = true; waSend('pairCode', { phone }); renderAll();
      };
      card.append(
        h('div.wa-field-row', null,
          phoneField,
          UI.button(WA.pairBusy ? 'Gerando…' : 'Gerar código', { variant: 'primary', onClick: go, disabled: WA.pairBusy }),
        ),
      );
      if (WA.pairCode) {
        const fmt = WA.pairCode.length === 8 ? WA.pairCode.slice(0, 4) + '-' + WA.pairCode.slice(4) : WA.pairCode;
        card.append(
          h('div.wa-code-display', { title: 'Clique para copiar', onclick: () => { navigator.clipboard?.writeText(WA.pairCode); toast('Código copiado!'); } }, fmt),
          h('p.wa-hint', null, 'No celular: Dispositivos conectados → Conectar com número de telefone e digite o código acima.'),
        );
      } else {
        card.append(h('p.wa-hint', null, 'Digite apenas números com código do país (Brasil: 55).'));
      }
    }
    if (WA.pairError) card.append(h('div.wa-err', null, WA.pairError));
    wrap.append(card);
    return wrap;
  }

  /* ───────────────────────────── coluna esquerda: conversas (KEYED — ZERO LAG / ZERO CLIQUE PERDIDO!) ───────────────────────────── */

  function buildSidebar() {
    const side = h('aside.wa-side');
    const dot = h('span.wa-conn-dot', {
      class: 'wa-conn-dot ' + WA.connState,
      title: WA.connState === 'connected' ? (WA.me.name || 'Conectado') : (WA.connDetail || 'Desconectado'),
    });
    refs.connDot = dot;

    const starBtn = h('button.wa-ib' + (WA.sidePane === 'starred' && !WA.starredScope ? '.active' : ''), {
      title: 'Mensagens favoritas (todas as conversas)',
      onclick: () => openStarredPane(''),
    }, svgEl(WI.star));
    refs.globalStarBtn = starBtn;

    const hdr = h('div.wa-side-hdr', null,
      h('div.wa-side-title', null, 'Conversas', dot),
      h('div.grow'),
      starBtn,
      h('button.wa-ib', { title: 'Nova conversa', onclick: () => openNewChatModal() }, svgEl(WI.plus)),
      h('button.wa-ib', { title: 'Menu do WhatsApp', onclick: (e) => openMainMenu(e) }, svgEl(WI.dots)),
    );

    const searchField = UI.field({
      placeholder: 'Pesquisar conversa ou contato…',
      value: WA.filter,
      icon: WI.search,
      onInput: (val) => { WA.filter = val; renderChatList(); },
    });
    refs.searchInput = searchField.input;

    const filters = h('div.wa-filters');
    refs.filters = filters;

    // Delegação única na lista: cliques NUNCA se perdem durante atualizações!
    const list = h('div.wa-chat-list');
    list.addEventListener('click', (e) => {
      const item = e.target.closest('.wa-chat-item[data-jid]');
      if (!item) return;
      const jid = item.getAttribute('data-jid');
      if (jid) selectChat(jid, { forceReload: false });
    });
    list.addEventListener('contextmenu', (e) => {
      const item = e.target.closest('.wa-chat-item[data-jid]');
      if (!item) return;
      e.preventDefault();
      const c = WA.chatMap.get(item.getAttribute('data-jid'));
      if (c) openChatContextMenu(e, c);
    });
    refs.chatList = list;

    side.append(hdr, h('div.wa-search-wrap', null, searchField), filters, list);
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
      ['unread', 'Não lidas', unreadCnt, false],
      ['groups', 'Grupos', 0, false],
      ['pinned', 'Fixadas', pinnedCnt, true],
      ['archived', 'Arquivadas', archCnt, false],
    ];
    for (const [id, label, cnt, isPin] of tabs) {
      if (id === 'archived' && cnt === 0 && WA.filterTab !== 'archived') continue;
      refs.filters.append(h('button.wa-fchip' + (WA.filterTab === id ? '.on' : ''), {
        onclick: () => { Sound.play('tick'); WA.filterTab = id; renderFilters(); renderChatList(); },
      }, isPin ? svgEl(WI.pinFill) : null, label, cnt > 0 ? h('span.cnt', null, String(cnt)) : null));
    }
  }

  function avatarUrlFor(jid, hint = '') {
    return hint || WA.avatars.get(jid) || WA.chatMap.get(jid)?.avatar || '';
  }

  function avatarNode(jid, name, size = '', hintUrl = '') {
    const av = h('div.wa-av' + (size ? '.' + size : ''), { 'data-av-jid': jid || '' });
    av.style.background = avColor(jid || name || '?');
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

  function buildOrUpdateChatItem(c) {
    let el = chatItemNodes.get(c.jid);
    if (!el) {
      const av = avatarNode(c.jid, c.name, '', c.avatar);
      const nameEl = h('span.wa-ci-name');
      const timeEl = h('span.wa-ci-time');
      const prevEl = h('span.wa-ci-prev');
      const iconsEl = h('span.wa-ci-icons');
      const unreadEl = h('span.wa-ci-unread');
      el = h('div.wa-chat-item', { 'data-jid': c.jid },
        av,
        h('div.wa-ci-meta', null,
          h('div.wa-ci-top', null, nameEl, timeEl),
          h('div.wa-ci-bot', null, prevEl, iconsEl, unreadEl),
        ),
      );
      el._r = { av, nameEl, timeEl, prevEl, iconsEl, unreadEl, lastUrl: avatarUrlFor(c.jid, c.avatar), sig: '' };
      chatItemNodes.set(c.jid, el);
    }

    const r = el._r;
    const tp = WA.typing.get(c.jid);
    const typingText = tp && tp.until > Date.now()
      ? (tp.state === 'recording' ? 'gravando áudio…' : 'digitando…')
      : '';
    const isOn = WA.activeJid === c.jid;
    const hasUnread = (c.unread || 0) > 0;
    const url = avatarUrlFor(c.jid, c.avatar);

    const sig = `${isOn}|${c.name}|${c.lastTs}|${c.lastPreview}|${c.lastFromMe}|${c.lastStatus}|${c.unread}|${c.muted}|${c.pinned}|${typingText}|${url}`;
    if (r.sig === sig) return el;
    r.sig = sig;

    el.classList.toggle('on', isOn);
    el.classList.toggle('unread', hasUnread);

    if (url !== r.lastUrl) {
      r.lastUrl = url;
      r.av.innerHTML = '';
      if (url) r.av.append(h('img', { src: url, alt: '', loading: 'lazy' }));
      else r.av.textContent = initials(c.name || c.jid);
    } else if (!url && !r.av.querySelector('img')) {
      r.av.textContent = initials(c.name || c.jid);
    }

    r.nameEl.textContent = c.name || c.jid;
    r.timeEl.textContent = fmtChatTime(c.lastTs);
    r.timeEl.classList.toggle('unread', hasUnread);

    r.prevEl.className = 'wa-ci-prev' + (typingText ? ' typing' : '');
    r.prevEl.innerHTML = '';
    if (typingText) {
      r.prevEl.textContent = typingText;
    } else {
      if (c.lastFromMe && c.lastPreview) {
        r.prevEl.append(h('span.pv-tick' + ((c.lastStatus || 0) >= 3 ? '.read' : ''), null, tickSvg(c.lastStatus || 1)));
      }
      r.prevEl.append(document.createTextNode(c.lastPreview || ''));
    }

    r.iconsEl.innerHTML = '';
    if (c.muted) r.iconsEl.append(svgEl(WI.muteFill));
    if (c.pinned) r.iconsEl.append(svgEl(WI.pinFill));

    if (hasUnread) {
      r.unreadEl.style.display = '';
      r.unreadEl.className = 'wa-ci-unread' + (c.muted ? ' muted' : '');
      r.unreadEl.textContent = c.unread > 99 ? '99+' : String(c.unread);
    } else {
      r.unreadEl.style.display = 'none';
    }
    return el;
  }

  function renderChatList() {
    if (!refs.chatList) return;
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

    const container = refs.chatList;
    if (!list.length) {
      container.innerHTML = '';
      container.append(h('div.wa-chat-empty', null,
        h('span.wa-hint', null, WA.chats.length ? 'Nenhuma conversa neste filtro' : 'Sincronizando conversas…'),
      ));
      return;
    }

    // Remove placeholder vazio se existir
    const emptyEl = container.querySelector('.wa-chat-empty');
    if (emptyEl) emptyEl.remove();

    const keep = new Set(list.map((c) => c.jid));
    // Remove itens que saíram do filtro
    for (const child of Array.from(container.children)) {
      const j = child.getAttribute('data-jid');
      if (!j || !keep.has(j)) child.remove();
    }
    // Reconcilia ordem in-place (preserva nós DOM existentes -> ZERO cliques perdidos!)
    let cursor = container.firstElementChild;
    for (const c of list) {
      const node = buildOrUpdateChatItem(c);
      if (node !== cursor) {
        container.insertBefore(node, cursor || null);
      } else {
        cursor = cursor.nextElementSibling;
      }
    }
  }

  /* ───────────────────────────── coluna direita: shell persistente (troca instantânea!) ───────────────────────────── */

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
    syncLayoutVars();

    const chat = WA.activeJid ? WA.chatMap.get(WA.activeJid) : null;
    if (!chat) {
      refs.chatPane.innerHTML = '';
      WA.renderedFeedJid = null;
      refs.feed = null;
      refs.chatShellMounted = false;
      const dockBtn = h('button.wa-ib' + (isDocked() ? '.active' : ''), { title: isDocked() ? 'Modo flutuante' : 'Encaixar ao lado', onclick: () => setDocked(!isDocked()) }, svgEl(WI.dock));
      refs.dockBtn = dockBtn;
      refs.chatPane.append(
        h('div.wa-chat-empty-hdr', null, dockBtn, h('button.wa-ib', { title: 'Fechar (Esc)', onclick: () => close() }, svgEl(WI.x))),
        h('div.wa-chat-empty', null,
          h('div.wa-empty-ico', null, svgEl(WI.wa)),
          h('strong', { style: 'font-size:17px' }, 'WhatsApp no Solas'),
          h('span.wa-hint', { style: 'max-width:320px' }, 'Selecione uma conversa à esquerda ou clique em + para iniciar um novo chat.'),
        ),
      );
      return;
    }

    // Se a casca do chat já está montada, apenas atualiza cabeçalho + banner + feed (ZERO rebuild do composer!)
    if (refs.chatShellMounted && refs.feed) {
      refreshChatHeader(chat);
      renderPinBanner();
      renderInSearchSlot();
      renderReplySlot();
      renderAttachSlot();
      renderComposerPopups();
      renderFullFeed();
      return;
    }

    refs.chatPane.innerHTML = '';
    refs.chatShellMounted = true;

    const voiceCallBtn = h('button.wa-ib', {
      title: 'Ligação de voz',
      onclick: () => { if (WA.activeJid) startOutgoingCall(WA.activeJid, false); },
    }, svgEl(WI.phone));
    const videoCallBtn = h('button.wa-ib', {
      title: 'Chamada de vídeo',
      onclick: () => { if (WA.activeJid) startOutgoingCall(WA.activeJid, true); },
    }, svgEl(WI.video));
    const searchBtn = h('button.wa-ib' + (WA.inChatSearch ? '.active' : ''), {
      title: 'Buscar nesta conversa (Ctrl+F)',
      onclick: () => toggleInChatSearch(),
    }, svgEl(WI.search));
    const starBtn = h('button.wa-ib' + (WA.sidePane === 'starred' && WA.starredScope === chat.jid ? '.active' : ''), {
      title: 'Mensagens favoritas desta conversa',
      onclick: () => openStarredPane(WA.activeJid),
    }, svgEl(WI.star));
    const infoBtn = h('button.wa-ib' + (WA.sidePane === 'info' ? '.active' : ''), {
      title: 'Dados da conversa',
      onclick: () => toggleInfoPane(),
    }, svgEl(WI.info));
    const dockBtn = h('button.wa-ib' + (isDocked() ? '.active' : ''), {
      title: isDocked() ? 'Modo flutuante' : 'Encaixar ao lado',
      onclick: () => setDocked(!isDocked()),
    }, svgEl(WI.dock));
    refs.searchBtn = searchBtn;
    refs.chatStarBtn = starBtn;
    refs.infoBtn = infoBtn;
    refs.dockBtn = dockBtn;

    const hdrAvSlot = h('div', { style: 'display:contents' });
    const hdrTitle = h('div.wa-ch-title');
    const hdrSub = h('div.wa-ch-sub');
    refs.hdrAvSlot = hdrAvSlot;
    refs.chatHdrTitle = hdrTitle;
    refs.chatHdrSub = hdrSub;

    const hdr = h('div.wa-chat-hdr', null,
      h('button.wa-ib.wa-back-btn', {
        title: 'Voltar para conversas',
        onclick: () => { saveCurrentScroll(); WA.activeJid = null; WA.sidePane = null; mountChatForActiveJid(); renderSidePaneSlot(); renderChatList(); },
      }, svgEl(WI.back)),
      h('div.wa-ch-click', { onclick: () => toggleInfoPane() },
        hdrAvSlot,
        h('div.wa-ch-info', null, hdrTitle, hdrSub),
      ),
      voiceCallBtn, videoCallBtn,
      h('span.wa-hdr-sep'),
      searchBtn, starBtn, infoBtn,
      h('span.wa-hdr-sep'),
      dockBtn,
      h('button.wa-ib', { title: 'Fechar (Esc)', onclick: () => close() }, svgEl(WI.x)),
    );

    const pinSlot = h('div');
    const inSearchSlot = h('div');
    refs.pinSlot = pinSlot;
    refs.inSearchSlot = inSearchSlot;

    const feedWrap = h('div.wa-feed-wrap');
    const feed = h('div.wa-feed');
    const jumpBtn = h('button.wa-jump-bottom', {
      title: 'Ir para o final',
      onclick: () => { WA.atBottom = true; feed.scrollTop = feed.scrollHeight; jumpBtn.classList.remove('show'); },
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

    refs.chatPane.append(hdr, pinSlot, inSearchSlot, feedWrap, replySlot, attachSlot, composerSlot);
    refreshChatHeader(chat);
    renderPinBanner();
    renderInSearchSlot();
    renderReplySlot();
    renderAttachSlot();
    renderComposerSlot();
    renderFullFeed();
  }

  function refreshChatHeader(chat) {
    if (!chat) return;
    if (refs.hdrAvSlot) {
      refs.hdrAvSlot.innerHTML = '';
      refs.hdrAvSlot.append(avatarNode(chat.jid, chat.name, 'sm', chat.avatar));
    }
    if (refs.chatHdrTitle) refs.chatHdrTitle.textContent = chat.name || chat.jid;
    if (refs.chatHdrSub) {
      const pr = fmtPresence(chat.jid, chat);
      refs.chatHdrSub.textContent = pr.text;
      refs.chatHdrSub.classList.toggle('live', pr.live);
    }
    refs.searchBtn?.classList.toggle('active', WA.inChatSearch);
    refs.infoBtn?.classList.toggle('active', WA.sidePane === 'info');
    refs.chatStarBtn?.classList.toggle('active', WA.sidePane === 'starred' && WA.starredScope === chat.jid);
  }

  function renderPinBanner() {
    if (!refs.pinSlot) return;
    refs.pinSlot.innerHTML = '';
    const chat = WA.activeJid ? WA.chatMap.get(WA.activeJid) : null;
    const pins = chat?.pinnedMessages || [];
    if (!pins.length) return;
    const idx = WA.pinCycleIdx % pins.length;
    const cur = pins[idx];

    const bars = pins.length > 1
      ? h('div.wa-pin-bars', null, pins.map((_, i) => h('span.wa-pin-bar-dot' + (i === idx ? '.on' : ''))))
      : null;

    const banner = h('div.wa-pin-banner', {
      title: pins.length > 1 ? 'Clique para ir à mensagem e alternar entre fixadas' : 'Ir para a mensagem fixada',
      onclick: () => {
        jumpToQuoted(cur.msgId);
        if (pins.length > 1) { WA.pinCycleIdx = (idx + 1) % pins.length; renderPinBanner(); }
      },
    },
      bars,
      h('span.wa-pin-ico', null, svgEl(WI.pinFill)),
      h('div.wa-pin-body', null,
        h('div.wa-pin-lbl', null,
          'Mensagem fixada',
          pins.length > 1 ? h('span', { style: 'opacity:.75;font-weight:500' }, `${idx + 1}/${pins.length}`) : null,
          cur.senderName ? h('span', { style: 'color:var(--wa-text3);font-weight:400' }, `· ${cur.senderName}`) : null,
        ),
        h('div.wa-pin-txt', null, cur.text || 'Mensagem fixada'),
      ),
      h('button.wa-ib.sm', {
        title: 'Desafixar mensagem',
        onclick: (e) => {
          e.stopPropagation();
          waSend('pinMessage', { jid: chat.jid, msgId: cur.msgId, sender: '', fromMe: false, pinned: false, durationSecs: 0 });
        },
      }, svgEl(WI.x)),
    );
    refs.pinSlot.append(banner);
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
    const f = UI.field({
      placeholder: 'Buscar mensagens nesta conversa…',
      value: WA.inChatQuery,
      icon: WI.search,
      onInput: (val) => { WA.inChatQuery = val; renderFullFeed(); },
    });
    const cnt = h('span.wa-cnt', null, '');
    refs.inSearchInput = f.input;
    refs.inSearchCount = cnt;
    refs.inSearchSlot.append(h('div.wa-insearch', null, f, cnt,
      h('button.wa-ib.sm', { onclick: () => toggleInChatSearch() }, svgEl(WI.x)),
    ));
  }

  function renderReplySlot() {
    if (!refs.replySlot) return;
    refs.replySlot.innerHTML = '';
    if (WA.editingMsg) {
      refs.replySlot.append(h('div.wa-reply-bar.edit', null,
        h('strong', null, 'Editando mensagem'),
        h('span.grow', null, WA.editingMsg.text),
        h('button.wa-ib.sm', { onclick: () => { WA.editingMsg = null; renderReplySlot(); if (refs.ta) { refs.ta.value = ''; syncComposerBtn(); } } }, svgEl(WI.x)),
      ));
    } else if (WA.replyTo) {
      refs.replySlot.append(h('div.wa-reply-bar', null,
        h('strong', null, WA.replyTo.senderName || 'Mensagem'),
        h('span.grow', null, WA.replyTo.text || 'Mídia'),
        h('button.wa-ib.sm', { onclick: () => { WA.replyTo = null; renderReplySlot(); } }, svgEl(WI.x)),
      ));
    }
    pinBottomIfNeeded();
  }

  function renderAttachSlot() {
    if (!refs.attachSlot) return;
    refs.attachSlot.innerHTML = '';
    if (!WA.pendingAttach) return;
    const pa = WA.pendingAttach;
    const canViewOnce = pa.kind === 'image' || pa.kind === 'video' || pa.kind === 'audio';
    refs.attachSlot.append(h('div.wa-attach-bar', null,
      pa.previewUrl ? h('img.wa-attach-thumb', { src: pa.previewUrl }) : h('div.wa-attach-thumb', { style: 'display:flex;align-items:center;justify-content:center' }, svgEl(WI.file)),
      h('div.wa-attach-info', null,
        h('div.wa-attach-name', null, pa.filename),
        h('div.wa-attach-sub', null, `${pa.kind.toUpperCase()} · ${fmtBytes(pa.size)} · legenda opcional`),
      ),
      canViewOnce ? h('button.wa-vo-toggle' + (pa.viewOnce ? '.on' : ''), {
        title: 'Enviar como visualização única',
        onclick: () => { Sound.play('toggle'); pa.viewOnce = !pa.viewOnce; renderAttachSlot(); },
      }, svgEl(WI.viewOnce), h('span', null, pa.viewOnce ? 'Única ativa' : 'Única')) : null,
      h('button.wa-ib.sm', { title: 'Remover anexo', onclick: () => { WA.pendingAttach = null; renderAttachSlot(); syncComposerBtn(); } }, svgEl(WI.x)),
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
    refs.composerEl = comp;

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

    const fileInputDoc = h('input', { type: 'file', hidden: true, onchange: (e) => { const f = e.target.files?.[0]; if (f) stageAttachedFile(f, 'document'); e.target.value = ''; } });
    const fileInputMedia = h('input', { type: 'file', accept: 'image/*,video/*', hidden: true, onchange: (e) => { const f = e.target.files?.[0]; if (f) stageAttachedFile(f); e.target.value = ''; } });
    const fileInputAudio = h('input', { type: 'file', accept: 'audio/*', hidden: true, onchange: (e) => { const f = e.target.files?.[0]; if (f) stageAttachedFile(f, 'audio'); e.target.value = ''; } });
    const fileInputSticker = h('input', { type: 'file', accept: 'image/*', hidden: true, onchange: (e) => { const f = e.target.files?.[0]; if (f) openStickerMakerModal(f); e.target.value = ''; } });
    refs.fileInputs = { doc: fileInputDoc, media: fileInputMedia, audio: fileInputAudio, sticker: fileInputSticker };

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
      ta.style.height = Math.min(124, Math.max(34, ta.scrollHeight)) + 'px';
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

    const clipBtn = h('button.wa-ib' + (WA.clipOpen ? '.active' : ''), {
      title: 'Anexar (Documento, Fotos, Câmera, Enquete, Pix, Evento, Figurinha)',
      onclick: (e) => {
        e.stopPropagation();
        Sound.play('click');
        WA.clipOpen = !WA.clipOpen;
        if (WA.clipOpen) WA.pickerOpen = false;
        renderComposerPopups();
      },
    }, svgEl(WI.clip));

    const emojiBtn = h('button.wa-ib' + (WA.pickerOpen ? '.active' : ''), {
      title: 'Emojis e figurinhas',
      onclick: (e) => {
        e.stopPropagation();
        Sound.play('click');
        WA.pickerOpen = WA.pickerOpen ? false : 'emoji';
        if (WA.pickerOpen) { WA.clipOpen = false; waSend('getStickers'); }
        renderComposerPopups();
      },
    }, svgEl(WI.emoji));

    refs.clipBtn = clipBtn;
    refs.emojiBtn = emojiBtn;

    const popupSlot = h('div', { style: 'display:contents' });
    refs.popupSlot = popupSlot;

    const pill = h('div.wa-comp-pill', null, clipBtn, emojiBtn, ta);
    comp.append(fileInputDoc, fileInputMedia, fileInputAudio, fileInputSticker, popupSlot, pill, actionBtn);
    refs.composerSlot.append(comp);
    renderComposerPopups();
  }

  function renderComposerPopups() {
    if (!refs.popupSlot) return;
    refs.popupSlot.innerHTML = '';
    refs.clipBtn?.classList.toggle('active', WA.clipOpen);
    refs.emojiBtn?.classList.toggle('active', !!WA.pickerOpen);

    if (WA.clipOpen) {
      const items = [
        { label: 'Documento', icon: WI.file, color: '#7f66ff', run: () => refs.fileInputs?.doc.click() },
        { label: 'Fotos e vídeos', icon: WI.image, color: '#007bfc', run: () => refs.fileInputs?.media.click() },
        { label: 'Câmera', icon: WI.camera, color: '#ff2e74', run: () => openCameraModal() },
        { label: 'Áudio', icon: WI.headphones, color: '#fa6533', run: () => refs.fileInputs?.audio.click() },
        { label: 'Contato', icon: WI.user, color: '#009de2', run: () => openSendContactModal() },
        { label: 'Enquete', icon: WI.poll, color: '#ffbc38', run: () => openPollModal() },
        { label: 'Pix', icon: WI.pix, color: '#32bcad', run: () => openPixModal() },
        { label: 'Evento', icon: WI.calendar, color: '#ff2e74', run: () => openEventModal() },
        { label: 'Nova figurinha', icon: WI.sticker, color: '#00a884', run: () => refs.fileInputs?.sticker.click() },
      ];
      const menu = h('div.wa-clip-menu');
      for (const it of items) {
        menu.append(h('button.wa-clip-item', {
          onclick: () => { Sound.play('click'); WA.clipOpen = false; renderComposerPopups(); it.run(); },
        }, h('span.wa-clip-ico', { style: `--ci:${it.color}` }, svgEl(it.icon)), h('span', null, it.label)));
      }
      refs.clipPop = menu;
      refs.pickerPop = null;
      refs.popupSlot.append(menu);
      return;
    }

    refs.clipPop = null;
    if (!WA.pickerOpen) { refs.pickerPop = null; return; }

    const pop = h('div.wa-picker-pop');
    const seg = UI.seg([['emoji', 'Emojis'], ['sticker', 'Figurinhas']], WA.pickerOpen, (v) => {
      WA.pickerOpen = v;
      if (v === 'sticker') waSend('getStickers');
      renderComposerPopups();
    }, { size: 'sm' });

    const top = h('div.wa-pk-top', null, seg);
    const body = h('div.wa-pk-body');

    if (WA.pickerOpen === 'emoji') {
      const sf = UI.field({
        placeholder: 'Pesquisar emoji…',
        value: WA.emojiQuery,
        icon: WI.search,
        onInput: (val) => { WA.emojiQuery = val; paintEmojis(); },
      });
      top.append(sf);

      const paintEmojis = () => {
        body.innerHTML = '';
        const q = WA.emojiQuery.trim().toLowerCase();
        const insertEmoji = (em) => {
          pushRecentEmoji(em);
          Sound.play('tick');
          if (!refs.ta) return;
          const pos = refs.ta.selectionStart ?? refs.ta.value.length;
          refs.ta.value = refs.ta.value.slice(0, pos) + em + refs.ta.value.slice(pos);
          refs.ta.focus();
          refs.ta.selectionStart = refs.ta.selectionEnd = pos + em.length;
          syncComposerBtn();
        };
        if (!q && WA.recentEmojis.length) {
          body.append(h('div.wa-emoji-cat', { 'data-ecat': 'recent' }, 'Recentes'));
          const g = h('div.wa-emoji-grid');
          for (const em of WA.recentEmojis) g.append(h('button', { onclick: () => insertEmoji(em) }, em));
          body.append(g);
        }
        let totalHits = 0;
        for (const cat of EMOJI_DATA) {
          const matched = q ? cat.items.filter(([e, kw]) => kw.includes(q) || e === q) : cat.items;
          if (!matched.length) continue;
          totalHits += matched.length;
          body.append(h('div.wa-emoji-cat', { 'data-ecat': cat.id }, cat.label));
          const g = h('div.wa-emoji-grid');
          for (const [em] of matched) g.append(h('button', { onclick: () => insertEmoji(em) }, em));
          body.append(g);
        }
        if (!totalHits) body.append(h('div.wa-chat-empty', null, h('span.wa-hint', null, 'Nenhum emoji encontrado')));
      };
      paintEmojis();

      const rail = h('div.wa-pk-rail', null,
        h('button', { title: 'Recentes', onclick: () => body.querySelector('[data-ecat="recent"]')?.scrollIntoView({ behavior: 'smooth', block: 'start' }) }, '🕒'),
        ...EMOJI_DATA.map((c) => h('button', {
          title: c.label,
          onclick: () => body.querySelector(`[data-ecat="${c.id}"]`)?.scrollIntoView({ behavior: 'smooth', block: 'start' }),
        }, c.icon)),
      );
      pop.append(top, body, rail);
      setTimeout(() => sf.input.focus(), 20);
    } else {
      const favs = WA.stickers.filter((s) => s.favorite);
      const recs = WA.stickers.filter((s) => !s.favorite);
      const buildGrid = (title, list) => {
        if (!list.length) return;
        body.append(h('div.wa-emoji-cat', null, title));
        const g = h('div.wa-stk-grid');
        for (const s of list) {
          const url = s.dataUrl || WA.stickerUrls.get(s.hash);
          const cell = h('div.wa-stk-cell', {
            title: 'Clique para enviar figurinha',
            onclick: () => {
              if (!WA.activeJid) return;
              Sound.play('click');
              waSend('sendSticker', { jid: WA.activeJid, hash: s.hash });
              WA.pickerOpen = false;
              renderComposerPopups();
            },
          });
          if (url) {
            cell.append(h('img', { src: url, alt: 'Figurinha' }));
          } else {
            cell.append(h('div.wa-spin.sm'));
            if (s.canDownload) waSend('downloadSticker', { hash: s.hash });
          }
          g.append(cell);
        }
        body.append(g);
      };
      buildGrid(`Favoritas (${favs.length})`, favs);
      buildGrid(`Recentes (${recs.length})`, recs);
      if (!favs.length && !recs.length) {
        body.append(h('div.wa-chat-empty', null,
          h('span.wa-hint', null, 'Suas figurinhas favoritas e recebidas aparecerão aqui.'),
        ));
      }
      const foot = h('div.wa-stk-foot', null,
        h('span.wa-hint', null, 'WebP 512×512'),
        UI.button('Nova figurinha', { variant: 'primary', size: 'sm', icon: WI.plus, onClick: () => { WA.pickerOpen = false; renderComposerPopups(); refs.fileInputs?.sticker.click(); } }),
      );
      pop.append(top, body, foot);
    }

    refs.pickerPop = pop;
    refs.popupSlot.append(pop);
  }

  /* ───────────────────────────── painel lateral: Info OU Favoritas (Global / Conversa) ───────────────────────────── */

  function toggleInfoPane() {
    if (!WA.activeJid) return;
    WA.sidePane = WA.sidePane === 'info' ? null : 'info';
    if (WA.sidePane === 'info') waSend('getChatInfo', { jid: WA.activeJid });
    refreshChatHeader(WA.chatMap.get(WA.activeJid));
    refs.globalStarBtn?.classList.remove('active');
    renderSidePaneSlot();
  }

  function openStarredPane(scopeJid = '') {
    if (WA.sidePane === 'starred' && WA.starredScope === scopeJid) {
      WA.sidePane = null;
    } else {
      WA.sidePane = 'starred';
      WA.starredScope = scopeJid || '';
      waSend('getStarred', { jid: WA.starredScope });
    }
    refs.globalStarBtn?.classList.toggle('active', WA.sidePane === 'starred' && !WA.starredScope);
    if (WA.activeJid) refreshChatHeader(WA.chatMap.get(WA.activeJid));
    renderSidePaneSlot();
  }

  function renderSidePaneSlot() {
    if (!refs.infoSlot) return;
    refs.infoSlot.innerHTML = '';
    if (!WA.sidePane) return;

    if (WA.sidePane === 'starred') {
      const scopeChat = WA.starredScope ? WA.chatMap.get(WA.starredScope) : null;
      const pane = h('aside.wa-info-pane', null,
        h('div.wa-info-hdr', null,
          svgEl(WI.starSolid),
          h('span', null, scopeChat ? 'Favoritas da conversa' : 'Mensagens favoritas'),
          h('div.grow'),
          h('button.wa-ib.sm', { onclick: () => { WA.sidePane = null; renderSidePaneSlot(); refs.globalStarBtn?.classList.remove('active'); if (WA.activeJid) refreshChatHeader(WA.chatMap.get(WA.activeJid)); } }, svgEl(WI.x)),
        ),
      );
      const sec = h('div.wa-info-sec', { style: 'border-bottom:none' });
      if (!WA.starredList.length) {
        sec.append(h('div.wa-chat-empty', null,
          h('span.wa-hint', null, 'Nenhuma mensagem favoritada encontrada aqui. Clique com o botão direito em uma mensagem para favoritar.'),
        ));
      } else {
        for (const sm of WA.starredList) {
          sec.append(h('div.wa-star-card', {
            onclick: () => {
              if (sm.chat && sm.chat !== WA.activeJid) {
                selectChat(sm.chat, { jumpMsgId: sm.id });
              } else {
                jumpToQuoted(sm.id);
              }
            },
          },
            h('div.wa-star-top', null,
              h('span.wa-star-ico', null, svgEl(WI.starSolid)),
              h('span.grow', null, !WA.starredScope && sm.chatName ? `${sm.senderName} · ${sm.chatName}` : (sm.senderName || 'Mensagem')),
              h('span', { style: 'font-weight:400;color:var(--wa-text3)' }, fmtChatTime(sm.ts)),
            ),
            h('div.wa-star-txt', null, sm.text || (sm.media ? `[${sm.kind}]` : 'Mensagem')),
          ));
        }
      }
      pane.append(sec);
      refs.infoSlot.append(pane);
      return;
    }

    if (!WA.activeJid) return;
    const chat = WA.chatMap.get(WA.activeJid);
    if (!chat) return;
    const info = WA.chatInfo.get(chat.jid);
    const msgs = WA.messages.get(chat.jid) || [];
    const mediaMsgs = msgs.filter((m) => m.media && !m.media.viewOnce && (m.kind === 'image' || m.kind === 'video' || m.kind === 'document')).slice(-18).reverse();
    const starredMsgs = msgs.filter((m) => m.starred && !m.deleted).slice(-20).reverse();

    const pane = h('aside.wa-info-pane', null,
      h('div.wa-info-hdr', null,
        h('span', null, chat.isGroup ? 'Dados do grupo' : 'Dados do contato'),
        h('div.grow'),
        h('button.wa-ib.sm', { onclick: () => toggleInfoPane() }, svgEl(WI.x)),
      ),
      h('div.wa-info-hero', null,
        avatarNode(chat.jid, chat.name, 'lg', chat.avatar),
        h('div.wa-info-name', null, chat.name || chat.jid),
        h('div.wa-info-sub', null, chat.isGroup ? `${info?.participants?.length || chat.participantCount || 0} participantes` : (chat.jid.endsWith('@s.whatsapp.net') ? '+' + chat.jid.split('@')[0] : '')),
        h('div.wa-info-acts', null,
          UI.button(chat.pinned ? 'Desafixar' : 'Fixar', { size: 'sm', onClick: () => waSend('pinChat', { jid: chat.jid, pinned: !chat.pinned }) }),
          UI.button(chat.muted ? 'Ativar som' : 'Silenciar', { size: 'sm', onClick: () => waSend('muteChat', { jid: chat.jid, muted: !chat.muted }) }),
          UI.button(chat.archived ? 'Desarquivar' : 'Arquivar', { size: 'sm', onClick: () => waSend('archiveChat', { jid: chat.jid, archived: !chat.archived }) }),
        ),
      ),
    );

    const desc = info?.description || chat.description;
    if (desc) pane.append(h('div.wa-info-sec', null, h('h5', null, 'Descrição'), h('div.wa-info-desc', null, desc)));

    if ((chat.pinnedMessages || []).length) {
      const pSec = h('div.wa-info-sec', null, h('h5', null, `Fixadas (${chat.pinnedMessages.length})`));
      for (const pm of chat.pinnedMessages) {
        pSec.append(h('div.wa-star-card', { onclick: () => jumpToQuoted(pm.msgId) },
          h('div.wa-star-top', null, h('span', { style: 'color:var(--wa-green);display:inline-flex' }, svgEl(WI.pinFill)), h('span.grow', null, pm.senderName || 'Fixada')),
          h('div.wa-star-txt', null, pm.text),
        ));
      }
      pane.append(pSec);
    }

    const sSec = h('div.wa-info-sec', null,
      h('h5', null, `Favoritas (${starredMsgs.length})`, starredMsgs.length ? h('button.wa-btn.sm', { onclick: () => openStarredPane(chat.jid) }, 'Ver todas') : null),
    );
    if (starredMsgs.length) {
      for (const sm of starredMsgs.slice(0, 6)) {
        sSec.append(h('div.wa-star-card', { onclick: () => jumpToQuoted(sm.id) },
          h('div.wa-star-top', null, h('span.wa-star-ico', null, svgEl(WI.starSolid)), h('span.grow', null, sm.senderName || 'Mensagem'), h('span', { style: 'font-weight:400;color:var(--wa-text3)' }, fmtChatTime(sm.ts))),
          h('div.wa-star-txt', null, sm.text || sm.kind),
        ));
      }
    } else {
      sSec.append(h('span.wa-hint', null, 'Nenhuma mensagem favoritada nesta conversa.'));
    }
    pane.append(sSec);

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

    if (chat.isGroup && info?.participants?.length) {
      const pSec = h('div.wa-info-sec', null, h('h5', null, `Participantes (${info.participants.length})`));
      for (const p of info.participants.slice(0, 100)) {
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
          parent.append(h('span.wa-mention' + (info?.isMe ? '.me' : ''), {
            onclick: (e) => {
              if (info?.jid && info.jid.endsWith('@s.whatsapp.net') && !info.isMe) {
                e.stopPropagation();
                waSend('startChat', { phone: info.jid.split('@')[0] });
              }
            },
          }, label));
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
    WA.feedDirty.delete(WA.activeJid);
    refs.feed.innerHTML = '';

    const chat = WA.chatMap.get(WA.activeJid);
    const allMsgs = WA.messages.get(WA.activeJid) || [];
    const q = WA.inChatSearch ? WA.inChatQuery.trim() : '';
    const msgs = q ? allMsgs.filter((m) => (m.text || '').toLowerCase().includes(q.toLowerCase())) : allMsgs;
    if (refs.inSearchCount) refs.inSearchCount.textContent = q ? `${msgs.length} resultado(s)` : '';

    if (!msgs.length) {
      refs.feed.append(h('div.wa-chat-empty', null,
        h('span.wa-hint', null, q ? 'Nenhuma mensagem encontrada para essa busca.' : 'Carregando mensagens…'),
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

    // Auto-download silencioso das últimas 8 imagens/figurinhas (nunca visualizações únicas!)
    if (!q) {
      let autoCount = 0;
      for (let i = msgs.length - 1; i >= 0 && autoCount < 8; i--) {
        const m = msgs[i];
        if (!m.media || m.media.viewOnce || !m.media.canDownload || WA.mediaUrls.has(m.id) || WA.mediaLoading.has(m.id) || WA.mediaFailed.has(m.id)) continue;
        if (m.kind === 'sticker' || (m.kind === 'image' && (!m.media.size || m.media.size < 2_500_000))) {
          autoCount++;
          WA.mediaLoading.add(m.id);
          waSend('downloadMedia', { jid: m.chat, msgId: m.id, save: false, silent: true });
        }
      }
    }
  }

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
    oldEl.replaceWith(buildMsgLine(m, WA.chatMap.get(jid), isHead, q));

    if (wasBottom) { WA.atBottom = true; f.scrollTop = f.scrollHeight; }
    else if (isAboveViewport) f.scrollTop = prevTop + (f.scrollHeight - prevHeight);
    else f.scrollTop = prevTop;
  }

  function appendSingleMessage(m) {
    if (!refs.feed || WA.activeJid !== m.chat) return;
    if (WA.inChatSearch && WA.inChatQuery.trim()) { renderFullFeed(); return; }
    if (refs.feed.querySelector(`.wa-msg-line[data-mid="${CSS.escape(m.id)}"]`)) {
      patchSingleMessage(m.chat, m.id);
      return;
    }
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
    if (shouldStick) { WA.atBottom = true; refs.feed.scrollTop = refs.feed.scrollHeight; }
  }

  function jumpToQuoted(msgId) {
    if (!refs.feed) return;
    const el = refs.feed.querySelector(`.wa-msg-line[data-mid="${CSS.escape(msgId)}"] .wa-msg-row`);
    if (!el) { toast('Mensagem fora do histórico carregado'); return; }
    el.scrollIntoView({ behavior: 'smooth', block: 'center' });
    el.classList.add('flash');
    setTimeout(() => el.classList.remove('flash'), 1500);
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
      const tip = m.status >= 3 ? 'Lida · clique para ver detalhes' : (m.status === 2 ? 'Entregue · clique para ver detalhes' : 'Enviada · clique para ver detalhes');
      frag.append(h('span.wa-ticks' + (m.status >= 3 ? '.read' : ''), {
        title: tip,
        onclick: (e) => { e.stopPropagation(); openMessageInfoModal(m); },
      }, tickSvg(m.status)));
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
    const isViewOnce = !!(m.media && m.media.viewOnce);
    const isMediaOnly = !m.deleted && !isViewOnce && !m.text && (m.kind === 'image' || m.kind === 'video') && !m.quote && !(isGroup && !m.fromMe && isHead);
    const isAudio = m.kind === 'audio' && !m.deleted && !!m.media && !isViewOnce;
    const isRichCard = !m.deleted && (m.kind === 'poll' || m.kind === 'event' || m.kind === 'contact' || m.kind === 'pix' || isViewOnce);

    const bubble = h('div.wa-bubble' + (m.deleted ? '.deleted' : '') + (isMediaOnly ? '.media-only' : '') + (isSticker ? '.sticker-bubble' : ''));

    if (!m.deleted) {
      bubble.addEventListener('dblclick', (e) => {
        if (e.target.closest('a, button, input, video, audio, .wa-wave, .wa-media-img, .wa-doc-card, .wa-ticks, .wa-poll-opt, .wa-ev-rsvp')) return;
        window.getSelection()?.removeAllRanges();
        startReply(m);
      });
      bubble.addEventListener('contextmenu', (e) => {
        const sel = window.getSelection()?.toString();
        if (sel && sel.trim().length > 0) return;
        e.preventDefault();
        openMessageMenuAt(e.clientX, e.clientY, m, false);
      });
    }

    // SEMPRE exibir o nome de quem mandou no grupo (inclusive em respostas!), com alta legibilidade!
    if (!m.fromMe && isGroup && (isHead || m.quote) && !isSticker) {
      const displaySender = m.senderName || (m.sender ? '+' + m.sender.split('@')[0] : 'Participante');
      const sn = h('div.wa-sender', {
        'data-sender': m.sender,
        onclick: (e) => {
          if (m.sender && m.sender.endsWith('@s.whatsapp.net')) {
            e.stopPropagation();
            waSend('startChat', { phone: m.sender.split('@')[0] });
          }
        },
      }, displaySender);
      sn.style.color = senderColor(m.sender || displaySender);
      bubble.append(sn);
    }

    if (m.forwarded && !m.deleted) {
      bubble.append(h('div.wa-fwd-tag', null, svgEl(WI.forward), h('span', null, 'Encaminhada')));
    }

    if (m.deleted) {
      bubble.append(h('div.wa-body-txt', null,
        h('div.wa-text.wa-del-txt', null, svgEl(WI.ban), h('span', null, 'Mensagem apagada')),
        h('span.wa-meta-spacer'),
        h('span.wa-meta', null, buildMetaContent(m)),
      ));
    } else if (isViewOnce) {
      if (m.quote?.text) bubble.append(buildQuoteNode(m.quote));
      bubble.append(buildViewOnceNode(m));
      bubble.append(h('div.wa-meta.static', null, buildMetaContent(m)));
    } else if (isAudio) {
      if (m.quote?.text) bubble.append(buildQuoteNode(m.quote));
      bubble.append(buildPttPlayer(m, chat));
    } else if (isRichCard) {
      if (m.quote?.text) bubble.append(buildQuoteNode(m.quote));
      if (m.kind === 'poll' && m.poll) bubble.append(buildPollCard(m));
      else if (m.kind === 'event' && m.event) bubble.append(buildEventCard(m));
      else if (m.kind === 'contact' && m.contact) bubble.append(buildContactCard(m));
      else if (m.kind === 'pix' && m.pix) bubble.append(buildPixCard(m));
      bubble.append(h('div.wa-meta.static', null, buildMetaContent(m)));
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
      bubble.append(h('div.wa-bubble-tools', null,
        h('button.wa-bt', { title: 'Reagir', onclick: (e) => { e.stopPropagation(); const r = e.currentTarget.getBoundingClientRect(); openMessageMenuAt(r.left, r.bottom + 4, m, true); } }, svgEl(WI.react)),
        h('button.wa-bt', { title: 'Opções da mensagem', onclick: (e) => { e.stopPropagation(); const r = e.currentTarget.getBoundingClientRect(); openMessageMenuAt(r.left, r.bottom + 4, m, false); } }, svgEl(WI.chev)),
      ));
    }

    if (hasRx) {
      const counts = new Map();
      const mineSet = new Set();
      for (const r of m.reactions) {
        if (!r.emoji) continue;
        counts.set(r.emoji, (counts.get(r.emoji) || 0) + 1);
        if (r.isMe) mineSet.add(r.emoji);
      }
      const rxRow = h('div.wa-rx-row');
      for (const [emoji, count] of counts) {
        const isMine = mineSet.has(emoji);
        rxRow.append(h('button.wa-rx-pill' + (isMine ? '.mine' : ''), {
          title: 'Ver quem reagiu',
          onclick: (e) => { e.stopPropagation(); Sound.play('click'); openReactionsModal(m, emoji); },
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
      au.style.color = senderColor(q.sender || q.senderName);
      qEl.append(au);
    }
    qEl.append(h('div.wa-quote-txt', null, q.text));
    return qEl;
  }

  /* ───────── Cards Ricos: Visualização Única, Enquete, Evento, Contato, Pix ───────── */

  function buildViewOnceNode(m) {
    const md = m.media;
    const loading = WA.mediaLoading.has(m.id);
    const kindName = md.kind === 'video' ? 'Vídeo' : (md.kind === 'audio' ? 'Áudio' : 'Foto');
    const card = h('div.wa-vo-card' + (md.viewOnceOpened ? '.opened' : ''), {
      onclick: () => {
        const loaded = WA.mediaUrls.get(m.id);
        if (loaded) {
          openViewOnceViewer(m, loaded);
        } else {
          WA.pendingViewOnceId = m.id;
          requestMedia(m, false, false);
        }
      },
    },
      h('div.wa-vo-ico', null, loading ? h('div.wa-spin.sm') : svgEl(WI.viewOnce)),
      h('div.wa-vo-info', null,
        h('div.wa-vo-title', null, `${kindName} · Visualização única`),
        h('div.wa-vo-sub', null, loading ? 'Baixando mídia protegida…' : (md.viewOnceOpened ? 'Aberta · clique para rever no cache' : 'Clique para visualizar')),
      ),
    );
    return card;
  }

  function openViewOnceViewer(m, dataUrl) {
    waSend('markViewOnceOpened', { jid: m.chat, msgId: m.id });
    if (m.media?.kind === 'audio') {
      const aud = new Audio(dataUrl);
      if (activeAudio) activeAudio.pause();
      activeAudio = aud;
      aud.play().catch(() => toast('Não foi possível reproduzir o áudio'));
      toast('Reproduzindo áudio de visualização única…');
      return;
    }
    openLightbox(dataUrl, m.media?.filename || 'visualizacao_unica', { isVideo: m.media?.kind === 'video', viewOnce: true });
  }

  function buildPollCard(m) {
    const p = m.poll;
    const total = Math.max(1, p.totalVoters || 0);
    const single = p.selectableCount === 1;
    const card = h('div.wa-poll-card', null,
      h('div.wa-poll-q', null, p.name),
      h('div.wa-poll-sub', null, single ? 'Selecione uma opção' : 'Selecione uma ou mais opções'),
    );
    for (const opt of p.options || []) {
      const pct = p.totalVoters > 0 ? Math.round((opt.count / total) * 100) : 0;
      const optEl = h('div.wa-poll-opt' + (opt.voted ? '.voted' : ''), {
        onclick: () => {
          if (!p.canVote) { toast('Enquete antiga sem chave de voto disponível'); return; }
          const curMine = (p.options || []).filter((o) => o.voted).map((o) => o.name);
          let next;
          if (opt.voted) next = curMine.filter((x) => x !== opt.name);
          else next = single ? [opt.name] : [...curMine, opt.name];
          Sound.play('click');
          waSend('votePoll', { jid: m.chat, msgId: m.id, options: next });
        },
      },
        h('span.wa-poll-fill', { style: `width:${pct}%` }),
        h('span.wa-poll-chk', null, opt.voted ? svgEl(WI.check) : null),
        h('span.wa-poll-name', null, opt.name),
        h('span.wa-poll-cnt', null, String(opt.count || 0)),
      );
      card.append(optEl);
    }
    if (p.totalVoters > 0) {
      card.append(h('div.wa-poll-sub', { style: 'margin-top:0' }, `${p.totalVoters} ${p.totalVoters === 1 ? 'voto' : 'votos'}`));
    }
    return card;
  }

  function buildEventCard(m) {
    const ev = m.event;
    const dt = ev.startTime ? new Date(ev.startTime * 1000) : null;
    const mon = dt ? dt.toLocaleDateString('pt-BR', { month: 'short' }).replace('.', '') : 'EV';
    const day = dt ? String(dt.getDate()) : '•';
    const when = dt ? fmtFullDateTime(ev.startTime) : 'Sem data definida';

    const card = h('div.wa-ev-card', null,
      h('div.wa-ev-top', null,
        h('div.wa-ev-cal', null, h('div.wa-ev-mon', null, mon), h('div.wa-ev-day', null, day)),
        h('div', { style: 'flex:1;min-width:0' },
          h('div.wa-ev-title', null, ev.name),
          h('div.wa-ev-when', null, when),
        ),
      ),
      ev.description ? h('div.wa-ev-desc', null, ev.description) : null,
      ev.location ? h('div.wa-ev-loc', null, svgEl(WI.mapPin), h('span', null, ev.location)) : null,
      ev.joinLink ? h('a', { href: ev.joinLink, style: 'font-size:12px;color:var(--wa-blue)', onclick: (e) => { e.preventDefault(); newTab(ev.joinLink); } }, ev.joinLink) : null,
    );

    const rsvpRow = h('div.wa-ev-rsvp');
    const btns = [
      ['going', `Vou${ev.going?.length ? ` (${ev.going.length})` : ''}`],
      ['maybe', `Talvez${ev.maybe?.length ? ` (${ev.maybe.length})` : ''}`],
      ['not_going', `Não vou${ev.notGoing?.length ? ` (${ev.notGoing.length})` : ''}`],
    ];
    for (const [val, label] of btns) {
      rsvpRow.append(h('button' + (ev.myRsvp === val ? '.on' : ''), {
        onclick: () => {
          if (!ev.canRespond) { toast('Evento sem chave para resposta'); return; }
          Sound.play('click');
          waSend('respondEvent', { jid: m.chat, msgId: m.id, response: val });
        },
      }, label));
    }
    card.append(rsvpRow);
    return card;
  }

  function buildContactCard(m) {
    const c = m.contact;
    const digits = (c.phone || '').replace(/\D/g, '');
    return h('div.wa-ct-card', null,
      h('div.wa-ct-top', null,
        avatarNode(digits ? digits + '@s.whatsapp.net' : c.displayName, c.displayName, 'sm'),
        h('div', { style: 'min-width:0;flex:1' },
          h('div.wa-ct-name', null, c.displayName),
          c.phone ? h('div.wa-ct-phone', null, c.phone) : null,
        ),
      ),
      digits.length >= 8 ? h('button.wa-ct-btn', {
        onclick: () => { Sound.play('click'); waSend('startChat', { phone: digits }); },
      }, 'Conversar') : null,
    );
  }

  function buildPixCard(m) {
    const p = m.pix;
    return h('div.wa-pix-card', null,
      h('div.wa-pix-head', null, svgEl(WI.pix), h('span', null, 'Pix' + (p.keyType ? ` · ${p.keyType}` : ''))),
      p.amount ? h('div.wa-pix-amt', null, p.amount) : null,
      p.merchantName ? h('div.wa-pix-row', null, h('strong', null, p.merchantName)) : null,
      h('div.wa-pix-row', null, p.key),
      h('button.wa-pix-copy', {
        onclick: () => { Sound.play('click'); navigator.clipboard?.writeText(p.key); toast('Chave Pix copiada!'); },
      }, svgEl(WI.copy), h('span', null, 'Copiar chave Pix')),
    );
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
      out.push(Math.round(Math.min(96, Math.max(14, 18 + Math.abs(seed % 70) * (0.45 + 0.55 * env)))));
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
      else if (state === 'pause') playBtn.append(svgEl(WI.pause));
      else playBtn.append(svgEl(WI.play));
    };
    setPlayIcon(loading ? 'loading' : 'play');

    const waveEl = h('div.wa-wave');
    const barEls = [];
    for (const v of bars) {
      const b = h('span.wa-wbar');
      b.style.height = Math.max(4, Math.round((v / 100) * 24)) + 'px';
      waveEl.append(b); barEls.push(b);
    }
    const dotEl = h('span.wa-wdot');
    dotEl.style.left = '0%';
    waveEl.append(dotEl);

    const timeEl = h('span', null, fmtDur(md.duration));
    const foot = h('div.wa-ptt-foot', null, timeEl, h('span.wa-ptt-meta', null, buildMetaContent(m)));

    const rightBox = h('div.wa-ptt-right');
    const avJid = m.fromMe ? (WA.me.jid || 'me') : m.sender;
    const avName = m.fromMe ? (WA.me.name || 'Você') : (m.senderName || chat?.name);
    const renderAvatarMode = () => {
      rightBox.innerHTML = '';
      rightBox.append(avatarNode(avJid, avName, 'md', m.fromMe ? '' : m.senderAvatar), h('span.wa-ptt-mic', null, svgEl(WI.micFill)));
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
        audio.onplay = () => { if (activeAudio && activeAudio !== audio) activeAudio.pause(); activeAudio = audio; setPlayIcon('pause'); renderSpeedMode(); };
        audio.onpause = () => { setPlayIcon('play'); renderAvatarMode(); };
        audio.onended = () => { setPlayIcon('play'); renderAvatarMode(); paintProgress(0); timeEl.textContent = fmtDur(audio.duration || md.duration); };
        audio.ontimeupdate = () => {
          const d = (isFinite(audio.duration) && audio.duration > 0) ? audio.duration : (md.duration || 1);
          paintProgress(audio.currentTime / d);
          timeEl.textContent = fmtDur(audio.currentTime);
        };
        audio.onloadedmetadata = () => { if (isFinite(audio.duration) && audio.duration > 0 && audio.paused) timeEl.textContent = fmtDur(audio.duration); };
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
      } else triggerPlay();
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
          onclick: () => openLightbox(dataUrl, md.filename || (md.kind === 'sticker' ? 'figurinha.webp' : 'imagem.jpg')),
        });
        img.onload = () => pinBottomIfNeeded();
        box.append(img);
        if (md.kind === 'sticker') {
          box.append(h('button.wa-stk-fav-btn', {
            title: 'Adicionar às figurinhas favoritas',
            onclick: (e) => { e.stopPropagation(); Sound.play('star'); waSend('favoriteSticker', { jid: m.chat, msgId: m.id, hash: md.fileHash || '', favorite: true }); },
          }, svgEl(WI.starSolid)));
        }
      } else if (md.thumb) {
        const img = h('img.wa-media-img' + (loading ? '.soft' : ''), { src: md.thumb, onclick: () => requestMedia(m, false, false) });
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
        }, loading ? h('div.wa-spin') : svgEl(WI.play)));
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

  /* ───────────────────────────── seleção de conversa (1 clique SEMPRE!) ───────────────────────────── */

  let pendingJumpMsgId = null;

  function selectChat(jid, { forceReload = false, jumpMsgId = null } = {}) {
    if (!jid) return;
    if (jumpMsgId) pendingJumpMsgId = jumpMsgId;

    const alreadySame = WA.activeJid === jid && WA.renderedFeedJid === jid;
    if (alreadySame && !forceReload && !WA.feedDirty.has(jid)) {
      if (jumpMsgId) { pendingJumpMsgId = null; jumpToQuoted(jumpMsgId); }
      return;
    }

    if (WA.activeJid && WA.activeJid !== jid) saveCurrentScroll();
    WA.activeJid = jid;
    WA.pinCycleIdx = 0;
    WA.replyTo = null;
    WA.editingMsg = null;
    WA.pendingAttach = null;
    WA.inChatSearch = false;
    WA.inChatQuery = '';
    WA.pickerOpen = false;
    WA.clipOpen = false;
    WA.atBottom = true;
    WA.scrollPos.set(jid, { top: 0, atBottom: true });
    WA.feedDirty.delete(jid);

    const chat = WA.chatMap.get(jid);
    if (chat && chat.unread > 0) { chat.unread = 0; waSend('markRead', { jid }); }
    waSend('getMessages', { jid, limit: 180 });
    if (WA.sidePane === 'info') waSend('getChatInfo', { jid });
    if (WA.sidePane === 'starred' && WA.starredScope) { WA.starredScope = jid; waSend('getStarred', { jid }); }

    renderChatList();
    renderFilters();
    renderRailButton();
    mountChatForActiveJid();
    renderSidePaneSlot();
    setTimeout(() => refs.ta?.focus(), 40);
  }

  function submitComposer() {
    if (!WA.activeJid) return;
    const text = refs.ta?.value.trim() || '';

    if (WA.editingMsg) {
      if (!text) return;
      waSend('editMessage', { jid: WA.activeJid, msgId: WA.editingMsg.id, text });
      WA.editingMsg = null;
      if (refs.ta) { refs.ta.value = ''; refs.ta.style.height = '34px'; }
      renderReplySlot(); syncComposerBtn();
      setTimeout(() => refs.ta?.focus(), 20);
      return;
    }
    if (WA.pendingAttach) {
      const pa = WA.pendingAttach; WA.pendingAttach = null;
      const payload = {
        jid: WA.activeJid, kind: pa.kind, mime: pa.mime, filename: pa.filename,
        dataB64: pa.dataB64, caption: text, ptt: false, duration: 0, waveform: [],
        viewOnce: !!pa.viewOnce,
      };
      if (WA.replyTo) {
        payload.replyToId = WA.replyTo.id;
        payload.replyToSender = WA.replyTo.sender;
        payload.replyToText = WA.replyTo.text;
        WA.replyTo = null;
        renderReplySlot();
      }
      waSend('sendMedia', payload);
      if (refs.ta) { refs.ta.value = ''; refs.ta.style.height = '34px'; }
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
    if (refs.ta) { refs.ta.value = ''; refs.ta.style.height = '34px'; }
    if (WA.pickerOpen || WA.clipOpen) { WA.pickerOpen = false; WA.clipOpen = false; renderComposerPopups(); }
    syncComposerBtn();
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

  function stageAttachedFile(file, forcedKind = '') {
    if (!WA.activeJid) return;
    if (file.size > 20 * 1024 * 1024) { toast('Arquivo muito grande (máx. 20 MB)'); return; }
    const reader = new FileReader();
    reader.onload = () => {
      const res = String(reader.result || '');
      const idx = res.indexOf(',');
      if (idx < 0) return;
      const mime = file.type || 'application/octet-stream';
      let kind = forcedKind || 'document';
      if (!forcedKind) {
        if (mime.startsWith('image/')) kind = 'image';
        else if (mime.startsWith('video/')) kind = 'video';
        else if (mime.startsWith('audio/')) kind = 'audio';
      }
      WA.pendingAttach = {
        kind, mime, filename: file.name || 'anexo', size: file.size,
        dataB64: res.slice(idx + 1), previewUrl: kind === 'image' ? res : '',
        viewOnce: false,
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
          dataB64: res.slice(idx + 1), caption: '', ptt: true, duration: dur, waveform, viewOnce: false,
        });
      };
      reader.readAsDataURL(blob);
    };
    if (rec.mr.state !== 'inactive') rec.mr.stop();
    else for (const tr of rec.stream.getTracks()) tr.stop();
    if (WA.open) renderComposerSlot();
  }

  /* ───────────────────────────── menus de contexto & modais Solas Glass ───────────────────────────── */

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
      h('button', { onclick: () => { closeCtx(); openStarredPane(''); } }, svgEl(WI.star), h('span', null, 'Mensagens favoritas')),
      h('button', { onclick: () => { closeCtx(); waSend('resyncContacts'); } }, svgEl(WI.refresh), h('span', null, 'Sincronizar contatos e agenda')),
      h('button', { onclick: () => { closeCtx(); settings.waTheme = isClassic ? 'glass' : 'classic'; save('settings'); syncLayoutVars(); } }, svgEl(WI.palette), h('span', null, isClassic ? 'Usar estilo Vidro Solas' : 'Usar estilo WhatsApp Clássico')),
      h('button', { onclick: () => { closeCtx(); settings.waSounds = settings.waSounds === false; save('settings'); if (settings.waSounds) WaSound.play('notify'); else WaSound.stopLoop(); toast(settings.waSounds ? 'Sons do WhatsApp ligados' : 'Sons do WhatsApp desligados'); } }, svgEl(settings.waSounds === false ? ICONS.volume2 : ICONS.volumeX), h('span', null, settings.waSounds === false ? 'Ligar sons do WhatsApp' : 'Desligar sons do WhatsApp')),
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
      h('button', { onclick: () => { closeCtx(); selectChat(chat.jid); openStarredPane(chat.jid); } }, svgEl(WI.star), h('span', null, 'Mensagens favoritas')),
      h('button', { onclick: () => { closeCtx(); selectChat(chat.jid); WA.sidePane = 'info'; waSend('getChatInfo', { jid: chat.jid }); renderSidePaneSlot(); } }, svgEl(WI.info), h('span', null, 'Dados da conversa')),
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
      const chat = WA.chatMap.get(m.chat);
      const isPinned = (chat?.pinnedMessages || []).some((pm) => pm.msgId === m.id);
      const canEdit = m.fromMe && m.kind === 'text' && m.text && (Date.now() / 1000 - m.ts < 900);
      appendAll(
        menu,
        h('button', { onclick: () => { closeCtx(); startReply(m); } }, svgEl(WI.reply), h('span', null, 'Responder')),
        m.fromMe ? h('button', { onclick: () => { closeCtx(); openMessageInfoModal(m); } }, svgEl(WI.info), h('span', null, 'Dados da mensagem')) : null,
        h('button', { onclick: () => { closeCtx(); if (isPinned) waSend('pinMessage', { jid: m.chat, msgId: m.id, sender: m.sender, fromMe: m.fromMe, pinned: false, durationSecs: 0 }); else openPinDurationModal(m); } }, svgEl(isPinned ? WI.pinOff : WI.pinFill), h('span', null, isPinned ? 'Desafixar mensagem' : 'Fixar mensagem')),
        h('button', { onclick: () => { closeCtx(); waSend('starMessage', { jid: m.chat, msgId: m.id, sender: m.sender, fromMe: m.fromMe, starred: !m.starred }); } }, svgEl(m.starred ? WI.starSolid : WI.star), h('span', null, m.starred ? 'Remover favorita' : 'Favoritar mensagem')),
        m.kind === 'sticker' ? h('button', { onclick: () => { closeCtx(); waSend('favoriteSticker', { jid: m.chat, msgId: m.id, hash: m.media?.fileHash || '', favorite: true }); } }, svgEl(WI.sticker), h('span', null, 'Salvar figurinha')) : null,
        h('button', { onclick: () => { closeCtx(); openForwardModal(m); } }, svgEl(WI.forward), h('span', null, 'Encaminhar')),
        canEdit ? h('button', { onclick: () => { closeCtx(); WA.replyTo = null; WA.editingMsg = { id: m.id, text: m.text }; renderReplySlot(); if (refs.ta) { refs.ta.value = m.text; refs.ta.focus(); syncComposerBtn(); } } }, svgEl(WI.edit), h('span', null, 'Editar mensagem')) : null,
        m.text ? h('button', { onclick: () => { closeCtx(); navigator.clipboard?.writeText(m.text); toast('Texto copiado'); } }, svgEl(WI.copy), h('span', null, 'Copiar texto')) : null,
        m.media && !m.media.viewOnce ? h('button', { onclick: () => { closeCtx(); requestMedia(m, true, false); } }, svgEl(WI.download), h('span', null, 'Salvar mídia em Downloads')) : null,
        m.fromMe ? h('button.danger', { onclick: () => { closeCtx(); waSend('revoke', { jid: m.chat, msgId: m.id }); } }, svgEl(WI.trash), h('span', null, 'Apagar para todos')) : null,
      );
    }
    placeCtx(menu, x, y);
  }

  function closeModal() {
    UI.closeDropdown(true);
    if (WA.modalCleanup) { try { WA.modalCleanup(); } catch (_) {} WA.modalCleanup = null; }
    if (WA.modalEl) { WA.modalEl.remove(); WA.modalEl = null; }
  }

  function showModal(title, contentNodes, { onClose = null } = {}) {
    closeModal();
    WA.modalCleanup = onClose;
    const wrap = h('div.wa-modal-wrap', { onclick: (e) => { if (e.target === wrap) closeModal(); } },
      h('div.wa-modal', null,
        h('div.wa-modal-hdr', null, h('h4', null, title), h('button.wa-ib.sm', { onclick: closeModal }, svgEl(WI.x))),
        ...contentNodes.filter(Boolean),
      ),
    );
    WA.modalEl = wrap;
    drawerEl.append(wrap);
    return wrap;
  }

  /* ── Modal: Nova Conversa (Agenda pesquisável + Número com DDI via UI.select) ── */
  function openNewChatModal() {
    waSend('getContacts');
    let ddi = '55', query = '';
    const ddiSel = UI.select([
      ['55', '🇧🇷 +55', { hint: 'Brasil' }],
      ['1', '🇺🇸 +1', { hint: 'EUA / Canadá' }],
      ['351', '🇵🇹 +351', { hint: 'Portugal' }],
      ['44', '🇬🇧 +44', { hint: 'Reino Unido' }],
      ['34', '🇪🇸 +34', { hint: 'Espanha' }],
      ['54', '🇦🇷 +54', { hint: 'Argentina' }],
      ['', 'Outro', { hint: 'Número completo' }],
    ], ddi, (v) => { ddi = v; }, { width: 112 });

    const inp = UI.field({
      placeholder: 'Buscar contato ou digitar número…',
      icon: WI.search,
      autofocus: true,
      onInput: (v) => { query = v; paintContacts(); },
      onEnter: () => goNumber(),
    });

    const listEl = h('div.wa-modal-list');
    refs.newChatList = listEl;

    const goNumber = () => {
      const digits = inp.input.value.replace(/\D/g, '');
      if (digits.length < 8) { toast('Digite um número válido ou clique em um contato'); return; }
      const full = ddi && !digits.startsWith(ddi) && digits.length <= 11 ? ddi + digits : digits;
      waSend('startChat', { phone: full });
      closeModal();
    };

    const paintContacts = () => {
      listEl.innerHTML = '';
      const q = query.trim().toLowerCase();
      const filtered = WA.contacts.filter((c) => !q || (c.name || '').toLowerCase().includes(q) || (c.phone || '').includes(q)).slice(0, 40);
      if (!filtered.length) {
        listEl.append(h('div.wa-hint', { style: 'padding:12px;text-align:center' }, q ? 'Nenhum contato encontrado — pressione Enter para abrir pelo número.' : 'Carregando contatos…'));
        return;
      }
      for (const c of filtered) {
        listEl.append(h('div.wa-part-row', {
          onclick: () => { waSend('startChat', { phone: c.jid.split('@')[0] }); closeModal(); },
        },
          avatarNode(c.jid, c.name, 'sm', c.avatar),
          h('div', { style: 'flex:1;min-width:0' },
            h('div.wa-part-name', null, c.name),
            h('div.wa-hint', { style: 'font-size:11px' }, c.phone),
          ),
          c.saved ? UI.badge('Agenda', '') : null,
        ));
      }
    };
    refs.paintNewChatContacts = paintContacts;
    paintContacts();

    showModal('Nova conversa', [
      h('div.wa-field-row', null, ddiSel, inp),
      h('div.wa-modal-lbl', null, 'Contatos'),
      listEl,
      h('div.wa-modal-acts', null,
        UI.button('Cancelar', { onClick: closeModal }),
        UI.button('Abrir número', { variant: 'primary', icon: WI.send, onClick: goNumber }),
      ),
    ], { onClose: () => { refs.newChatList = null; refs.paintNewChatContacts = null; } });
  }

  /* ── Modal: Dados da Mensagem (Quem visualizou / Quem recebeu) ── */
  function openMessageInfoModal(m) {
    const body = h('div.wa-modal-sec', null,
      h('div.wa-mi-preview', null, m.text || (m.media ? `[${m.kind}]` : 'Mensagem')),
      h('div', { style: 'display:flex;align-items:center;gap:8px;padding:12px 0;justify-content:center' }, h('div.wa-spin.sm'), h('span.wa-hint', null, 'Carregando recibos…')),
    );
    refs.msgInfoBody = body;
    refs.msgInfoId = m.id;
    showModal('Dados da mensagem', [
      body,
      h('div.wa-modal-acts', null, UI.button('Fechar', { variant: 'primary', onClick: closeModal })),
    ], { onClose: () => { refs.msgInfoBody = null; refs.msgInfoId = null; } });
    waSend('getMessageInfo', { jid: m.chat, msgId: m.id });
  }

  function renderMessageInfoBody(info) {
    if (!refs.msgInfoBody || refs.msgInfoId !== info.msgId) return;
    const b = refs.msgInfoBody;
    b.innerHTML = '';
    b.append(h('div.wa-mi-preview', null, info.text || 'Mensagem'));

    const addSection = (title, icon, items, isRead) => {
      b.append(h('div.wa-mi-sec-title' + (isRead ? '.read' : ''), null, svgEl(icon), h('span', null, `${title} (${items.length})`)));
      if (!items.length) {
        b.append(h('span.wa-hint', { style: 'padding-left:4px' }, '—'));
        return;
      }
      const list = h('div.wa-modal-list', { style: 'max-height:140px' });
      for (const it of items) {
        list.append(h('div.wa-mi-row', null,
          avatarNode(it.jid, it.name, 'xs', it.avatar),
          h('span.grow', null, it.name || it.jid),
          h('span.wa-mi-ts', null, it.ts ? fmtFullDateTime(it.ts) : 'Confirmado'),
        ));
      }
      b.append(list);
    };

    if ((info.playedBy || []).length) addSection('Reproduzido por', WI.play, info.playedBy, true);
    addSection('Lido por', WI.checkCheck, info.readBy || [], true);
    addSection('Entregue para', WI.checkCheck, info.deliveredTo || [], false);
    if (info.isGroup && info.remaining > 0) {
      b.append(h('div.wa-hint', { style: 'margin-top:4px' }, `Faltam ${info.remaining} ${info.remaining === 1 ? 'participante ler' : 'participantes lerem'}.`));
    }
  }

  /* ── Modal: Fixar Mensagem (24h / 7 dias / 30 dias) ── */
  function openPinDurationModal(m) {
    let dur = 7 * 86400;
    const seg = UI.seg([
      [86400, '24 horas'],
      [7 * 86400, '7 dias'],
      [30 * 86400, '30 dias'],
    ], dur, (v) => { dur = v; });

    showModal('Fixar mensagem', [
      UI.note('Escolha por quanto tempo esta mensagem ficará fixada no topo da conversa.'),
      seg,
      h('div.wa-modal-acts', null,
        UI.button('Cancelar', { onClick: closeModal }),
        UI.button('Fixar', {
          variant: 'primary',
          icon: WI.pinFill,
          onClick: () => {
            waSend('pinMessage', { jid: m.chat, msgId: m.id, sender: m.sender, fromMe: m.fromMe, pinned: true, durationSecs: dur });
            closeModal();
          },
        }),
      ),
    ]);
  }

  /* ── Modal: Criar Enquete E2E ── */
  function openPollModal() {
    if (!WA.activeJid) return;
    const qField = UI.field({ placeholder: 'Faça uma pergunta…', autofocus: true });
    const optInputs = [];
    const optsWrap = h('div.wa-modal-sec');
    let multi = true;

    const addOpt = (ph) => {
      const f = UI.field({ placeholder: ph || `Opção ${optInputs.length + 1}` });
      optInputs.push(f);
      optsWrap.append(f);
    };
    addOpt('Opção 1');
    addOpt('Opção 2');
    addOpt('Opção 3 (opcional)');

    const multiToggle = UI.row('Permitir várias respostas', null, UI.toggle(multi, (v) => { multi = v; }));

    showModal('Nova enquete', [
      h('div.wa-modal-lbl', null, 'Pergunta'),
      qField,
      h('div.wa-modal-lbl', null, 'Opções'),
      optsWrap,
      UI.button('Adicionar opção', { size: 'sm', icon: WI.plus, onClick: () => { if (optInputs.length < 12) addOpt(); } }),
      multiToggle,
      h('div.wa-modal-acts', null,
        UI.button('Cancelar', { onClick: closeModal }),
        UI.button('Enviar enquete', {
          variant: 'primary',
          icon: WI.send,
          onClick: () => {
            const name = qField.input.value.trim();
            const options = optInputs.map((f) => f.input.value.trim()).filter(Boolean);
            if (!name || options.length < 2) { toast('Informe a pergunta e ao menos 2 opções'); return; }
            waSend('sendPoll', { jid: WA.activeJid, name, options, selectableCount: multi ? options.length : 1 });
            closeModal();
          },
        }),
      ),
    ]);
  }

  /* ── Modal: Criar Evento E2E (100% Solas Kit — ZERO inputs nativos de data/hora!) ── */
  function openEventModal() {
    if (!WA.activeJid) return;
    const now = new Date();
    const dayOpts = [];
    for (let i = 0; i < 30; i++) {
      const d = new Date(now); d.setDate(now.getDate() + i);
      const iso = d.toISOString().slice(0, 10);
      const lbl = i === 0 ? 'Hoje' : (i === 1 ? 'Amanhã' : d.toLocaleDateString('pt-BR', { weekday: 'short', day: '2-digit', month: 'short' }));
      dayOpts.push([iso, lbl]);
    }
    const hourOpts = Array.from({ length: 24 }, (_, i) => [String(i), String(i).padStart(2, '0') + 'h']);
    const minOpts = ['00', '15', '30', '45'].map((m) => [m, ':' + m]);

    let selDay = dayOpts[0][0], selHour = String((now.getHours() + 1) % 24), selMin = '00';
    const nameF = UI.field({ placeholder: 'Nome do evento', autofocus: true });
    const descF = UI.field({ placeholder: 'Descrição (opcional)' });
    const locF = UI.field({ placeholder: 'Local ou endereço (opcional)', icon: WI.mapPin });
    const linkF = UI.field({ placeholder: 'Link da chamada (opcional)' });

    const daySel = UI.select(dayOpts, selDay, (v) => { selDay = v; }, { width: 170 });
    const hourSel = UI.select(hourOpts, selHour, (v) => { selHour = v; }, { width: 84 });
    const minSel = UI.select(minOpts, selMin, (v) => { selMin = v; }, { width: 78 });

    showModal('Novo evento', [
      h('div.wa-modal-lbl', null, 'Nome'),
      nameF,
      h('div.wa-modal-lbl', null, 'Data e hora'),
      h('div.wa-field-row', null, daySel, hourSel, minSel),
      h('div.wa-modal-lbl', null, 'Detalhes'),
      descF,
      locF,
      linkF,
      h('div.wa-modal-acts', null,
        UI.button('Cancelar', { onClick: closeModal }),
        UI.button('Criar evento', {
          variant: 'primary',
          icon: WI.calendar,
          onClick: () => {
            const name = nameF.input.value.trim();
            if (!name) { toast('Informe o nome do evento'); return; }
            const [y, mo, da] = selDay.split('-').map(Number);
            const dt = new Date(y, mo - 1, da, Number(selHour), Number(selMin), 0);
            const startTime = Math.floor(dt.getTime() / 1000);
            waSend('sendEvent', {
              jid: WA.activeJid,
              name,
              description: descF.input.value.trim(),
              startTime,
              endTime: startTime + 3600,
              location: locF.input.value.trim(),
              joinLink: linkF.input.value.trim(),
            });
            closeModal();
          },
        }),
      ),
    ]);
  }

  /* ── Modal: Enviar Pix ── */
  function openPixModal() {
    if (!WA.activeJid) return;
    let keyType = 'CPF/CNPJ';
    const typeSel = UI.select([
      ['CPF/CNPJ', 'CPF / CNPJ'],
      ['Celular', 'Celular'],
      ['E-mail', 'E-mail'],
      ['Aleatória', 'Chave aleatória'],
    ], keyType, (v) => { keyType = v; });
    const keyF = UI.field({ placeholder: 'Chave Pix', autofocus: true });
    const nameF = UI.field({ placeholder: 'Nome do favorecido (opcional)' });
    const amtF = UI.field({ placeholder: 'Valor ex: R$ 50,00 (opcional)' });

    showModal('Enviar dados Pix', [
      h('div.wa-modal-lbl', null, 'Tipo de chave'),
      typeSel,
      h('div.wa-modal-lbl', null, 'Chave Pix'),
      keyF,
      nameF,
      amtF,
      h('div.wa-modal-acts', null,
        UI.button('Cancelar', { onClick: closeModal }),
        UI.button('Enviar Pix', {
          variant: 'primary',
          icon: WI.pix,
          onClick: () => {
            const key = keyF.input.value.trim();
            if (!key) { toast('Informe a chave Pix'); return; }
            waSend('sendPix', {
              jid: WA.activeJid,
              key,
              keyType,
              merchantName: nameF.input.value.trim(),
              amount: amtF.input.value.trim(),
            });
            closeModal();
          },
        }),
      ),
    ]);
  }

  /* ── Modal: Enviar Contato (vCard) ── */
  function openSendContactModal() {
    if (!WA.activeJid) return;
    waSend('getContacts');
    let q = '';
    const listEl = h('div.wa-modal-list');
    const paint = () => {
      listEl.innerHTML = '';
      const filtered = WA.contacts.filter((c) => !q || (c.name || '').toLowerCase().includes(q.toLowerCase()) || (c.phone || '').includes(q)).slice(0, 40);
      for (const c of filtered) {
        listEl.append(h('div.wa-part-row', {
          onclick: () => {
            waSend('sendContact', { jid: WA.activeJid, name: c.name, phone: c.jid.split('@')[0] });
            closeModal();
          },
        },
          avatarNode(c.jid, c.name, 'sm', c.avatar),
          h('div', { style: 'flex:1;min-width:0' }, h('div.wa-part-name', null, c.name), h('div.wa-hint', { style: 'font-size:11px' }, c.phone)),
        ));
      }
      if (!filtered.length) listEl.append(h('div.wa-hint', { style: 'padding:12px;text-align:center' }, 'Nenhum contato encontrado.'));
    };
    refs.paintSendContacts = paint;
    paint();

    const searchF = UI.field({ placeholder: 'Filtrar contato para enviar…', icon: WI.search, autofocus: true, onInput: (v) => { q = v; paint(); } });
    showModal('Enviar contato', [
      searchF,
      listEl,
      h('div.wa-modal-acts', null, UI.button('Cancelar', { onClick: closeModal })),
    ], { onClose: () => { refs.paintSendContacts = null; } });
  }

  /* ── Modal: Câmera ao Vivo ── */
  async function openCameraModal() {
    if (!WA.activeJid) return;
    let stream = null;
    const vid = h('video.wa-cam-video', { autoplay: true, playsinline: true, muted: true });
    let viewOnce = false;
    const voBtn = h('button.wa-vo-toggle', {
      onclick: () => { Sound.play('toggle'); viewOnce = !viewOnce; voBtn.classList.toggle('on', viewOnce); },
    }, svgEl(WI.viewOnce), h('span', null, 'Visualização única'));

    const snap = () => {
      if (!vid.videoWidth) { toast('Câmera ainda inicializando…'); return; }
      const cv = document.createElement('canvas');
      cv.width = vid.videoWidth; cv.height = vid.videoHeight;
      cv.getContext('2d').drawImage(vid, 0, 0);
      const dataUrl = cv.toDataURL('image/jpeg', 0.88);
      const idx = dataUrl.indexOf(',');
      waSend('sendMedia', {
        jid: WA.activeJid, kind: 'image', mime: 'image/jpeg', filename: `camera_${Date.now()}.jpg`,
        dataB64: dataUrl.slice(idx + 1), caption: '', ptt: false, duration: 0, waveform: [], viewOnce,
      });
      closeModal();
      toast('Foto enviada!');
    };

    showModal('Câmera', [
      vid,
      h('div.wa-modal-acts', { style: 'justify-content:space-between' },
        voBtn,
        h('div', { style: 'display:flex;gap:8px' },
          UI.button('Cancelar', { onClick: closeModal }),
          UI.button('Tirar foto e enviar', { variant: 'primary', icon: WI.camera, onClick: snap }),
        ),
      ),
    ], { onClose: () => { if (stream) stream.getTracks().forEach((t) => t.stop()); } });

    try {
      stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: 'user', width: { ideal: 1280 }, height: { ideal: 720 } } });
      vid.srcObject = stream;
    } catch (_) {
      closeModal();
      toast('Câmera indisponível ou sem permissão');
    }
  }

  /* ── Modal: Criador de Figurinha (converte qualquer imagem em WebP 512×512!) ── */
  function openStickerMakerModal(file) {
    if (!WA.activeJid) return;
    const reader = new FileReader();
    reader.onload = () => {
      const img = new Image();
      img.onload = () => {
        let mode = 'contain';
        const prevBox = h('div.wa-stk-preview-box');
        let lastWebpB64 = '';
        const renderWebp = () => {
          const cv = document.createElement('canvas');
          cv.width = 512; cv.height = 512;
          const ctx = cv.getContext('2d');
          ctx.clearRect(0, 0, 512, 512);
          const sw = img.width, sh = img.height;
          if (mode === 'cover') {
            const scale = Math.max(512 / sw, 512 / sh);
            const dw = sw * scale, dh = sh * scale;
            ctx.drawImage(img, (512 - dw) / 2, (512 - dh) / 2, dw, dh);
          } else {
            const scale = Math.min(512 / sw, 512 / sh);
            const dw = sw * scale, dh = sh * scale;
            ctx.drawImage(img, (512 - dw) / 2, (512 - dh) / 2, dw, dh);
          }
          const dataUrl = cv.toDataURL('image/webp', 0.85);
          lastWebpB64 = dataUrl.slice(dataUrl.indexOf(',') + 1);
          prevBox.innerHTML = '';
          prevBox.append(h('img', { src: dataUrl, alt: 'Prévia figurinha' }));
        };
        renderWebp();
        const seg = UI.seg([['contain', 'Inteira'], ['cover', 'Preencher quadrado']], mode, (v) => { mode = v; renderWebp(); });

        showModal('Nova figurinha', [
          prevBox,
          seg,
          UI.note('A figurinha será enviada em WebP 512×512 e salva no seu painel de figurinhas.'),
          h('div.wa-modal-acts', null,
            UI.button('Cancelar', { onClick: closeModal }),
            UI.button('Enviar figurinha', {
              variant: 'primary',
              icon: WI.sticker,
              onClick: () => {
                if (!lastWebpB64) return;
                waSend('sendMedia', {
                  jid: WA.activeJid, kind: 'sticker', mime: 'image/webp', filename: 'sticker.webp',
                  dataB64: lastWebpB64, caption: '', ptt: false, duration: 0, waveform: [], viewOnce: false,
                });
                closeModal();
                toast('Enviando figurinha…');
              },
            }),
          ),
        ]);
      };
      img.src = String(reader.result || '');
    };
    reader.readAsDataURL(file);
  }

  /* ── Modal: Quem reagiu (com filtro por emoji, horário e opção de remover a própria) ── */
  function openReactionsModal(m, initialEmoji = '') {
    const reactions = (m.reactions || []).filter((r) => !!r.emoji);
    if (!reactions.length) return;
    const byEmoji = new Map();
    for (const r of reactions) byEmoji.set(r.emoji, (byEmoji.get(r.emoji) || 0) + 1);

    let activeFilter = initialEmoji && byEmoji.has(initialEmoji) ? initialEmoji : 'all';
    const tabsEl = h('div.wa-rx-tabs');
    const listEl = h('div.wa-modal-list');

    const paint = () => {
      tabsEl.innerHTML = '';
      tabsEl.append(h('button.wa-rx-tab' + (activeFilter === 'all' ? '.on' : ''), {
        onclick: () => { Sound.play('tick'); activeFilter = 'all'; paint(); },
      }, `Todas ${reactions.length}`));
      for (const [em, cnt] of byEmoji) {
        tabsEl.append(h('button.wa-rx-tab' + (activeFilter === em ? '.on' : ''), {
          onclick: () => { Sound.play('tick'); activeFilter = em; paint(); },
        }, cnt > 1 ? `${em} ${cnt}` : em));
      }

      listEl.innerHTML = '';
      const filtered = activeFilter === 'all' ? reactions : reactions.filter((r) => r.emoji === activeFilter);
      const sorted = [...filtered].sort((a, b) => (b.isMe ? 1 : 0) - (a.isMe ? 1 : 0) || (b.ts || 0) - (a.ts || 0));
      for (const r of sorted) {
        const timeStr = r.ts ? fmtFullDateTime(r.ts) : '';
        const sub = r.isMe ? (timeStr ? `${timeStr} · Clique para remover` : 'Clique para remover') : timeStr;
        listEl.append(h('div.wa-rx-item' + (r.isMe ? '.mine' : ''), {
          onclick: r.isMe ? () => {
            Sound.play('click');
            waSend('react', { jid: m.chat, msgId: m.id, sender: m.sender, fromMe: m.fromMe, emoji: '' });
            closeModal();
          } : null,
        },
          avatarNode(r.sender, r.senderName, 'sm', r.senderAvatar || ''),
          h('div.wa-rx-item-info', null,
            h('div.wa-rx-item-name', null, r.isMe ? 'Você' : (r.senderName || r.sender)),
            sub ? h('div.wa-rx-item-sub', null, sub) : null,
          ),
          h('span.wa-rx-item-em', null, r.emoji),
        ));
      }
    };
    paint();

    showModal(`Reações (${reactions.length})`, [
      tabsEl,
      listEl,
      h('div.wa-modal-acts', null, UI.button('Fechar', { variant: 'primary', onClick: closeModal })),
    ]);
  }

  /* ───────────────────────────── Motor de Ligações (UI + Ringtone + WebCodecs H.264) ───────────────────────────── */

  /* ── Efeitos sonoros do WhatsApp (notify oficial do WA Web, conversa aberta, envio, toque, chamando, fim) ── */
  const WaSound = {
    ctx: null, master: null, bufs: {}, loading: null, last: {}, loop: null, loopName: '',
    files: ['notify', 'incoming', 'sent', 'ring'],
    on() { return settings.waSounds !== false; },
    init() {
      if (this.ctx) return this.ctx;
      try {
        this.ctx = new (window.AudioContext || window.webkitAudioContext)();
        this.master = this.ctx.createGain();
        this.master.connect(this.ctx.destination);
      } catch (_) { this.ctx = null; }
      return this.ctx;
    },
    preload() {
      if (this.loading) return this.loading;
      const c = this.init(); if (!c) return Promise.resolve();
      this.loading = Promise.all(this.files.map(async (n) => {
        try { const r = await fetch(`sounds/whatsapp/${n}.mp3`); if (r.ok) this.bufs[n] = await c.decodeAudioData(await r.arrayBuffer()); } catch (_) {}
      }));
      return this.loading;
    },
    vol() { return clamp(settings.waSoundVol ?? 0.8, 0, 1); },
    play(name, gain = 1) {
      if (!this.on()) return;
      const now = performance.now();
      if (now - (this.last[name] || 0) < 350) return; // rajadas (sync) tocam uma vez só
      this.last[name] = now;
      const c = this.init(); if (!c) return;
      if (c.state === 'suspended') c.resume().catch(() => {});
      const fire = () => {
        const b = this.bufs[name]; if (!b) return;
        const g = c.createGain(); g.gain.value = this.vol() * gain;
        const s = c.createBufferSource(); s.buffer = b; s.connect(g); g.connect(this.master); s.start();
      };
      this.bufs[name] ? fire() : this.preload().then(fire);
    },
    // Toque de chamada recebida: arquivo oficial em loop sem emendas
    startRing() {
      this.stopLoop();
      if (!this.on()) return;
      const c = this.init(); if (!c) return;
      if (c.state === 'suspended') c.resume().catch(() => {});
      this.loopName = 'ring';
      const go = () => {
        if (this.loopName !== 'ring' || !this.bufs.ring) return;
        const g = c.createGain(); g.gain.value = this.vol();
        const s = c.createBufferSource(); s.buffer = this.bufs.ring; s.loop = true; s.connect(g); g.connect(this.master); s.start();
        this.loop = { stop: () => { try { g.gain.setTargetAtTime(0, c.currentTime, 0.05); s.stop(c.currentTime + 0.3); } catch (_) {} } };
      };
      this.bufs.ring ? go() : this.preload().then(go);
    },
    // "Chamando…": ringback 425 Hz (1 s ligado / 3 s desligado), timbre suave estilo WhatsApp
    startRingback() {
      this.stopLoop();
      if (!this.on()) return;
      const c = this.init(); if (!c) return;
      if (c.state === 'suspended') c.resume().catch(() => {});
      this.loopName = 'ringback';
      const burst = () => {
        const t = c.currentTime + 0.02, v = 0.09 * this.vol();
        const g = c.createGain(); g.connect(this.master);
        g.gain.setValueAtTime(0.0001, t);
        g.gain.exponentialRampToValueAtTime(v, t + 0.04);
        g.gain.setValueAtTime(v, t + 1.0);
        g.gain.exponentialRampToValueAtTime(0.0001, t + 1.08);
        [425, 850].forEach((f, i) => { const o = c.createOscillator(); o.type = 'sine'; o.frequency.value = f; const og = c.createGain(); og.gain.value = i ? 0.18 : 1; o.connect(og); og.connect(g); o.start(t); o.stop(t + 1.12); });
      };
      burst();
      const id = setInterval(burst, 4000);
      this.loop = { stop: () => clearInterval(id) };
    },
    stopLoop() { if (this.loop) { this.loop.stop(); this.loop = null; } this.loopName = ''; },
    // Bipes de fim de ligação (três notas descendentes)
    hangup() {
      if (!this.on()) return;
      const c = this.init(); if (!c) return;
      if (c.state === 'suspended') c.resume().catch(() => {});
      const t0 = c.currentTime + 0.02;
      [[620, 0], [520, 0.16], [440, 0.32]].forEach(([f, dt]) => {
        const t = t0 + dt, o = c.createOscillator(), g = c.createGain();
        o.type = 'sine'; o.frequency.value = f;
        g.gain.setValueAtTime(0.0001, t); g.gain.exponentialRampToValueAtTime(0.1 * this.vol(), t + 0.02); g.gain.exponentialRampToValueAtTime(0.0001, t + 0.14);
        o.connect(g); g.connect(this.master); o.start(t); o.stop(t + 0.16);
      });
    },
  };

  function startRingtone() { WaSound.startRing(); }
  function stopRingtone() { WaSound.stopLoop(); }

  function u8ToB64(u8) {
    let s = '';
    const chunk = 0x8000;
    for (let i = 0; i < u8.length; i += chunk) s += String.fromCharCode.apply(null, u8.subarray(i, i + chunk));
    return btoa(s);
  }

  function b64ToU8(b64) {
    const bin = atob(b64);
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }

  async function startLocalCameraCapture() {
    if (camStream) return;
    try {
      camStream = await navigator.mediaDevices.getUserMedia({ video: { width: { ideal: 640 }, height: { ideal: 360 }, frameRate: { ideal: 15, max: 20 } } });
      if (refs.callPipVideo) {
        refs.callPipVideo.srcObject = camStream;
        refs.callPipVideo.style.display = '';
      }
      if (typeof VideoEncoder === 'undefined') {
        toast('WebCodecs indisponível nesta WebView para enviar vídeo');
        return;
      }
      vidLoopStop = false;
      forceNextKeyframe = true;
      let frameSeq = 0;
      vidEncoder = new VideoEncoder({
        output: (chunk) => {
          const buf = new Uint8Array(chunk.byteLength);
          chunk.copyTo(buf);
          waSend('callVideoFrame', { dataB64: u8ToB64(buf) });
        },
        error: () => {},
      });
      vidEncoder.configure({
        codec: 'avc1.42E01F',
        avc: { format: 'annexb' },
        width: 640,
        height: 360,
        bitrate: 600_000,
        framerate: 15,
        latencyMode: 'realtime',
      });
      const track = camStream.getVideoTracks()[0];
      const capVid = document.createElement('video');
      capVid.srcObject = camStream;
      capVid.muted = true;
      await capVid.play().catch(() => {});

      const pump = () => {
        if (vidLoopStop || !camStream || !vidEncoder || vidEncoder.state !== 'configured' || track.readyState !== 'live') return;
        if (capVid.readyState >= 2 && vidEncoder.encodeQueueSize < 3) {
          try {
            const vf = new VideoFrame(capVid, { timestamp: Math.round(performance.now() * 1000) });
            const key = forceNextKeyframe || (frameSeq % 30 === 0);
            forceNextKeyframe = false;
            frameSeq++;
            vidEncoder.encode(vf, { keyFrame: key });
            vf.close();
          } catch (_) {}
        }
        setTimeout(pump, 66); // ~15 fps
      };
      setTimeout(pump, 120);
    } catch (_) {
      toast('Câmera indisponível ou sem permissão');
      if (WA.activeCall) { WA.activeCall.cameraOn = false; waSend('callCamera', { on: false }); renderCallUi(); }
    }
  }

  function stopLocalCameraCapture() {
    vidLoopStop = true;
    if (vidEncoder) { try { vidEncoder.close(); } catch (_) {} vidEncoder = null; }
    if (camStream) { camStream.getTracks().forEach((t) => t.stop()); camStream = null; }
    if (refs.callPipVideo) { refs.callPipVideo.srcObject = null; refs.callPipVideo.style.display = 'none'; }
  }

  function stopRemoteVideoDecoder() {
    decoderGotKey = false;
    if (vidDecoder) { try { vidDecoder.close(); } catch (_) {} vidDecoder = null; }
  }

  function feedRemoteVideoChunk(d) {
    if (!WA.activeCall || typeof VideoDecoder === 'undefined') return;
    if (!WA.activeCall.peerVideoOn) {
      WA.activeCall.peerVideoOn = true;
      WA.activeCall.isVideo = true;
      renderCallUi();
    }
    if (!vidDecoder || vidDecoder.state === 'closed') {
      decoderGotKey = false;
      vidDecoder = new VideoDecoder({
        output: (vf) => {
          const cv = refs.callRemoteCanvas;
          if (cv) {
            if (cv.width !== vf.displayWidth || cv.height !== vf.displayHeight) {
              cv.width = vf.displayWidth;
              cv.height = vf.displayHeight;
            }
            const ctx = cv.getContext('2d');
            if (ctx) ctx.drawImage(vf, 0, 0, cv.width, cv.height);
          }
          vf.close();
        },
        error: () => { decoderGotKey = false; },
      });
      vidDecoder.configure({ codec: 'avc1.42E01F', optimizeForLatency: true });
    }
    const isKey = !!d.keyframe;
    if (!decoderGotKey && !isKey) return;
    if (isKey) decoderGotKey = true;
    try {
      const data = b64ToU8(d.dataB64);
      const chunk = new EncodedVideoChunk({
        type: isKey ? 'key' : 'delta',
        timestamp: Math.round(performance.now() * 1000),
        data,
      });
      vidDecoder.decode(chunk);
    } catch (_) {}
  }

  function renderIncomingCallCard() {
    if (incCallEl) { incCallEl.remove(); incCallEl = null; }
    const inc = WA.incomingCall;
    if (!inc) { stopRingtone(); return; }

    incCallEl = h('div.wa-inc-call', null,
      h('div.wa-inc-top', null,
        h('div.wa-inc-ring', null, avatarNode(inc.chatJid, inc.title, 'md', inc.avatar)),
        h('div.wa-inc-info', null,
          h('div.wa-inc-name', null, inc.title || 'WhatsApp'),
          h('div.wa-inc-sub', null, svgEl(inc.isVideo ? WI.video : WI.phone), h('span', null, inc.subtitle || (inc.isVideo ? 'Chamada de vídeo' : 'Chamada de voz'))),
        ),
      ),
      h('div.wa-inc-acts', null,
        h('button.wa-inc-btn.rej', {
          onclick: () => {
            Sound.play('close');
            const cid = inc.callId;
            WA.incomingCall = null;
            renderIncomingCallCard();
            waSend('callReject', { callId: cid });
          },
        }, svgEl(WI.phoneOff), h('span', null, 'Recusar')),
        h('button.wa-inc-btn.acc', {
          onclick: () => {
            Sound.play('click');
            const cid = inc.callId;
            WA.incomingCall = null;
            renderIncomingCallCard();
            open();
            waSend('callAccept', { callId: cid, video: false });
          },
        }, svgEl(WI.phone), h('span', null, 'Atender')),
        inc.isVideo ? h('button.wa-inc-btn.vid', {
          onclick: () => {
            Sound.play('click');
            const cid = inc.callId;
            WA.incomingCall = null;
            renderIncomingCallCard();
            open();
            waSend('callAccept', { callId: cid, video: true });
          },
        }, svgEl(WI.video), h('span', null, 'Vídeo')) : null,
      ),
    );
    document.body.append(incCallEl);
    Overlay.sync({ focusPage: false });
  }

  function fmtCallStatus(c) {
    if (!c) return '';
    if (c.state === 'connected' && c.startedAt) return fmtDur((Date.now() - c.startedAt) / 1000);
    if (c.state === 'calling') return 'Chamando…';
    if (c.state === 'ringing') return 'Tocando…';
    return 'Conectando…';
  }

  function ensureCallTimer() {
    clearInterval(callTimerId);
    if (!WA.activeCall) return;
    callTimerId = setInterval(() => {
      if (!WA.activeCall) { clearInterval(callTimerId); return; }
      const txt = fmtCallStatus(WA.activeCall);
      if (refs.callStatusTxt) refs.callStatusTxt.textContent = txt;
      if (refs.callMiniTime) refs.callMiniTime.textContent = txt;
    }, 1000);
  }

  function startOutgoingCall(jid, video) {
    if (!jid) return;
    Sound.play('click');
    WaSound.startRingback();
    const chat = WA.chatMap.get(jid);
    const isGroup = !!(chat?.isGroup || jid.endsWith('@g.us'));
    WA.activeCall = {
      callId: '',
      state: 'calling',
      chatJid: jid,
      title: chat?.name || jid.split('@')[0],
      avatar: chat?.avatar || WA.avatars.get(jid) || '',
      isGroup,
      isVideo: !!video,
      muted: false,
      deafened: false,
      cameraOn: !!video,
      minimized: false,
      startedAt: 0,
      participants: [],
      peerVideoOn: false,
      upgradeRequestFrom: null,
    };
    renderCallUi();
    if (video) startLocalCameraCapture();
    waSend('callStart', { jid, video: !!video });
  }

  function renderCallUi() {
    const c = WA.activeCall;
    if (!c || !drawerEl) {
      if (callMiniSlot) callMiniSlot.innerHTML = '';
      if (callStageEl) { callStageEl.remove(); callStageEl = null; }
      refs.callStatusTxt = null;
      refs.callMiniTime = null;
      refs.callRemoteCanvas = null;
      refs.callPipVideo = null;
      refs.callStage = null;
      clearInterval(callTimerId);
      return;
    }
    ensureCallTimer();

    if (c.minimized) {
      if (callStageEl) { callStageEl.remove(); callStageEl = null; refs.callStage = null; refs.callStatusTxt = null; refs.callRemoteCanvas = null; refs.callPipVideo = null; }
      if (callMiniSlot) {
        callMiniSlot.innerHTML = '';
        const tm = h('span.wa-call-mini-time', null, fmtCallStatus(c));
        refs.callMiniTime = tm;
        callMiniSlot.append(h('div.wa-call-mini', {
          onclick: () => { c.minimized = false; renderCallUi(); },
        },
          h('span.wa-call-mini-dot'),
          h('span.wa-call-mini-txt', null, `${c.title} · ${c.isGroup ? 'Grupo' : (c.isVideo ? 'Vídeo' : 'Voz')}`),
          tm,
          h('button.wa-ib.sm' + (c.muted ? '.danger' : ''), {
            title: c.muted ? 'Ativar microfone' : 'Silenciar microfone',
            onclick: (e) => { e.stopPropagation(); c.muted = !c.muted; waSend('callMute', { muted: c.muted }); renderCallUi(); },
          }, svgEl(c.muted ? WI.micOff : WI.mic)),
          h('button.wa-ib.sm.danger', {
            title: 'Encerrar ligação',
            onclick: (e) => { e.stopPropagation(); waSend('callHangup'); },
          }, svgEl(WI.phoneOff)),
        ));
      }
      return;
    }

    if (callMiniSlot && callMiniSlot.childNodes.length) {
      callMiniSlot.innerHTML = '';
      refs.callMiniTime = null;
    }

    // Monta o palco da chamada UMA única vez e apenas atualiza em-place (zero flicker/piscar!)
    if (!callStageEl || !refs.callStage) {
      const topAvatarWrap = h('div');
      const topTitle = h('div.wa-call-top-title');
      const stTxt = h('div.wa-call-top-sub');
      refs.callStatusTxt = stTxt;

      const upgSlot = h('div');
      const bodySlot = h('div', { style: 'width:100%;height:100%;display:flex;align-items:center;justify-content:center' });
      const pip = h('video.wa-call-pip', { autoplay: true, playsinline: true, muted: true, style: 'display:none' });
      refs.callPipVideo = pip;

      const mid = h('div.wa-call-mid', null, upgSlot, bodySlot, pip);

      const muteBtn = h('button.wa-cd-btn', {
        onclick: () => {
          const cur = WA.activeCall; if (!cur) return;
          Sound.play('toggle');
          cur.muted = !cur.muted;
          waSend('callMute', { muted: cur.muted });
          renderCallUi();
        },
      });
      const camBtn = h('button.wa-cd-btn', {
        onclick: () => {
          const cur = WA.activeCall; if (!cur) return;
          Sound.play('toggle');
          cur.cameraOn = !cur.cameraOn;
          waSend('callCamera', { on: cur.cameraOn });
          if (cur.cameraOn) startLocalCameraCapture();
          else stopLocalCameraCapture();
          renderCallUi();
        },
      }, svgEl(WI.video));
      const deafBtn = h('button.wa-cd-btn', {
        onclick: () => {
          const cur = WA.activeCall; if (!cur) return;
          Sound.play('toggle');
          cur.deafened = !cur.deafened;
          waSend('callDeafen', { deafened: cur.deafened });
          renderCallUi();
        },
      });
      const hangupBtn = h('button.wa-cd-btn.hangup', {
        title: 'Encerrar ligação',
        onclick: () => { Sound.play('close'); waSend('callHangup'); },
      }, svgEl(WI.phoneOff));

      const dock = h('div.wa-call-dock', null, muteBtn, camBtn, deafBtn, hangupBtn);

      callStageEl = h('div.wa-call-stage', null,
        h('div.wa-call-top', null,
          topAvatarWrap,
          h('div', { style: 'flex:1;min-width:0' }, topTitle, stTxt),
          h('button.wa-ib', { title: 'Minimizar para continuar conversando', onclick: () => { if (WA.activeCall) { WA.activeCall.minimized = true; renderCallUi(); } } }, svgEl(WI.minimize)),
        ),
        mid,
        dock,
      );
      refs.callStage = {
        topAvatarWrap, topTitle, stTxt, upgSlot, bodySlot, muteBtn, camBtn, deafBtn,
        lastTopKey: '', lastUpgKey: null, lastBodyMode: '', lastRosterSig: '', lastMuted: null, lastDeaf: null,
      };
      drawerEl.append(callStageEl);
    }

    const st = refs.callStage;
    const topKey = `${c.chatJid}|${c.title}|${c.avatar}`;
    if (st.lastTopKey !== topKey) {
      st.lastTopKey = topKey;
      st.topAvatarWrap.innerHTML = '';
      st.topAvatarWrap.append(avatarNode(c.chatJid, c.title, 'xs', c.avatar));
      st.topTitle.textContent = c.title || 'WhatsApp';
    }
    st.stTxt.textContent = fmtCallStatus(c);

    // Upgrade request banner
    const upgKey = c.upgradeRequestFrom || '';
    if (st.lastUpgKey !== upgKey) {
      st.lastUpgKey = upgKey;
      st.upgSlot.innerHTML = '';
      if (upgKey) {
        st.upgSlot.append(h('div.wa-call-upg-bar', null,
          h('span', null, `${upgKey} quer mudar para vídeo`),
          UI.button('Aceitar', {
            variant: 'primary', size: 'sm',
            onClick: () => {
              const cur = WA.activeCall; if (!cur) return;
              cur.upgradeRequestFrom = null; cur.cameraOn = true; cur.isVideo = true;
              waSend('callCamera', { on: true }); startLocalCameraCapture(); renderCallUi();
            },
          }),
          UI.button('Agora não', { size: 'sm', onClick: () => { if (WA.activeCall) { WA.activeCall.upgradeRequestFrom = null; renderCallUi(); } } }),
        ));
      }
    }

    // Corpo central (vídeo remoto / grade grupo / avatar hero) — só recria se modo ou roster mudar
    const parts = c.participants || [];
    const bodyMode = c.peerVideoOn ? 'video' : (c.isGroup && parts.length ? 'roster' : 'hero');
    const rosterSig = bodyMode === 'roster'
      ? parts.map((p) => `${p.jid}|${p.name}|${p.state}|${p.avatar ? 1 : 0}`).join(';')
      : (bodyMode === 'hero' ? `${c.chatJid}|${c.title}|${c.isGroup}|${c.avatar}` : 'video');

    if (st.lastBodyMode !== bodyMode || st.lastRosterSig !== rosterSig) {
      st.lastBodyMode = bodyMode;
      st.lastRosterSig = rosterSig;
      st.bodySlot.innerHTML = '';
      refs.callRemoteCanvas = null;
      if (bodyMode === 'video') {
        const cv = h('canvas.wa-call-remote-canvas');
        refs.callRemoteCanvas = cv;
        st.bodySlot.append(cv);
      } else if (bodyMode === 'roster') {
        const roster = h('div.wa-call-roster');
        for (const p of parts) {
          roster.append(h('div.wa-call-tile', null,
            avatarNode(p.jid, p.name, 'md', p.avatar),
            h('div.wa-call-tile-name', null, p.name || p.jid),
            h('div.wa-call-tile-st', null, p.state || 'Na chamada'),
          ));
        }
        st.bodySlot.append(roster);
      } else {
        st.bodySlot.append(h('div.wa-call-avatar-hero', null,
          avatarNode(c.chatJid, c.title, 'lg', c.avatar),
          h('div', { style: 'font:600 18px/1.2 var(--font-d)' }, c.title),
          h('div.wa-hint', null, c.isGroup ? 'Ligação em grupo criptografada ponta a ponta' : 'Ligação criptografada ponta a ponta'),
        ));
      }
    }

    // PIP da câmera local
    if (refs.callPipVideo) {
      if (c.cameraOn && camStream) {
        if (refs.callPipVideo.srcObject !== camStream) refs.callPipVideo.srcObject = camStream;
        refs.callPipVideo.style.display = '';
      } else {
        refs.callPipVideo.style.display = 'none';
      }
    }

    // Botões do dock
    if (st.lastMuted !== !!c.muted) {
      st.lastMuted = !!c.muted;
      st.muteBtn.classList.toggle('off', !!c.muted);
      st.muteBtn.title = c.muted ? 'Ativar microfone' : 'Silenciar microfone';
      st.muteBtn.innerHTML = '';
      st.muteBtn.append(svgEl(c.muted ? WI.micOff : WI.mic));
    }
    st.camBtn.classList.toggle('on', !!c.cameraOn);
    st.camBtn.title = c.cameraOn ? 'Desligar câmera' : 'Ligar câmera';
    if (st.lastDeaf !== !!c.deafened) {
      st.lastDeaf = !!c.deafened;
      st.deafBtn.classList.toggle('off', !!c.deafened);
      st.deafBtn.title = c.deafened ? 'Ativar áudio' : 'Silenciar alto-falante';
      st.deafBtn.innerHTML = '';
      st.deafBtn.append(svgEl(c.deafened ? WI.headphoneOff : WI.headphones));
    }
  }

  function openForwardModal(m) {
    let q = '';
    const listEl = h('div.wa-modal-list');
    const draw = () => {
      listEl.innerHTML = '';
      const filtered = WA.chats.filter((c) => !q || (c.name || c.jid).toLowerCase().includes(q.toLowerCase())).slice(0, 35);
      for (const c of filtered) {
        listEl.append(h('div.wa-part-row', {
          onclick: () => { waSend('forward', { fromJid: m.chat, msgId: m.id, toJid: c.jid }); closeModal(); },
        }, avatarNode(c.jid, c.name, 'sm', c.avatar), h('span.wa-part-name', null, c.name || c.jid)));
      }
    };
    const inp = UI.field({ placeholder: 'Filtrar conversa de destino…', icon: WI.search, autofocus: true, onInput: (v) => { q = v; draw(); } });
    draw();
    showModal('Encaminhar mensagem', [inp, listEl, h('div.wa-modal-acts', null, UI.button('Cancelar', { onClick: closeModal }))]);
  }

  function openConfirmLogout() {
    showModal('Desconectar WhatsApp?', [
      UI.note('Isso desvincula este dispositivo e apaga o cache local de conversas do Solas.'),
      h('div.wa-modal-acts', null,
        UI.button('Cancelar', { onClick: closeModal }),
        UI.button('Desconectar', { variant: 'danger', icon: WI.logOut, onClick: () => { closeModal(); waSend('logout'); } }),
      ),
    ]);
  }

  function openLightbox(url, filename = 'imagem.jpg', { isVideo = false, viewOnce = false } = {}) {
    if (!lightboxEl) return;
    lightboxEl.innerHTML = '';
    const mediaEl = isVideo ? h('video', { src: url, controls: true, autoplay: true }) : h('img', { src: url });
    lightboxEl.append(
      mediaEl,
      h('div.wa-lb-bar', null,
        viewOnce ? UI.badge('Visualização única', '') : h('a.wa-btn.primary', { href: url, download: filename, style: 'text-decoration:none' }, svgEl(WI.download), h('span', null, 'Salvar')),
        UI.button('Fechar', { onClick: closeLightbox }),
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
    for (const jid of Array.from(WA.chatMap.keys())) {
      if (!valid.has(jid)) {
        WA.chatMap.delete(jid);
        chatItemNodes.delete(jid);
      }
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

    const byId = new Map(freshMsgs.map((m) => [m.id, m]));
    for (const line of refs.feed.querySelectorAll('.wa-msg-line[data-mid]')) {
      const m = byId.get(line.getAttribute('data-mid'));
      if (!m) continue;
      const sn = line.querySelector('.wa-sender');
      if (sn && m.senderName && sn.textContent !== m.senderName) {
        sn.textContent = m.senderName;
        sn.dataset.sender = m.sender;
        sn.style.color = senderColor(m.sender || m.senderName);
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

  /* ── Área de IA: confirmação de envio pedida por um agente ── */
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
      case 'qr': { WA.phase = 'pair'; WA.qrExpired = false; WA.qrDataUrl = d.dataUrl || ''; WA.pairError = ''; if (WA.open) renderAll(); break; }
      case 'qrExhausted': { WA.qrExpired = true; WA.pairError = d.msg || ''; if (WA.open) renderAll(); break; }
      case 'pairCode': { WA.phase = 'pair'; WA.pairTab = 'phone'; WA.pairCode = d.code || ''; WA.pairBusy = false; WA.pairError = ''; if (WA.open) renderAll(); break; }
      case 'pairError': { WA.pairBusy = false; WA.pairError = d.msg || 'Erro no pareamento'; if (WA.open) renderAll(); break; }
      case 'snapshot':
      case 'ready': {
        const wasPair = WA.phase !== 'ready';
        WA.phase = 'ready'; WA.hasSaved = true; WA.qrDataUrl = ''; WA.pairCode = ''; WA.qrExpired = false;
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
          renderFilters(); renderChatList();
          if (WA.activeJid) { refreshHeaderSub(); renderPinBanner(); }
          requestBatchAvatars();
        }
        renderRailButton();
        break;
      }
      case 'chatUpsert': {
        upsertChat(d);
        if (WA.open && WA.phase === 'ready') {
          renderFilters(); renderChatList();
          if (WA.activeJid === d.jid) {
            refreshHeaderSub();
            renderPinBanner();
            if (WA.sidePane === 'info') renderSidePaneSlot();
          }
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
          if (WA.open && WA.activeJid === d.jid) { refreshHeaderSub(); if (WA.sidePane === 'info') renderSidePaneSlot(); }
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
      case 'selectChat': { if (d.jid) selectChat(d.jid, { forceReload: true }); break; }
      case 'messages': {
        const fresh = Array.isArray(d.messages) ? d.messages : [];
        // Se pedimos por um JID alias (@lid) e o Rust retornou o JID canônico, atualiza activeJid!
        if (d.requestedJid && WA.activeJid === d.requestedJid && d.jid && d.jid !== d.requestedJid) {
          WA.activeJid = d.jid;
        }
        WA.messages.set(d.jid, fresh);
        if (WA.open && WA.activeJid === d.jid) {
          // Compara contra o DOM REAL renderizado (nunca contra o array WA.messages!)
          const domNodes = refs.feed ? refs.feed.querySelectorAll('.wa-msg-line[data-mid]') : [];
          const domLastId = domNodes.length ? domNodes[domNodes.length - 1].getAttribute('data-mid') : '';
          const freshLastId = fresh.length ? fresh[fresh.length - 1].id : '';
          const domMatches = WA.renderedFeedJid === d.jid && domNodes.length === fresh.length && domLastId === freshLastId && fresh.length > 0;
          if (domMatches) patchMessageNamesAndAvatars(d.jid, fresh);
          else renderFullFeed();
          if (pendingJumpMsgId) {
            const target = pendingJumpMsgId;
            pendingJumpMsgId = null;
            setTimeout(() => jumpToQuoted(target), 40);
          }
        }
        break;
      }
      case 'messagesPatch': {
        patchMessageNamesAndAvatars(d.jid, d.messages);
        break;
      }
      case 'starredMessages': {
        WA.starredList = Array.isArray(d.messages) ? d.messages : [];
        if (WA.sidePane === 'starred') renderSidePaneSlot();
        break;
      }
      case 'messageInfo': {
        renderMessageInfoBody(d);
        break;
      }
      case 'contactsList': {
        WA.contacts = Array.isArray(d.contacts) ? d.contacts : [];
        if (refs.paintNewChatContacts) refs.paintNewChatContacts();
        if (refs.paintSendContacts) refs.paintSendContacts();
        break;
      }
      case 'stickersList': {
        WA.stickers = Array.isArray(d.stickers) ? d.stickers : [];
        for (const s of WA.stickers) if (s.dataUrl) WA.stickerUrls.set(s.hash, s.dataUrl);
        if (WA.pickerOpen === 'sticker') renderComposerPopups();
        break;
      }
      case 'stickerReady': {
        if (d.hash && d.dataUrl) {
          WA.stickerUrls.set(d.hash, d.dataUrl);
          if (WA.pickerOpen === 'sticker') renderComposerPopups();
        }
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

        const viewingThis = WA.open && WA.activeJid === msg.chat && WA.renderedFeedJid === msg.chat;
        if (viewingThis && !msg.fromMe) {
          if (d.live && !msg.reaction) WaSound.play('incoming', 0.75);
          const c = WA.chatMap.get(msg.chat); if (c) c.unread = 0;
          waSend('markRead', { jid: msg.chat });
        } else {
          // Marca o feed como dirty para recarregar imediatamente quando o usuário abrir!
          WA.feedDirty.add(msg.chat);
          if (d.live && !msg.fromMe) {
            const chat = WA.chatMap.get(msg.chat);
            if (!chat?.muted) {
              WaSound.play('notify');
              const isGroup = !!chat?.isGroup;
              const kindLabel = { image: 'Foto', video: 'Vídeo', audio: 'Áudio', ptt: 'Áudio', document: 'Documento', sticker: 'Figurinha', poll: 'Enquete', event: 'Evento', contact: 'Contato', pix: 'Pix' };
              const sender = msg.senderName || chat?.name || 'WhatsApp';
              const title = isGroup ? sender : (chat?.name || sender);
              const meta = isGroup ? (chat?.name || 'Grupo') : '';
              const body = msg.media?.viewOnce ? 'Visualização única' : (msg.text || (msg.media ? (kindLabel[msg.kind] || 'Nova mídia') : (kindLabel[msg.kind] || 'Nova mensagem')));
              const avatar = isGroup
                ? (avatarUrlFor(msg.chat, chat?.avatar || '') || avatarUrlFor(msg.sender, msg.senderAvatar || ''))
                : avatarUrlFor(msg.chat, msg.senderAvatar || chat?.avatar || '');
              send({ t: 'whatsappNotify', title, meta, sub: body.slice(0, 140), avatar, jid: msg.chat });
            }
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
            if (WA.sidePane === 'info') renderSidePaneSlot();
          }
        }
        if (WA.sidePane === 'starred') waSend('getStarred', { jid: WA.starredScope });
        break;
      }
      case 'receipts': {
        const list = WA.messages.get(d.jid);
        if (list && Array.isArray(d.items)) {
          const byId = new Map(d.items.map((x) => [x.id, x]));
          for (const m of list) {
            const it = byId.get(m.id);
            if (!it) continue;
            m.status = Math.max(m.status || 0, it.status || 0);
            m.readCount = it.readCount;
            m.deliveredCount = it.deliveredCount;
            if (WA.open && WA.activeJid === d.jid && refs.feed) {
              const tickEl = refs.feed.querySelector(`.wa-msg-line[data-mid="${CSS.escape(m.id)}"] .wa-ticks`);
              if (tickEl) {
                tickEl.replaceChildren(tickSvg(m.status));
                tickEl.classList.toggle('read', m.status >= 3);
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
        if (d.dataUrl) {
          if (WA.mediaUrls.has(d.msgId)) WA.mediaUrls.delete(d.msgId);
          WA.mediaUrls.set(d.msgId, d.dataUrl);
          while (WA.mediaUrls.size > 64) {
            const oldest = WA.mediaUrls.keys().next().value;
            if (oldest === undefined) break;
            WA.mediaUrls.delete(oldest);
          }
        }
        if (WA.pendingViewOnceId === d.msgId && d.dataUrl) {
          WA.pendingViewOnceId = null;
          const m = (WA.messages.get(d.jid) || []).find((x) => x.id === d.msgId);
          if (m) openViewOnceViewer(m, d.dataUrl);
        }
        if (WA.open && WA.activeJid === d.jid) patchSingleMessage(d.jid, d.msgId);
        break;
      }
      case 'mediaFailed': {
        WA.mediaLoading.delete(d.msgId);
        WA.mediaFailed.add(d.msgId);
        if (WA.autoplayAudioId === d.msgId) WA.autoplayAudioId = null;
        if (WA.autoplayVideoId === d.msgId) WA.autoplayVideoId = null;
        if (WA.pendingViewOnceId === d.msgId) WA.pendingViewOnceId = null;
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
      case 'callIncoming': {
        WA.incomingCall = d;
        startRingtone();
        renderIncomingCallCard();
        send({ t: 'whatsappNotify', title: d.title || 'WhatsApp', meta: d.isVideo ? 'Chamada de vídeo' : 'Chamada de voz', sub: d.subtitle || 'Tocando…', avatar: d.avatar || '', jid: d.chatJid || '' });
        break;
      }
      case 'callNotice': {
        toast(`Ligação em grupo iniciada em ${d.title || 'grupo'}`);
        break;
      }
      case 'callState': {
        if (WaSound.loopName === 'ring') stopRingtone();
        WA.incomingCall = null;
        renderIncomingCallCard();
        const prev = WA.activeCall;
        WA.activeCall = {
          callId: d.callId || prev?.callId || '',
          state: d.state || 'calling',
          chatJid: d.chatJid || prev?.chatJid || '',
          title: d.title || prev?.title || 'WhatsApp',
          avatar: d.avatar || prev?.avatar || '',
          isGroup: !!d.isGroup,
          isVideo: !!d.isVideo,
          muted: !!d.muted,
          deafened: !!d.deafened,
          cameraOn: !!d.cameraOn,
          minimized: prev ? !!prev.minimized : false,
          startedAt: d.state === 'connected' ? (prev?.startedAt || Date.now()) : (prev?.startedAt || 0),
          participants: prev?.participants || [],
          peerVideoOn: prev?.peerVideoOn || false,
          upgradeRequestFrom: prev?.upgradeRequestFrom || null,
        };
        if (WA.activeCall.cameraOn) startLocalCameraCapture();
        if (WA.activeCall.state === 'calling' || WA.activeCall.state === 'ringing') { if (WaSound.loopName !== 'ringback') WaSound.startRingback(); }
        else WaSound.stopLoop();
        renderCallUi();
        break;
      }
      case 'callConnected': {
        WaSound.stopLoop();
        if (WA.activeCall) {
          WA.activeCall.state = 'connected';
          if (!WA.activeCall.startedAt) WA.activeCall.startedAt = Date.now();
          renderCallUi();
        }
        break;
      }
      case 'callCameraState': {
        if (WA.activeCall) {
          WA.activeCall.cameraOn = !!d.cameraOn;
          if (WA.activeCall.cameraOn) startLocalCameraCapture();
          else stopLocalCameraCapture();
          renderCallUi();
        }
        break;
      }
      case 'callPeerVideo': {
        if (WA.activeCall) {
          if (d.state === 'upgrade_request') {
            WA.activeCall.upgradeRequestFrom = d.name || 'Contato';
          } else if (d.state === 'enabled') {
            WA.activeCall.peerVideoOn = true;
            WA.activeCall.isVideo = true;
          } else if (d.state === 'disabled' || d.state === 'paused') {
            WA.activeCall.peerVideoOn = false;
            stopRemoteVideoDecoder();
          }
          renderCallUi();
        }
        break;
      }
      case 'callRequestKeyframe': {
        forceNextKeyframe = true;
        break;
      }
      case 'callVideoRx': {
        feedRemoteVideoChunk(d);
        break;
      }
      case 'callGroupUpdate': {
        if (WA.activeCall) {
          WA.activeCall.participants = Array.isArray(d.participants) ? d.participants : [];
          renderCallUi();
        }
        break;
      }
      case 'callEnded': {
        stopRingtone();
        let matched = false;
        if (WA.incomingCall && (!d.callId || WA.incomingCall.callId === d.callId)) {
          WA.incomingCall = null;
          renderIncomingCallCard();
          matched = true;
        }
        if (WA.activeCall && (!d.callId || !WA.activeCall.callId || WA.activeCall.callId === d.callId)) {
          stopLocalCameraCapture();
          stopRemoteVideoDecoder();
          WA.activeCall = null;
          renderCallUi();
          matched = true;
        }
        if (matched) WaSound.hangup();
        if (matched && d.reason) toast(d.reason);
        break;
      }
      case 'loggedOut': {
        WA.phase = 'pair'; WA.hasSaved = false; WA.connState = 'disconnected'; WA.shellBuilt = false;
        WA.chats = []; WA.chatMap.clear(); WA.messages.clear(); WA.avatars.clear(); WA.activeJid = null;
        chatItemNodes.clear(); WA.qrDataUrl = ''; WA.pairCode = ''; WA.sidePane = null;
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
    if (WA.pickerOpen || WA.clipOpen) { WA.pickerOpen = false; WA.clipOpen = false; renderComposerPopups(); return true; }
    if (WA.inChatSearch) { toggleInChatSearch(); return true; }
    if (WA.sidePane) { WA.sidePane = null; renderSidePaneSlot(); refs.globalStarBtn?.classList.remove('active'); if (WA.activeJid) refreshChatHeader(WA.chatMap.get(WA.activeJid)); return true; }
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
      if (WA.clipOpen && refs.clipPop && !refs.clipPop.contains(e.target) && !refs.clipBtn?.contains(e.target)) {
        WA.clipOpen = false; renderComposerPopups();
      }
      if (WA.pickerOpen && refs.pickerPop && !refs.pickerPop.contains(e.target) && !refs.emojiBtn?.contains(e.target)) {
        WA.pickerOpen = false; renderComposerPopups();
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
    openChat: (jid) => { open(); if (jid) selectChat(jid, { forceReload: true }); },
    isOpen: () => WA.open,
    aiReadOnly: () => !!WA.aiReadOnly,
    isFloatingOpen: () => WA.open && !isDocked(),
    isDockedOpen: () => WA.open && isDocked(),
    isLightboxOpen: () => !!lightboxEl?.classList.contains('on') || !!WA.incomingCall,
    dockedWidth: () => (WA.open && isDocked() ? currentWidth() + 8 : 0),
    iconSvg: WI.wa,
  };
})();

'use strict';
/* ═══════════════════════════ Solas — Área de IA (Studio Minimal) ═══════════════════════════
 * Interface limpa, profissional e nativa do Solas Browser:
 * - Sidebar minimalista com Circular Quota Gauges animados (100% = cheio/pronto)
 * - Estado inicial centrado e calmo; feed editorial com timeline compacta de ações agênticas
 * - Seletor de Assinatura + Modelo com quota ao vivo, controle de esforço (Rápido/Médio/Alto)
 * - Links locais clicáveis no Markdown e renomeação inline (zero window.prompt)
 */

const AiUI = (() => {
  const AI = {
    open: false,
    booted: false,
    shellBuilt: false,
    sideCollapsed: false,
    searchOpen: false,
    view: 'chat', // 'chat' | 'schedules' | 'skills' | 'connections' | 'settings'

    accounts: [],
    projects: [],
    agents: [],
    side: {}, // ordem manual da barra lateral
    teamMemoryCount: 0,
    conversations: [],
    schedules: [],
    runningScheduleIds: new Set(),
    schedQuery: '',
    schedFilter: 'all',
    schedExpandedRuns: new Set(),
    schedModal: null,
    schedConfirmDel: '',
    skills: [],
    externalSkills: [],
    skillsScanning: false,
    skillsMigratingPath: '',
    skillsMigratingAll: false,
    skillQuery: '',
    skillFilter: 'all',
    skillExtFilter: 'all',
    skillModal: null,
    skillConfirmDel: '',
    activeAgentId: '',
    agentModal: null,
    agentBrain: null,
    agentConfirmDel: '',
    connections: [],
    localMcps: [],
    systemInfo: {
      cli: { claude: { installed: false }, codex: { installed: false }, antigravity: { installed: false } },
      detected: [],
    },
    defaultCwd: '',

    activeConvId: null,
    activeConv: null,
    activeProjectId: '',
    selectedAccountId: '',
    selectedModel: '',
    draftCwd: '',
    draftPermMode: 'agent',
    draftEffort: 'medium',
    ultraEfficient: false,

    runningConvs: new Set(),
    doneUnseen: new Set(), // terminaram enquanto você olhava outra conversa
    actAll: new Set(), // turnos ao vivo com todas as etapas à mostra
    questions: new Map(), // id da solicitação → pergunta e rascunho enquanto a IA aguarda
    ctxCompacting: new Set(),
    rotationDisabled: new Set(),
    projectSkills: [],
    projectSkillsKey: '',
    projectSkillsReq: { key: '', at: 0 },
    projShown: new Map(), // projectId -> quantos chats mostrar (padrão 5, +5 por clique)
    searchQuery: '',
    atBottom: true,

    authLive: null,
    renamingAccId: null,
    projModal: null,

    connQuery: '',
    connCat: '',
    connBusy: '',
    connAuthLive: null,
    connExpanded: '',
    connError: '',
    connErrorKind: '',
    connConfirmDis: '',
    connSheetKind: '',

    popoverEl: null,
    popoverKind: null, // 'model' | 'quota' | 'perm' | 'effort'
    mention: null, // { el, trigger, query, anchorNode, startOffset, endOffset, items, activeIdx }
    modalEl: null,
    ctxEl: null,

    pendingAttachments: [],
    draftAttachments: new Map(),
    savedDrafts: new Map(),
    queues: new Map(),
    dragDepth: 0,
    lightbox: null,
    loadedImgUrls: new Set(),
    imgDims: new Map(),
    pendingCopyReqs: new Map(),
  };

  let drawerEl = null, scrimEl = null, lightboxEl = null;
  let refs = {};
  let quotaTimer = 0;
  let schedTickTimer = 0;
  let streamRaf = 0;
  let streamTimer = 0;
  let lastStreamFlush = 0;
  let dirtyMsgIds = new Set();
  let beamAnims = [], beamSize = '', beamFocused = false;

  const PERM_MODES = [
    { id: 'agent', label: 'Agente', desc: 'Executa comandos e manipula arquivos no PC', icon: ICONS.terminal },
    { id: 'readonly', label: 'Leitura', desc: 'Apenas lê e responde sem alterar o sistema', icon: ICONS.eye },
  ];

  const PROJECT_COLORS = [
    { id: '', label: 'Padrão' },
    { id: '#eab308', label: 'Amarelo' },
    { id: '#22c55e', label: 'Verde' },
    { id: '#3b82f6', label: 'Azul' },
    { id: '#f97316', label: 'Laranja' },
    { id: '#ec4899', label: 'Rosa' },
    { id: '#a855f7', label: 'Roxo' },
    { id: '#06b6d4', label: 'Ciano' },
    { id: '#ef4444', label: 'Vermelho' },
    { id: '#10b981', label: 'Esmeralda' },
  ];

  const PROJECT_ICONS = [
    'folder', 'code', 'globe', 'terminal', 'brain', 'skull', 'orb', 'rocket', 'gamepad',
    'layers', 'database', 'book', 'palette', 'flame', 'shield', 'music', 'compass', 'star',
  ];

  const AGENT_ICONS = [
    'crown', 'bot', 'brain', 'sparkles', 'code', 'terminal', 'rocket', 'shield',
    'zap', 'compass', 'database', 'book', 'palette', 'flame', 'globe', 'layers', 'star', 'orb',
  ];

  const EFFORT_RANK = { low: 0, medium: 1, high: 2, xhigh: 3, max: 4, ultra: 5 };

  function effortLabelFor(id) {
    const map = { low: 'Low', medium: 'Medium', high: 'High', xhigh: 'Extra', max: 'Max', ultra: 'Ultra' };
    return map[id] || (id ? id[0].toUpperCase() + id.slice(1) : '');
  }

  function aiSend(op, extra = {}) { send({ t: 'ai', op, ...extra }); }
  function providerIcon(p) { if (p === 'lmstudio') return ICONS.cpu; return p === 'codex' ? ICONS.codex : p === 'antigravity' ? ICONS.antigravity : ICONS.claude; }
  function providerTitle(p) { if (p === 'lmstudio') return 'LM Studio'; return p === 'codex' ? 'OpenAI Codex' : p === 'antigravity' ? 'Antigravity' : 'Claude Code'; }

  function quotaColor(pct) {
    if (pct == null || Number.isNaN(pct)) return 'var(--ai-text3)';
    if (pct >= 50) return 'var(--ai-ok)';
    if (pct >= 20) return 'var(--ai-warn)';
    return 'var(--ai-low)';
  }

  function normPerm(raw) { return raw === 'readonly' ? 'readonly' : 'agent'; }

  function resolveEffortForModel(mdl, requested) {
    const levels = Array.isArray(mdl?.effortLevels) ? mdl.effortLevels : [];
    if (!levels.length) return { levels: [], current: null, idx: -1 };
    let idx = levels.findIndex((l) => l.id === requested);
    if (idx < 0 && requested && requested in EFFORT_RANK) {
      // Ao trocar de modelo (ex.: Ultra -> modelo que vai até Max), encaixa no nível mais próximo!
      const targetR = EFFORT_RANK[requested];
      let bestI = 0, bestDiff = 999;
      levels.forEach((l, i) => {
        const r = l.id in EFFORT_RANK ? EFFORT_RANK[l.id] : i;
        const d = Math.abs(r - targetR);
        if (d < bestDiff) { bestDiff = d; bestI = i; }
      });
      idx = bestI;
    }
    if (idx < 0 && mdl?.defaultEffort) {
      idx = levels.findIndex((l) => l.id === mdl.defaultEffort);
    }
    if (idx < 0) idx = 0;
    return { levels, current: levels[idx], idx };
  }

  function activeEffortConfig() {
    const acc = findAccount(AI.selectedAccountId);
    const mdl = findModelInfo(acc, AI.selectedModel);
    const raw = AI.activeConv?.effort || AI.draftEffort || mdl?.defaultEffort || 'medium';
    return resolveEffortForModel(mdl, raw);
  }

  function commitEffort(effortId) {
    if (!effortId) return;
    AI.draftEffort = effortId;
    settings.aiLastEffort = effortId;
    save('settings');
    if (AI.activeConv) {
      AI.activeConv.effort = effortId;
      aiSend('updateConv', { convId: AI.activeConv.id, effort: effortId });
    }
    const ag = activeAgent();
    if (ag) {
      ag.effort = effortId;
      aiSend('updateAgent', { agentId: ag.id, effort: effortId });
    }
  }

  function folderBasename(p) {
    if (!p) return 'Pasta pessoal';
    const clean = p.replace(/[\\/]+$/, '');
    const parts = clean.split(/[\\/]/);
    return parts[parts.length - 1] || clean;
  }

  /* ───────────────────────────── helpers de mídia & anexos ───────────────────────────── */

  function fmtBytes(n) {
    const v = Number(n || 0);
    if (!v || v < 1024) return `${Math.max(0, Math.round(v))} B`;
    if (v < 1024 * 1024) return `${(v / 1024).toFixed(1)} KB`;
    if (v < 1024 * 1024 * 1024) return `${(v / (1024 * 1024)).toFixed(1)} MB`;
    return `${(v / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  function encodeBase64UrlUtf8(str) {
    const bytes = new TextEncoder().encode(String(str || ''));
    let bin = '';
    for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
    return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  }

  function safeDecodeUri(s) {
    try { return decodeURIComponent(s); } catch { return s; }
  }

  function normalizeLocalPath(raw) {
    let s = String(raw || '').trim();
    if (s.startsWith('<') && s.endsWith('>')) s = s.slice(1, -1).trim();
    if (/^file:\/\/\//i.test(s)) s = safeDecodeUri(s.replace(/^file:\/\/\/?/i, ''));
    else if (/^file:\/\//i.test(s)) s = safeDecodeUri(s.replace(/^file:\/\//i, ''));
    if (/^\/[a-zA-Z]:[\\/]/.test(s)) s = s.slice(1);
    return s;
  }

  function isAbsoluteWinPath(s) {
    return /^[a-zA-Z]:[\\/]/.test(String(s || ''));
  }

  function isRemoteUrl(s) {
    return /^https?:\/\//i.test(String(s || '').trim());
  }

  function isDataImageUri(s) {
    return /^data:image\//i.test(String(s || '').trim());
  }

  function resolveMediaTarget(rawTarget) {
    const t = String(rawTarget || '').trim().replace(/^<|>$/g, '').trim();
    if (!t) return null;
    if (isRemoteUrl(t)) return { source: 'url', src: t, url: t };
    if (isDataImageUri(t) || /^data:(audio|video)\//i.test(t)) return { source: 'data', src: t, url: t };
    const norm = normalizeLocalPath(t);
    if (isAbsoluteWinPath(norm)) {
      return { source: 'local', src: norm, url: aiMediaUrl(norm) };
    }
    if (!t.startsWith('#') && !t.includes('://') && /\.(png|jpe?g|jfif|webp|gif|bmp|svg|avif|ico|tiff?|mp3|wav|ogg|opus|m4a|aac|flac|weba|mp4|m4v|webm|mov|ogv|glb|gltf|obj|stl|ply|csv|tsv)$/i.test(t.split(/[?#]/)[0])) {
      const base = (effectiveCwd() || '').replace(/[\\/]+$/, '');
      if (base) {
        const joined = `${base}\\${t.replace(/^\.[\\/]/, '').replace(/\//g, '\\')}`;
        return { source: 'local', src: joined, url: aiMediaUrl(joined) };
      }
    }
    return null;
  }

  function resolveImageTarget(rawTarget) {
    return resolveMediaTarget(rawTarget);
  }

  function aiMediaUrl(localPath) {
    // ?v= muda a cada turno: arquivo sobrescrito (mesmo caminho) não reaproveita a prévia antiga do cache.
    const v = AI.activeConv?.messages?.length || 0;
    return `/__ai-media/${encodeBase64UrlUtf8(normalizeLocalPath(localPath))}?v=${v}`;
  }

  function mediaDedupeKey(source, src) {
    if (source === 'local') return normalizeLocalPath(src).replace(/\//g, '\\').toLowerCase();
    return String(src || '').trim();
  }

  function basenameOfPath(p) {
    const clean = String(p || '').split(/[?#]/)[0].replace(/[\\/]+$/, '');
    const parts = clean.split(/[\\/]/);
    return parts[parts.length - 1] || 'imagem';
  }

  function fileTypeMeta(att) {
    const ext = String(att?.ext || (att?.name || '').split('.').pop() || '').toLowerCase();
    const kind = att?.kind || '';
    if (kind === 'image' || ['png', 'jpg', 'jpeg', 'jfif', 'webp', 'gif', 'bmp', 'svg', 'avif'].includes(ext)) {
      return { icon: ICONS.image, cls: 'img', badge: (ext || 'IMG').toUpperCase() };
    }
    if (ext === 'pdf') return { icon: ICONS.fileText, cls: 'pdf', badge: 'PDF' };
    if (['xls', 'xlsx', 'csv', 'tsv', 'ods'].includes(ext)) return { icon: ICONS.grid, cls: 'sheet', badge: ext.toUpperCase() };
    if (['ppt', 'pptx'].includes(ext)) return { icon: ICONS.layers, cls: 'slide', badge: ext.toUpperCase() };
    if (kind === 'code' || ['rs', 'js', 'ts', 'tsx', 'jsx', 'py', 'go', 'json', 'html', 'css', 'sql', 'yaml', 'yml', 'toml', 'sh', 'ps1', 'c', 'cpp', 'java', 'cs'].includes(ext)) {
      return { icon: ICONS.code, cls: 'code', badge: (ext || 'CODE').toUpperCase() };
    }
    if (kind === 'audio' || ['mp3', 'wav', 'ogg', 'opus', 'm4a', 'flac'].includes(ext)) {
      return { icon: ICONS.music, cls: 'audio', badge: (ext || 'AUDIO').toUpperCase() };
    }
    if (kind === 'video' || ['mp4', 'webm', 'mov', 'mkv', 'avi'].includes(ext)) {
      return { icon: ICONS.film, cls: 'video', badge: (ext || 'VIDEO').toUpperCase() };
    }
    if (kind === 'archive' || ['zip', 'rar', '7z', 'tar', 'gz'].includes(ext)) {
      return { icon: ICONS.archive, cls: 'zip', badge: (ext || 'ZIP').toUpperCase() };
    }
    return { icon: ICONS.fileText, cls: 'doc', badge: (ext || 'ARQ').toUpperCase().slice(0, 6) };
  }

  function copySameOriginUrlAsPng(url) {
    return new Promise((resolve, reject) => {
      const img = new Image();
      img.crossOrigin = 'anonymous';
      img.onload = () => {
        try {
          const canvas = document.createElement('canvas');
          canvas.width = img.naturalWidth || img.width;
          canvas.height = img.naturalHeight || img.height;
          const ctx = canvas.getContext('2d');
          ctx.drawImage(img, 0, 0);
          canvas.toBlob(async (blob) => {
            if (!blob) { reject(new Error('Falha ao converter imagem')); return; }
            try {
              await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
              resolve();
            } catch (err) { reject(err); }
          }, 'image/png');
        } catch (err) { reject(err); }
      };
      img.onerror = () => reject(new Error('Falha ao carregar imagem'));
      img.src = url;
    });
  }

  async function copyImageItem(item) {
    if (!item) return;
    if (item.source === 'local' || item.source === 'data' || String(item.url || '').startsWith('/__ai-media/')) {
      try {
        await copySameOriginUrlAsPng(item.url || aiMediaUrl(item.src));
        toast('Imagem copiada');
        Sound.play('tick');
        return;
      } catch { /* fallback abaixo */ }
    }
    if (item.source === 'url' || isRemoteUrl(item.src)) {
      // Tenta direto primeiro; se o servidor bloquear CORS, o Rust baixa em cache local para cópia limpa
      try {
        await copySameOriginUrlAsPng(item.src);
        toast('Imagem copiada');
        Sound.play('tick');
        return;
      } catch {
        const reqId = `cp_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`;
        AI.pendingCopyReqs.set(reqId, true);
        aiSend('prepareImageCopy', { reqId, url: item.src });
        return;
      }
    }
    toast('Não foi possível copiar esta imagem');
  }

  function saveImageItem(item) {
    if (!item) return;
    const suggested = item.name || item.caption || basenameOfPath(item.src);
    aiSend('saveImage', {
      src: item.src,
      source: item.source || (isRemoteUrl(item.src) ? 'url' : 'local'),
      name: suggested,
    });
  }

  function openLightbox(items, startIdx = 0) {
    if (!lightboxEl || !items || !items.length) return;
    closePopover();
    closeMentionMenu();
    closeCtx();
    AI.lightbox = {
      items,
      idx: clamp(startIdx, 0, items.length - 1),
      zoomed: false,
    };
    renderLightbox();
    lightboxEl.classList.add('on');
    Overlay.sync({ focusPage: false });
    Sound.play('open');
  }

  function closeLightbox() {
    if (!AI.lightbox && !lightboxEl?.classList.contains('on')) return;
    AI.lightbox = null;
    if (lightboxEl) {
      lightboxEl.classList.remove('on');
      lightboxEl.replaceChildren();
    }
    Overlay.sync({ focusPage: false });
  }

  function stepLightbox(delta) {
    if (!AI.lightbox || AI.lightbox.items.length <= 1) return;
    const len = AI.lightbox.items.length;
    AI.lightbox.idx = (AI.lightbox.idx + delta + len) % len;
    AI.lightbox.zoomed = false;
    renderLightbox();
    Sound.play('tick');
  }

  function renderLightbox() {
    if (!lightboxEl || !AI.lightbox) return;
    const { items, idx, zoomed } = AI.lightbox;
    const cur = items[idx];
    if (!cur) { closeLightbox(); return; }

    lightboxEl.replaceChildren();

    const imgEl = h(`img.ai-lb-img${zoomed ? '.zoomed' : ''}`, {
      src: cur.url || (cur.source === 'local' ? aiMediaUrl(cur.src) : cur.src),
      alt: cur.caption || cur.name || 'Imagem',
      referrerpolicy: 'no-referrer',
      onclick: (e) => {
        e.stopPropagation();
        AI.lightbox.zoomed = !AI.lightbox.zoomed;
        imgEl.classList.toggle('zoomed', AI.lightbox.zoomed);
      },
    });

    const stage = h('div.ai-lb-stage', null, imgEl);
    if (items.length > 1) {
      stage.append(
        h('button.ai-lb-nav.prev', {
          title: 'Anterior (←)',
          onclick: (e) => { e.stopPropagation(); stepLightbox(-1); },
        }, svg(ICONS.chevronLeft)),
        h('button.ai-lb-nav.next', {
          title: 'Próxima (→)',
          onclick: (e) => { e.stopPropagation(); stepLightbox(1); },
        }, svg(ICONS.chevronRight)),
      );
    }

    const titleTxt = cur.caption || cur.name || basenameOfPath(cur.src);
    const bar = h('div.ai-lb-bar', { onclick: (e) => e.stopPropagation() },
      h('div.ai-lb-meta', null,
        items.length > 1 ? h('span.ai-lb-count', null, `${idx + 1} / ${items.length}`) : null,
        cur.origin ? h('span.ai-lb-origin', null, cur.origin) : null,
        h('span.ai-lb-title', { title: titleTxt }, titleTxt),
      ),
      h('div.ai-lb-acts', null,
        h('button.ai-lb-btn', {
          title: 'Copiar imagem',
          onclick: () => copyImageItem(cur),
        }, svg(ICONS.copy), h('span', null, 'Copiar')),
        h('button.ai-lb-btn.primary', {
          title: 'Salvar em Downloads',
          onclick: () => saveImageItem(cur),
        }, svg(ICONS.download), h('span', null, 'Salvar')),
        cur.source === 'local'
          ? h('button.ai-lb-btn', {
              title: 'Mostrar na pasta',
              onclick: () => send({ t: 'revealPath', path: cur.src }),
            }, svg(ICONS.folder), h('span', null, 'Pasta'))
          : null,
        cur.source === 'local'
          ? h('button.ai-lb-btn', { title: 'Guardar nos Documentos', onclick: () => Docs.saveFiles([cur.src]) }, svg(ICONS.book), h('span', null, 'Guardar'))
          : null,
        h('button.ai-lb-btn', {
          title: cur.source === 'local' ? 'Abrir no visualizador padrão' : 'Abrir em nova aba',
          onclick: () => {
            if (cur.source === 'local') send({ t: 'openPath', path: cur.src });
            else if (typeof newTab === 'function') newTab(cur.src);
          },
        }, svg(ICONS.externalLink)),
        h('button.ai-lb-btn', {
          title: 'Fechar (Esc)',
          onclick: () => closeLightbox(),
        }, svg(ICONS.x)),
      ),
    );

    lightboxEl.append(stage, bar);
  }

  function fmtRelTime(ts) {
    if (!ts) return '';
    const diff = Math.max(0, Math.floor(Date.now() / 1000) - ts);
    if (diff < 60) return 'agora';
    if (diff < 3600) return `${Math.floor(diff / 60)}m`;
    if (diff < 86400) return `${Math.floor(diff / 3600)}h`;
    const d = new Date(ts * 1000);
    return d.toLocaleDateString('pt-BR', { day: '2-digit', month: 'short' }).replace('.', '');
  }

  function fmtResetTime(raw) {
    if (!raw) return '';
    let ms = /^\d+$/.test(String(raw)) ? Number(raw) * 1000 : Date.parse(raw);
    if (!ms || Number.isNaN(ms)) return '';
    const diffSec = Math.floor((ms - Date.now()) / 1000);
    if (diffSec <= 0) return 'Reiniciando agora';
    const h = Math.floor(diffSec / 3600);
    const m = Math.floor((diffSec % 3600) / 60);
    if (h >= 24) {
      const d = new Date(ms);
      return `Reinicia ${d.toLocaleDateString('pt-BR', { weekday: 'short', day: '2-digit', month: '2-digit' })} às ${d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' })}`;
    }
    if (h > 0) return `Reinicia em ${h}h ${m}m`;
    return `Reinicia em ${Math.max(1, m)}m`;
  }

  function cleanCmdDisplay(raw) {
    let s = String(raw || '').trim();
    const m = s.match(/(?:powershell|pwsh|cmd|bash)(?:\.exe)?"?\s+.*?(?:-Command|-c|\/c)\s+([\s\S]+)$/i);
    if (m) {
      s = m[1].trim();
      if ((s.startsWith('"') && s.endsWith('"')) || (s.startsWith("'") && s.endsWith("'"))) {
        s = s.slice(1, -1);
      }
      s = s.replace(/\\"/g, '"');
    }
    return s;
  }

  function connectedAccounts() { return AI.accounts.filter((a) => a.status === 'connected'); }
  function findAccount(id) { return AI.accounts.find((a) => a.id === id) || null; }
  function findProject(id) { return id ? (AI.projects.find((p) => p.id === id) || null) : null; }
  function findAgent(id) { return id ? (AI.agents.find((a) => a.id === id) || null) : null; }
  function activeAgent() {
    const aid = AI.activeConv?.agentId || AI.activeAgentId || '';
    return findAgent(aid);
  }
  function makeAgentAvatarEl(ag, size = '') {
    const hasImg = !!(ag?.avatarData && ag.avatarData.startsWith('data:image/'));
    const cls = `span.ai-ag-av${size ? '.' + size : ''}${ag?.isRightHand ? '.rh' : ''}${hasImg ? '.has-img' : ''}`;
    const initial = (ag?.name || '').trim().slice(0, 1).toUpperCase() || 'A';
    const el = hasImg
      ? h(cls, null, h('img', { src: ag.avatarData, alt: ag.name || 'Agente' }))
      : h(cls, null, h('span.ai-ag-ini', null, initial));
    if (ag?.color) el.style.setProperty('--ag-c', ag.color);
    return el;
  }

  function pickAgentAvatarFile(onDataUrl) {
    const inp = h('input', { type: 'file', accept: 'image/*', style: 'display:none' });
    inp.addEventListener('change', () => {
      const f = inp.files?.[0];
      inp.remove();
      if (!f) return;
      const reader = new FileReader();
      reader.onload = () => {
        const img = new Image();
        img.onload = () => {
          const S = 160;
          const cv = document.createElement('canvas');
          cv.width = S; cv.height = S;
          const ctx = cv.getContext('2d');
          const minSide = Math.min(img.width, img.height);
          const sx = (img.width - minSide) / 2;
          const sy = (img.height - minSide) / 2;
          ctx.drawImage(img, sx, sy, minSide, minSide, 0, 0, S, S);
          const out = cv.toDataURL('image/webp', 0.88);
          onDataUrl(out.startsWith('data:image/') ? out : cv.toDataURL('image/jpeg', 0.88));
        };
        img.src = String(reader.result || '');
      };
      reader.readAsDataURL(f);
    });
    document.body.append(inp);
    inp.click();
  }
  function activeProject() {
    const pid = AI.activeConv?.projectId || AI.activeProjectId || '';
    return findProject(pid);
  }
  function makeProjIconEl(p) {
    const el = h('span.ai-proj-ico', null, svg(ICONS[p?.icon] || ICONS.folder));
    if (p?.color) el.style.setProperty('--proj-color', p.color);
    return el;
  }
  function effectiveCwd() {
    const proj = activeProject();
    if (proj && Array.isArray(proj.folders) && proj.folders.length) return proj.folders[0];
    return AI.activeConv?.cwd || AI.draftCwd || AI.defaultCwd;
  }
  function findModelInfo(acc, modelId) {
    if (!acc) return null;
    return (acc.models || []).find((m) => m.id === modelId) || (acc.models || [])[0] || null;
  }

  function localStatus(acc) {
    if (acc.status === 'checking') return '…';
    if (acc.status === 'empty') return 'Vazio';
    if (acc.status !== 'connected') return acc.statusDetail?.includes('protegido') ? 'Token' : 'Off';
    if (acc.models.some(m => m.local?.loaded)) return 'Pronto';
    return acc.models.some(m => m.badge === 'Disponível') ? 'Online' : 'Ocioso';
  }

  function unavailableLocal() {
    const a = findAccount(AI.selectedAccountId);
    if (!a && AI.selectedAccountId?.startsWith('lmstudio-')) return true;
    return a?.provider === 'lmstudio' && (a.status !== 'connected' || !a.models.some(m => m.id === AI.selectedModel));
  }

  function ensureSelection() {
    // Uma queda do servidor local nunca deve redirecionar o rascunho para a nuvem.
    const local = findAccount(AI.selectedAccountId);
    if (!local && AI.selectedAccountId?.startsWith('lmstudio-')) return;
    if (local?.provider === 'lmstudio') {
      if (!AI.selectedModel && local.models.length) AI.selectedModel = local.models[0].id;
      return;
    }
    const conn = connectedAccounts();
    if (!conn.length) { AI.selectedAccountId = ''; AI.selectedModel = ''; return; }
    let acc = conn.find((a) => a.id === AI.selectedAccountId);
    if (!acc) { acc = conn[0]; AI.selectedAccountId = acc.id; }
    const mdl = (acc.models || []).find((m) => m.id === AI.selectedModel) || (acc.models || [])[0];
    if (mdl) AI.selectedModel = mdl.id;
  }

  function selectAccountAndModel(accountId, modelId, { saveDefault = true } = {}) {
    const acc = findAccount(accountId);
    if (!acc) return;
    const mdl = findModelInfo(acc, modelId);
    AI.selectedAccountId = acc.id;
    AI.selectedModel = mdl ? mdl.id : (modelId || '');
    const resolved = resolveEffortForModel(mdl, AI.activeConv?.effort || AI.draftEffort || mdl?.defaultEffort || '');
    const effId = resolved.current ? resolved.current.id : '';
    if (effId) AI.draftEffort = effId;
    // Dentro de uma conversa, a troca vale só para ela (não sobrescreve o padrão das novas conversas).
    if (!AI.activeConv) rememberSel();
    if (saveDefault && !AI.activeConv) {
      settings.aiLastAccount = AI.selectedAccountId;
      settings.aiLastModel = AI.selectedModel;
      if (effId) settings.aiLastEffort = effId;
      save('settings');
    }
    if (AI.activeConv) {
      AI.activeConv.accountId = AI.selectedAccountId;
      AI.activeConv.provider = acc.provider;
      AI.activeConv.model = AI.selectedModel;
      AI.activeConv.effort = effId;
      aiSend('updateConv', {
        convId: AI.activeConv.id,
        accountId: AI.selectedAccountId,
        provider: acc.provider,
        model: AI.selectedModel,
        effort: effId,
      });
    }
    const ag = activeAgent();
    if (ag) {
      ag.accountId = AI.selectedAccountId;
      ag.provider = acc.provider;
      ag.model = AI.selectedModel;
      ag.effort = effId;
      aiSend('updateAgent', {
        agentId: ag.id,
        accountId: AI.selectedAccountId,
        model: AI.selectedModel,
        effort: effId,
      });
    }
    renderQuotaDock();
    renderComposerBar();
  }

  /* ───────────────────────────── layout & janela ───────────────────────────── */

  function isDocked() { return !!settings.aiDocked; }
  function leftOffset() {
    const rail = settings.railHidden ? 0 : 52;
    if (settings.orientation === 'side') return rail + (settings.vcollapsed ? 52 : 236);
    return rail || 8;
  }
  function topOffset() { return settings.orientation === 'side' ? 48 : 88; }
  function currentWidth() {
    const maxW = Math.max(460, innerWidth - leftOffset() - (isDocked() ? 240 : 16));
    return clamp(settings.aiWidth || 1020, 460, Math.min(1320, maxW));
  }

  function syncLayoutVars() {
    if (!drawerEl) return;
    const w = currentWidth(), l = leftOffset(), t = topOffset();
    drawerEl.style.setProperty('--ai-w', w + 'px');
    drawerEl.style.setProperty('--ai-left', (isDocked() ? l : l + 4) + 'px');
    drawerEl.style.setProperty('--ai-top', (isDocked() ? t : t + 4) + 'px');
    drawerEl.classList.toggle('docked', isDocked());
    drawerEl.classList.toggle('narrow', w < 800);
    drawerEl.classList.toggle('tiny', w < 600);
    drawerEl.classList.toggle('side-collapsed', w < 600 ? !AI._tinySideOpen : AI.sideCollapsed);
    const collapsed = drawerEl.classList.contains('side-collapsed');
    if (refs.side) refs.side.inert = collapsed;
    if (refs.toggleSideBtn) {
      refs.toggleSideBtn.title = collapsed ? 'Mostrar barra lateral' : 'Ocultar barra lateral';
      refs.toggleSideBtn.setAttribute('aria-expanded', String(!collapsed));
    }
    if (typeof AiReader !== 'undefined' && AiReader.isOpen()) AiReader.syncLayout();
  }

  function ensureDom() {
    if (drawerEl) return;
    drawerEl = $('#ai-drawer');
    scrimEl = $('#ai-scrim');
    lightboxEl = $('#ai-lightbox');
    if (scrimEl) scrimEl.addEventListener('click', () => close());
    if (lightboxEl) {
      lightboxEl.addEventListener('click', (e) => {
        if (e.target === lightboxEl || e.target.classList.contains('ai-lb-stage')) closeLightbox();
      });
    }
  }

  function attachResizeHandle() {
    const rz = h('div.ai-resize', { title: 'Arraste para redimensionar' });
    rz.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      rz.setPointerCapture(e.pointerId);
      drawerEl.classList.add('resizing');
      const startX = e.clientX, startW = drawerEl.getBoundingClientRect().width;
      const mv = (ev) => {
        const maxW = Math.max(460, innerWidth - leftOffset() - (isDocked() ? 240 : 16));
        settings.aiWidth = Math.round(clamp(startW + (ev.clientX - startX), 460, Math.min(1320, maxW)));
        syncLayoutVars();
        if (isDocked()) layout(); else BlurSync.kick(80);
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

  function renderRailButton() {
    const btn = $('#b-ai');
    if (!btn) return;
    const isBusy = AI.runningConvs.size > 0 || AI.runningScheduleIds.size > 0 || !!AI.authLive || !!AI.connAuthLive;
    const hasConn = connectedAccounts().length > 0 || (!AI.booted && !!BOOT.aiHasAccounts);
    btn.classList.toggle('open', AI.open);
    btn.classList.toggle('connected', hasConn && !isBusy);
    btn.classList.toggle('busy', isBusy);
    const awaiting = Array.from(AI.questions.values()).some((q) => !q.thread?.childId);
    btn.classList.toggle('awaiting', awaiting);
    btn.setAttribute('aria-label', awaiting ? 'Área de IA · Aguardando sua resposta' : 'Área de IA');
  }

  /* ───────────────────────────── animação orbital do outline do composer ───────────────────────────── */

  function stopBeamLoop() {
    for (const a of beamAnims) a.pause();
  }

  function beamShouldRun() {
    return AI.open
      && !!refs.composer
      && (DM.on() || refs.composer.classList.contains('working'))
      && !refs.questionSlot?.firstElementChild
      && !document.hidden
      && !['unfocused', 'intray', 'eco', 'reduce'].some((c) => body.classList.contains(c));
  }

  // O brilho anda só por transform (WAAPI): roda no compositor e não trava com a UI ocupada.
  function layoutBeam() {
    const w = refs.composer.offsetWidth, hh = refs.composer.offsetHeight;
    if (!w || !hh) return false;
    const size = `${w}x${hh}`;
    if (size === beamSize) return true;
    beamSize = size;
    // Trechos proporcionais a cada lado: velocidade igual em todo o contorno.
    const half = w + hh, at = (x, y, offset) => ({ transform: `translate3d(${x}px, ${y}px, 0)`, offset });
    const frames = [at(0, 0, 0), at(w, 0, w / half / 2), at(w, hh, .5), at(0, hh, .5 + w / half / 2), at(0, 0, 1)];
    if (beamAnims.length) for (const a of beamAnims) a.effect.setKeyframes(frames);
    else {
      beamAnims = [...refs.composer.querySelectorAll('.ai-beam > i')].map((el) => el.animate(frames, { duration: 10500, iterations: Infinity }));
      new ResizeObserver(() => layoutBeam()).observe(refs.composer);
    }
    return true;
  }

  function startBeamLoop() {
    if (!beamShouldRun() || !layoutBeam()) { stopBeamLoop(); return; }
    // Calmo em repouso (~10,5 s por volta), vivo ao digitar ou com a IA respondendo (~3,4 s).
    const live = beamFocused || AI.runningConvs.size > 0;
    const rate = live ? 3.1 : 1;
    // Em degraus de ~60 e ~30 qps: um monitor de 180 Hz faria a GPU recompor a janela 180 vezes por segundo.
    const easing = live ? 'steps(200)' : 'steps(315)';
    for (const a of beamAnims) {
      if (a.effect.getTiming().easing !== easing) a.effect.updateTiming({ easing });
      if (a.playbackRate !== rate) a.updatePlaybackRate(rate);
      if (a.playState !== 'running') a.play();
    }
  }

  function syncAiDropRect() {
    if (!AI.open || !drawerEl) {
      send({ t: 'aiDropRect', on: false });
      return;
    }
    const r = drawerEl.getBoundingClientRect();
    if (r.width > 0 && r.height > 0) {
      send({ t: 'aiDropRect', on: true, x: r.left, y: r.top, w: r.width, h: r.height });
    }
  }

  function open() {
    ensureDom();
    if (AI.open) return;
    if (typeof Pop !== 'undefined' && Pop.cur) Pop.hide({ instant: true, silent: true });
    if (typeof DiscordUI !== 'undefined' && DiscordUI.isOpen()) DiscordUI.close({ silent: true });
    if (typeof WhatsappUI !== 'undefined' && WhatsappUI.isOpen()) WhatsappUI.close({ silent: true });
    AI.open = true;
    AI.doneUnseen.delete(AI.activeConvId);
    buildShell();
    aiSend('docsOpen');
    syncLayoutVars();
    drawerEl.classList.add('open');
    scrimEl.classList.toggle('on', !isDocked());
    Sound.play('open');
    if (isDocked()) layout(); else Overlay.sync();
    BlurSync.kick(320);
    renderRailButton();
    startBeamLoop();
    requestAnimationFrame(() => { syncAiDropRect(); });
    setTimeout(() => { syncAiDropRect(); }, 280);
    // Compila o efeito de soltar com a interface parada: no 1º arrasto ele custava ~100 ms.
    setTimeout(() => requestIdleCallback(() => {
      if (!AI.open || dropRipple.gl || AI.dragDepth || body.classList.contains('reduce')) return;
      warmDropRippleCanvas();
      if (!refs.bodyArea.classList.contains('dragover')) releaseDropRippleFX();
    }, { timeout: 2000 }), 700);

    if (!AI.booted) { AI.booted = true; aiSend('init'); aiSend('serverGet'); }
    else aiSend('refreshAllQuotas', { force: false });
    setTimeout(() => (refs.questionSlot?.firstElementChild || refs.input)?.focus(), 140);
  }

  function close({ silent = false } = {}) {
    if (!AI.open) return;
    stopBeamLoop();
    releaseDropRippleFX();
    if (schedTickTimer) { clearInterval(schedTickTimer); schedTickTimer = 0; }
    closePopover();
    closeMentionMenu();
    closeCtx();
    closeModal();
    closeLightbox();
    if (typeof AiReader !== 'undefined') AiReader.close({ silent: true });
    AI.open = false;
    send({ t: 'aiDropRect', on: false });
    drawerEl?.classList.remove('open');
    scrimEl?.classList.remove('on');
    if (!silent) Sound.play('shut');
    if (isDocked()) layout(); else Overlay.sync();
    BlurSync.kick(260);
    renderRailButton();
  }

  function toggle() { AI.open ? close() : open(); }

  function toggleDock() {
    settings.aiDocked = !settings.aiDocked;
    save('settings');
    syncLayoutVars();
    scrimEl?.classList.toggle('on', AI.open && !isDocked());
    layout();
    Overlay.sync({ focusPage: false });
    BlurSync.kick(240);
    renderTopBar();
    Sound.play('toggle');
    requestAnimationFrame(syncAiDropRect);
    setTimeout(syncAiDropRect, 260);
    if (typeof AiReader !== 'undefined' && AiReader.isOpen()) {
      requestAnimationFrame(() => AiReader.syncLayout());
      setTimeout(() => AiReader.syncLayout(), 260);
    }
  }
  AI.ensureDocked = () => {
    if (AI.open && !isDocked()) toggleDock();
  };

  /* ───────────────────────────── SVG Circular Quota Ring ───────────────────────────── */

  function buildQuotaSvg(pct, size = 38, stroke = 2.4) {
    const r = (size - stroke * 2) / 2;
    const c = 2 * Math.PI * r;
    const clamped = pct == null ? 100 : clamp(pct, 0, 100);
    const offset = c * (1 - clamped / 100);
    const color = quotaColor(pct);
    const s = document.createElement('span');
    s.innerHTML = `<svg class="ai-gauge-svg" viewBox="0 0 ${size} ${size}" style="--gauge-color:${color}" aria-hidden="true">
      <circle class="ai-gauge-track" cx="${size / 2}" cy="${size / 2}" r="${r.toFixed(2)}" stroke-width="${stroke}"/>
      <circle class="ai-gauge-fill" cx="${size / 2}" cy="${size / 2}" r="${r.toFixed(2)}" stroke-width="${stroke}" stroke-dasharray="${c.toFixed(2)}" stroke-dashoffset="${offset.toFixed(2)}"/>
    </svg>`;
    return s.firstElementChild;
  }

  /* ───────────────────────────── construção do Shell ───────────────────────────── */

  function buildShell() {
    if (AI.shellBuilt || !drawerEl) return;
    AI.shellBuilt = true;
    drawerEl.replaceChildren();

    // ── Sidebar ──
    const composeBtn = h('button.ai-compose-btn', {
      title: 'Nova conversa',
      onclick: () => startNewChat(),
    }, svg(ICONS.penLine), h('span', null, 'Nova conversa'));

    const searchBtn = UI.iconButton(ICONS.search, { label: 'Buscar conversas (Ctrl+F)', onClick: () => toggleSearch() });

    const sideTop = h('div.ai-side-top', null, composeBtn, searchBtn);

    const schedNavBadge = h('span.ai-nav-badge', { hidden: true }, '0');
    const schedNavBtn = h('button.ai-nav-btn', {
      title: 'Tarefas agendadas e automações recorrentes',
      onclick: () => setView(AI.view === 'schedules' ? 'chat' : 'schedules'),
    }, svg(ICONS.calendarClock), h('span', null, 'Agendados'), schedNavBadge);
    const docsNavBtn = h('button.ai-nav-btn', {
      title: 'Notas, páginas, imagens e arquivos seus e dos agentes',
      onclick: () => setView(AI.view === 'docs' ? 'chat' : 'docs'),
    }, svg(ICONS.book), h('span', null, 'Documentos'));
    const workBadge = h('span.ai-nav-badge', { hidden: true }, '0');
    const workNavBtn = h('button.ai-nav-btn', {
      title: 'Tarefas em paralelo, cada uma na sua cópia do projeto',
      onclick: () => setView(AI.view === 'work' ? 'chat' : 'work'),
    }, svg(ICONS.layoutGrid), h('span', null, 'Quadro'), workBadge);
    const libNavBtn = h('button.ai-nav-btn', {
      title: 'Prompts, respostas favoritas, uso e lixeira',
      onclick: () => setView(AI.view === 'library' ? 'chat' : 'library'),
    }, svg(ICONS.star), h('span', null, 'Biblioteca'));
    const undoSlot = h('div.ai-undo-slot');
    const skillsNavBadge = h('span.ai-nav-badge', { hidden: true }, '0');
    const skillsNavBtn = h('button.ai-nav-btn', {
      title: 'Skills universais para todos os agentes e provedores',
      onclick: () => setView(AI.view === 'skills' ? 'chat' : 'skills'),
    }, svg(ICONS.sparkles), h('span', null, 'Skills'), skillsNavBadge);
    const connNavBadge = h('span.ai-nav-badge', { hidden: true }, '0');
    const connNavBtn = h('button.ai-nav-btn', {
      title: 'Gerenciar conexões, MCPs e plugins',
      onclick: () => setView(AI.view === 'connections' ? 'chat' : 'connections'),
    }, svg(ICONS.plug), h('span', null, 'Conexões'), connNavBadge);
    const srvNavDot = h('span.ai-srv-dot', { hidden: true });
    const srvNavBtn = h('button.ai-mini-ib.ai-srv-btn', {
      title: 'Servidor próprio / VPS para o Solas AI Hub',
      onclick: () => setView(AI.view === 'server' ? 'chat' : 'server'),
    }, svg(ICONS.server), srvNavDot);
    const setNavBtn = h('button.ai-nav-btn', {
      title: 'Instruções e configurações dos agentes',
      onclick: () => setView(AI.view === 'settings' ? 'chat' : 'settings'),
    }, svg(ICONS.sliders), h('span', null, 'Configurações'));
    const sideNav = h('nav.ai-side-nav', { 'aria-label': 'Área de IA' }, workNavBtn, docsNavBtn, libNavBtn, schedNavBtn, skillsNavBtn, connNavBtn);

    const refreshBtn = h('button.ai-mini-ib', {
      title: 'Atualizar limites',
      onclick: () => {
        refreshBtn.classList.add('spinning');
        aiSend('refreshAllQuotas', { force: true });
        setTimeout(() => refreshBtn.classList.remove('spinning'), 1600);
      },
    }, svg(ICONS.rotateCw));
    const addAccBtn = h('button.ai-mini-ib', {
      title: 'Conectar assinatura',
      onclick: () => openAccountsModal(),
    }, svg(ICONS.plus));

    const gaugeStrip = h('div.ai-gauge-strip');
    const sideFoot = h('footer.ai-side-foot', null,
      gaugeStrip,
      h('div.ai-side-foot-row', null, setNavBtn, srvNavBtn, refreshBtn, addAccBtn),
    );

    const searchField = UI.field({
      placeholder: 'Buscar…',
      onInput: value => {
        AI.searchQuery = value;
        Chat.search(value);
        convList.scrollTop = 0;
        renderConvList();
      },
    });
    const searchInput = searchField.input;
    searchInput.setAttribute('aria-label', 'Buscar no título e no conteúdo das conversas');
    const searchFilter = UI.select([
      ['all', 'Todas'], ['waiting', 'Aguardando resposta'], ['running', 'Em andamento'],
      ['queued', 'Com fila'], ['draft', 'Com rascunho'], ['pinned', 'Fixadas'], ['thread', 'Threads'],
    ], 'all', () => {
      convList.scrollTop = 0;
      renderConvList();
      queueMicrotask(() => searchInput.focus());
    }, { label: 'Filtrar conversas' });
    searchFilter.prepend(svg(ICONS.sliders));
    const searchCount = h('span.ai-search-count', { role: 'status' });
    const searchWrap = h('div.ai-search-wrap', { hidden: true }, searchField, searchFilter, searchCount);
    sideTop.insertBefore(searchWrap, searchBtn);
    const convList = h('div.ai-conv-list');
    const resultSelector = '.ai-conv-row:not(.ai-search-parent), .ai-ag-row';
    searchInput.addEventListener('keydown', e => {
      if (e.isComposing) return;
      if (e.key === 'Escape') {
        e.stopPropagation();
        toggleSearch(false);
      } else if (['ArrowDown', 'ArrowUp', 'Enter'].includes(e.key)) {
        e.preventDefault();
        const rows = convList.querySelectorAll(resultSelector);
        if (e.key === 'Enter') rows[0]?.click();
        else rows[e.key === 'ArrowDown' ? 0 : rows.length - 1]?.focus();
      }
    });
    convList.addEventListener('pointerdown', sideDown);
    convList.addEventListener('dragstart', e => e.preventDefault()); // a foto do agente não vira arraste nativo
    convList.addEventListener('keydown', e => {
      if (!e.target.matches('.ai-conv-row, .ai-ag-row')) return;
      if (e.altKey && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
        e.preventDefault();
        sideNudge(e.target, e.key === 'ArrowDown' ? 1 : -1);
        return;
      }
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        e.target.click();
      } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        const rows = [...convList.querySelectorAll('.ai-conv-row, .ai-ag-row')];
        const next = rows.indexOf(e.target) + (e.key === 'ArrowDown' ? 1 : -1);
        if (next < 0 && AI.searchOpen) searchInput.focus();
        else rows[next]?.focus();
      }
    });
    const manageCount = null;
    const side = h('aside.ai-side', null, sideTop, sideNav, convList, undoSlot, sideFoot);

    // ── Área Principal ──
    const topBar = h('header.ai-topbar');

    const feedInner = h('div.ai-feed-inner');
    const feed = h('div.ai-feed', {
      onscroll: () => {
        if (!feed.clientHeight) return; // gaveta escondida
        // Só solta do fim quem rolou para cima; conteúdo que cresce depois (imagens, cards) não conta.
        const top = feed.scrollTop, up = top < feedTop - 1;
        feedTop = top;
        if (feedDist() < 64) AI.atBottom = true;
        else if (up) AI.atBottom = false;
        syncJump();
        outlineRaf ||= requestAnimationFrame(() => { outlineRaf = 0; syncOutline(); });
      },
      onpointerdown: () => { feedTouch = performance.now(); },
      onkeydown: () => { feedTouch = performance.now(); },
    }, feedInner);

    const jumpBtn = h('button.ai-jump-btn', {
      title: 'Ir para o final',
      onclick: () => { AI.atBottom = true; feed.scrollTo({ top: feed.scrollHeight, behavior: 'smooth' }); },
    }, svg(ICONS.arrowDown));

    const outline = h('nav.ai-outline', { hidden: true, 'aria-label': 'Perguntas desta conversa' });
    const feedWrap = h('div.ai-feed-wrap', null, feed, outline, jumpBtn);

    const textarea = h('div.ai-input', {
      contentEditable: 'true',
      role: 'textbox',
      'aria-multiline': 'true',
      spellcheck: 'true',
      dataset: { placeholder: 'Escreva uma mensagem… (@ conexões · / skills)' },
      oninput: () => { syncInputEmptyClass(); updateSendButtonState(); checkMentionTrigger(); saveDraftSoon(); },
      onkeyup: (e) => {
        if (['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(e.key)) checkMentionTrigger();
      },
      onclick: () => checkMentionTrigger(),
      onfocus: () => { beamFocused = true; composer.classList.add('focused'); startBeamLoop(); },
      onblur: () => { beamFocused = false; composer.classList.remove('focused'); startBeamLoop(); },
      onkeydown: (e) => handleComposerKeydown(e),
      onpaste: (e) => {
        const items = e.clipboardData?.items;
        const files = [];
        if (items) {
          for (const it of items) {
            if (it.kind === 'file') {
              const f = it.getAsFile();
              if (f) files.push(f);
            }
          }
        }
        if (files.length) {
          e.preventDefault();
          for (const f of files) stageDroppedFile(f);
          return;
        }
        e.preventDefault();
        const plain = e.clipboardData?.getData('text/plain') || '';
        if (plain) {
          insertTextAtCaret(plain);
          syncInputEmptyClass();
          updateSendButtonState();
          checkMentionTrigger();
        }
      },
    });
    const compBar = h('div.ai-comp-bar');
    const voiceBar = h('div.ai-voice', { hidden: true });
    const composerInner = h('div.ai-composer-inner', null, textarea, compBar, voiceBar);
    const compFoot = h('div.ai-comp-foot');
    const composer = h('div.ai-composer', null,
      h('span.ai-beam', { 'aria-hidden': 'true' }, h('i')), composerInner,
      h('span.ai-beam.ring', { 'aria-hidden': 'true' }, h('i')));
    const attachTray = h('div.ai-attach-tray', { hidden: true });
    const onboardSlot = h('div');
    const questionSlot = h('div.ai-question-slot', { 'aria-live': 'polite' });
    const queueSlot = h('div.ai-queue', { 'aria-live': 'polite' });
    const replySlot = h('div.dm-reply-slot');
    const composerWrap = h('div.ai-composer-wrap', null, questionSlot, queueSlot, attachTray, replySlot, composer, compFoot, onboardSlot);

    const dropOverlay = h('div.ai-drop-overlay', { 'aria-hidden': 'true' },
      h('div.ai-drop-card', null,
        h('div.ai-drop-ico', null, svg(ICONS.paperclip)),
        h('div.ai-drop-title', null, 'Solte arquivos ou fotos aqui'),
        h('div.ai-drop-sub', null, 'Imagens, PDFs, documentos, código ou qualquer arquivo'),
      ),
    );

    const dropRippleCanvas = h('canvas.ai-drop-ripple', { 'aria-hidden': 'true' });

    const hasDraggedFiles = (e) => {
      const types = e.dataTransfer?.types;
      return !!types && Array.from(types).includes('Files');
    };
    const clearDragVisual = () => {
      AI.dragDepth = 0;
      bodyArea.classList.remove('dragover');
      composer.classList.remove('dragover');
    };
    const triggerDropFeedback = (clientX, clientY) => {
      clearDragVisual();
      if (AI.view !== 'chat') setView('chat');
      const rect = dropRipple.rect || bodyArea.getBoundingClientRect();
      let cx = clientX, cy = clientY;
      if (!Number.isFinite(cx) || !Number.isFinite(cy) || (cx === 0 && cy === 0)) {
        cx = rect.left + rect.width * 0.5;
        cy = rect.top + rect.height * 0.65;
      }
      fireDropRipple(cx, cy);
      composer.classList.add('drop-flash');
      clearTimeout(AI._dropFlashTimer);
      AI._dropFlashTimer = setTimeout(() => composer.classList.remove('drop-flash'), 680);
      Sound.play('star');
      refs.input?.focus();
    };
    AI._triggerDropFeedback = triggerDropFeedback;
    AI._nativeDrag = (on) => {
      if (!on) { clearDragVisual(); return; }
      bodyArea.classList.add('dragover');
      composer.classList.add('dragover');
      warmDropRippleCanvas();
    };
    const handleDroppedFiles = (e, files) => {
      if (!files.length) return;
      triggerDropFeedback(e.clientX, e.clientY);
      // Adia leitura FileReader/Base64 para depois do 1º frame do ripple para zero engasgo
      requestAnimationFrame(() => {
        for (const f of files) stageDroppedFile(f);
      });
    };

    const bodyArea = h('div.ai-body.empty', {
      ondragenter: (e) => {
        if (!hasDraggedFiles(e)) return;
        e.preventDefault();
        if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
        if (AI.dragDepth === 0) warmDropRippleCanvas();
        AI.dragDepth++;
        bodyArea.classList.add('dragover');
        composer.classList.add('dragover');
      },
      ondragover: (e) => {
        if (!hasDraggedFiles(e)) return;
        e.preventDefault();
        if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
        if (!bodyArea.classList.contains('dragover')) {
          bodyArea.classList.add('dragover');
          composer.classList.add('dragover');
        }
      },
      ondragleave: (e) => {
        if (!hasDraggedFiles(e)) return;
        AI.dragDepth = Math.max(0, AI.dragDepth - 1);
        if (AI.dragDepth === 0 || !e.relatedTarget || !bodyArea.contains(e.relatedTarget)) {
          clearDragVisual();
        }
      },
      ondrop: (e) => {
        if (!hasDraggedFiles(e)) return;
        e.preventDefault();
        e.stopPropagation();
        clearDragVisual();
        const files = Array.from(e.dataTransfer?.files || []);
        handleDroppedFiles(e, files);
      },
    }, feedWrap, composerWrap, dropOverlay, dropRippleCanvas);

    // Impede a WebView de navegar se o usuário soltar um arquivo na barra lateral ou topo da gaveta
    drawerEl.addEventListener('dragenter', (e) => {
      if (!hasDraggedFiles(e)) return;
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
    });
    drawerEl.addEventListener('dragover', (e) => {
      if (!hasDraggedFiles(e)) return;
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
    });
    drawerEl.addEventListener('drop', (e) => {
      if (!hasDraggedFiles(e)) return;
      e.preventDefault();
      e.stopPropagation();
      clearDragVisual();
      const files = Array.from(e.dataTransfer?.files || []);
      handleDroppedFiles(e, files);
    });
    window.addEventListener('dragend', clearDragVisual);
    window.addEventListener('blur', clearDragVisual);

    // ── Página Conexões / Marketplace MCP ──
    const connHeadEl = h('div.ai-cn-stack');
    const connTopSlot = h('div.ai-cn-stack');
    const connSearchInput = h('input', {
      type: 'text',
      placeholder: 'Buscar app',
      spellcheck: 'false',
      oninput: (e) => {
        AI.connQuery = e.target.value;
        renderConnectionsTop();
        renderConnectionsCatalog();
      },
      onkeydown: (e) => {
        if (e.key === 'Escape' && AI.connQuery) {
          AI.connQuery = '';
          connSearchInput.value = '';
          renderConnectionsTop();
          renderConnectionsCatalog();
          e.stopPropagation();
        }
      },
    });
    const connToolbar = h('div.ai-conn-search', null, svg(ICONS.search), connSearchInput);
    const connCatalogEl = h('div');
    const connDetectEl = h('div');
    const connPage = h('div.ai-conn-page', { hidden: true },
      h('div.ai-conn-inner', null, connHeadEl, connToolbar, connTopSlot, connCatalogEl, connDetectEl),
    );

    const schedPage = h('div.ai-conn-page.ai-sched-page', { hidden: true }, h('div.ai-conn-inner'));
    const skillsPage = h('div.ai-conn-page.ai-skills-page', { hidden: true }, h('div.ai-conn-inner'));
    const setPage = h('div.ai-conn-page', { hidden: true }, h('div.ai-conn-inner.slim'));
    const docsPage = h('div.ai-conn-page.dx-page', { hidden: true }, h('div.ai-conn-inner'));
    Docs.wirePage(docsPage);
    const workPage = h('div.ai-conn-page.wk-page', { hidden: true }, h('div.ai-conn-inner'));
    const srvPage = h('div.ai-conn-page', { hidden: true }, h('div.ai-conn-inner.slim'));
    const libPage = h('div.ai-conn-page.lb-page', { hidden: true }, h('div.ai-conn-inner'));
    const cmpPage = h('div.ai-conn-page.cp-page', { hidden: true }, h('div.ai-conn-inner'));
    Chat.wire(libPage, cmpPage);
    const main = h('section.ai-main', null, topBar, bodyArea, workPage, docsPage, libPage, cmpPage, schedPage, skillsPage, connPage, srvPage, setPage);
    const shell = h('div.ai-shell', null, side, main);

    drawerEl.append(shell, attachResizeHandle());

    refs = {
      side, schedNavBtn, schedNavBadge, skillsNavBtn, skillsNavBadge, connNavBtn, connNavBadge, searchBtn, searchWrap, searchInput, searchField, searchFilter, searchCount, gaugeStrip, refreshBtn, convList, manageCount,
      main, topBar, bodyArea, compFoot, outline, feed, feedInner, jumpBtn, attachTray, dropOverlay, dropRippleCanvas, questionSlot, queueSlot, composer, replySlot, input: textarea, compBar, voiceBar, onboardSlot,
      libPage, libNavBtn, cmpPage, undoSlot, workPage, workNavBtn, workBadge, docsPage, docsNavBtn, schedPage, skillsPage, connPage, connHeadEl, connTopSlot, connSearchInput, connCatalogEl, connDetectEl,
      setPage, setNavBtn, srvPage, srvNavBtn, srvNavDot,
    };

    syncLayoutVars();
    dropRipple.canvas = dropRippleCanvas;
    if (typeof ResizeObserver !== 'undefined') {
      new ResizeObserver(() => {
        if (AI.open) {
          syncAiDropRect();
          if (dropRipple.gl) resizeDropRipple();
        }
      }).observe(drawerEl);
      const feedRo = new ResizeObserver(onFeedResize);
      feedRo.observe(refs.feed); feedRo.observe(refs.feedInner);
    }
    window.addEventListener('resize', () => { if (AI.open) syncAiDropRect(); });
    renderAll();
  }

  /* ───────────────────────────── WebGL Wobbly Luminous Shader Drop Ripple ───────────────────────────── */

  const dropRipple = {
    canvas: null,
    gl: null,
    u: {},
    waves: [],
    raf: 0,
    dpr: 1,
    rect: null,
    warmed: false,
    LIFE: 1.05,
  };

  function initDropRippleFX(canvas) {
    dropRipple.canvas = canvas;
    dropRipple.gl = null;
    if (!canvas) return;
    const gl = canvas.getContext('webgl', {
      alpha: true,
      premultipliedAlpha: true,
      antialias: false,
      depth: false,
      stencil: false,
      powerPreference: 'low-power',
    });
    if (!gl) return;

    const vs = 'attribute vec2 p; void main(){ gl_Position = vec4(p, 0.0, 1.0); }';
    const fs = `
precision highp float;
uniform vec2 uRes;
uniform float uDpr;
uniform float uLight;
uniform vec4 uWaves[3];
void main() {
  vec2 css = vec2(gl_FragCoord.x, uRes.y - gl_FragCoord.y) / uDpr;
  vec2 size = uRes / uDpr;
  float diag = max(length(size), 320.0);

  vec3 cPink   = mix(vec3(0.957, 0.447, 0.714), vec3(0.859, 0.153, 0.467), uLight);
  vec3 cHot    = mix(vec3(0.925, 0.282, 0.600), vec3(0.780, 0.110, 0.440), uLight);
  vec3 cViolet = mix(vec3(0.659, 0.333, 0.969), vec3(0.486, 0.227, 0.929), uLight);
  vec3 cDeep   = mix(vec3(0.576, 0.200, 0.918), vec3(0.420, 0.145, 0.850), uLight);
  vec3 cCore   = mix(vec3(1.000, 0.955, 0.985), vec3(1.000, 0.885, 0.955), uLight);

  vec3 col = vec3(0.0);
  float alpha = 0.0;

  for (int i = 0; i < 3; i++) {
    vec4 wv = uWaves[i];
    if (wv.w <= 0.0) continue;
    float age = wv.z;
    float life = 1.08;
    float p = clamp(age / life, 0.0, 1.0);
    if (p >= 1.0) continue;

    vec2 d = css - wv.xy;
    float r = length(d);
    float ang = atan(d.y, d.x);
    float seed = wv.w;

    float ease = 1.0 - pow(1.0 - p, 2.75);
    float baseR = 14.0 + ease * (diag * 1.06);

    float wob = sin(ang * 4.0 + age * 5.4 + seed) * 0.45
              + sin(ang * 7.0 - age * 8.1 + seed * 1.9) * 0.28
              + cos(ang * 11.0 + age * 4.6 - r * 0.015) * 0.17
              + sin(ang * 15.0 - age * 11.2 + r * 0.010) * 0.10;
    float wobAmp = (16.0 + 44.0 * ease) * (1.0 - p * 0.38);
    float waveR = baseR + wob * wobAmp;

    float disp = (10.0 + 18.0 * ease) * (0.75 + 0.25 * sin(ang * 3.0 - age * 4.5));
    float thick = mix(46.0, 108.0, ease);

    float dPink   = abs(r - (waveR - disp * 0.85));
    float dCore   = abs(r - waveR);
    float dViolet = abs(r - (waveR + disp * 0.95));

    float bPink   = exp(-pow(dPink   / (thick * 0.72), 2.0));
    float bViolet = exp(-pow(dViolet / (thick * 0.88), 2.0));
    float bCore   = exp(-pow(dCore   / (thick * 0.24), 2.0));

    float caustic = 0.55 + 0.45 * pow(0.5 + 0.5 * sin(ang * 6.0 + age * 7.4 - r * 0.018 + seed), 2.0);
    float fade = smoothstep(0.0, 0.06, p) * pow(1.0 - p, 1.55);

    float p2 = clamp((age - 0.14) / (life - 0.14), 0.0, 1.0);
    float echo = 0.0;
    if (p2 > 0.0 && p2 < 1.0) {
      float ease2 = 1.0 - pow(1.0 - p2, 2.4);
      float wob2 = sin(ang * 5.0 - age * 6.2 + seed * 2.3) * 0.6
                 + cos(ang * 9.0 + age * 5.1) * 0.4;
      float r2 = 8.0 + ease2 * (diag * 0.82) + wob2 * (14.0 + 28.0 * ease2);
      float d2 = abs(r - r2);
      float fade2 = smoothstep(0.0, 0.08, p2) * pow(1.0 - p2, 1.8);
      echo = exp(-pow(d2 / mix(28.0, 74.0, ease2), 2.0)) * fade2 * 0.52;
    }

    float impact = exp(-r / (58.0 + 130.0 * ease)) * exp(-age * 5.4) * 0.72;
    float trail = smoothstep(waveR + 10.0, waveR - thick * 1.4, r)
                * smoothstep(waveR - thick * 2.8, waveR - thick * 0.4, r)
                * fade * 0.16;

    float ringStr = (bPink * 0.62 + bViolet * 0.58 + bCore * 0.68 * caustic) * fade;
    vec3 wCol = cHot * (bPink * 0.82 * fade + impact * 0.58)
              + cViolet * (bViolet * 0.80 * fade + echo * 0.75 + trail * 0.60)
              + cPink * (echo * 0.55 + trail * 0.65)
              + cCore * (bCore * 0.74 * caustic * fade + impact * 0.48)
              + cDeep * (bViolet * 0.28 * fade);

    float wAlpha = clamp((ringStr + echo * 0.55 + impact * 0.65 + trail) * mix(0.86, 0.62, uLight), 0.0, 0.92);
    col += wCol * mix(0.92, 0.72, uLight);
    alpha = max(alpha, wAlpha);
  }

  if (alpha < 0.002) { gl_FragColor = vec4(0.0); return; }
  vec3 rgb = min(col / max(alpha, 0.001), vec3(1.0));
  gl_FragColor = vec4(rgb * alpha, alpha);
}`;

    const compile = (type, src) => {
      const sh = gl.createShader(type);
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
        console.warn('ai drop ripple shader', gl.getShaderInfoLog(sh));
        return null;
      }
      return sh;
    };
    const vsh = compile(gl.VERTEX_SHADER, vs);
    const fsh = compile(gl.FRAGMENT_SHADER, fs);
    if (!vsh || !fsh) return;
    const prog = gl.createProgram();
    gl.attachShader(prog, vsh);
    gl.attachShader(prog, fsh);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      console.warn('ai drop ripple link', gl.getProgramInfoLog(prog));
      return;
    }
    gl.useProgram(prog);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const loc = gl.getAttribLocation(prog, 'p');
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
    dropRipple.u = {
      uRes: gl.getUniformLocation(prog, 'uRes'),
      uDpr: gl.getUniformLocation(prog, 'uDpr'),
      uLight: gl.getUniformLocation(prog, 'uLight'),
      uWaves: gl.getUniformLocation(prog, 'uWaves'),
    };
    dropRipple.gl = gl;

    if (!canvas._rippleLossHooked) {
      canvas._rippleLossHooked = true;
      canvas.addEventListener('webglcontextlost', (e) => { e.preventDefault(); dropRipple.gl = null; dropRipple.warmed = false; });
      canvas.addEventListener('webglcontextrestored', () => { if (dropRipple.waves.length) initDropRippleFX(canvas); });
    }
    dropRipple.warmed = false;
  }

  function releaseDropRippleFX(hard = false) {
    if (dropRipple.raf) { cancelAnimationFrame(dropRipple.raf); dropRipple.raf = 0; }
    if (dropRipple.idleTimer) { clearTimeout(dropRipple.idleTimer); dropRipple.idleTimer = 0; }
    dropRipple.waves = [];
    dropRipple.warmed = false;
    if (hard && dropRipple.gl) {
      try { dropRipple.gl.getExtension('WEBGL_lose_context')?.loseContext(); } catch {}
      dropRipple.gl = null;
    } else if (dropRipple.gl) {
      dropRipple.gl.clearColor(0, 0, 0, 0);
      dropRipple.gl.clear(dropRipple.gl.COLOR_BUFFER_BIT);
    }
    if (dropRipple.canvas) {
      dropRipple.canvas.width = 0;
      dropRipple.canvas.height = 0;
    }
  }

  function resizeDropRipple() {
    const c = dropRipple.canvas;
    if (!c) return false;
    const w = c.offsetWidth, hh = c.offsetHeight;
    if (!w || !hh) return false;
    const dpr = Math.min(devicePixelRatio || 1, 2);
    const pw = Math.round(w * dpr), ph = Math.round(hh * dpr);
    if (c.width !== pw || c.height !== ph || dropRipple.dpr !== dpr) {
      c.width = pw;
      c.height = ph;
      dropRipple.dpr = dpr;
    }
    if (refs.bodyArea) dropRipple.rect = refs.bodyArea.getBoundingClientRect();
    return true;
  }

  // Pré-aquece o buffer e o pipeline do shader na GPU sob demanda (durante drag/drop)
  function warmDropRippleCanvas() {
    if (!dropRipple.gl && dropRipple.canvas) initDropRippleFX(dropRipple.canvas);
    const gl = dropRipple.gl;
    if (!gl || !resizeDropRipple() || dropRipple.warmed) return;
    dropRipple.warmed = true;
    const u = dropRipple.u;
    gl.viewport(0, 0, dropRipple.canvas.width, dropRipple.canvas.height);
    gl.uniform2f(u.uRes, dropRipple.canvas.width, dropRipple.canvas.height);
    gl.uniform1f(u.uDpr, dropRipple.dpr);
    gl.uniform1f(u.uLight, document.body.classList.contains('light') ? 1 : 0);
    gl.uniform4fv(u.uWaves, new Float32Array(12));
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  function fireDropRipple(clientX, clientY) {
    if (!refs.bodyArea) return;
    if (!document.body.classList.contains('reduce') && !dropRipple.gl && dropRipple.canvas) {
      initDropRippleFX(dropRipple.canvas);
      resizeDropRipple();
    }
    const rect = dropRipple.rect || refs.bodyArea.getBoundingClientRect();
    const x = clamp(clientX - rect.left, 0, rect.width || 1);
    const y = clamp(clientY - rect.top, 0, rect.height || 1);

    if (document.body.classList.contains('reduce') || !dropRipple.gl) {
      const fb = h('div.ai-drop-ripple-fb', { style: `left:${Math.round(x)}px;top:${Math.round(y)}px` });
      refs.bodyArea.append(fb);
      setTimeout(() => fb.remove(), 820);
      return;
    }

    if (dropRipple.idleTimer) { clearTimeout(dropRipple.idleTimer); dropRipple.idleTimer = 0; }
    const now = performance.now();
    // Inicia com 28ms de avanço para o clarão + anel wobbly já estarem visíveis no Frame 0 instantâneo
    dropRipple.waves.push({ x, y, t: now - 28, seed: 0.7 + Math.random() * 5.2 });
    if (dropRipple.waves.length > 3) dropRipple.waves.shift();
    if (dropRipple.raf) {
      cancelAnimationFrame(dropRipple.raf);
      dropRipple.raf = 0;
    }
    // Renderiza Frame 0 imediatamente de forma síncrona (elimina 1 frame inteiro de latência!)
    stepDropRipple(now);
  }

  function stepDropRipple(now) {
    dropRipple.raf = 0;
    const gl = dropRipple.gl;
    if (!gl || !dropRipple.canvas?.isConnected) {
      dropRipple.waves = [];
      return;
    }
    if (!dropRipple.canvas.width || !dropRipple.canvas.height) {
      if (!resizeDropRipple()) { dropRipple.waves = []; return; }
    }

    dropRipple.waves = dropRipple.waves.filter((w) => (now - w.t) / 1000 < dropRipple.LIFE);
    gl.viewport(0, 0, dropRipple.canvas.width, dropRipple.canvas.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);

    if (!dropRipple.waves.length) {
      dropRipple.idleTimer = setTimeout(() => {
        if (!dropRipple.waves.length && !AI.dragDepth) releaseDropRippleFX();
      }, 1500);
      return;
    }

    const u = dropRipple.u;
    gl.uniform2f(u.uRes, dropRipple.canvas.width, dropRipple.canvas.height);
    gl.uniform1f(u.uDpr, dropRipple.dpr);
    gl.uniform1f(u.uLight, document.body.classList.contains('light') ? 1 : 0);
    const arr = new Float32Array(12);
    dropRipple.waves.forEach((w, i) => arr.set([w.x, w.y, (now - w.t) / 1000, w.seed], i * 4));
    gl.uniform4fv(u.uWaves, arr);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    dropRipple.raf = requestAnimationFrame(stepDropRipple);
  }

  function toggleSearch(force) {
    AI.searchOpen = force !== undefined ? !!force : !AI.searchOpen;
    if (refs.searchWrap) refs.searchWrap.hidden = !AI.searchOpen;
    refs.searchBtn.replaceChildren(svg(AI.searchOpen ? ICONS.x : ICONS.search));
    refs.searchBtn.title = AI.searchOpen ? 'Fechar busca (Esc)' : 'Buscar conversas (Ctrl+F)';
    refs.searchBtn.setAttribute('aria-label', refs.searchBtn.title);
    refs.searchBtn?.setAttribute('aria-expanded', String(AI.searchOpen));
    if (AI.searchOpen) {
      renderConvList();
      refs.searchInput?.focus();
      refs.searchInput?.select();
    } else {
      AI.searchQuery = '';
      Chat.search('');
      if (UI._dd?.trig === refs.searchFilter) UI.closeDropdown(true);
      refs.searchFilter.value = 'all';
      refs.searchInput.value = '';
      refs.searchField.classList.remove('filled');
      refs.searchBtn.focus();
      renderConvList();
    }
  }

  function autoSizeInput() {
    syncInputEmptyClass();
  }

  function setView(view) {
    const next = ['work', 'docs', 'library', 'compare', 'connections', 'settings', 'schedules', 'skills', 'server'].includes(view) ? view : 'chat';
    if (AI.view === next && refs.connPage) {
      if (next === 'connections') renderConnectionsPage();
      else if (next === 'schedules') renderSchedulesPage();
      else if (next === 'skills') renderSkillsPage();
      else if (next === 'work') Work.renderBoard();
      else if (next === 'library') Chat.enter();
      return;
    }
    closePopover(); closeMentionMenu(); closeCtx();
    if (AI.view === 'docs') Docs.leave();
    AI.view = next;
    if (refs.docsPage) refs.docsPage.hidden = next !== 'docs';
    refs.docsNavBtn?.classList.toggle('active', next === 'docs');
    if (refs.workPage) refs.workPage.hidden = next !== 'work';
    refs.workNavBtn?.classList.toggle('active', next === 'work');
    if (refs.libPage) refs.libPage.hidden = next !== 'library';
    if (refs.cmpPage) refs.cmpPage.hidden = next !== 'compare';
    refs.libNavBtn?.classList.toggle('active', next === 'library');
    if (refs.bodyArea) refs.bodyArea.hidden = next !== 'chat';
    if (refs.schedPage) refs.schedPage.hidden = next !== 'schedules';
    if (refs.skillsPage) refs.skillsPage.hidden = next !== 'skills';
    if (refs.connPage) refs.connPage.hidden = next !== 'connections';
    if (refs.setPage) refs.setPage.hidden = next !== 'settings';
    if (refs.srvPage) refs.srvPage.hidden = next !== 'server';
    refs.setNavBtn?.classList.toggle('active', next === 'settings');
    refs.srvNavBtn?.classList.toggle('active', next === 'server');
    renderSchedulesNav();
    renderSkillsNav();
    renderConnectionsNav();
    renderConvList();
    renderTopBar();
    if (schedTickTimer) { clearInterval(schedTickTimer); schedTickTimer = 0; }
    if (next === 'work') {
      aiSend('jobsGet');
      Work.renderBoard();
      if (drawerEl?.classList.contains('tiny')) { AI._tinySideOpen = false; syncLayoutVars(); }
    } else if (next === 'library' || next === 'compare') {
      next === 'library' ? Chat.enter() : Chat.renderCompare();
      if (drawerEl?.classList.contains('tiny')) { AI._tinySideOpen = false; syncLayoutVars(); }
    } else if (next === 'docs') {
      Docs.enter();
      if (drawerEl?.classList.contains('tiny')) { AI._tinySideOpen = false; syncLayoutVars(); }
    } else if (next === 'schedules') {
      aiSend('listSchedules');
      renderSchedulesPage();
      schedTickTimer = setInterval(() => {
        if (AI.open && AI.view === 'schedules' && !AI.modalEl) renderSchedulesPage();
      }, 30000);
      if (drawerEl?.classList.contains('tiny')) { AI._tinySideOpen = false; syncLayoutVars(); }
    } else if (next === 'skills') {
      AI.skillsScanning = true;
      aiSend('listSkills');
      aiSend('detectExternalSkills');
      renderSkillsPage();
      if (drawerEl?.classList.contains('tiny')) { AI._tinySideOpen = false; syncLayoutVars(); }
    } else if (next === 'server') {
      aiSend('serverGet');
      renderServerPage();
      if (drawerEl?.classList.contains('tiny')) { AI._tinySideOpen = false; syncLayoutVars(); }
    } else if (next === 'settings') {
      aiSend('getInstructions');
      renderSettingsPage();
      if (drawerEl?.classList.contains('tiny')) { AI._tinySideOpen = false; syncLayoutVars(); }
    } else if (next === 'connections') {
      aiSend('listConnections');
      aiSend('detectLocalMcps');
      renderConnectionsPage();
      if (drawerEl?.classList.contains('tiny')) { AI._tinySideOpen = false; syncLayoutVars(); }
    } else {
      setTimeout(() => refs.input?.focus(), 40);
    }
    Sound.play('click');
  }

  function renderSkillsNav() {
    if (!refs.skillsNavBtn || !refs.skillsNavBadge) return;
    refs.skillsNavBtn.classList.toggle('active', AI.view === 'skills');
    const activeCount = (AI.skills || []).filter((s) => s.enabled).length;
    const total = (AI.skills || []).length;
    if (total > 0) {
      refs.skillsNavBadge.hidden = false;
      refs.skillsNavBadge.textContent = String(activeCount || total);
      refs.skillsNavBadge.classList.toggle('live', activeCount > 0);
    } else {
      refs.skillsNavBadge.hidden = true;
      refs.skillsNavBadge.classList.remove('live');
    }
  }

  function renderSchedulesNav() {
    if (!refs.schedNavBtn || !refs.schedNavBadge) return;
    refs.schedNavBtn.classList.toggle('active', AI.view === 'schedules');
    const activeCount = AI.schedules.filter((t) => t.enabled).length;
    const runningCount = AI.runningScheduleIds.size;
    refs.schedNavBtn.classList.toggle('running', runningCount > 0);
    if (runningCount > 0) {
      refs.schedNavBadge.hidden = false;
      refs.schedNavBadge.textContent = `${runningCount}`;
      refs.schedNavBadge.classList.add('live', 'pulse');
    } else if (activeCount > 0) {
      refs.schedNavBadge.hidden = false;
      refs.schedNavBadge.textContent = String(activeCount);
      refs.schedNavBadge.classList.add('live');
      refs.schedNavBadge.classList.remove('pulse');
    } else {
      refs.schedNavBadge.hidden = true;
      refs.schedNavBadge.classList.remove('live', 'pulse');
    }
  }

  function renderConnectionsNav() {
    if (!refs.connNavBtn || !refs.connNavBadge) return;
    refs.connNavBtn.classList.toggle('active', AI.view === 'connections');
    const activeCount = AI.connections.filter((c) => c.connected && c.enabled && !isGoogleApp(c)).length;
    const totalConn = AI.connections.filter((c) => c.connected && !isGoogleApp(c)).length;
    if (totalConn > 0) {
      refs.connNavBadge.hidden = false;
      refs.connNavBadge.textContent = String(totalConn);
      refs.connNavBadge.classList.toggle('live', activeCount > 0);
    } else {
      refs.connNavBadge.hidden = true;
      refs.connNavBadge.classList.remove('live');
    }
  }

  function renderAll() {
    if (!AI.shellBuilt) return;
    ensureSelection();
    renderSchedulesNav();
    renderSkillsNav();
    renderConnectionsNav();
    renderQuotaDock();
    renderConvList();
    renderTopBar();
    renderFeed();
    renderAttachTray();
    renderComposerBar();
    if (AI.view === 'connections') renderConnectionsPage();
    else if (AI.view === 'schedules') renderSchedulesPage();
    else if (AI.view === 'skills') renderSkillsPage();
    else if (AI.view === 'docs') Docs.render();
    else if (AI.view === 'work') Work.renderBoard();
    renderRailButton();
  }

  /* ───────────────────────────── render: Dock de Quotas ───────────────────────────── */

  function providerGroups(list = AI.accounts) {
    const poolCounts = new Map();
    for (const acc of list) {
      if (acc.poolId) {
        const k = `${acc.provider || 'claude'}:${acc.poolId}`;
        poolCounts.set(k, (poolCounts.get(k) || 0) + 1);
      }
    }
    const out = [];
    const byPool = new Map();
    for (const acc of list) {
      const p = acc.provider || 'claude';
      const pid = acc.poolId || '';
      const k = pid ? `${p}:${pid}` : '';
      if (pid && (poolCounts.get(k) || 0) > 1) {
        let g = byPool.get(k);
        if (!g) {
          g = { provider: p, poolId: pid, accounts: [] };
          byPool.set(k, g);
          out.push(g);
        }
        g.accounts.push(acc);
      } else {
        out.push({ provider: p, poolId: '', accounts: [acc] });
      }
    }
    return out;
  }

  function providerPools(provider, list = AI.accounts) {
    return providerGroups(list).filter((g) => g.provider === provider && g.poolId && g.accounts.length > 1);
  }

  function isPoolRotationOn(poolId, provider) {
    if (!poolId) return false;
    const conn = AI.accounts.filter((a) => a.provider === provider && a.poolId === poolId && a.status === 'connected');
    return conn.length > 1 && !AI.rotationDisabled.has(poolId);
  }

  function poolRemainingPct(accounts) {
    const conn = accounts.filter((a) => a.status === 'connected');
    const withQ = conn.filter((a) => a.quota && a.quota.remainingPct != null);
    if (!withQ.length) return null;
    const sum = withQ.reduce((acc, a) => acc + clamp(a.quota.remainingPct, 0, 100), 0);
    return Math.round(sum / withQ.length);
  }

  function parseResetTsClient(raw) {
    if (!raw) return null;
    const s = String(raw).trim();
    if (!s) return null;
    if (/^\d+$/.test(s)) {
      const n = Number(s);
      return n > 1e10 ? Math.floor(n / 1000) : n;
    }
    const ms = Date.parse(s);
    return Number.isFinite(ms) ? Math.floor(ms / 1000) : null;
  }

  function pickBestAccountForPool(provider, poolId) {
    const conn = AI.accounts.filter((a) => a.provider === provider && a.poolId === poolId && a.status === 'connected');
    if (!conn.length) return null;
    const now = Math.floor(Date.now() / 1000);
    let best = null;
    let bestScore = -Infinity;
    for (const acc of conn) {
      const q = acc.quota;
      const weeklyRem = q ? clamp(q.secondaryRemaining ?? q.remainingPct ?? 100, 0, 100) : 100;
      const sessionRem = q ? clamp(q.primaryRemaining ?? 100, 0, 100) : 100;
      const resetTs = q ? parseResetTsClient(q.secondaryResetsAt) : null;
      const daysLeft = resetTs && resetTs > now ? clamp((resetTs - now) / 86400, 0.25, 7) : 7;
      const avail = sessionRem > 3 && weeklyRem > 1;
      let score;
      if (avail) {
        const weeklyPace = weeklyRem / daysLeft;
        const sessionFactor = sessionRem >= 30 ? 1 : (0.4 + 0.6 * clamp(sessionRem / 30, 0, 1));
        score = weeklyPace * sessionFactor;
      } else {
        score = -1000 + Math.min(weeklyRem, sessionRem);
      }
      if (!best || (Math.abs(score - bestScore) < 1.5 ? (acc.lastUsedAt || 0) < (best.lastUsedAt || 0) : score > bestScore)) {
        best = acc;
        bestScore = score;
      }
    }
    return best;
  }

  function renderQuotaDock() {
    if (!refs.gaugeStrip) return;
    refs.gaugeStrip.replaceChildren();
    if (refs.manageCount) refs.manageCount.textContent = String(connectedAccounts().length);

    if (!AI.accounts.length) {
      refs.gaugeStrip.append(
        h('button.ai-dock-empty', { onclick: () => openAccountsModal() },
          svg(ICONS.plus),
          h('span', null, 'Conectar assinatura ou LM Studio'),
        ),
      );
      return;
    }

    for (const grp of providerGroups()) {
      const { provider, accounts } = grp;
      if (accounts.length === 1) {
        const acc = accounts[0];
        const rem = acc.quota ? Math.round(acc.quota.remainingPct) : null;
        const isSelected = acc.id === AI.selectedAccountId;
        const isUnknown = provider !== 'lmstudio' && rem == null && acc.status === 'connected';
        const cls = [
          'ai-gauge-item',
          isSelected ? 'selected' : '',
          isUnknown ? 'unknown' : '',
          acc.status === 'needs_auth' || acc.status === 'error' ? 'needs-auth' : '',
          acc.status === 'authenticating' ? 'auth-busy' : '',
        ].filter(Boolean).join('.');

        const local = provider === 'lmstudio';
        const pctLabel = local ? localStatus(acc) : acc.status === 'authenticating'
          ? '…'
          : acc.status !== 'connected'
            ? '!'
            : (rem != null ? `${rem}%` : '—');

        const tip = local ? `${acc.label} · ${acc.plan} · ${acc.statusDetail}` : acc.status === 'connected'
          ? `${acc.label}${acc.plan ? ` (${acc.plan})` : ''}${rem != null ? ` · ${rem}% disponível` : ''}`
          : `${acc.label} · ${acc.statusDetail || 'Precisa reconectar'}`;

        const item = h(`button.${cls}`, {
          dataset: { provider: acc.provider, id: acc.id },
          title: tip,
          onclick: (e) => {
            e.stopPropagation();
            if (!local) return openQuotaPopover(acc, item);
            if (acc.status !== 'connected' || !refs.modelBtn) return openAccountsModal();
            if (!acc.models.some(m => acc.id === AI.selectedAccountId && m.id === AI.selectedModel))
              selectAccountAndModel(acc.id, acc.models[0].id);
            toggleModelPicker(refs.modelBtn);
          },
        },
          h('div.ai-gauge-ring-wrap', null,
            buildQuotaSvg(local ? (pctLabel === 'Pronto' ? 100 : acc.status === 'connected' || acc.status === 'empty' ? 40 : 10) : acc.status === 'connected' ? rem : 15, 26, 2),
            h('div.ai-gauge-core', null, svg(providerIcon(acc.provider))),
          ),
          h('span.ai-gauge-val', null, pctLabel),
        );
        refs.gaugeStrip.append(item);
        continue;
      }

      const conn = accounts.filter((a) => a.status === 'connected');
      const anyAuth = accounts.some((a) => a.status === 'authenticating');
      const rem = poolRemainingPct(accounts);
      const isSelected = accounts.some((a) => a.id === AI.selectedAccountId);
      const isUnknown = rem == null && conn.length > 0;
      const cls = [
        'ai-gauge-item',
        'grouped',
        isSelected ? 'selected' : '',
        isUnknown ? 'unknown' : '',
        !conn.length && !anyAuth ? 'needs-auth' : '',
        anyAuth && !conn.length ? 'auth-busy' : '',
      ].filter(Boolean).join('.');

      const pctLabel = anyAuth && !conn.length
        ? '…'
        : !conn.length
          ? '!'
          : (rem != null ? `${rem}%` : '—');

      const rotOn = isPoolRotationOn(grp.poolId, provider);
      const tip = `${providerTitle(provider)} (${conn.length}/${accounts.length} contas)${rem != null ? ` · ${rem}% pool` : ''}${rotOn ? ' · Rotação automática' : ''}`;

      const item = h(`button.${cls}`, {
        dataset: { provider, group: grp.poolId },
        title: tip,
        onclick: (e) => { e.stopPropagation(); openQuotaPopover(grp, item); },
      },
        h('div.ai-gauge-ring-wrap', null,
          buildQuotaSvg(conn.length ? rem : 15, 26, 2),
          h('div.ai-gauge-core', null, svg(providerIcon(provider))),
          h('span.ai-gauge-cnt', null, String(accounts.length)),
        ),
        h('span.ai-gauge-val', null, pctLabel),
      );
      refs.gaugeStrip.append(item);
    }

  }

  /* ───────────────────────────── render: Projetos & Conversas ───────────────────────────── */

  function questionFor(convId) {
    for (const q of AI.questions.values()) if (q.convId === convId) return q;
  }

  function pendingQuestion(convId) {
    const q = questionFor(convId);
    return q?.thread?.childId ? undefined : q;
  }

  function questionDot() {
    const label = 'Aguardando sua resposta';
    return h('span.ai-question-dot', { title: label, role: 'img', 'aria-label': label });
  }

  function questionContent(text) {
    // Também aceita as referências locais que o agente já envia como pílulas.
    const md = String(text || '').split(/(\x60{3}[\s\S]*?\x60{3}|\x60[^\x60\n]*\x60)/g).map((part, i) =>
      i % 2 ? part : part.replace(/\["([^"\r\n]+)"\]/g, (token, path) => {
        if (!isAbsoluteWinPath(path) || !/\.(png|jpe?g|jfif|webp|gif|bmp|svg|avif|ico|mp3|wav|ogg|opus|m4a|aac|flac|weba|mp4|m4v|webm|mov|ogv|glb|gltf|obj|stl|ply)$/i.test(path)) return token;
        return '![](<'+ path +'>)';
      })).join('');
    const root = h('div.ai-md.ai-question-content');
    root.innerHTML = renderMarkdown(md);
    root.querySelectorAll('.ai-thread-slot').forEach(el => el.remove());
    wireMarkdownInteractions(root);
    return root;
  }

  function questionHistory(msg) {
    if (!msg.questions?.length) return null;
    return h('div.ai-answers', null, msg.questions.map(({ question, answer, childId }) =>
      h('div.ai-answer', null,
        questionContent(question),
        h('strong', null, svg(ICONS.check), h('span', null, answer)),
        childId && AI.conversations.some((c) => c.id === childId)
          ? UI.button('Ver thread', { variant: 'ghost', icon: ICONS.thread, size: 'sm', onClick: () => openConversation(childId) })
          : null,
      )));
  }

  // Cada confirmação encerra um trecho. Registros antigos, sem posição,
  // continuam depois da atividade em vez de inventar uma ordem.
  function activitySegments(msg) {
    const text = msg.thinking || '';
    const tools = msg.tools || [];
    const items = msg.interjections || [];
    const parts = [];
    let start = 0, first = 0;
    for (let i = 0; i <= items.length; i++) {
      const item = items[i];
      const end = Number.isInteger(item?.thinkingAt) ? clamp(item.thinkingAt, start, text.length) : text.length;
      const last = Number.isInteger(item?.toolCount) ? clamp(item.toolCount, first, tools.length) : tools.length;
      const actions = tools.slice(first, last);
      parts.push({
        item, actions, start, thinking: text.slice(start, end),
        tools: start ? actions.map((t) => Number.isFinite(t.at) ? { ...t, at: Math.max(0, t.at - start) } : t) : actions,
        content: item ? '' : msg.content, media: msg.media,
        ts: item ? 0 : msg.ts, durationMs: item || items.length ? 0 : msg.durationMs,
      });
      start = end;
      first = last;
    }
    return parts;
  }

  function syncActivityTimeline(root, msg, streaming) {
    const parts = activitySegments(msg);
    while (root.childElementCount > parts.length) root.lastElementChild.remove();
    let tail = null;
    parts.forEach((part, index) => {
      let slot = root.children[index];
      if (!slot) {
        slot = h('div.ai-activity-slot');
        root.append(slot);
      }
      const prev = slot._part;
      const item = part.item;
      // Fixar os trechos já encerrados preserva imagens, áudio e a expansão
      // manual. Uma ferramenta em andamento ainda pode receber atualização.
      if (item && prev?.item === item && prev.thinking === part.thinking && prev.start === part.start && prev.media === part.media
          && prev.actions.length === part.actions.length && prev.actions.every((t, i) => t === part.actions[i])) return;
      const old = slot.querySelector(':scope > .ai-activity');
      const openStepIds = old ? new Set(Array.from(old.querySelectorAll('details.ai-act-step[open]'), (d) => d.dataset.stepKey)) : null;
      // Texto chegando não muda as etapas: manter o bloco preserva cliques e evita refazer a lista a cada trecho.
      const sig = DM.on() ? '' : JSON.stringify([part.thinking.length, part.actions.map((t) => [t.id, t.status, t.summary, (t.output || '').length]),
        (part.media || []).map((m) => m.status), streaming && !item, !!pendingQuestion(AI.activeConvId), !!part.content?.trim(), part.durationMs]);
      const act = DM.on() ? DM.thought(old, part, streaming && !item, openStepIds)
        : old && old._sig === sig ? old
          : buildActivityEl(part, streaming && !item, { prevOpen: old?._touched ? old.open : null, openStepIds });
      if (act && act !== old && !DM.on()) { act._sig = sig; act._touched = old?._touched; }
      if (old !== act) {
        old?.remove();
        if (act) slot.prepend(act);
      }
      if (!item) tail = act;
      if (prev?.item !== item) {
        slot.querySelector(':scope > .ai-interjections')?.remove();
        if (item) {
          const el = buildMessageEl({ role: 'user', id: item.id, content: item.text, attachments: item.attachments });
          el.prepend(h('span.ai-interjection-label', null, 'Você · Enviado durante a tarefa'));
          slot.append(h('div.ai-interjections', null, el));
        }
      }
      slot._part = part;
    });
    return tail;
  }

  // O backend envia a lista completa. Manter o objeto local preserva o texto,
  // a seleção e o bloqueio contra duplo envio durante mudanças em outros chats.
  function syncQuestions(items) {
    const old = AI.questions;
    const next = new Map();
    for (const q of items) {
      const prev = old.get(q.id);
      const unchanged = prev && prev.thread?.childId === q.thread?.childId;
      next.set(q.id, unchanged ? prev : { ...q, options: q.options || [], choice: -1, text: '' });
      AI.runningConvs.add(q.convId);
    }
    AI.questions = next;
    if (items.some((q) => q.browserWrite == null && !q.thread?.childId && !old.has(q.id))) Sound.play('pop');
    renderRailButton();
    renderConvList();
    renderQuestion();
  }

  function renderQuestion() {
    const slot = refs.questionSlot;
    if (!slot) return;
    const q = AI.activeConv?.id === AI.activeConvId ? questionFor(AI.activeConvId) : null;
    if (slot.firstElementChild?.dataset.id === q?.id && slot.firstElementChild?.dataset.child === (q?.thread?.childId || undefined)) return;
    if (slot.querySelector('[aria-expanded="true"].select')) UI.closeDropdown(true);
    slot.querySelectorAll('.ai-3d-card').forEach(el => el._dispose3D?.());
    slot.querySelectorAll('video,audio').forEach(el => el.pause());
    slot.replaceChildren();
    const last = AI.activeConv?.messages?.at(-1);
    if (last?.role === 'assistant') scheduleMessagePatch(last.id, { immediate: true });
    if (!q) { startBeamLoop(); return; }
    if (typeof q.browserWrite === 'boolean') {
      stopBeamLoop();
      closeMentionMenu();
      const tabs = browserChoices();
      let chosen, write = false;
      const submit = approved => {
        if (q.busy || pendingQuestion(AI.activeConvId) !== q) return;
        if (approved && !chosen) return toast('Escolha uma aba');
        UI.closeDropdown(true);
        q.busy = true;
        aiSend('answerQuestion', {
          id: q.id, convId: q.convId,
          answer: approved ? (write ? 'Permiti visualizar e interagir' : 'Permiti visualizar') : 'Não permiti',
          browserChoice: approved ? { id: chosen.id, url: chosen.url, write } : null
        });
      };
      const picker = UI.select(tabs.map(t => [t.id, t.label]), '', id => {
        chosen = tabs.find(t => t.id === id);
        address.textContent = chosen?.url.slice(0, 240) || '';
      }, { label: 'Aba pessoal', placeholder: 'Escolher uma aba carregada' });
      const address = UI.note('');
      const card = h('section.ai-question', { dataset: { id: q.id }, tabindex: -1, 'aria-label': 'Compartilhar uma aba com a IA' },
        h('div.ai-question-body', null,
        h('div.ai-question-head', null, svg(ICONS.eye), 'Permissão'),
        h('div.ai-thread-title', null, 'Compartilhar uma aba com a IA?'),
        UI.note('A IA vai ler o que aparece nesta aba, inclusive dados da sua conta, tirar capturas de tela e ver a atividade de rede e do console. O acesso acaba quando a aba muda de endereço ou a resposta termina. Dá para revogar no menu da aba.'),
        tabs.length ? picker : UI.empty('Nenhuma aba pessoal carregada e disponível.'),
        address,
        tabs.length && q.browserWrite ? UI.row('Permitir interações', 'Clicar, preencher formulários, editar o visual e testar tamanhos. Vale só nesta resposta.', UI.toggle(false, v => { write = v; }, { label: 'Permitir interações' })) : null),
        h('div.ai-question-actions', null, UI.button('Recusar', { variant: 'ghost', onClick: () => submit(false) }),
          UI.button('Compartilhar', { variant: 'primary', disabled: !tabs.length, onClick: () => submit(true) })));
      slot.append(card);
      scrollBottomIfPinned();
      return;
    }
    if (q.browserScript) {
      stopBeamLoop();
      closeMentionMenu();
      const { site, code, early, file } = q.browserScript;
      const submit = ok => {
        if (q.busy || pendingQuestion(AI.activeConvId) !== q) return;
        q.busy = true;
        aiSend('answerQuestion', { id: q.id, convId: q.convId, answer: ok ? 'Permiti nesta conversa' : 'Não permiti', browserChoice: ok });
      };
      const card = h('section.ai-question', { dataset: { id: q.id }, tabindex: -1, 'aria-label': 'Permitir que a IA rode código nesta aba' },
        h('div.ai-question-body', null,
          h('div.ai-question-head', null, svg(ICONS.terminal), 'Permissão'),
          h('div.ai-thread-title', null, `Rodar código em ${site.replace(/^https?:\/\//, '')}?`),
          UI.note('O código roda com a sua conta neste site e pode ler e fazer o que você faria nele. Se permitir, a IA não pergunta de novo neste site durante esta conversa.'),
          h('pre.ai-lm-approval', null, code),
          early || file ? UI.note([early && 'Roda antes de a página carregar.', file && `O resultado vai para Downloads: ${file}`].filter(Boolean).join(' ')) : null),
        h('div.ai-question-actions', null,
          UI.button('Recusar', { variant: 'ghost', onClick: () => submit(false) }),
          UI.button('Permitir', { variant: 'primary', onClick: () => submit(true) })));
      slot.append(card);
      if (AI.open && AI.view === 'chat' && !AI.modalEl && (document.activeElement === body || document.activeElement === refs.input)) card.focus({ preventScroll: true });
      scrollBottomIfPinned();
      return;
    }
    if (q.thread) {
      const childId = q.thread.childId;
      if (!childId) { stopBeamLoop(); closeMentionMenu(); }
      const card = childId ? threadLink(q.thread.title, childId, true) : threadApproval(q);
      card.dataset.id = q.id;
      if (childId) card.dataset.child = childId;
      slot.append(card);
      if (!childId && AI.open && AI.view === 'chat' && (document.activeElement === body || document.activeElement === refs.input)) {
        card.focus({ preventScroll: true });
      }
      scrollBottomIfPinned();
      return;
    }
    stopBeamLoop();
    closeMentionMenu();

    // Autorização do LM Studio: só há duas respostas, então vira aprovar ou recusar, com o comando inteiro à vista.
    const LM = 'LM Studio · autorizar uma vez?\n';
    if (String(q.question).startsWith(LM) && q.options.length === 2) {
      const [tool, dir, ...detail] = q.question.slice(LM.length).split('\n');
      const reply = (answer) => {
        if (q.busy || pendingQuestion(AI.activeConvId) !== q) return;
        q.busy = true;
        card.querySelectorAll('.btn').forEach((b) => { b.disabled = true; });
        aiSend('answerQuestion', { id: q.id, convId: q.convId, answer });
      };
      const card = h('section.ai-question', { dataset: { id: q.id }, tabindex: -1, 'aria-label': 'Autorização do LM Studio' },
        h('div.ai-question-body', null,
          h('div.ai-question-head', null, svg(ICONS.terminal), `LM Studio · ${tool}`),
          h('div.ai-thread-title', null, tool === 'powershell' ? 'Rodar este comando?' : 'Autorizar esta ação?'),
          h('pre.ai-lm-approval', null, detail.join('\n')),
          UI.note(dir)),
        h('div.ai-question-actions', null,
          UI.button('Recusar', { variant: 'ghost', onClick: () => reply(q.options[0]) }),
          UI.button(q.options[1], { variant: 'primary', onClick: () => reply(q.options[1]) })));
      slot.append(card);
      if (AI.open && AI.view === 'chat' && !AI.modalEl && (document.activeElement === body || document.activeElement === refs.input)) card.focus({ preventScroll: true });
      scrollBottomIfPinned();
      return;
    }

    const { id, convId, options } = q;
    const custom = () => !options.length || q.choice === options.length;
    const answer = () => custom() ? q.text.trim() : options[q.choice];
    const sendAnswer = () => {
      if (q.busy || !answer() || pendingQuestion(AI.activeConvId) !== q) return;
      q.busy = true;
      refresh();
      aiSend('answerQuestion', { id, convId, answer: answer() });
    };
    const submit = UI.button('Responder', { variant: 'primary', icon: ICONS.check, onClick: sendAnswer });
    const stop = UI.button('Parar tarefa', {
      variant: 'ghost', icon: ICONS.stopSquare,
      onClick: () => {
        if (q.busy || pendingQuestion(AI.activeConvId) !== q) return;
        q.busy = true;
        refresh();
        aiSend('stopTurn', { convId, questionId: id });
      },
    });
    const pickOther = () => { if (options.length && q.choice !== options.length) { q.choice = options.length; refresh(); } };
    const field = UI.field({
      placeholder: options.length ? 'Ou escreva outra resposta…' : 'Digite sua resposta…', value: q.text, icon: options.length ? ICONS.pencil : null,
      onInput: (text) => { q.text = text; pickOther(); refresh(); },
    });
    field.classList.add('ai-question-other');
    field.input.maxLength = 4000;
    field.input.setAttribute('aria-label', 'Sua resposta');
    field.input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.isComposing && !e.repeat) {
        e.preventDefault();
        sendAnswer();
      }
    });
    const choices = options.map((label, i) => {
      const btn = UI.button(label, { onClick: () => { q.choice = i; refresh(); } });
      btn.addEventListener('dblclick', sendAnswer);
      btn.prepend(UI.kbd(String(i + 1)));
      btn.append(svg(ICONS.check));
      return btn;
    });
    function refresh() {
      choices.forEach((btn, i) => {
        btn.setAttribute('aria-pressed', String(q.choice === i));
        btn.disabled = !!q.busy;
      });
      field.classList.toggle('on', !!options.length && custom());
      field.inert = !!q.busy;
      stop.disabled = !!q.busy;
      submit.disabled = !!q.busy || !answer();
    }
    const card = h('section.ai-question', { dataset: { id }, tabindex: -1, 'aria-label': 'Pergunta da IA' },
      h('div.ai-question-body', null,
        h('div.ai-question-head', null, svg(ICONS.messageSquare), 'A IA precisa da sua resposta'),
        h('div.ai-question-text', null, questionContent(q.question)),
        options.length ? h('div.ai-question-opts', null, choices) : null, field,
      ),
      h('div.ai-question-actions', null, stop, submit),
    );
    card.addEventListener('keydown', (e) => {
      if (e.target.closest('.ai-question-content') || e.target === field.input || e.ctrlKey || e.altKey || e.metaKey || e.repeat) return;
      if (/^[1-9]$/.test(e.key) && choices[e.key - 1]) {
        e.preventDefault();
        choices[e.key - 1].click();
        submit.focus();
      }
    });
    refresh();
    slot.append(card);
    if (AI.open && AI.view === 'chat' && !AI.modalEl && !refs.side?.contains(document.activeElement) &&
        (document.activeElement === body || document.activeElement === refs.input)) {
      card.focus({ preventScroll: true });
    }
    scrollBottomIfPinned();
  }

  function buildConvRow(c, kids = []) {
    const active = AI.view === 'chat' && c.id === AI.activeConvId;
    const running = AI.runningConvs.has(c.id);
    const waiting = pendingQuestion(c.id);

    const moreBtn = h('button.ai-mini-ib.ai-conv-more', {
      title: 'Opções',
      onclick: (e) => {
        e.stopPropagation();
        const r = moreBtn.getBoundingClientRect();
        openConvContextMenu(c, r.right, r.bottom + 4);
      },
    }, svg(ICONS.ellipsis));

    const row = h(`div.ai-conv-row${active ? '.active' : ''}${c.parentId ? '.thread' : ''}`, {
      tabindex: 0, role: 'group', 'aria-current': active ? 'true' : null,
      'aria-label': [c.title || 'Nova conversa', waiting ? 'Aguardando resposta' : running ? 'Em andamento' : '', c.pinned && 'Fixada'].filter(Boolean).join(', '),
      title: c.title || 'Nova conversa',
      onclick: () => openConversation(c.id),
      oncontextmenu: (e) => { e.preventDefault(); openConvContextMenu(c, e.clientX, e.clientY); },
    },
      waiting ? h('span.ai-conv-ico', null, questionDot()) : running
        ? h('span.ai-conv-ico', null, h('span.ai-spinner', { style: 'width:12px;height:12px;border-width:1.6px' }))
        : h(`span.ai-conv-ico.${c.provider || ''}`, null, svg(c.provider ? providerIcon(c.provider) : ICONS.messageSquare)),
      h('span.ai-conv-title', null, c.title || 'Nova conversa'),
      c.pinned ? (() => { const s = svg(ICONS.pin); s.classList.add('ai-conv-pin'); return s; })() : null,
      h('span.ai-conv-end', null,
        waiting ? h('span.ai-conv-st.ask', null, 'Responder')
          : !running && AI.doneUnseen.has(c.id) ? h('span.ai-conv-st.done', { title: 'Terminou e você ainda não viu' }, 'Pronto')
            : running ? null : h('time.ai-conv-time', null, fmtRelTime(c.updatedAt || c.createdAt)),
        moreBtn),
    );
    row.dataset.key = 'chat:' + c.id;
    if (c.parentId) return [row];
    kids.sort((a, b) => a.createdAt - b.createdAt);
    return [row, ...kids.flatMap(child => buildConvRow(child))];
  }

  /* ── Threads: sub-conversas aninhadas sob uma conversa-mãe ── */
  function threadsOf(parentId) {
    return (AI.conversations || []).filter((t) => t.parentId === parentId).sort((a, b) => a.createdAt - b.createdAt);
  }
  function findThread(parentId, title) {
    return AI.conversations.find((c) => c.parentId === parentId && c.title === title);
  }

  function threadLink(title, childId, working) {
    return h('div.ai-thread-card', { tabindex: -1 },
      h('span.ai-thread-ico', null, working ? h('span.ai-spinner') : svg(ICONS.thread)),
      h('div.ai-thread-meta', null,
        h('b', null, title),
        h('span', null, working ? 'Em execução · O resultado voltará para este chat' : 'Conversa vinculada'),
      ),
      UI.button('Ver thread', { icon: ICONS.thread, size: 'sm', onClick: () => openConversation(childId) }),
    );
  }

  function threadApproval(q) {
    const { id, convId, thread } = q;
    const live = !!id;
    const accounts = connectedAccounts().filter((a) => a.models?.length);
    const match = (a, requested) => requested && a.models.find((m) => m.id === requested || m.name === requested);
    const suggestion = String(thread.model || '').trim();
    const preferred = accounts.find((a) => a.id === thread.accountId);
    const suggested = preferred && match(preferred, suggestion) ? preferred : accounts.find((a) => match(a, suggestion));
    let account = accounts.find((a) => a.id === q.pickedAccount)
      || suggested
      || preferred || accounts.find((a) => a.id === AI.selectedAccountId) || accounts[0];
    const fields = h('div.ai-thread-fields');
    const card = h('section.ai-question.ai-thread-approval', { tabindex: -1, 'aria-label': 'Aprovar thread' });
    const sendChoice = (approved) => {
      if (q.busy || AI.activeConvId !== convId || (live && pendingQuestion(convId) !== q)) return;
      const model = q.pickedModel || '';
      const effort = q.pickedEffort || '';
      const accountId = account?.id || '';
      if (approved && !connectedAccounts().some((a) => a.id === accountId && a.models?.some((m) => m.id === model))) {
        toast('Escolha uma assinatura e um modelo disponíveis');
        return;
      }
      if (!live && !approved) {
        card.replaceWith(UI.button('Rever proposta de thread', {
          icon: ICONS.thread, size: 'sm', onClick: (e) => e.currentTarget.replaceWith(card),
        }));
        return;
      }
      q.busy = true;
      card.querySelectorAll('button').forEach((b) => { b.disabled = true; });
      if (live) {
        aiSend('answerThread', { id, convId, approved, accountId, model, effort });
      } else {
        aiSend('startThread', { parentId: convId, title: thread.title, prompt: thread.prompt, accountId, model, effort });
      }
    };
    const approve = UI.button(thread.resumeId ? 'Aprovar e enviar' : 'Aprovar e iniciar', { icon: ICONS.thread, variant: 'primary', onClick: () => sendChoice(true) });
    const decline = UI.button('Recusar', { variant: 'ghost', onClick: () => sendChoice(false) });
    const renderFields = () => {
      if (!account) {
        fields.replaceChildren(UI.button('Conectar assinatura', { onClick: () => openAccountsModal() }));
      } else {
        q.pickedAccount = account.id;
        q.pickedModel = (match(account, q.pickedModel) || match(account, suggestion) || account.models[0]).id;
        const mdl = match(account, q.pickedModel);
        const { levels, current } = resolveEffortForModel(mdl, q.pickedEffort || (mdl.id === suggestion && thread.effort) || mdl.defaultEffort);
        q.pickedEffort = current?.id || '';
        const lbl = (text, sel) => h('div.ai-thread-field', null, h('span', null, text), sel);
        const refocus = (i) => fields.querySelectorAll('.select')[i]?.focus();
        fields.replaceChildren(
          lbl('Assinatura', UI.select(accounts.map((a) => [a.id, a.label, { icon: providerIcon(a.provider), hint: providerTitle(a.provider) }]),
            q.pickedAccount, (v) => { account = accounts.find((a) => a.id === v); renderFields(); refocus(0); },
            { label: 'Assinatura da thread' })),
          lbl('Modelo', UI.select(account.models.map((m) => [m.id, m.name || m.id]), q.pickedModel, (v) => { q.pickedModel = v; renderFields(); refocus(1); },
            { label: 'Modelo da thread' })),
        );
        if (levels.length) fields.append(lbl('Raciocínio', UI.select(
          levels.map(l => [l.id, l.label || effortLabelFor(l.id)]),
          current.id, v => { q.pickedEffort = v; }, { label: 'Raciocínio da thread' })));
      }
      approve.disabled = !account;
      if (q.busy) card.querySelectorAll('button').forEach((b) => { b.disabled = true; });
    };
    card.append(
      h('div.ai-question-body', null,
        h('div.ai-question-head', null, svg(ICONS.thread), thread.resumeId ? 'Continuar thread' : 'Nova thread'),
        h('div.ai-thread-title', null, thread.title),
        h('div.ai-thread-prompt', null, thread.prompt),
        thread.resumeId
          ? UI.button('Ver histórico', { icon: ICONS.thread, variant: 'ghost', size: 'sm', onClick: () => openConversation(thread.resumeId) })
          : h('div.ai-thread-hint', null, 'Começa sem o histórico deste chat e devolve o resultado aqui.'),
        suggestion && !suggested ? h('div.ai-thread-hint', null, 'Modelo sugerido indisponível: ', h('b', null, suggestion)) : null,
        fields,
      ),
      h('div.ai-question-actions', null, decline, approve),
    );
    renderFields();
    if (live) card.dataset.id = id;
    card._refreshThread = (failed) => {
      if (!live) {
        const found = findThread(convId, thread.title);
        if (found) { card.replaceWith(threadLink(thread.title, found.id, false)); return; }
        if (failed) { q.busy = false; decline.disabled = false; }
      }
      if (!q.busy && !card.querySelector('.select[aria-expanded="true"]')) {
        const fresh = connectedAccounts().filter((a) => a.models?.length);
        if (JSON.stringify(fresh.map((a) => [a.id, a.label, a.models])) !== JSON.stringify(accounts.map((a) => [a.id, a.label, a.models]))) {
          card.replaceWith(threadApproval(q));
        } else if (failed && !live) renderFields();
      }
    };
    return card;
  }

  function refreshThreadCards(failed = false) {
    for (const el of drawerEl?.querySelectorAll('.ai-thread-approval') || []) el._refreshThread(failed);
  }

  // Blocos antigos são só propostas. Renderizar o histórico nunca inicia uma tarefa.
  function hydrateThreadCards(root) {
    for (const slot of root.querySelectorAll('.ai-thread-slot')) {
      let spec;
      try { spec = JSON.parse(slot.dataset.payload); } catch { slot.remove(); continue; }
      const convId = AI.activeConv?.id;
      const prompt = String(spec?.prompt || '').trim();
      const title = Array.from(String(spec?.title || '').trim() || 'Thread').slice(0, 48).join('');
      if (!convId || !prompt || AI.activeConv.parentId) {
        slot.replaceWith(h('div.ai-thread-prompt', null, prompt || title));
        continue;
      }
      const existing = findThread(convId, title);
      slot.replaceWith(existing ? threadLink(title, existing.id, false)
        : threadApproval({ convId, thread: { ...spec, title, prompt } }));
    }
  }

  /* ───────────────────────────── Barra lateral: ordem e arrastar ───────────────────────────── */

  // Listas: 'sections', 'projects', 'team', 'agents:<projeto>', 'chats:<projeto>', 'pinned', 'recent:<faixa de data>'.
  // A ordem manual fica em AI.side[lista] = { ids, at }; lista ausente segue a ordem automática.
  const SIDE_SECS = [['team', 'Equipe'], ['projects', 'Projetos'], ['chats', 'Conversas']];
  const DAY_GROUPS = ['Hoje', 'Ontem', 'Últimos 7 dias', 'Mais antigas'];
  let SD = null; // arraste em andamento
  let sideLand = ''; // item pousando depois de solto
  let sideKeep = ''; // chat recém-movido: fica à vista mesmo além do "Mostrar mais"

  const chatTs = (c) => c.updatedAt || c.createdAt || 0;
  const chatProject = (c) => (c.projectId && findProject(c.projectId) ? c.projectId : '');
  const agentHome = (a) => (a.homeProjectId && findProject(a.homeProjectId) ? a.homeProjectId : '');
  const dayGroup = (c) => {
    const day0 = new Date().setHours(0, 0, 0, 0) / 1000, ts = chatTs(c);
    return ts >= day0 ? 0 : ts >= day0 - 86400 ? 1 : ts >= day0 - 7 * 86400 ? 2 : 3;
  };
  /** Conversas de primeiro nível: sem agentes e sem threads. */
  function sideRoots() {
    const byId = new Map(AI.conversations.map((c) => [c.id, c]));
    return AI.conversations
      .filter((c) => !c.agentId && !(byId.get(c.parentId) && !byId.get(c.parentId).agentId))
      .sort((a, b) => chatTs(b) - chatTs(a));
  }
  /** Aplica a ordem manual. Quem ainda não está nela entra no começo (ou no fim). */
  function sideOrdered(key, items, newLast = false) {
    const ids = AI.side[key]?.ids;
    if (!ids) return items;
    const pos = new Map(ids.map((id, i) => [id, i]));
    const at = new Map(items.map((x, i) => [x, pos.get(x.id) ?? (newLast ? 1e6 : -1e6) + i]));
    return [...items].sort((a, b) => at.get(a) - at.get(b));
  }
  /** Soltas: a posição manual vale até a conversa ser usada de novo; aí volta a subir sozinha. */
  function sideRecent(items) {
    const { ids, at } = AI.side.recent || {};
    if (!ids) return items;
    const pos = new Map(ids.map((id, i) => [id, i]));
    const held = items.filter((c) => pos.has(c.id) && chatTs(c) <= at).sort((a, b) => pos.get(a.id) - pos.get(b.id));
    const out = [...held];
    for (const c of items) {
      if (held.includes(c)) continue;
      const i = out.findIndex((x) => chatTs(x) < chatTs(c));
      out.splice(i < 0 ? out.length : i, 0, c);
    }
    return out;
  }
  function sideItems(list, roots) {
    const [kind, id] = list.split(/:(.*)/);
    if (kind === 'sections') return sideOrdered(kind, SIDE_SECS.map(([sid, label]) => ({ id: sid, label })), true);
    if (kind === 'projects') return sideOrdered(kind, AI.projects);
    if (kind === 'team') return sideOrdered(kind, AI.agents.filter((a) => !agentHome(a)), true);
    if (kind === 'agents') return sideOrdered(list, AI.agents.filter((a) => agentHome(a) === id), true);
    roots ||= sideRoots();
    if (kind === 'chats') {
      const all = sideOrdered(list, roots.filter((c) => chatProject(c) === id));
      return [...all.filter((c) => c.pinned), ...all.filter((c) => !c.pinned)];
    }
    const loose = roots.filter((c) => !chatProject(c));
    if (kind === 'pinned') return sideOrdered(kind, loose.filter((c) => c.pinned));
    return sideRecent(loose.filter((c) => !c.pinned && dayGroup(c) === +id));
  }
  function saveSideOrder(key, ids) {
    if (ids.length) AI.side[key] = { ids, at: Date.now() / 1000 };
    else delete AI.side[key];
    aiSend('setSideOrder', { key, ids });
  }

  /** Muda a conversa (e as threads dela) de projeto; '' = fora de projetos. */
  function moveChat(c, pid, pinned = !!c.pinned) {
    const p = findProject(pid);
    const msg = { convId: c.id };
    if ((c.projectId || '') !== pid) msg.projectId = pid;
    if (!!c.pinned !== pinned) msg.pinned = pinned;
    aiSend('updateConv', msg);
    c.pinned = pinned;
    c.projectId = pid;
    for (const t of AI.conversations) if (t.parentId === c.id && !t.agentId) t.projectId = pid;
    const open = AI.activeConv;
    if (msg.projectId != null && open && (open.id === c.id || open.parentId === c.id)) {
      open.projectId = pid;
      AI.activeProjectId = pid;
      if (p?.folders?.length) open.cwd = p.folders[0];
      renderTopBar();
      renderComposerBar();
    }
    if (msg.projectId != null) toast(p ? `Movido para ${p.name}` : 'Fora do projeto');
    else if (msg.pinned != null) toast(pinned ? 'Fixado' : 'Desafixado');
  }
  /** Coloca o agente dentro de um projeto; '' = universal. */
  function moveAgent(ag, pid) {
    if (agentHome(ag) === pid) return;
    const p = findProject(pid);
    ag.homeProjectId = pid;
    aiSend('moveAgent', { agentId: ag.id, projectId: pid });
    renderTopBar();
    toast(!p ? `${ag.name} voltou a ser universal`
      : p.folders?.length ? `${ag.name} agora trabalha em ${p.name}`
        : `${ag.name} entrou em ${p.name}. Sem pasta no projeto, vale a pasta do agente`, p && !p.folders?.length ? 3600 : 2200);
  }

  /** Grava o resultado de um arraste: muda de lugar e, quando a posição importa, salva a ordem. */
  function sideCommit(kind, id, to, from) {
    const [k, pid] = to.list.split(/:(.*)/);
    const place = () => {
      const ids = sideItems(to.list).map((x) => x.id).filter((x) => x !== id);
      const i = to.after == null ? 0 : (ids.indexOf(to.after) + 1 || ids.length);
      ids.splice(i, 0, id);
      return ids;
    };
    if (kind === 'sec' || kind === 'proj') {
      saveSideOrder(k, place());
      if (kind === 'proj') AI.projects = sideItems('projects');
      return;
    }
    if (kind === 'agent') {
      moveAgent(findAgent(id), pid || '');
      if (!to.into) saveSideOrder(to.list, place());
      return;
    }
    const c = AI.conversations.find((x) => x.id === id);
    if (!c) return;
    if (to.list !== from.list) moveChat(c, k === 'chats' ? pid : '', k === 'chats' ? !!c.pinned : k === 'pinned');
    sideKeep = id;
    if (k === 'recent') saveSideOrder('recent', DAY_GROUPS.flatMap((_, i) => (String(i) === pid ? place() : sideItems(`recent:${i}`).map((x) => x.id))));
    else if (k === 'pinned') saveSideOrder('pinned', place());
    else if (!to.into && (to.list === from.list || AI.side[to.list])) {
      if (!AI.side[to.list]) toast(`${findProject(pid).name} agora segue a sua ordem`, 2600);
      saveSideOrder(to.list, place());
    }
  }

  const sideKey = (kind, id) => `${kind}:${id}`;
  const reducedMotion = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  const SIDE_EASE = 'cubic-bezier(.22, .9, .28, 1)';

  /** Refaz a lista e desliza cada item do lugar antigo para o novo. */
  function sideFlip(build) {
    const L = refs.convList;
    const searching = AI.searchQuery.trim() || refs.searchFilter.value !== 'all';
    const on = AI.open && L.offsetParent && !searching && !L._wasSearch && !reducedMotion();
    L._wasSearch = searching;
    const first = new Map();
    if (on) for (const el of L.querySelectorAll('[data-key]')) first.set(el.dataset.key, el.getBoundingClientRect().top);
    const st = L.scrollTop;
    build();
    if (SD?.kind !== 'sec' && L.scrollTop !== st) L.scrollTop = st;
    if (!first.size) return;
    const box = L.getBoundingClientRect();
    const items = [...L.querySelectorAll('[data-key]')].map((el) => ({ el, key: el.dataset.key, top: el.getBoundingClientRect().top }));
    const shift = new Map();
    for (const it of items) {
      const was = first.get(it.key);
      const parent = it.el.parentElement.closest('[data-key]');
      const base = (parent && shift.get(parent.dataset.key)) || 0;
      if (was == null) {
        shift.set(it.key, base);
        if (it.key !== sideLand) it.el.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 160, easing: 'ease-out' });
        continue;
      }
      const seen = (y) => y > box.top - 60 && y < box.bottom + 20;
      const d = it.key === sideLand || !(seen(was) || seen(it.top)) ? base : was - it.top;
      shift.set(it.key, d);
      if (Math.abs(d - base) > .5) it.el.animate([{ transform: `translateY(${d - base}px)` }, { transform: 'none' }], { duration: 230, easing: SIDE_EASE });
    }
  }

  function renderConvList() {
    if (!refs.convList) return;
    if (!SD?.on) return sideFlip(buildConvList);
    sideFlip(() => { sideMeasure(); SD.target = sideTarget(); buildConvList(); });
  }

  /** Mede a lista sem o item arrastado. O alvo sai sempre daqui, então nunca oscila com a prévia. */
  function sideMeasure() {
    const L = refs.convList;
    const scroll = L.scrollTop;
    SD.target = null;
    buildConvList();
    const off = L.scrollTop - L.getBoundingClientRect().top;
    const box = (el) => { const r = el.getBoundingClientRect(); return { top: r.top + off, bottom: r.bottom + off }; };
    SD.rows = {};
    for (const el of L.querySelectorAll('[data-list]')) {
      let last = el;
      while (last.nextElementSibling?.dataset.of === el.dataset.id) last = last.nextElementSibling;
      (SD.rows[el.dataset.list] ||= []).push({ id: el.dataset.id, pinned: 'pinned' in el.dataset, top: box(el).top, bottom: box(last).bottom });
    }
    SD.zones = [...L.querySelectorAll('[data-zone]')].map((el) => ({ id: el.dataset.zone, closed: 'closed' in el.dataset, ...box(el) }));
    L.scrollTop = scroll;
  }

  function sideTarget() {
    const L = refs.convList, r = L.getBoundingClientRect(), home = SD.home;
    if (SD.x > r.right + 90 || SD.x < r.left - 90) return home; // longe da barra: desiste
    const y = SD.y - r.top + L.scrollTop, top = y - SD.grab;
    const chat = SD.kind === 'chat' ? SD.item : null;
    /** Vaga mais próxima dentro da lista, respeitando a divisão entre fixados e soltos. */
    const near = (list) => {
      const all = SD.rows[list] || [];
      const rows = chat && list.startsWith('chats:') ? all.filter((x) => x.pinned === !!chat.pinned) : all;
      const before = rows.length ? all[all.indexOf(rows[0]) - 1] : chat?.pinned ? null : all.at(-1);
      const slots = [{ after: before?.id ?? null, y: rows[0]?.top ?? 0 }, ...rows.map((x, i) => ({ after: x.id, y: rows[i + 1]?.top ?? x.bottom }))];
      const best = slots.reduce((a, b) => (Math.abs(b.y - top) < Math.abs(a.y - top) ? b : a));
      return { list, after: best.after };
    };
    if (SD.kind === 'sec') return near('sections');
    if (SD.kind === 'proj') return near('projects');
    const dist = (z) => Math.max(z.top - y, y - z.bottom, 0);
    const z = SD.zones.reduce((a, b) => (!a || dist(b) < dist(a) ? b : a), null);
    if (!z) return home;
    const pid = z.id.startsWith('proj:') ? z.id.slice(5) : '';
    if (!chat) {
      if (z.id === 'team') return near('team');
      if (!pid) return home;
      return z.closed ? { list: `agents:${pid}`, after: null, into: true } : near(`agents:${pid}`);
    }
    if (z.id === 'team') return home;
    if (z.id === 'pinned') return near('pinned');
    if (!pid) return near(`recent:${dayGroup(chat)}`);
    const list = `chats:${pid}`;
    if (z.closed) return { list, after: null, into: true };
    if (home.list === list || AI.side[list]) return near(list);
    // Projeto em ordem automática: mostra onde a conversa vai ficar pela data
    const above = sideItems(list).filter((c) => c.id !== chat.id && (c.pinned === chat.pinned ? chatTs(c) >= chatTs(chat) : c.pinned));
    return { list, after: above.at(-1)?.id ?? null };
  }

  function sideRetarget() {
    const t = sideTarget(), cur = SD.target;
    if (t.list === cur?.list && t.after === cur.after && !!t.into === !!cur.into) return;
    SD.target = t;
    clearTimeout(SD.spring);
    if (t.into) {
      const pid = t.list.split(/:(.*)/)[1];
      SD.spring = setTimeout(() => { SD?.opened.add(pid); if (SD) renderConvList(); }, 550);
    }
    sideFlip(buildConvList);
  }

  function sideStart() {
    const { row, kind, id } = SD, L = refs.convList;
    const r = row.getBoundingClientRect();
    const list = row.closest('[data-list]').dataset.list;
    const peers = [...L.querySelectorAll('[data-list]')].filter((el) => el.dataset.list === list).map((el) => el.dataset.id);
    closeCtx();
    SD.on = true;
    SD.item = kind === 'chat' ? AI.conversations.find((c) => c.id === id) : null;
    SD.grab = SD.y0 - r.top;
    SD.h = r.height;
    SD.home = { list, after: peers[peers.indexOf(id) - 1] ?? null };
    SD.opened = new Set();
    SD.key = sideKey(kind, id);
    sideKeep = '';
    const copy = row.cloneNode(true);
    copy.classList.remove('active');
    SD.ghost = h('div.ai-side-ghost', { style: `width:${r.width}px`, 'aria-hidden': 'true' }, h('div', null, copy));
    drawerEl.append(SD.ghost);
    const g = SD.ghost.getBoundingClientRect(); // a gaveta pode ter transform: corrige a origem do fixed
    SD.ox = r.left - g.left;
    SD.oy = r.top - g.top;
    drawerEl.classList.add('side-drag');
    try { L.setPointerCapture(SD.pid); } catch { /* ponteiro já solto */ }
    sideGhost();
    if (kind !== 'sec') renderConvList();
    else sideFlip(() => {
      // Só os títulos: o que está na mão continua embaixo do ponteiro
      sideMeasure();
      const rows = SD.rows.sections, i = rows.findIndex((x) => x.id === SD.home.after);
      L.scrollTop = 0;
      L.style.paddingTop = `${Math.max(4, 4 + r.top - L.getBoundingClientRect().top - (i < 0 ? rows[0].top : rows[i].bottom))}px`;
      sideMeasure();
      SD.target = sideTarget();
      buildConvList();
    });
    const edge = () => {
      if (!SD) return;
      const b = L.getBoundingClientRect(), zone = 38;
      const v = SD.y < b.top + zone ? SD.y - b.top - zone : SD.y > b.bottom - zone ? SD.y - b.bottom + zone : 0;
      if (v) {
        const was = L.scrollTop;
        L.scrollTop += clamp(v / 4, -11, 11);
        if (L.scrollTop !== was) sideRetarget();
      }
      SD.raf = requestAnimationFrame(edge);
    };
    SD.raf = requestAnimationFrame(edge);
  }
  function sideGhost() {
    SD.ghost.style.transform = `translate3d(${SD.ox + clamp(SD.x - SD.x0, -28, 28)}px, ${SD.oy + SD.y - SD.y0}px, 0)`;
  }

  function sideDown(e) {
    if (SD || e.button !== 0 || e.pointerType === 'touch' || AI.searchQuery.trim() || refs.searchFilter.value !== 'all') return;
    const row = e.target.closest('[data-drag]');
    if (!row || e.target.closest('button, input, a')) return;
    const [kind, id] = row.dataset.drag.split(/:(.*)/);
    SD = { on: false, row, kind, id, pid: e.pointerId, x0: e.clientX, y0: e.clientY, x: e.clientX, y: e.clientY };
    addEventListener('pointermove', sideMove, true);
    addEventListener('pointerup', sideUp, true);
    addEventListener('pointercancel', sideCancel, true);
    addEventListener('blur', sideCancel);
  }
  function sideMove(e) {
    if (!SD || e.pointerId !== SD.pid) return;
    SD.x = e.clientX;
    SD.y = e.clientY;
    if (!SD.on) {
      if (Math.hypot(SD.x - SD.x0, SD.y - SD.y0) < 5) return;
      if (!SD.row.isConnected) SD.row = refs.convList.querySelector(`[data-drag="${CSS.escape(SD.row.dataset.drag)}"]`);
      if (!SD.row) return sideEnd(false);
      return sideStart();
    }
    e.preventDefault();
    sideGhost();
    sideRetarget();
  }
  const sideUp = (e) => { if (e.pointerId === SD?.pid) sideEnd(true); };
  const sideCancel = () => sideEnd(false);

  function sideEnd(commit) {
    const s = SD;
    if (!s) return;
    removeEventListener('pointermove', sideMove, true);
    removeEventListener('pointerup', sideUp, true);
    removeEventListener('pointercancel', sideCancel, true);
    removeEventListener('blur', sideCancel);
    clearTimeout(s.spring);
    cancelAnimationFrame(s.raf);
    SD = null;
    if (!s.on) return;
    // O clique que o navegador dispara ao soltar não abre nada
    const eat = (e) => { e.stopPropagation(); e.preventDefault(); };
    addEventListener('click', eat, { capture: true, once: true });
    setTimeout(() => removeEventListener('click', eat, true), 60);
    const L = refs.convList, to = s.target;
    try { L.releasePointerCapture(s.pid); } catch { /* já solto */ }
    drawerEl.classList.remove('side-drag');
    if (commit && to && (to.list !== s.home.list || (to.after !== s.home.after && !to.into))) {
      const p = s.opened.has(to.list.split(/:(.*)/)[1]) && findProject(to.list.split(/:(.*)/)[1]);
      if (p) { p.collapsed = false; aiSend('updateProject', { projectId: p.id, collapsed: false }); }
      sideCommit(s.kind, s.id, to, s.home);
      Sound.play('tick');
    }
    sideLand = s.key;
    renderConvList();
    const find = (key) => L.querySelector(`[data-key="${CSS.escape(key)}"]`);
    const el = find(s.key), inside = !el && to && find(sideKey('proj', to.list.split(/:(.*)/)[1]));
    el?.scrollIntoView({ block: 'nearest' });
    const from = s.ghost.getBoundingClientRect(), dest = (el || inside)?.getBoundingClientRect();
    const done = () => {
      s.ghost.remove();
      if (sideLand === s.key) sideLand = '';
      find(s.key)?.classList.remove('landing');
    };
    if (!dest || reducedMotion()) return done();
    const now = new DOMMatrix(getComputedStyle(s.ghost).transform);
    s.ghost.classList.add('drop');
    const move = s.ghost.animate([
      { transform: `translate3d(${now.e}px, ${now.f}px, 0)`, opacity: 1 },
      { transform: `translate3d(${now.e + dest.left - from.left}px, ${now.f + dest.top - from.top}px, 0)`, opacity: el ? 1 : 0 },
    ], { duration: 200, easing: SIDE_EASE, fill: 'forwards' });
    move.onfinish = move.oncancel = done;
    setTimeout(done, 400); // janela oculta não termina animações
  }

  /** Alt+↑/↓ move o item focado dentro da própria lista. */
  function sideNudge(row, step) {
    const list = row.dataset.list, id = row.dataset.id;
    if (!list || !row.dataset.drag) return;
    const items = sideItems(list), i = items.findIndex((x) => x.id === id), other = items[i + step];
    if (!other || !!other.pinned !== !!items[i].pinned) return;
    sideCommit(row.dataset.drag.split(':')[0], id, { list, after: (step > 0 ? other : items[i - 2])?.id ?? null }, { list });
    renderConvList();
    refs.convList.querySelector(`[data-key="${CSS.escape(row.dataset.key)}"]`)?.focus();
  }

  function buildAgentRow(ag, list) {
    const mini = list !== 'team';
    const isAct = AI.view === 'chat' && (AI.activeAgentId === ag.id || AI.activeConv?.agentId === ag.id);
    const isRun = ag.running || (ag.dmConvId && AI.runningConvs.has(ag.dmConvId));
    const size = mini ? '.xs' : '';
    const home = findProject(agentHome(ag));
    const moreBtn = h('button.ai-mini-ib', {
      title: 'Opções do agente',
      onclick: (e) => {
        e.stopPropagation();
        const r = moreBtn.getBoundingClientRect();
        openAgentContextMenu(ag, r.right, r.bottom + 4);
      },
    }, svg(ICONS.ellipsis));
    const key = sideKey('agent', ag.id);
    return h(`div.ai-ag-row${isAct ? '.active' : ''}${ag.isRightHand ? '.rh' : ''}${mini ? '.mini' : ''}${sideLand === key ? '.landing' : ''}`, {
      tabindex: 0, role: 'group', 'aria-label': home ? `${ag.name}, agente em ${home.name}` : ag.name,
      dataset: { key, drag: key, list, id: ag.id },
      title: `${ag.name}${ag.role ? ' — ' + ag.role : ''}${home ? `\nTrabalha em: ${home.name}` : ''}\nModelo: ${ag.model || 'Padrão'}\nMemórias: ${ag.memoryCount || 0}`,
      onclick: () => openAgentDm(ag.id),
      oncontextmenu: (e) => { e.preventDefault(); openAgentContextMenu(ag, e.clientX, e.clientY); },
    },
      pendingQuestion(ag.dmConvId) ? h(`span.ai-ag-av${size}`, null, questionDot()) : isRun
        ? h(`span.ai-ag-av.busy${size}`, { style: ag.color ? `--ag-c:${ag.color}` : null }, h('span.ai-spinner', { style: 'width:12px;height:12px;border-width:1.6px' }))
        : makeAgentAvatarEl(ag, mini ? 'xs' : ''),
      h('div.ai-ag-meta', null,
        h('div.ai-ag-name-row', null,
          h('span.ai-ag-name', null, ag.name),
          ag.isRightHand ? h('span.ai-ag-rh-tag', { title: 'Braço Direito' }, svg(ICONS.crown)) : null,
        ),
        mini ? null : h('span.ai-ag-role', null, ag.role || (ag.isRightHand ? 'Braço Direito' : 'Especialista')),
      ),
      ag.dmUnread > 0
        ? h('span.ai-ag-unread.dm', { title: `${ag.dmUnread} mensagem(ns) nova(s)` }, String(ag.dmUnread))
        : ag.unreadNotes > 0
        ? h('span.ai-ag-unread', { title: `${ag.unreadNotes} briefing(s) da equipe` }, String(ag.unreadNotes))
        : null,
      h('div.ai-ag-acts', null, moreBtn),
    );
  }

  function buildConvList() {
    const L = refs.convList;
    L.replaceChildren();
    const drag = SD?.on ? SD : null;
    if (drag?.kind !== 'sec') L.style.paddingTop = '';
    const others = (items, kind) => (drag?.kind === kind ? items.filter((x) => x.id !== drag.id) : items);
    const target = (list) => (drag?.target?.list === list && !drag.target.into ? drag.target : null);
    /** Põe os itens no lugar e abre a vaga do que está sendo arrastado. */
    const fill = (host, list, items, make) => {
      const t = target(list);
      const slot = () => h('div.ai-side-slot', {
        dataset: { key: drag.key },
        style: `height:${drag.kind === 'agent' ? (list === 'team' ? Math.max(drag.h, 42) : 32) : drag.h}px`,
      });
      let open = !!t;
      if (t && t.after == null) { host.append(slot()); open = false; }
      for (const x of items) {
        host.append(...[make(x)].flat());
        if (open && t.after === x.id) { host.append(slot()); open = false; }
      }
      if (open) host.append(slot());
    };

    // Arrastando uma seção: só os títulos
    if (drag?.kind === 'sec') {
      fill(L, 'sections', others(sideItems('sections'), 'sec'), (s) =>
        h('div.ai-sec-hd', { dataset: { key: sideKey('sec', s.id), list: 'sections', id: s.id } }, h('span.ai-sec-lbl', null, s.label)));
      return;
    }

    const terms = normSearchText(AI.searchQuery).trim().split(/\s+/).filter(Boolean);
    const filter = refs.searchFilter.value;
    const q = terms.length > 0 || filter !== 'all';
    const matches = (...fields) => {
      if (!terms.length) return true;
      const text = normSearchText(fields.join(' '));
      return terms.every(term => text.includes(term));
    };
    const projects = new Map(AI.projects.map(p => [p.id, p.name]));
    const byId = new Map(AI.conversations.map(c => [c.id, c]));
    const waiting = new Set([...AI.questions.values()].filter(item => !item.thread?.childId).map(item => item.convId));
    const waitingRoots = new Set([...waiting].map(id => byId.get(id)?.parentId || id));
    const runningRoots = new Set([...AI.runningConvs].map(id => byId.get(id)?.parentId || id));
    const matchesFilter = id => {
      const key = 'c:' + id;
      switch (filter) {
        case 'waiting': return waiting.has(id);
        case 'running': return AI.runningConvs.has(id);
        case 'queued': return !!AI.queues.get(id)?.length;
        case 'draft': return !!(AI.savedDrafts.get(key)?.length || (key === AI._draftKey
          ? AI.pendingAttachments.length || getComposerText().trim()
          : drafts()[key] || AI.draftAttachments.get(key)?.length));
        case 'pinned': return !!byId.get(id)?.pinned;
        case 'thread': return !!byId.get(id)?.parentId;
        default: return true;
      }
    };
    const hits = new Set();
    const children = new Map();
    for (const c of AI.conversations) {
      if (c.agentId) continue;
      const parent = byId.get(c.parentId);
      if (q && (!matchesFilter(c.id) || !matches(c.title, c.preview, projects.get(c.projectId || parent?.projectId), parent?.title))) continue;
      hits.add(c.id);
      if (parent && !parent.agentId) {
        if (!children.has(parent.id)) children.set(parent.id, []);
        children.get(parent.id).push(c);
      }
    }
    // Mantém a conversa-mãe como contexto, sem contá-la como resultado da thread.
    const rowFor = (c, list) => {
      const rows = buildConvRow(c, children.get(c.id));
      const row = rows[0], key = sideKey('chat', c.id);
      Object.assign(row.dataset, { key, drag: key, list, id: c.id });
      if (c.pinned) row.dataset.pinned = '';
      if (sideLand === key) row.classList.add('landing');
      for (const t of rows.slice(1)) t.dataset.of = c.id;
      if (!hits.has(c.id)) row.classList.add('ai-search-parent');
      return rows;
    };
    const keepVisible = c => waitingRoots.has(c.id) || c.id === AI.activeConvId || c.id === byId.get(AI.activeConvId)?.parentId || c.id === sideKeep;
    const roots = sideRoots();
    // DMs privadas vivem na linha do agente, não entre os chats
    const chatsOf = (list) => others(sideItems(list, roots), 'chat').filter((c) => hits.has(c.id) || children.has(c.id));
    const agentHit = (a) => (filter === 'all' || (a.dmConvId && matchesFilter(a.dmConvId))) && matches(a.name, a.role, a.tagline);
    const agentsOf = (list) => others(sideItems(list), 'agent').filter(agentHit);
    const addAgents = (host, list) => fill(host, list, agentsOf(list), (ag) => {
      const out = [buildAgentRow(ag, list)];
      const isAct = AI.view === 'chat' && (AI.activeAgentId === ag.id || AI.activeConv?.agentId === ag.id);
      if (!drag && (isAct || q)) for (const c of Radar.sidesOf(ag.id).filter((c) => !q || hits.has(c.id)).slice(0, 8)) {
        const [row] = buildConvRow(c);
        row.classList.add('ai-ag-side');
        out.push(row);
      }
      return out;
    });

    const visibleProjects = sideItems('projects').filter(p => !q || chatsOf(`chats:${p.id}`).length || agentsOf(`agents:${p.id}`).length || (filter === 'all' && matches(p.name)));
    const total = hits.size + AI.agents.filter(agentHit).length
      + visibleProjects.filter(p => !chatsOf(`chats:${p.id}`).length && !agentsOf(`agents:${p.id}`).length).length;
    refs.searchFilter.classList.toggle('filtered', filter !== 'all');
    refs.searchFilter.title = filter === 'all' ? 'Filtrar conversas' : 'Filtro ativo · ' + refs.searchFilter.querySelector('.sel-v').textContent;
    refs.searchFilter.setAttribute('aria-label', refs.searchFilter.title);
    refs.searchInput.placeholder = filter === 'all' ? 'Buscar…' : refs.searchFilter.querySelector('.sel-v').textContent;
    const inside = filter === 'all' ? Chat.hitsSection() : null;
    refs.searchCount.textContent = AI.searchOpen && q ? String(total + (inside ? Chat.hits().length : 0)) : '';
    refs.searchCount.setAttribute('aria-label', total === 1 ? '1 resultado' : total + ' resultados');
    if (q && !total && filter === 'all' && Chat.pending()) { L.append(h('div.ai-set-loading', null, h('span.ai-spinner'))); return; }
    if (q && !total && !inside) {
      L.append(UI.empty('Nenhum resultado'), UI.button('Limpar filtros', {
        size: 'sm', variant: 'ghost', onClick: () => {
          refs.searchFilter.value = 'all';
          refs.searchInput.value = '';
          refs.searchInput.dispatchEvent(new Event('input'));
          refs.searchInput.focus();
        },
      }));
      return;
    }

    const header = (sec, label, add, first = true) => {
      const key = sideKey('sec', sec);
      return h(`div.ai-sec-hd${first && sideLand === key ? '.landing' : ''}`, { dataset: { drag: key, key: first ? key : `${key}:${label}` } }, h('span.ai-sec-lbl', null, label), add);
    };
    const plus = (title, onclick) => h('button.ai-mini-ib', { title, onclick }, svg(ICONS.plus));

    const team = (sec) => {
      if (q && !agentsOf('team').length) return;
      sec.dataset.zone = 'team';
      sec.append(header('team', 'Equipe', plus(AI.agents.length ? 'Novo agente especialista' : 'Criar seu Braço Direito', () => openAgentModal(null))));
      if (!AI.agents.length && !q) {
        sec.append(
          h('button.ai-ag-invite', { onclick: () => openAgentModal({ preset: 'right-hand' }) },
            h('span.ai-ag-av.rh', { style: '--ag-c:#eab308' }, svg(ICONS.crown)),
            h('div.ai-ag-invite-txt', null,
              h('b', null, 'Crie seu Braço Direito'),
              h('span', null, 'DM privada, memória avançada e poderes de equipe'),
            ),
          ),
        );
      } else addAgents(sec, 'team');
    };

    const projectBlock = (p) => {
      const chats = `chats:${p.id}`, agents = `agents:${p.id}`;
      const convs = chatsOf(chats), staff = agentsOf(agents);
      const isExpanded = drag?.kind === 'proj' && drag.id === p.id ? false : q || !p.collapsed || !!drag?.opened.has(p.id);
      const isActiveProj = (AI.activeConv?.projectId === p.id) || (!AI.activeConvId && AI.activeProjectId === p.id);

      const newChatBtn = h('button.ai-mini-ib', {
        title: `Novo chat em ${p.name}`,
        onclick: (e) => { e.stopPropagation(); startNewChatInProject(p.id); },
      }, svg(ICONS.penLine));

      const moreBtn = h('button.ai-mini-ib', {
        title: 'Opções do projeto',
        onclick: (e) => {
          e.stopPropagation();
          const r = moreBtn.getBoundingClientRect();
          openProjectContextMenu(p, r.right, r.bottom + 4);
        },
      }, svg(ICONS.ellipsis));

      // Trabalho em andamento que não está à vista: projeto fechado ou chat atrás do "Mostrar mais".
      const STEP = 5;
      const limit = q ? Infinity : (AI.projShown.get(p.id) || STEP);
      const hidden = convs.filter((c, i) => i >= limit && !keepVisible(c));
      const busy = (isExpanded ? hidden : convs).some((c) => runningRoots.has(c.id))
        || (!isExpanded && staff.some((a) => a.running || AI.runningConvs.has(a.dmConvId)));
      const asking = !isExpanded && (convs.some((c) => waitingRoots.has(c.id)) || staff.some((a) => waiting.has(a.dmConvId)));

      const key = sideKey('proj', p.id);
      const unread = isExpanded ? 0 : staff.reduce((n, a) => n + (a.dmUnread || 0), 0);
      const projRow = h(`div.ai-proj-row${isActiveProj ? '.active' : ''}`, {
        dataset: { drag: key },
        title: `${p.name}${p.folders?.length ? `\n${p.folders[0]}` : ''}`,
        onclick: () => {
          if (!convs.length && !staff.length) {
            if (p.collapsed) {
              p.collapsed = false;
              aiSend('updateProject', { projectId: p.id, collapsed: false });
            }
            startNewChatInProject(p.id);
            return;
          }
          if (q) {
            const list = block.querySelector('.ai-proj-convs');
            list.hidden = !list.hidden;
            return;
          }
          p.collapsed = !p.collapsed;
          aiSend('updateProject', { projectId: p.id, collapsed: p.collapsed });
          renderConvList();
        },
        oncontextmenu: (e) => { e.preventDefault(); openProjectContextMenu(p, e.clientX, e.clientY); },
      },
        makeProjIconEl(p),
        h('span.ai-proj-name', null, p.name),
        asking ? questionDot() : busy ? h('span.ai-spinner', { title: 'IA trabalhando neste projeto', role: 'img', 'aria-label': 'IA trabalhando neste projeto' }) : null,
        unread ? h('span.ai-ag-unread.dm', { title: `${unread} mensagem(ns) nova(s) de agentes` }, String(unread)) : null,
        h('div.ai-proj-acts', null, newChatBtn, moreBtn),
      );

      const t = drag?.target;
      const into = t && drag.kind !== 'proj' && t.list !== drag.home.list && (t.list === chats || t.list === agents);
      const block = h(`div.ai-proj-block${into ? '.into' : ''}${sideLand === key ? '.landing' : ''}`, {
        dataset: { key, list: 'projects', id: p.id, zone: key }, style: p.color ? `--proj-color:${p.color}` : null,
      }, projRow);
      if (!isExpanded) { block.dataset.closed = ''; return block; }
      const convsEl = h('div.ai-proj-convs');
      addAgents(convsEl, agents);
      if (!convs.length) {
        if (target(chats)) fill(convsEl, chats, [], rowFor);
        else if (!staff.length && !target(agents)) convsEl.append(h('div.ai-proj-empty-hint', null, 'Nenhum chat ainda'));
      } else {
        const hiddenSet = new Set(hidden);
        fill(convsEl, chats, convs.filter((c) => !hiddenSet.has(c)), (c) => rowFor(c, chats));
        const moreButton = (label, next) => h('button.ai-proj-more', {
          onclick: () => { AI.projShown.set(p.id, next); renderConvList(); },
        }, label);
        const canCollapse = !q && limit > STEP && convs.length > STEP;
        if (hidden.length || canCollapse) {
          // Avança até revelar mais 5 dos ocultos (os sempre visíveis não contam).
          const last = hidden[Math.min(STEP, hidden.length) - 1];
          convsEl.append(h('div.ai-proj-more-row', { dataset: { key: `more:${p.id}` } },
            hidden.length ? moreButton('Mostrar mais', convs.indexOf(last) + 1) : null,
            canCollapse ? moreButton('Mostrar menos', STEP) : null,
          ));
        }
      }
      block.append(convsEl);
      return block;
    };
    const projectsSec = (sec) => {
      if (!visibleProjects.length && q) return;
      sec.append(header('projects', 'Projetos', plus('Novo projeto', () => openProjectModal(null))));
      fill(sec, 'projects', others(visibleProjects, 'proj'), projectBlock);
    };

    // Conversas fora de projetos: fixadas e depois por data
    const chatsSec = (sec) => {
      let any = false;
      for (const [list, label] of [['pinned', 'Fixadas'], ...DAY_GROUPS.map((g, i) => [`recent:${i}`, g])]) {
        const items = chatsOf(list);
        if (!items.length && !target(list)) continue;
        const grp = h('div.ai-side-grp', { dataset: { zone: list } }, header('chats', label, null, !any));
        any = true;
        fill(grp, list, items, (c) => rowFor(c, list));
        sec.append(grp);
      }
      if (any || q) return;
      if (drag?.kind === 'chat') sec.append(h('div.ai-side-out', { dataset: { zone: 'recent' } }, 'Solte aqui para tirar do projeto'));
      else if (!visibleProjects.length) sec.append(h('div.ai-conv-empty', null, 'Sem conversas ainda.'));
    };

    for (const s of sideItems('sections')) {
      const sec = h('section.ai-side-sec', { dataset: { list: 'sections', id: s.id } });
      ({ team, projects: projectsSec, chats: chatsSec })[s.id](sec);
      if (sec.childElementCount) L.append(sec);
    }
    if (q && inside) L.append(inside);
  }

  /* ───────────────────────────── render: Barra Superior ───────────────────────────── */

  function renderTopBar() {
    syncDraft();
    if (!refs.topBar) return;
    refs.topBar.replaceChildren();

    const proj = activeProject();
    const hasMsgs = !!(AI.activeConv?.messages?.length);

    const toggleSideBtn = h('button.ai-ib', {
      title: drawerEl.classList.contains('side-collapsed') ? 'Mostrar barra lateral' : 'Ocultar barra lateral',
      onclick: () => {
        if (drawerEl.classList.contains('tiny')) AI._tinySideOpen = !AI._tinySideOpen;
        else AI.sideCollapsed = !AI.sideCollapsed;
        syncLayoutVars();
      },
    }, svg(ICONS.panelLeft));
    refs.toggleSideBtn = toggleSideBtn;
    toggleSideBtn.setAttribute('aria-expanded', String(!refs.side.inert));

    const crumb = (icon, name, title, onclick) => h('button.ai-crumb', { title, onclick }, icon, h('span.nm', null, name));
    const crumbSep = () => h('span.ai-crumb-sep', { 'aria-hidden': 'true' }, '/');
    const parentConv = AI.activeConv?.parentId ? (AI.conversations || []).find((c) => c.id === AI.activeConv.parentId) : null;

    const dockBtn = h(`button.ai-ib${isDocked() ? '.on' : ''}`, {
      title: isDocked() ? 'Modo flutuante' : 'Fixar lado a lado',
      onclick: () => toggleDock(),
    }, svg(ICONS.appWindow));

    const closeBtn = h('button.ai-ib', {
      title: 'Fechar (Esc)',
      onclick: () => close(),
    }, svg(ICONS.x));

    if (AI.view !== 'chat') {
      const count = (n, one, many) => (n ? `${n} ${n === 1 ? one : many}` : '');
      const [name, sub] = {
        schedules: ['Agendados', AI.runningScheduleIds.size ? `${AI.runningScheduleIds.size} em execução`
          : count(AI.schedules.filter((t) => t.enabled).length, 'ativo', 'ativos')],
        skills: ['Skills', count((AI.skills || []).filter((x) => x.enabled).length, 'ativa', 'ativas')],
        connections: ['Conexões', count(AI.connections.filter((c) => c.connected && c.enabled && !isGoogleApp(c)).length, 'ativa', 'ativas')],
        work: ['Quadro', ''],
        library: ['Biblioteca', ''],
        compare: ['Comparar modelos', ''],
        docs: ['Documentos', count(Docs.count(), 'guardado', 'guardados')],
        settings: ['Configurações da IA', ''],
        server: ['Servidor', ''],
      }[AI.view];
      refs.topBar.append(
        toggleSideBtn,
        h('div.ai-top-title', null,
          crumb(svg(ICONS.arrowLeft), 'Conversa', 'Voltar para a conversa', () => setView('chat')),
          crumbSep(),
          h('span.ai-top-name', null, name),
          sub ? h('span.ai-top-sub', null, sub) : null),
        h('div.ai-top-acts', null, dockBtn, closeBtn),
      );
      return;
    }

    const ag = activeAgent();
    if (ag) {
      const memCount = ag.memoryCount || 0;
      const homeProj = findProject(agentHome(ag));
      const linkedProjs = (ag.projectIds || []).map(findProject).filter(Boolean);
      const projHint = homeProj
        ? h('span.ai-ag-top-proj', { title: `Trabalha na pasta do projeto ${homeProj.name}` }, makeProjIconEl(homeProj), h('span', null, homeProj.name))
        : linkedProjs.length
        ? h('span.ai-ag-top-proj', { title: linkedProjs.map((p) => p.name).join(', ') },
            svg(ICONS.folder),
            h('span', null, linkedProjs.length === 1 ? linkedProjs[0].name : `${linkedProjs[0].name} +${linkedProjs.length - 1}`),
          )
        : null;
      refs.topBar.append(
        toggleSideBtn,
        h('div.ai-top-title.ai-ag-top', null,
          h('span.dm-pres', null, makeAgentAvatarEl(ag, 'sm'), h('i')),
          h('div.ai-ag-top-txt', null,
            h('div.ai-ag-top-line', null,
              h('span.ai-top-name', null, ag.name),
              ag.isRightHand ? h('span.ai-ag-pill.rh', null, svg(ICONS.crown), h('span', null, 'Braço Direito')) : null,
            ),
            h('span.ai-ag-top-role', { 'aria-live': 'polite' }, ag.role || ''),
          ),
          projHint,
        ),
        h('div.ai-top-acts', null,
          ...Guard.topActions(ag),
          ...Radar.topActions(ag),
          h('button.ai-ag-top-btn', {
            title: 'Abrir Cérebro, Memória Avançada, SOUL e Skills',
            onclick: () => openAgentBrainModal(ag.id, 'memory'),
          }, svg(ICONS.brain), h('span', null, memCount ? `Memória · ${memCount}` : 'Cérebro')),
          h('button.ai-ib', {
            title: 'Configurar agente',
            onclick: () => openAgentModal({ agent: ag }),
          }, svg(ICONS.sliders)),
          dockBtn, closeBtn,
        ),
      );
      DM.syncStatus();
      return;
    }

    const titleBtn = h('button.ai-top-name', {
      title: 'Opções da conversa',
      onclick: () => {
        const c = AI.conversations.find((x) => x.id === AI.activeConvId);
        if (!c) return;
        const r = titleBtn.getBoundingClientRect();
        openConvContextMenu(c, r.left, r.bottom + 4);
      },
    }, h('span.nm', null, AI.activeConv?.title || 'Conversa'), svg(ICONS.chevronDown));
    renderCompFoot();
    refs.topBar.append(
      toggleSideBtn,
      h('div.ai-top-title', null,
        proj ? [crumb(makeProjIconEl(proj), proj.name, `Projeto: ${proj.name}\nClique para editar`, () => openProjectModal(proj)), hasMsgs ? crumbSep() : null] : null,
        parentConv ? [crumb(svg(ICONS.thread), parentConv.title || 'Conversa', 'Voltar para a conversa que abriu esta thread', () => openConversation(parentConv.id)), crumbSep()] : null,
        hasMsgs ? titleBtn : null,
      ),
      h('div.ai-top-acts', null, dockBtn, closeBtn),
    );
  }

  /* ───────────────────────────── render: Feed & Estado Vazio ───────────────────────────── */

  function modelDivider(before, after) {
    // Aviso espontâneo do agente pode vir de outro modelo; não é troca de cérebro.
    if (!before || !after?.model || !before.model || before.origin || after.origin) return null;
    const accountChanged = before.accountId && after.accountId && before.accountId !== after.accountId;
    if (before.model === after.model && !accountChanged && before.provider === after.provider) return null;
    const name = (msg) => {
      const account = findAccount(msg.accountId);
      const model = account?.models?.find((m) => m.id === msg.model)?.name || msg.model;
      const label = msg.accountLabel || account?.label;
      return accountChanged && label ? `${model} · ${label}` : model;
    };
    const from = name(before);
    const to = name(after);
    const label = from === to ? `Nova assinatura · ${to}` : `${from} → ${to}`;
    return h('div.ai-model-divider', { role: 'separator', title: label, 'aria-label': label },
      h('span', null, label));
  }

  function renderFeed({ fresh = false } = {}) {
    syncDraft();
    renderQuestion();
    if (!refs.feedInner || !refs.bodyArea) return;
    const kept = DM.keepFeed(fresh);
    DM.beginFeed();
    if (!kept) {
      for (const c of refs.feedInner.querySelectorAll('.ai-3d-card')) c._dispose3D?.();
      refs.feedInner.replaceChildren();
    }
    refs.onboardSlot?.replaceChildren();

    if (AI.activeConvId && !AI.activeConv && !AI.activeAgentId) {
      const id = AI.activeConvId;
      const status = h('div.ai-empty-hero', { role: 'status' }, UI.note('Carregando conversa…'));
      refs.feedInner.append(status);
      renderOutline();
      refs.bodyArea.classList.add('empty');
      refs.jumpBtn.classList.remove('show');
      setTimeout(() => {
        if (!status.isConnected || AI.activeConvId !== id || AI.activeConv) return;
        status.replaceChildren(UI.note('A conversa ainda não carregou.'),
          UI.button('Tentar novamente', { size: 'sm', onClick: () => openConversation(id) }));
      }, 8000);
      return;
    }
    const msgs = AI.activeConv?.messages || [];
    const isEmpty = msgs.length === 0;
    refs.bodyArea.classList.toggle('empty', isEmpty);
    if (isEmpty && DM.renderPending()) return;

    if (isEmpty) {
      const conn = connectedAccounts();
      const ag = activeAgent();
      if (ag) {
        const acc = findAccount(ag.accountId) || conn[0] || null;
        const mdl = findModelInfo(acc, ag.model);
        const homeProj = findProject(agentHome(ag));
        const linkedProjs = (ag.projectIds || []).filter((id) => id !== homeProj?.id).map(findProject).filter(Boolean);
        const quickPrompts = ag.isRightHand
          ? [
              'Ver modelos e configuração',
              'Criar um especialista na equipe',
              'Memorizar minhas preferências',
            ]
          : [
              'O que você enxerga agora?',
              'Criar uma skill de rotina',
              'Salvar objetivo na memória',
            ];
        refs.feedInner.append(
          h('div.ai-empty-hero.ai-ag-hero', null,
            makeAgentAvatarEl(ag, 'lg'),
            h('div.ai-ag-hero-hd', null,
              h('h2', null, ag.name),
              ag.isRightHand ? h('span.ai-ag-pill.rh', null, svg(ICONS.crown), h('span', null, 'Braço Direito')) : null,
            ),
            h('div.ai-ag-hero-role', null, ag.role || 'Agente Especializado · DM Privada'),
            ag.tagline || ag.soul
              ? h('p.ai-ag-hero-bio', null, ag.tagline || (ag.soul.length > 160 ? ag.soul.slice(0, 160) + '…' : ag.soul))
              : null,
            h('div.ai-ag-hero-chips', null,
              mdl || ag.model
                ? h('span.ai-sched-chip', null,
                    acc ? h(`span.ai-pdot.${acc.provider}`, null, svg(providerIcon(acc.provider))) : svg(ICONS.cpu),
                    h('span', null, mdl?.name || ag.model))
                : null,
              h('button.ai-sched-chip.btn-like', {
                onclick: () => openAgentBrainModal(ag.id, 'memory'),
              }, svg(ICONS.brain), h('span', null, `${ag.memoryCount || 0} memória${(ag.memoryCount || 0) === 1 ? '' : 's'}`)),
              ag.skills?.length
                ? h('button.ai-sched-chip.btn-like', {
                    onclick: () => openAgentBrainModal(ag.id, 'soul'),
                  }, svg(ICONS.zap), h('span', null, `${ag.skills.length} skill${ag.skills.length === 1 ? '' : 's'}`))
                : null,
              homeProj ? h('span.ai-sched-chip.accent', { title: 'Trabalha na pasta deste projeto' }, makeProjIconEl(homeProj), h('span', null, `Trabalha em ${homeProj.name}`)) : null,
              ...linkedProjs.map((p) =>
                h('span.ai-sched-chip', null, makeProjIconEl(p), h('span', null, p.name)),
              ),
              ag.capabilities?.canSelfConfig
                ? h('span.ai-sched-chip.accent', { title: 'Pode alterar o próprio modelo, esforço e configurações quando você pedir' }, svg(ICONS.sliders), h('span', null, 'Auto-config'))
                : null,
              (ag.isRightHand || ag.capabilities?.canManageTeam)
                ? h('span.ai-sched-chip.accent', { title: 'Pode criar, editar e coordenar outros agentes da equipe' }, svg(ICONS.users), h('span', null, 'Gestão de equipe'))
                : null,
            ),
            conn.length
              ? h('div.ai-ag-hero-prompts', null,
                  ...quickPrompts.map((qp) =>
                    h('button.ai-ag-prompt-chip', {
                      onclick: () => {
                        if (refs.input) {
                          setComposerText(qp);
                          refs.input.focus();
                        }
                      },
                    }, svg(ICONS.sparkles), h('span', null, qp)),
                  ),
                )
              : null,
          ),
        );
        if (!conn.length && refs.onboardSlot) renderOnboardStrip(refs.onboardSlot);
        refs.jumpBtn?.classList.remove('show');
        return;
      }

      const proj = activeProject();
      refs.feedInner.append(
        h('div.ai-empty-hero', null,
          h('h2', null, !conn.length ? 'Conecte sua assinatura'
            : proj ? ['O que vamos fazer em ', h('em', null, proj.name), '?'] : 'No que vamos trabalhar?'),
          !conn.length ? h('p', null, 'Vincule Claude Code, OpenAI Codex ou Antigravity para começar.') : null,
        ),
      );
      if (refs.onboardSlot) conn.length ? renderResume(refs.onboardSlot, proj) : renderOnboardStrip(refs.onboardSlot);
      refs.jumpBtn?.classList.remove('show');
      renderOutline();
      return;
    }

    let previousTurn;
    const out = [];
    for (let i = 0; i < msgs.length; i++) {
      const msg = msgs[i];
      try {
        if (msg.role === 'user') {
          const next = msgs[i + 1]?.role === 'assistant' ? msgs[i + 1] : msg;
          const divider = modelDivider(previousTurn, next);
          if (divider) out.push(divider);
        } else if (msg.role === 'assistant') {
          if (msgs[i - 1]?.role === 'assistant') {
            const divider = modelDivider(previousTurn, msg);
            if (divider) out.push(divider);
          }
          previousTurn = msg;
        }
        const stamp = DM.separator(msgs[i - 1], msg);
        if (stamp) out.push(stamp);
        out.push((kept && DM.reuse(msg)) || buildMessageEl(msg));
      } catch (err) {
        console.error('ai render msg failed', err);
        out.push(h('div.ai-err-box', null, 'Não foi possível renderizar esta mensagem.'));
      }
    }
    // Quem continua na conversa não sai do DOM: mover um nó reinicia animações e recarrega iframes.
    const stay = new Set(out);
    for (const el of [...refs.feedInner.children]) {
      if (stay.has(el)) continue;
      for (const c of el.querySelectorAll('.ai-3d-card')) c._dispose3D?.();
      el.remove();
    }
    let at = refs.feedInner.firstChild;
    for (const el of out) {
      if (el === at) at = at.nextSibling;
      else refs.feedInner.insertBefore(el, at);
    }
    DM.endFeed();
    Work.sync();
    renderOutline();
    scrollBottomIfPinned();
    Chat.landed();
  }

  // Tela inicial: retoma as últimas conversas sem passar pela barra lateral.
  function renderResume(container, proj) {
    const list = AI.conversations
      .filter((c) => !c.agentId && !c.parentId && (!proj || c.projectId === proj.id))
      .sort((a, b) => b.updatedAt - a.updatedAt).slice(0, 3);
    if (!list.length) return;
    container.append(h('div.ai-resume', null,
      h('span.ai-sec-lbl', null, 'Continuar de onde parou'),
      ...list.map((c) => h('button.ai-resume-row', { onclick: () => openConversation(c.id) },
        h(`span.ai-conv-ico.${c.provider || ''}`, null, AI.runningConvs.has(c.id) ? h('span.ai-spinner') : svg(providerIcon(c.provider))),
        h('span.ai-conv-title', null, c.title || 'Nova conversa'),
        !proj && findProject(c.projectId) ? h('span.ai-resume-proj', null, findProject(c.projectId).name) : null,
        h('time.ai-conv-time', null, fmtRelTime(c.updatedAt)),
      )),
    ));
  }

  // Régua lateral com uma marca por pergunta: pula direto para qualquer ponto de uma conversa longa.
  function renderOutline() {
    if (!refs.outline) return;
    const asks = DM.on() ? [] : (AI.activeConv?.messages || []).filter((m) => m.role === 'user' && !m.sourceThreadId && m.content?.trim());
    refs.outline.hidden = asks.length < 3;
    refs.outline.replaceChildren(...(asks.length < 3 ? [] : asks).map((m) => h('button', {
      dataset: { to: m.id }, 'aria-label': `Ir para: ${m.content.trim().slice(0, 80)}`,
      onclick: () => {
        const el = refs.feedInner.querySelector(`.ai-msg[data-mid="${CSS.escape(m.id)}"]`);
        if (el) refs.feed.scrollTo({ top: el.offsetTop - 16, behavior: 'smooth' });
      },
    }, h('i'), h('span', null, m.content.trim().replace(/\s+/g, ' ').slice(0, 90)))));
    syncOutline();
  }

  let outlineRaf = 0;
  function syncOutline() {
    if (!refs.outline || refs.outline.hidden) return;
    const y = refs.feed.scrollTop + refs.feed.clientHeight * .4;
    let cur = null;
    for (const b of refs.outline.children) {
      if (!b._msg?.isConnected) b._msg = refs.feedInner.querySelector(`:scope > .ai-msg[data-mid="${CSS.escape(b.dataset.to)}"]`);
      const el = b._msg;
      if (!cur || (el && el.offsetTop <= y)) cur = b;
    }
    for (const b of refs.outline.children) b.classList.toggle('on', b === cur);
  }

  function renderOnboardStrip(container) {
    const detected = AI.systemInfo?.detected || [];
    const detC = detected.find((d) => d.provider === 'claude' && d.available && !d.alreadyLinked);
    const detX = detected.find((d) => d.provider === 'codex' && d.available && !d.alreadyLinked);
    const detG = detected.find((d) => d.provider === 'antigravity' && d.available && !d.alreadyLinked);

    const makeItem = (prov, title, sub, det) => h('div.ai-onboard-item', null,
      h(`div.ai-onboard-ico.${prov}`, null, svg(providerIcon(prov))),
      h('div.ai-onboard-txt', null,
        h('b', null, title),
        h('span', null, det?.email || sub),
      ),
      det
        ? h('button.btn.primary.sm', {
            onclick: () => { aiSend('importSystem', { provider: prov }); toast(`Vinculando ${title}…`); },
          }, 'Vincular')
        : h('button.btn.sm', {
            onclick: () => { openAccountsModal(); setTimeout(() => startOAuthConnect(prov, '', false), 60); },
          }, 'Conectar'),
    );

    container.append(
      h('div.ai-onboard-strip', null,
        makeItem('claude', 'Claude Code', 'Pro / Max', detC),
        makeItem('codex', 'OpenAI Codex', 'Plus / Pro', detX),
        makeItem('antigravity', 'Antigravity', 'Conta Google', detG),
        UI.button('LM Studio', { icon: ICONS.cpu, onClick: openAccountsModal }),
      ),
    );
  }

  /* ───────────────────────────── render: Mensagens & Timeline Compacta ───────────────────────────── */

  function isMsgStreaming(msg) {
    if (!AI.activeConv || !AI.runningConvs.has(AI.activeConv.id)) return false;
    const msgs = AI.activeConv.messages || [];
    const last = msgs[msgs.length - 1];
    return last && last.id === msg.id && msg.role === 'assistant';
  }

  // Miniaturas das imagens que a ação abriu/gerou (caminhos locais no resumo/saída + mídia ligada à tool)
  const TOOL_IMG_RE = /(?:[A-Za-z]:[\\/]|\/)[^\n"'<>|*?]*?\.(?:png|jpe?g|webp|gif|bmp)\b/gi;
  function buildToolThumbs(t, msg) {
    const seen = new Set();
    const items = [];
    const add = (src) => {
      const p = String(src || '').trim().replace(/\\\\/g, '\\');
      const k = p.toLowerCase().replace(/\//g, '\\');
      if (!p || seen.has(k) || items.length >= 6) return;
      seen.add(k);
      items.push({ id: `tt_${items.length}`, source: 'local', src: p, url: aiMediaUrl(p), name: basenameOfPath(p), caption: basenameOfPath(p), origin: '' });
    };
    for (const m of (msg.media || [])) if (m.toolId === t.id && m.status === 'ready' && m.source === 'local') add(m.src);
    for (const txt of [t.summary, t.output]) {
      for (const m of String(txt || '').matchAll(TOOL_IMG_RE)) add(m[0]);
    }
    if (!items.length) return null;
    const wrap = h('div.ai-act-thumbs');
    items.forEach((it, i) => {
      const img = h('img', { src: it.url, alt: it.name, loading: 'lazy', draggable: false });
      const b = h('button.ai-act-thumb', {
        type: 'button', title: it.src,
        onclick: (e) => { e.preventDefault(); e.stopPropagation(); openLightbox(items, i); },
      }, img);
      img.onerror = () => b.remove();
      wrap.append(b);
    });
    return wrap;
  }

  // Verbo, ícone e contagem por ferramenta: a lista lê como frase ("Leu ai.js") em qualquer provedor.
  const TOOL_KINDS = [
    [/^(terminal|bash|powershell|shell|exec|monitor)/i, 'terminal', 'Executou', 'Executando', 'comando', 'comandos'],
    [/^(read|ler|notebookread)(?![\w ]*thread)/i, 'eye', 'Leu', 'Lendo', 'leitura', 'leituras'],
    [/^(edit|write|multiedit|notebookedit|editar|arquivos|apply_patch)/i, 'pencil', 'Editou', 'Editando', 'edição', 'edições'],
    [/^(busca web|web)/i, 'globe', 'Pesquisou', 'Pesquisando', 'pesquisa', 'pesquisas'],
    [/^(grep|glob|buscar|ls$|toolsearch)/i, 'search', 'Buscou', 'Buscando', 'busca', 'buscas'],
    [/^(navegar|devtools)/i, 'mousePointer', 'Navegou', 'Navegando', 'ação no navegador', 'ações no navegador'],
    [/^(subagente|agent$|task$)/i, 'bot', 'Delegou', 'Delegando', 'subagente', 'subagentes'],
    [/thread/i, 'thread'], [/^skill/i, 'sparkles'], [/^(todo|update_steps|tarefa)/i, 'checkCheck'], [/pergunta/i, 'messageSquare'],
  ];
  function toolView(t) {
    const raw = String(t.name || 'Ação');
    const name = raw.replace(/^mcp__(.+?)__(.+)$/, (_, app, tool) => `${app} · ${tool}`).replace(/_/g, ' ');
    const [, icon, did, doing, one, many] = TOOL_KINDS.find(([re]) => re.test(raw)) || [null, name.includes('·') ? 'plug' : 'wrench'];
    const cmd = cleanCmdDisplay(t.summary);
    const path = normalizeLocalPath(cmd);
    const isPath = icon !== 'terminal' && isAbsoluteWinPath(path) && !/\n/.test(cmd);
    return {
      icon: ICONS[icon], cmd, one: one || 'outra ação', many: many || 'outras ações',
      verb: (t.status === 'running' ? doing : did) || name,
      detail: isPath ? basenameOfPath(path) : cmd === raw ? '' : cmd,
      dir: isPath ? path.slice(0, -basenameOfPath(path).length).replace(/[\\/]$/, '') : '',
    };
  }

  function fmtWorked(ms) {
    const s = Math.max(1, Math.round(ms / 1000));
    if (s < 60) return `${s}s`;
    return s < 3600 ? `${Math.floor(s / 60)}min ${s % 60}s` : `${Math.floor(s / 3600)}h ${Math.floor(s % 3600 / 60)}min`;
  }

  let workTimer = 0;
  function tickWork() {
    const els = refs.feedInner?.querySelectorAll('.ai-act-time[data-since]') || [];
    if (!els.length) { clearInterval(workTimer); workTimer = 0; return; }
    for (const el of els) el.textContent = fmtWorked(Date.now() - el.dataset.since * 1000);
  }

  function buildActivityEl(msg, streaming, { prevOpen = null, openStepIds = null } = {}) {
    const tools = msg.tools || [];
    const hasThink = !!(msg.thinking && msg.thinking.trim());
    const waiting = streaming && pendingQuestion(AI.activeConvId);
    if (!tools.length && !hasThink) {
      if (waiting) return h('div.ai-activity', null, h('div.ai-act-sum', null, questionDot(), h('span.ai-act-lbl', null, 'Aguardando sua resposta')));
      if (!streaming || msg.content?.trim() || !msg.ts) return null;
    }

    const runningTools = tools.filter((t) => t.status === 'running');
    const errTools = tools.filter((t) => t.status === 'error');
    const isActive = streaming && !waiting;
    const working = isActive && (runningTools.length > 0 || !msg.content?.trim());

    let label = 'Trabalhou';
    let preview = '';
    if (waiting) {
      label = 'Aguardando sua resposta';
    } else if (isActive) {
      label = 'Trabalhando';
      const view = runningTools.length ? toolView(runningTools[0]) : null;
      preview = runningTools.length > 1 ? `${runningTools.length} ações em paralelo`
        : view ? `${view.verb} ${view.detail}`.trim()
          : working && hasThink ? String(msg.thinking).trim().split('\n').map((l) => l.trim()).filter(Boolean).pop() || '' : '';
    } else if (tools.some((t) => t.status === 'interrupted')) {
      label = 'Retomada em outra conta';
      preview = 'Uma ação ficou sem confirmação';
    } else {
      if (!tools.length) label = 'Raciocinou';
      const counts = new Map();
      for (const t of tools) {
        const v = toolView(t);
        const c = counts.get(v.one) || { n: 0, v };
        c.n++;
        counts.set(v.one, c);
      }
      preview = [...counts.values()].sort((a, b) => b.n - a.n).slice(0, 3).map(({ n, v }) => `${n} ${n === 1 ? v.one : v.many}`).join(' · ');
    }

    // Cada etapa é uma função: só vira elemento quando o bloco abre. Turnos longos passam de mil etapas.
    const list = h('div.ai-act-list');
    const rows = [];
    const thinkTxt = msg.thinking || '';
    let pos = 0;
    const pushThink = (end) => {
      const seg = thinkTxt.slice(pos, end).trim();
      pos = Math.max(pos, end);
      if (seg) rows.push(() => h('div.ai-tl-think', null, seg));
    };
    // Ordem real: cada ação carrega `at` (onde ela entrou no raciocínio). Mensagens antigas sem `at`: raciocínio primeiro.
    const ordered = tools
      .map((t, i) => ({ t, i, at: Number.isFinite(t.at) ? t.at : Infinity }))
      .sort((x, y) => (x.at - y.at) || (x.i - y.i));
    if (!ordered.some((o) => o.at !== Infinity)) pushThink(thinkTxt.length);

    const buildStep = (t) => {
      const st = t.status || 'done';
      const v = toolView(t);
      const stepKey = t.id || `${t.name}:${t.summary}`;
      const hd = (tag) => h(tag, null,
        h('span.ai-act-ico', null, st === 'running' ? h('span.ai-spinner') : svg(st === 'error' ? ICONS.x : v.icon)),
        h('span.ai-act-step-name', null, v.verb),
        v.detail ? h(`span.ai-act-step-cmd${v.dir ? '.file' : ''}`, { title: v.cmd }, v.detail) : null,
        v.dir ? h('span.ai-act-step-dir', null, v.dir) : null,
        st === 'error' ? h('span.ai-act-step-st', null, 'falhou') : null,
        st === 'interrupted' ? h('span.ai-act-step-st', null, 'sem confirmação') : null,
      );

      let stepEl;
      if (t.output) {
        const chev = svg(ICONS.chevronRight); chev.classList.add('chev');
        const sum = hd('summary.ai-act-step-hd');
        sum.append(chev);
        stepEl = h(`details.ai-act-step.${st}`, { dataset: { stepKey } },
          sum, h(`pre.ai-act-out${st === 'error' ? '.err' : ''}`, null, t.output));
        if (openStepIds?.has(stepKey)) stepEl.open = true;
      } else {
        stepEl = h(`div.ai-act-step.${st}`, { dataset: { stepKey } }, hd('div.ai-act-step-hd'));
      }
      const thumbs = buildToolThumbs(t, msg);
      if (thumbs) stepEl.append(thumbs);
      return stepEl;
    };
    for (const { t, at } of ordered) {
      if (at !== Infinity) pushThink(Math.min(at, thinkTxt.length));
      rows.push(() => buildStep(t));
    }
    pushThink(thinkTxt.length);
    let filled = false;
    const fill = () => {
      if (filled) return;
      filled = true;
      // Ao vivo, só as etapas mais recentes: um turno longo não empurra a conversa para fora da tela.
      const allKey = tools[0]?.id;
      const extra = rows.length - 6;
      const cut = isActive && !DM.on() && extra > 1 && allKey && !AI.actAll.has(allKey) ? extra : 0;
      list.append(...rows.slice(cut).map((r) => r()));
      if (working) {
        const lastThink = list.lastElementChild;
        if (lastThink?.classList.contains('ai-tl-think')) requestAnimationFrame(() => { lastThink.scrollTop = lastThink.scrollHeight; });
      }
      if (cut) {
        const more = h('button.ai-act-more', { type: 'button', onclick: () => {
          AI.actAll.add(allKey);
          more.replaceWith(...rows.slice(0, cut).map((r) => r()));
        } }, svg(ICONS.chevronUp), `Mostrar ${cut} etapas anteriores`);
        list.prepend(more);
      }
    };

    const chev = svg(ICONS.chevronRight);
    chev.classList.add('chev');
    const since = isActive && msg.ts ? msg.ts : 0;
    const time = since ? fmtWorked(Date.now() - since * 1000) : !waiting && msg.durationMs > 0 && label !== 'Retomada em outra conta' ? fmtWorked(msg.durationMs) : '';
    if (since && !workTimer) workTimer = setInterval(tickWork, 1000);
    const hasRows = !!rows.length;
    const head = [
      waiting ? questionDot() : null,
      h('span.ai-act-lbl', null, label, time ? [isActive ? ' há ' : ' por ', h('span.ai-act-time', { dataset: since ? { since } : {} }, time)] : null),
      hasRows ? chev : null,
      preview ? h('span.ai-act-preview', { title: preview }, preview) : null,
      !isActive && errTools.length ? h('span.ai-act-fail', null, errTools.length === 1 ? '1 falhou' : `${errTools.length} falharam`) : null,
    ];
    const cls = `ai-activity${isActive ? '.live' : ''}${errTools.length ? '.has-err' : ''}`;
    if (!hasRows) return h(`div.${cls}`, null, h('div.ai-act-sum', null, ...head));
    const el = h(`details.${cls}`, null, h('summary.ai-act-sum', { onclick: () => { el._touched = true; fill(); } }, ...head), list);
    el._fill = fill;
    el.addEventListener('toggle', () => { if (el.open) fill(); });
    // Aberto enquanto trabalha; recolhe sozinho quando a resposta começa, a menos que você tenha mexido.
    if (prevOpen !== null ? prevOpen : (working || (!!errTools.length && !msg.content))) { fill(); el.open = true; }
    return el;
  }

  /* ───────────────────────────── render: Imagens, Skeleton Aurora & Mensagens ───────────────────────────── */

  function extractMarkdownImageKeys(md) {
    const keys = new Set();
    const src = String(md || '');
    const re = /!\[[^\]]*\]\((<[^>\n]+>|[^)\n]+)\)/g;
    let m;
    while ((m = re.exec(src)) !== null) {
      const resolved = resolveImageTarget(m[1]);
      if (resolved) keys.add(mediaDedupeKey(resolved.source, resolved.src));
    }
    return keys;
  }

  function aspectToCss(aspect) {
    const a = String(aspect || '1:1').trim();
    const m = a.match(/^(\d+)\s*[:/xX]\s*(\d+)$/);
    if (m) {
      const w = clamp(Number(m[1]) || 1, 1, 32);
      const ht = clamp(Number(m[2]) || 1, 1, 32);
      return `${w} / ${ht}`;
    }
    return '1 / 1';
  }

  function buildGeneratingSkeletonEl(item) {
    const arCss = aspectToCss(item.aspect || '1:1');
    const originTxt = item.origin || 'Gerando imagem';
    const statusTxt = /gerando|buscando|baixando|criando/i.test(originTxt)
      ? `${originTxt}…`
      : `Gerando com ${originTxt}…`;
    const isPortrait = item.aspect === '9:16' || item.aspect === '3:4' || item.aspect === '2:3';
    const isWide = item.aspect === '16:9' || item.aspect === '3:2' || item.aspect === '4:3';
    const shapeCls = isPortrait ? '.portrait' : (isWide ? '.wide' : '');

    return h(`div.ai-skel-card${shapeCls}`, {
      dataset: { mediaId: item.id || '' },
      style: `--skel-ar:${arCss}`,
    },
      h('div.ai-skel-aurora', null,
        h('span.ai-skel-orb.a'),
        h('span.ai-skel-orb.b'),
        h('span.ai-skel-orb.c'),
      ),
      h('div.ai-skel-shimmer'),
      h('div.ai-skel-grid'),
      h('div.ai-skel-center', null,
        h('div.ai-skel-emblem', null, svg(ICONS.sparkles)),
      ),
      h('div.ai-skel-foot', null,
        h('div.ai-skel-pill', null,
          h('span.ai-skel-dot'),
          h('span.ai-skel-lbl', null, statusTxt),
          item.aspect ? h('span.ai-skel-ar', null, item.aspect) : null,
        ),
        item.caption ? h('div.ai-skel-prompt', { title: item.caption }, item.caption) : null,
      ),
    );
  }

  function applyImageCardRatio(card, nw, nh, compact) {
    if (!nw || !nh) return;
    const ar = nw / nh;
    card.style.setProperty('--img-ar', `${nw} / ${nh}`);
    const maxH = compact ? 340 : 450;
    const maxW = compact ? 360 : 540;
    const idealW = Math.max(88, Math.min(maxW, nw, Math.round(maxH * ar)));
    card.style.setProperty('--img-w', `${idealW}px`);
  }

  function buildImageCardEl(item, galleryItems, galleryIdx, { compact = false } = {}) {
    const url = item.url || (item.source === 'local' ? aiMediaUrl(item.src) : item.src);
    const alreadyLoaded = AI.loadedImgUrls.has(url);
    const cachedDims = AI.imgDims.get(url);
    const rawCaption = String(item.caption || '').trim();
    const showCaption = !compact
      && rawCaption
      && !/^(image|imagem|photo|foto|img|screenshot|print)$/i.test(rawCaption);

    const card = h(`figure.ai-img-card${alreadyLoaded ? '.loaded' : ''}${compact ? '.compact' : ''}`, {
      dataset: { mediaId: item.id || '', srcKey: mediaDedupeKey(item.source || 'local', item.src) },
    });

    if (cachedDims) {
      applyImageCardRatio(card, cachedDims.w, cachedDims.h, compact);
    } else if (item.aspect) {
      const m = String(item.aspect).match(/^(\d+)\s*[:/xX]\s*(\d+)$/);
      if (m) applyImageCardRatio(card, Number(m[1]) * 512, Number(m[2]) * 512, compact);
    }

    const frame = h('div.ai-img-frame', {
      onclick: () => openLightbox(galleryItems, galleryIdx),
    });

    const img = h('img.ai-img-el', {
      src: url,
      alt: rawCaption || item.name || 'Imagem',
      referrerpolicy: 'no-referrer',
      loading: alreadyLoaded ? 'eager' : 'lazy',
      decoding: 'async',
    });

    const markLoaded = () => {
      if (img.naturalWidth && img.naturalHeight) {
        AI.imgDims.set(url, { w: img.naturalWidth, h: img.naturalHeight });
        applyImageCardRatio(card, img.naturalWidth, img.naturalHeight, compact);
      }
      AI.loadedImgUrls.add(url);
      card.classList.add('loaded');
    };
    img.addEventListener('load', markLoaded);
    if (img.complete && img.naturalWidth > 0) markLoaded();

    img.addEventListener('error', () => {
      // Fallback elegante caso a URL não seja uma imagem válida ou o arquivo tenha sido movido
      const label = rawCaption || item.name || basenameOfPath(item.src);
      const fallback = item.source === 'local'
        ? h('button.ai-file-chip.fallback', {
            title: item.src,
            onclick: () => send({ t: 'openPath', path: item.src }),
          }, svg(ICONS.image), h('span', null, label))
        : h('button.ai-file-chip.fallback', {
            title: item.src,
            onclick: () => { if (typeof newTab === 'function') newTab(item.src); },
          }, svg(ICONS.externalLink), h('span', null, label));
      card.replaceWith(fallback);
    });

    const acts = h('div.ai-img-acts', { onclick: (e) => e.stopPropagation() },
      h('button.ai-img-act', {
        title: 'Copiar imagem',
        onclick: () => copyImageItem({ ...item, url }),
      }, svg(ICONS.copy)),
      h('button.ai-img-act', {
        title: 'Salvar em Downloads',
        onclick: () => saveImageItem({ ...item, url }),
      }, svg(ICONS.download)),
      item.source === 'local'
        ? h('button.ai-img-act', {
            title: 'Mostrar na pasta',
            onclick: () => send({ t: 'revealPath', path: item.src }),
          }, svg(ICONS.folder))
        : null,
      h('button.ai-img-act', {
        title: 'Ampliar',
        onclick: () => openLightbox(galleryItems, galleryIdx),
      }, svg(ICONS.maximize)),
    );

    const overlay = h('div.ai-img-overlay', null,
      item.origin ? h('span.ai-img-origin', null, item.origin) : h('span'),
      acts,
    );

    frame.append(h('div.ai-img-shimmer'), img, overlay);
    card.append(frame);
    if (showCaption) {
      card.append(h('figcaption.ai-img-cap', { title: rawCaption }, rawCaption));
    }
    return card;
  }

  function buildMediaGalleryEl(msg) {
    const allMedia = Array.isArray(msg.media) ? msg.media : [];
    if (!allMedia.length) return null;

    // Fora do raciocínio só aparece mídia final consciente: citada na resposta (sem ser inline) ou,
    // sem texto nenhum, a que não tem passo de ferramenta onde aparecer. O resto fica nas miniaturas do raciocínio.
    const inlineKeys = extractMarkdownImageKeys(msg.content);
    const streaming = isMsgStreaming(msg);
    const content = String(msg.content || '').replace(/\//g, '\\').toLowerCase();
    const rawLc = String(msg.content || '').toLowerCase();
    const visible = allMedia.filter((m) => {
      if (m.status === 'generating') return streaming && !m.toolId;
      if (m.status !== 'ready' || !m.src || streaming) return false;
      const key = mediaDedupeKey(m.source || 'local', m.src);
      if (inlineKeys.has(key)) return false;
      if (content && (content.includes(key) || rawLc.includes(key) || content.includes(basenameOfPath(m.src).toLowerCase()))) return true;
      return !content.trim() && !m.toolId;
    });
    if (!visible.length) return null;

    const readyItems = visible
      .filter((m) => m.status === 'ready')
      .map((m) => ({
        ...m,
        url: m.source === 'local' ? aiMediaUrl(m.src) : m.src,
        name: basenameOfPath(m.src),
      }));

    const countCls = visible.length === 1 ? '.single' : (visible.length === 2 ? '.pair' : '.multi');
    const gal = h(`div.ai-media-gallery${countCls}`);
    let readyIdx = 0;
    for (const item of visible) {
      if (item.status === 'generating') {
        gal.append(buildGeneratingSkeletonEl(item));
      } else {
        gal.append(buildImageCardEl(readyItems[readyIdx], readyItems, readyIdx));
        readyIdx++;
      }
    }
    gal.dataset.sig = visible.map((m) => `${m.id}:${m.status}:${m.src}`).join('|');
    return gal;
  }

  function openFileOrExternal(path) {
    if (!path) return;
    if (typeof AiReader !== 'undefined' && AiReader.canOpen(path)) {
      AiReader.open(path);
      return;
    }
    send({ t: 'openPath', path });
  }

  function buildUserDocChip(att) {
    const meta = fileTypeMeta(att);
    const canRead = att.path && typeof AiReader !== 'undefined' && AiReader.canOpen(att.path);
    return h(`div.ai-doc-pill.${meta.cls}`, {
      dataset: att.path ? { path: att.path } : undefined,
      title: `${att.name}\n${att.path}\n${canRead ? 'Clique para abrir no leitor' : 'Clique para abrir'}`,
      onclick: () => { if (att.path) openFileOrExternal(att.path); },
      oncontextmenu: (e) => {
        if (!att.path) return;
        e.preventDefault();
        closeCtx();
        placeCtx(h('div.ai-ctx', null,
          canRead
            ? h('button.ai-ctx-item', { onclick: () => { closeCtx(); AiReader.open(att.path, { reload: true }); } },
                svg(ICONS.eye), h('span', null, 'Abrir no leitor'))
            : null,
          h('button.ai-ctx-item', { onclick: () => { closeCtx(); send({ t: 'openPath', path: att.path }); } },
            svg(ICONS.externalLink), h('span', null, canRead ? 'Abrir no app padrão' : 'Abrir arquivo')),
          h('button.ai-ctx-item', { onclick: () => { closeCtx(); send({ t: 'revealPath', path: att.path }); } },
            svg(ICONS.folder), h('span', null, 'Mostrar na pasta')),
        ), e.clientX, e.clientY);
      },
    },
      h(`span.ai-doc-ico.${meta.cls}`, null, svg(meta.icon)),
      h('div.ai-doc-meta', null,
        h('span.ai-doc-name', null, att.name),
        h('span.ai-doc-sub', null, `${meta.badge}${att.size ? ` · ${fmtBytes(att.size)}` : ''}`),
      ),
    );
  }

  const copyText = (text) => { navigator.clipboard?.writeText(text); toast('Copiado'); };
  const footBtn = (icon, label, onclick) => h('button.ai-msg-act', { type: 'button', title: label, 'aria-label': label, onclick }, svg(icon));
  function fmtMsgTime(ts) {
    const d = new Date(ts * 1000);
    const hm = d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
    return d.toDateString() === new Date().toDateString() ? hm : `${d.toLocaleDateString('pt-BR', { day: '2-digit', month: 'short' }).replace('.', '')}, ${hm}`;
  }

  // Quem respondeu, com que esforço e a que custo: no rodapé, para o texto vir primeiro.
  function buildMsgFoot(msg, streaming) {
    if (streaming || !(msg.content || msg.media?.length)) return null;
    const mdl = findAccount(msg.accountId)?.models?.find((m) => m.id === msg.model);
    const effort = msg.effort && ((mdl?.effortLevels || []).find((e) => e.id === msg.effort)?.label || effortLabelFor(msg.effort));
    const worked = msg.tools?.length || msg.thinking?.trim();
    const meta = [
      msg.ts ? fmtMsgTime(msg.ts) : '',
      effort || '',
      !worked && msg.durationMs > 0 ? fmtWorked(msg.durationMs) : '',
      msg.tokensOut > 0 ? `${fmtCompactTokens(msg.tokensOut)} tokens` : '',
    ].filter(Boolean).join(' · ');
    return h('div.ai-msg-foot', null,
      msg.content ? footBtn(ICONS.copy, 'Copiar resposta', () => copyText(msg.content)) : null,
      msg.content ? footBtn(ICONS.book, 'Guardar nos Documentos', () => Docs.saveMsg(msg.content)) : null,
      ...(AI.activeConv && !AI.activeConv.agentId ? Chat.foot(msg) : []),
      h('span.ai-msg-model', { title: msg.accountLabel ? `Assinatura: ${msg.accountLabel}` : null },
        h(`span.ai-asst-ico.${msg.provider || 'claude'}`, null, svg(providerIcon(msg.provider))),
        mdl?.name || msg.model || providerTitle(msg.provider)),
      meta ? h('span.ai-msg-meta', null, meta) : null,
    );
  }

  function buildMessageEl(msg) {
    if (!msg._dm && DM.on() && !msg.sourceThreadId) return DM.build(msg);
    if (msg.role === 'user') {
      if (msg.sourceThreadId) {
        const child = AI.conversations.find((c) => c.id === msg.sourceThreadId);
        return h('article.ai-msg.ai-thread-return', { dataset: { mid: msg.id } },
          h('div.ai-question-head', null, svg(ICONS.thread), 'Resultado da thread',
            child ? UI.button(child.title, { size: 'sm', variant: 'ghost', onClick: () => openConversation(child.id) }) : null),
          h('div.ai-thread-prompt', null, msg.content),
        );
      }
      const atts = Array.isArray(msg.attachments) ? msg.attachments : [];
      const imgAtts = atts.filter((a) => a.kind === 'image' && a.path);
      const voiceAtts = atts.filter((a) => a.kind === 'audio' && a.path);
      const docAtts = atts.filter((a) => a.kind !== 'image' && !(a.kind === 'audio' && a.path));

      let imgGrid = null;
      if (imgAtts.length) {
        const galleryItems = imgAtts.map((a) => ({
          id: a.id,
          source: 'local',
          src: a.path,
          url: aiMediaUrl(a.path),
          name: a.name,
          caption: a.name,
          origin: '',
        }));
        const cls = imgAtts.length === 1 ? '.single' : (imgAtts.length === 2 ? '.pair' : '.multi');
        imgGrid = h(`div.ai-user-media${cls}`, null,
          ...galleryItems.map((it, i) => buildImageCardEl(it, galleryItems, i, { compact: true })),
        );
      }

      const docsRow = docAtts.length
        ? h('div.ai-user-files', null, ...docAtts.map(buildUserDocChip))
        : null;

      let bubble = null;
      if (msg.content && msg.content.trim()) {
        bubble = h('div.ai-user-bubble');
        bubble.innerHTML = renderUserBubbleHtml(msg.content);
        wireRefPillInteractions(bubble);
      }

      const voiceRow = voiceAtts.length
        ? h('div.ai-user-voices', null, ...voiceAtts.map(buildVoiceBubble))
        : null;

      return h('article.ai-msg.user', { dataset: { mid: msg.id } },
        imgGrid, docsRow, voiceRow, bubble,
        msg.ts && !DM.on() ? h('div.ai-msg-foot', null,
          h('time.ai-msg-meta', { title: new Date(msg.ts * 1000).toLocaleString('pt-BR') }, fmtMsgTime(msg.ts)),
          bubble ? footBtn(ICONS.copy, 'Copiar', () => copyText(msg.content)) : null,
          bubble ? footBtn(ICONS.pencil, 'Usar de novo no campo de mensagem', () => { setComposerText(msg.content); refs.input.focus(); saveDraftSoon(); }) : null,
          bubble ? footBtn(ICONS.sparkles, 'Salvar como prompt', () => Chat.editPrompt(null, msg.content)) : null,
          Work.backBtn(msg),
        ) : null,
      );
    }

    const streaming = isMsgStreaming(msg);
    const ag = activeAgent();
    let head;
    if (ag) {
      head = h('div.ai-asst-head.ai-ag-msg-head', null,
        makeAgentAvatarEl(ag, 'xs'),
        h('span.ai-asst-model', null, ag.name),
      );
    }

    const timeline = h('div.ai-turn-timeline');
    const activityEl = syncActivityTimeline(timeline, msg, streaming);
    const mediaEl = buildMediaGalleryEl(msg);

    const mdEl = h('div.ai-md');
    mdEl.dataset.rawMd = msg.content || '';
    if (msg.content) {
      mdEl.innerHTML = renderMarkdown(msg.content);
      wireMarkdownInteractions(mdEl);
      if (streaming) mdEl.append(h('span.ai-cursor'));
    } else if (streaming && !activityEl && !mediaEl) {
      mdEl.append(h('span', { style: 'color:var(--ai-text3);font-size:13px' }, 'Pensando'), h('span.ai-cursor'));
    }

    const errEl = msg.error ? h('div.ai-err-box', null, msg.error) : null;

    const foot = buildMsgFoot(msg, streaming);

    return h('article.ai-msg.assistant', { dataset: { mid: msg.id } },
      head, timeline, questionHistory(msg), mdEl, mediaEl, errEl, foot,
    );
  }

  // Atualiza o Markdown de uma mensagem preservando cards ricos (3D, áudio, vídeo, planilhas) já montados.
  // Cards de nível superior ficam PARADOS no DOM e o resto é inserido ao redor deles: um <iframe>
  // movido no DOM recarrega inteiro, e no streaming isso recriava o contexto WebGL a cada token.
  function patchMdPreservingRich(oldMd, newHtml) {
    const liveRich = new Map();
    for (const rc of oldMd.querySelectorAll('.ai-rich-card[data-rich-key], .ai-sheet-wrap[data-rich-key]')) {
      if (rc.dataset.richKey && !liveRich.has(rc.dataset.richKey)) liveRich.set(rc.dataset.richKey, rc);
    }
    const tmp = document.createElement('div');
    tmp.innerHTML = newHtml;
    const newTop = Array.from(tmp.childNodes);
    const keep = new Map(); // slot novo -> card existente
    if (liveRich.size) {
      for (const n of newTop) {
        if (n.nodeType !== 1 || !n.classList.contains('ai-rich-slot')) continue;
        const prev = liveRich.get(n.dataset.richKey || '');
        if (prev && prev.parentNode === oldMd && !Array.from(keep.values()).includes(prev)) keep.set(n, prev);
      }
    }
    const keptCards = Array.from(keep.values());
    const domOrder = Array.from(oldMd.children).filter((el) => keptCards.includes(el));
    const sameOrder = domOrder.length === keptCards.length && domOrder.every((el, i) => el === keptCards[i]);
    if (keep.size && sameOrder) {
      const keepSet = new Set(keptCards);
      for (const n of Array.from(oldMd.childNodes)) if (!keepSet.has(n)) n.remove();
      let ref = oldMd.firstChild;
      for (const n of newTop) {
        const prev = keep.get(n);
        if (prev) {
          liveRich.delete(n.dataset.richKey || '');
          ref = prev.nextSibling;
        } else {
          oldMd.insertBefore(n, ref);
        }
      }
    } else {
      oldMd.replaceChildren(...newTop);
    }
    // Cards aninhados (ex.: dentro de <p>) ainda precisam ser movidos para o novo slot
    for (const slot of oldMd.querySelectorAll('.ai-rich-slot[data-rich-key]')) {
      const prev = liveRich.get(slot.dataset.richKey);
      if (prev) { slot.replaceWith(prev); liveRich.delete(slot.dataset.richKey); }
    }
    for (const stale of liveRich.values()) stale._dispose3D?.();
  }

  // Conversa com agentes (balões, pensamento, digitando…): ui/ai-dm.js. As conversas normais não passam por lá.
  const Guard = createAiGuard({ aiSend, AI, activeAgent, fmtRelTime, renderTopBar,
    openBrain: (id, tab) => openAgentBrainModal(id, tab),
    connIcon: (kind) => h('span.rd-brand', { html: connIconHtmlFor(kind, AI.connections.find((c) => c.kind === kind)?.name) }),
  });
  const Brain = createAiBrain({ aiSend, AI, fmtRelTime, catLabel: memCatLabel, openConv: (id) => { closeModal(); openConversation(id); }, openDoc: (id) => { closeModal(); Docs.open(id); } });
  const Docs = createAiDocs({
    aiSend, AI, setView, openConversation, makeAgentAvatarEl, fmtRelTime, renderMarkdown, openLightbox, placeCtx, closeCtx, insertDoc,
    wire: wireMarkdownInteractions, mediaUrl: aiMediaUrl, renderTop: renderTopBar, openBrain: openAgentBrainModal,
    canRead: (p) => AiReader.canOpen(p), read: (p) => AiReader.open(p, { reload: true }),
  });
  const Radar = createAiRadar({ aiSend, seal: Guard.seal,
    AI, activeAgent, connectedAccounts, fmtRelTime, openAgentDm, openConversation, renderTopBar, renderFeed,
    openBrain: (id, tab) => openAgentBrainModal(id, tab),
    connIcon: (kind) => h('span.rd-brand', { html: connIconHtmlFor(kind, AI.connections.find((c) => c.kind === kind)?.name) }),
  });

  const Work = createAiWork({
    AI, aiSend, refs: () => refs, openEditor, closeModal, editorSend, fmInvalid, fmText, fmArea, fmMore, fmModel,
    fmBlock: (...a) => fmBlock(...a), fmRow: (...a) => fmRow(...a), fmToggle: (...a) => fmToggle(...a),
    findAccount, connectedAccounts, openConversation, openLightbox, setView, mediaUrl: aiMediaUrl, cwd: effectiveCwd,
    sourceFields: (f, again) => Radar.sourceFields(f, again), pin: () => scrollBottomIfPinned(),
    ago: (ts) => fmtRelTime(ts).replace(/^(\d+[a-z])/, 'há $1'),
    renderSettings: () => renderSettingsPage(), renderSchedules: () => renderSchedulesPage(),
    compose: (t) => { setComposerText(t); refs.input?.focus(); saveDraftSoon(); },
    openUrl: (url) => newTab(url),
  });

  const Chat = createAiChat({
    AI, aiSend, refs: () => refs, openEditor, closeModal, fmInvalid, fmText, fmArea, fmBlock: (...a) => fmBlock(...a),
    findAccount, connectedAccounts, providerIcon, toggleModelPicker, placeCtx, closeCtx, openConversation, openAgentDm, setView, fmtWorked,
    renderMarkdown, wireMarkdown: wireMarkdownInteractions, renderFeed: () => renderFeed(), renderConvList: () => renderConvList(),
    changedFiles: (id) => Work.changedFiles(id), ago: (ts) => fmtRelTime(ts).replace(/^(\d+[a-z])/, 'há $1'),
    compose: (t) => { if (getComposerText().trim()) insertTextAtCaret(t); else setComposerText(t); syncInputEmptyClass(); updateSendButtonState(); refs.input?.focus(); saveDraftSoon(); },
  });

  const DM = createAiDm({
    AI, originChip: Radar.originChip, approvals: Guard.inline, recalled: Brain.chip, saveDoc: Docs.saveMsg, place: Radar.place, refs: () => refs, activeAgent, makeAgentAvatarEl, connectedAccounts, buildMessageEl, buildActivityEl, syncActivityTimeline,
    buildMediaGalleryEl, questionHistory, renderMarkdown, wireMarkdownInteractions, patchMdPreservingRich, isMsgStreaming,
    pendingQuestion, scrollBottomIfPinned, closePopover, placePopover, insertTextAtCaret, checkMentionTrigger, placeCaretAtEnd,
    updateSendButtonState, syncInputEmptyClass, patchSoon: (id) => scheduleMessagePatch(id, { immediate: true }),
  });

  function flushDirtyMessages() {
    streamRaf = 0;
    lastStreamFlush = performance.now();
    if (!AI.activeConv || !refs.feedInner) { dirtyMsgIds.clear(); return; }
    for (const id of dirtyMsgIds) {
        const msg = (AI.activeConv.messages || []).find((m) => m.id === id);
        if (!msg) continue;
        const oldEl = refs.feedInner.querySelector(`.ai-msg[data-mid="${CSS.escape(id)}"]`);
        if (!oldEl || msg.role !== 'assistant') {
          const fresh = buildMessageEl(msg);
          if (oldEl) oldEl.replaceWith(fresh);
          else refs.feedInner.append(fresh);
          continue;
        }

        // Patch cirúrgico sem piscar: preserva skeletons aurora animados e imagens já carregadas!
        if (DM.on()) { DM.patch(oldEl, msg); continue; }
        const streaming = isMsgStreaming(msg);
        const timeline = oldEl.querySelector(':scope > .ai-turn-timeline');
        const newAct = syncActivityTimeline(timeline, msg, streaming);
        const oldMd = oldEl.querySelector(':scope > .ai-md');
        if (msg.questions?.length) {
          const history = oldEl.querySelector(':scope > .ai-answers');
          if (history?.childElementCount !== msg.questions.length) {
            history?.remove();
            oldMd?.before(questionHistory(msg));
          }
        }
        const oldGal = oldEl.querySelector(':scope > .ai-media-gallery');
        const oldErr = oldEl.querySelector(':scope > .ai-err-box');
        const oldFoot = oldEl.querySelector(':scope > .ai-msg-foot');

        const newGal = buildMediaGalleryEl(msg);
        const newSig = newGal ? (newGal.dataset.sig || '') : '';
        const oldSig = oldGal ? (oldGal.dataset.sig || '') : '';

        if (oldMd) {
          if (msg.content) {
            const newHtml = renderMarkdown(msg.content);
            if (oldMd.dataset.rawMd !== msg.content || !!oldMd.querySelector('.ai-cursor') !== streaming) {
              oldMd.dataset.rawMd = msg.content;
              patchMdPreservingRich(oldMd, newHtml);
              wireMarkdownInteractions(oldMd);
              if (streaming) oldMd.append(h('span.ai-cursor'));
            }
          } else {
            oldMd.dataset.rawMd = '';
            oldMd.replaceChildren();
            if (streaming && !newAct && !newGal) {
              oldMd.append(h('span', { style: 'color:var(--ai-text3);font-size:13px' }, 'Pensando'), h('span.ai-cursor'));
            }
          }
        }

        if (newSig !== oldSig) {
          if (oldGal && newGal) {
            // Reaproveita nós de skeleton existentes com mesmo data-media-id para nunca reiniciar o degradê
            const liveSkels = new Map();
            for (const sk of oldGal.querySelectorAll('.ai-skel-card[data-media-id]')) {
              liveSkels.set(sk.dataset.mediaId, sk);
            }
            for (const sk of newGal.querySelectorAll('.ai-skel-card[data-media-id]')) {
              const prev = liveSkels.get(sk.dataset.mediaId);
              if (prev) sk.replaceWith(prev);
            }
            oldGal.replaceWith(newGal);
          } else if (!oldGal && newGal) {
            if (oldMd) oldMd.after(newGal);
            else oldEl.append(newGal);
          } else if (oldGal && !newGal) {
            oldGal.remove();
          }
        }

        if (msg.error) {
          const errNode = h('div.ai-err-box', null, msg.error);
          if (oldErr) oldErr.replaceWith(errNode);
          else oldEl.append(errNode);
        } else if (oldErr) {
          oldErr.remove();
        }

        const newFoot = buildMsgFoot(msg, streaming);
        if (oldFoot && newFoot) oldFoot.replaceWith(newFoot);
        else if (!oldFoot && newFoot) oldEl.append(newFoot);
        else if (oldFoot && !newFoot) oldFoot.remove();
      }
      dirtyMsgIds.clear();
      Work.sync();
      scrollBottomIfPinned();
  }

  function scheduleMessagePatch(msgId, { immediate = false } = {}) {
    dirtyMsgIds.add(msgId);
    if (immediate) {
      if (streamTimer) { clearTimeout(streamTimer); streamTimer = 0; }
      if (!streamRaf) streamRaf = requestAnimationFrame(flushDirtyMessages);
      return;
    }
    if (streamRaf || streamTimer) return;
    const elapsed = performance.now() - lastStreamFlush;
    const delay = Math.max(0, 75 - elapsed);
    if (delay <= 8) {
      streamRaf = requestAnimationFrame(flushDirtyMessages);
    } else {
      streamTimer = setTimeout(() => {
        streamTimer = 0;
        if (!streamRaf) streamRaf = requestAnimationFrame(flushDirtyMessages);
      }, delay);
    }
  }

  let feedTop = 0, feedTouch = -1e4; // última posição da conversa · último toque do usuário nela
  const feedDist = () => (DM.on() ? DM.bottom() : refs.feed.scrollHeight - refs.feed.clientHeight) - refs.feed.scrollTop;
  const syncJump = () => {
    // No fim, quem segura a posição é o pinFeed; a ancoragem do Chromium brigaria com ele.
    refs.feed.style.overflowAnchor = AI.atBottom ? 'none' : '';
    refs.jumpBtn.classList.toggle('show', !AI.atBottom && !!AI.activeConv?.messages?.length);
  };

  function pinFeed() {
    refs.feed.scrollTop = DM.on() ? DM.bottom() : refs.feed.scrollHeight;
    feedTop = refs.feed.scrollTop;
    syncJump();
  }

  // A conversa (ou a área dela) mudou de tamanho: quem estava no fim continua no fim.
  function onFeedResize() {
    if (refs.feedInner) DM.measured();
    if (!refs.feed?.clientHeight || !AI.atBottom) return;
    // Abriu um bloco com um clique: deixa o que ele está lendo parado na tela.
    if (performance.now() - feedTouch < 600) { AI.atBottom = feedDist() < 64; syncJump(); return; }
    pinFeed();
  }

  function scrollBottomIfPinned() {
    if (!refs.feed || !AI.atBottom) return;
    pinFeed();
    DM.settle();
  }

  /* ───────────────────────────── ⭐ Botão + Painel Elástico de Reasoning ───────────────────────────── */

  function syncEffortTrigger(btn, level) {
    if (!btn || !level) return;
    btn.dataset.level = level.id;
    const lbl = btn.querySelector('.ai-ef-trigger-lbl');
    if (lbl) lbl.textContent = level.label;
  }

  function openEffortSliderPopover(anchor) {
    if (AI.popoverKind === 'effort') { closePopover(); return; }
    closePopover();

    const cfg = activeEffortConfig();
    if (!cfg.levels.length || !cfg.current) return;

    const levels = cfg.levels;
    const maxIdx = Math.max(1, levels.length - 1);
    let curIdx = cfg.idx;

    anchor.classList.add('open');

    const valDot = h('i');
    const valTxt = h('span', null, levels[curIdx].label);
    const valWrap = h('span.ai-ef-pop-val', null, valDot, valTxt);
    const warnEl = h('span.ai-ef-pop-warn', null, levels[curIdx].warning || '');
    const descEl = h('div.ai-ef-pop-desc', null, levels[curIdx].description || '');

    const fillEl = h('div.ai-ef-fill');
    const thumbEl = h('div.ai-ef-thumb');
    const dots = levels.map((_, i) => h('span.ai-ef-dot', { style: `left:${(i / maxIdx) * 100}%` }));
    const railEl = h('div.ai-ef-rail', null, fillEl, ...dots, thumbEl);
    const trackEl = h('div.ai-ef-track', {
      role: 'slider',
      tabindex: '0',
      'aria-label': 'Nível de raciocínio',
      'aria-valuemin': '0',
      'aria-valuemax': String(maxIdx),
      'aria-valuenow': String(curIdx),
      'aria-valuetext': levels[curIdx].label,
    }, railEl);

    const stopBtns = levels.map((lv, i) => h('button.ai-ef-stop', {
      onclick: (e) => {
        e.stopPropagation();
        stepTo(i);
      },
    }, lv.label === 'Medium' ? 'Med' : lv.label));

    const pop = h('div.ai-popover.ai-ef-pop', { dataset: { level: levels[curIdx].id } },
      h('div.ai-ef-pop-hd', null,
        h('span.ai-ef-pop-title', null, 'Reasoning'),
        valWrap,
        warnEl,
      ),
      trackEl,
      h('div.ai-ef-stops', null, ...stopBtns),
      descEl,
    );

    let dragging = false;
    let lastX = 0;
    let snapTimer = 0;

    const paint = (ratio, idx) => {
      const lv = levels[idx];
      pop.dataset.level = lv.id;
      pop.style.setProperty('--ef-p', `${(ratio * 100).toFixed(2)}%`);
      trackEl.setAttribute('aria-valuenow', String(idx));
      trackEl.setAttribute('aria-valuetext', lv.label);
      valTxt.textContent = lv.label;
      warnEl.textContent = lv.warning || '';
      descEl.textContent = lv.description || '';
      dots.forEach((d, i) => d.classList.toggle('lit', i <= idx));
      stopBtns.forEach((b, i) => b.classList.toggle('cur', i === idx));
      syncEffortTrigger(anchor, lv);
    };

    const triggerSnap = () => {
      pop.classList.remove('snap');
      void pop.offsetWidth;
      pop.classList.add('snap');
      clearTimeout(snapTimer);
      snapTimer = setTimeout(() => pop.classList.remove('snap'), 300);
    };

    const stepTo = (nextIdx) => {
      const clamped = clamp(nextIdx, 0, maxIdx);
      const changed = clamped !== curIdx;
      curIdx = clamped;
      paint(curIdx / maxIdx, curIdx);
      if (changed) {
        triggerSnap();
        Sound.play('tick');
        commitEffort(levels[curIdx].id);
      }
    };

    paint(curIdx / maxIdx, curIdx);

    const updateFromClientX = (clientX) => {
      const rr = railEl.getBoundingClientRect();
      const rawT = (clientX - rr.left) / Math.max(1, rr.width);
      // Resistência elástica (rubber-band) nas pontas
      let visualT = rawT;
      if (rawT < 0) visualT = Math.max(-0.07, rawT * 0.16);
      else if (rawT > 1) visualT = Math.min(1.07, 1 + (rawT - 1) * 0.16);

      const clampedT = clamp(rawT, 0, 1);
      const nearest = Math.round(clampedT * maxIdx);

      // Deformação elástica proporcional à velocidade horizontal do arraste
      const dx = clientX - lastX;
      lastX = clientX;
      const spd = Math.min(0.36, Math.abs(dx) * 0.022);
      pop.style.setProperty('--ef-sx', (1.1 + spd).toFixed(3));
      pop.style.setProperty('--ef-sy', (0.93 - spd * 0.42).toFixed(3));

      if (nearest !== curIdx) {
        curIdx = nearest;
        Sound.play('tick');
      }
      paint(clamp(visualT, -0.05, 1.05), curIdx);
    };

    trackEl.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      e.stopPropagation();
      dragging = true;
      lastX = e.clientX;
      pop.classList.add('dragging');
      trackEl.setPointerCapture(e.pointerId);
      updateFromClientX(e.clientX);
    });

    trackEl.addEventListener('pointermove', (e) => {
      if (!dragging) return;
      updateFromClientX(e.clientX);
    });

    const endDrag = (e) => {
      if (!dragging) return;
      dragging = false;
      pop.classList.remove('dragging');
      pop.style.setProperty('--ef-sx', '1');
      pop.style.setProperty('--ef-sy', '1');
      try { trackEl.releasePointerCapture(e.pointerId); } catch {}
      paint(curIdx / maxIdx, curIdx);
      triggerSnap();
      commitEffort(levels[curIdx].id);
    };

    trackEl.addEventListener('pointerup', endDrag);
    trackEl.addEventListener('pointercancel', endDrag);

    pop.addEventListener('wheel', (e) => {
      e.preventDefault();
      const dir = e.deltaY < 0 || e.deltaX > 0 ? 1 : -1;
      stepTo(curIdx + dir);
    }, { passive: false });

    trackEl.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowRight' || e.key === 'ArrowUp') { e.preventDefault(); stepTo(curIdx + 1); }
      else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') { e.preventDefault(); stepTo(curIdx - 1); }
      else if (e.key === 'Home') { e.preventDefault(); stepTo(0); }
      else if (e.key === 'End') { e.preventDefault(); stepTo(maxIdx); }
    });

    AI.popoverEl = pop;
    AI.popoverKind = 'effort';
    placePopover(pop, anchor, true);
    setTimeout(() => trackEl.focus(), 20);
  }

  /* ───────────────────────────── render: Bandeja Flutuante de Anexos & Composer Bar ───────────────────────────── */

  function stageDroppedFile(file, { kind: forceKind = '', attachments = AI.pendingAttachments } = {}) {
    if (!file) return '';
    const maxBytes = 45 * 1024 * 1024;
    if (file.size > maxBytes) {
      toast('Arquivo acima de 45 MB — clique no clipe para anexar direto do PC');
      Sound.play('error');
      return '';
    }
    const tempId = `tmp_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;
    const name = file.name || (file.type?.startsWith('image/') ? `imagem-${Date.now()}.png` : 'anexo');
    const isImg = (file.type || '').startsWith('image/') || /\.(png|jpe?g|jfif|webp|gif|bmp|svg|avif)$/i.test(name);
    const previewUrl = isImg ? URL.createObjectURL(file) : '';
    const ext = (name.includes('.') ? name.split('.').pop() : '').toLowerCase();

    attachments.push({
      id: tempId,
      tempId,
      name,
      path: '',
      kind: forceKind || (isImg ? 'image' : 'file'),
      forceKind,
      mime: file.type || 'application/octet-stream',
      size: file.size || 0,
      ext,
      uploading: true,
      previewUrl,
    });
    renderAttachTray();
    renderComposerBar();

    const reader = new FileReader();
    reader.onload = () => {
      const res = String(reader.result || '');
      const idx = res.indexOf(',');
      if (idx < 0) {
        removePendingByTempId(tempId, true);
        toast(`Não foi possível ler "${name}"`);
        return;
      }
      aiSend('stageAttachment', {
        tempId,
        name,
        mime: file.type || '',
        dataB64: res.slice(idx + 1),
      });
    };
    reader.onerror = () => {
      removePendingByTempId(tempId, true);
      toast('Para adicionar uma pasta, use o seletor de pasta no topo');
      Sound.play('error');
    };
    reader.readAsDataURL(file);
    return tempId;
  }

  // A leitura pode terminar depois que o usuário mudou de conversa ou abriu uma edição.
  // A reserva pertence ao próprio rascunho, inclusive se ele estiver guardado
  // enquanto o usuário edita uma mensagem da fila.
  function reserveAttachmentBatch(id, name) {
    AI.pendingAttachments.push({ id, name: name || 'Arquivos', kind: 'file', uploading: true });
    renderAttachTray();
    renderComposerBar();
  }

  function finishAttachmentBatch({ batch, attachments = [], fromDrop }) {
    const list = batch && pendingAttachmentList(batch);
    if (!list) {
      for (const att of attachments) aiSend('removeStagedAttachment', { path: att.path });
      return;
    }
    const index = list.findIndex((a) => a.id === batch);
    list.splice(index, 1, ...attachments.map((a) => ({ ...a, uploading: false, previewUrl: '' })));
    if (list !== AI.pendingAttachments) return;
    renderAttachTray();
    renderComposerBar();
    if (attachments.length && !fromDrop) Sound.play('tick');
    if (AI.open) refs.input?.focus();
  }

  function pendingAttachmentList(tempId) {
    const has = (list) => list.some((a) => a.tempId === tempId || a.id === tempId);
    if (has(AI.pendingAttachments)) return AI.pendingAttachments;
    for (const list of AI.draftAttachments.values()) if (has(list)) return list;
    for (const saved of AI.savedDrafts.values()) {
      for (const draft of saved) if (has(draft.attachments)) return draft.attachments;
    }
  }

  function removePendingByTempId(tempId, silent = false) {
    const list = pendingAttachmentList(tempId);
    if (!list) return;
    const idx = list.findIndex((a) => a.tempId === tempId || a.id === tempId);
    if (list === AI.pendingAttachments) removePendingAttachment(idx, { deleteDisk: false, silent });
    else {
      const [item] = list.splice(idx, 1);
      if (item.previewUrl?.startsWith('blob:')) URL.revokeObjectURL(item.previewUrl);
    }
  }

  function removePendingAttachment(idx, { deleteDisk = true, silent = false } = {}) {
    const item = AI.pendingAttachments[idx];
    if (!item) return;
    AI.pendingAttachments.splice(idx, 1);
    if (item.previewUrl && item.previewUrl.startsWith('blob:')) {
      try { URL.revokeObjectURL(item.previewUrl); } catch {}
    }
    if (deleteDisk && item.path) {
      aiSend('removeStagedAttachment', { path: item.path });
    }
    renderAttachTray();
    renderComposerBar();
    if (!silent) Sound.play('tick');
  }

  function clearPendingAttachments({ deleteDisk = true } = {}) {
    for (const item of AI.pendingAttachments) {
      if (item.previewUrl && item.previewUrl.startsWith('blob:')) {
        try { URL.revokeObjectURL(item.previewUrl); } catch {}
      }
      if (deleteDisk && item.path) {
        aiSend('removeStagedAttachment', { path: item.path });
      }
    }
    AI.pendingAttachments = [];
    renderAttachTray();
    renderComposerBar();
  }

  function renderAttachTray() {
    if (refs.searchFilter?.value === 'draft') renderConvList();
    if (!refs.attachTray) return;
    refs.attachTray.replaceChildren();
    const list = AI.pendingAttachments;
    if (!list.length) {
      refs.attachTray.hidden = true;
      refs.composer?.classList.remove('has-att');
      return;
    }
    refs.attachTray.hidden = false;
    refs.composer?.classList.add('has-att');

    const imgPreviewGallery = list
      .filter((a) => a.kind === 'image' && (a.previewUrl || a.path))
      .map((a) => ({
        id: a.id,
        source: a.path ? 'local' : 'data',
        src: a.path || a.previewUrl,
        url: a.previewUrl || aiMediaUrl(a.path),
        name: a.name,
        caption: a.name,
        origin: '',
      }));

    const strip = h('div.ai-att-strip');
    list.forEach((att, idx) => {
      const rmBtn = h('button.ai-att-rm', {
        title: 'Remover anexo',
        onclick: (e) => { e.stopPropagation(); removePendingAttachment(idx); },
      }, svg(ICONS.x));

      if (att.kind === 'image') {
        const src = att.previewUrl || (att.path ? aiMediaUrl(att.path) : '');
        const gIdx = imgPreviewGallery.findIndex((g) => g.id === att.id);
        strip.append(
          h(`div.ai-att-card.img${att.uploading ? '.loading' : ''}`, {
            title: `${att.name}${att.size ? ` · ${fmtBytes(att.size)}` : ''}`,
            onclick: () => { if (gIdx >= 0) openLightbox(imgPreviewGallery, gIdx); },
          },
            src ? h('img', { src, alt: att.name }) : h('div.ai-att-ph', null, svg(ICONS.image)),
            att.uploading ? h('span.ai-att-spin', null, h('span.ai-spinner')) : null,
            rmBtn,
          ),
        );
      } else {
        const meta = fileTypeMeta(att);
        strip.append(
          h(`div.ai-att-card.doc.${meta.cls}${att.uploading ? '.loading' : ''}`, {
            title: `${att.name}${att.size ? ` · ${fmtBytes(att.size)}` : ''}`,
            onclick: () => { if (att.path) openFileOrExternal(att.path); },
          },
            h(`span.ai-doc-ico.${meta.cls}`, null, att.uploading ? h('span.ai-spinner') : svg(meta.icon)),
            h('div.ai-doc-meta', null,
              h('span.ai-doc-name', null, att.name),
              h('span.ai-doc-sub', null, att.uploading ? 'Anexando…' : `${meta.badge}${att.size ? ` · ${fmtBytes(att.size)}` : ''}`),
            ),
            rmBtn,
          ),
        );
      }
    });

    if (list.length >= 2) {
      strip.append(
        h('button.ai-att-clear', {
          title: 'Remover todos os anexos',
          onclick: () => { clearPendingAttachments({ deleteDisk: true }); Sound.play('tick'); },
        }, 'Limpar'),
      );
    }

    refs.attachTray.append(strip);
  }

  function fmtCompactTokens(n) {
    if (!n || n <= 0) return '0';
    if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(n >= 10_000_000 ? 0 : 1)}M`;
    if (n >= 1_000) return `${(n / 1_000).toFixed(n >= 100_000 ? 0 : 1)}k`;
    return String(n);
  }

  function contextWindowFor(provider, modelId) {
    const id = String(modelId || '').toLowerCase();
    const p = String(provider || '').toLowerCase();
    if (p === 'lmstudio') return findAccount(AI.selectedAccountId)?.models.find(m => m.id === modelId)?.local?.context || 0;
    if (id.includes('1m') || p === 'antigravity' || id.includes('gemini')) return 1_000_000;
    if (p === 'codex' || id.includes('gpt-5') || id.includes('gpt-6') || id.includes('codex')) return 272_000;
    return 200_000;
  }

  // Teto efetivo: o da assinatura, preso à janela real do modelo quando a CLI já informou.
  function effectiveCtxLimit(acc, window, windowKnown) {
    const lim = Number(acc?.ctxLimit) || 0;
    if (!lim) return window;
    return windowKnown ? Math.min(lim, window) : lim;
  }

  function buildContextGaugeEl(acc, mdl) {
    const conv = AI.activeConv;
    const convAcc = (conv?.accountId && findAccount(conv.accountId)) || acc;
    const prov = convAcc?.provider || conv?.provider || '';
    const latest = conv?.messages?.findLast((m) => m.role === 'assistant');
    const changing = !!latest && ((latest.accountId && latest.accountId !== conv.accountId)
      || (latest.model && latest.model !== conv.model));
    // Ocupação REAL da janela (última chamada do modelo), medida pelo backend.
    // Não é a soma de tokens do turno — essa inclui cada chamada de ferramenta e não cabe na janela.
    const used = changing ? 0 : Number(conv?.ctxUsed) || 0;
    const windowKnown = !changing && Number(conv?.ctxWindow) > 0;
    const window = windowKnown ? Number(conv.ctxWindow) : contextWindowFor(prov, conv?.model || AI.selectedModel || mdl?.id);
    const limit = effectiveCtxLimit(convAcc, window, windowKnown);
    const userLimit = Number(convAcc?.ctxLimit) || 0;
    const compacting = !changing && !!(conv && AI.ctxCompacting.has(conv.id));
    const pct = limit > 0 ? clamp((used / limit) * 100, 0, 100) : 0;
    const estimated = !windowKnown && !userLimit;
    const pctInt = used > 0 && pct < 1 ? '<1%' : `${estimated ? '≈' : ''}${Math.round(pct)}%`;
    const color = compacting ? 'var(--accent)'
      : pct >= 85 ? 'var(--ai-low)' : pct >= 60 ? 'var(--ai-warn)' : (used > 0 ? 'var(--ai-ok)' : 'var(--ai-text3)');

    const size = 16, stroke = 2.1, r = (size - stroke * 2) / 2, c = 2 * Math.PI * r;
    const offset = c * (1 - pct / 100);
    const ringWrap = document.createElement('span');
    ringWrap.innerHTML = `<svg class="ai-ctx-ring" viewBox="0 0 ${size} ${size}" style="--ctx-c:${color}" aria-hidden="true">
      <circle class="t" cx="${size / 2}" cy="${size / 2}" r="${r.toFixed(2)}" stroke-width="${stroke}"/>
      <circle class="f" cx="${size / 2}" cy="${size / 2}" r="${r.toFixed(2)}" stroke-width="${stroke}" stroke-dasharray="${c.toFixed(2)}" stroke-dashoffset="${offset.toFixed(2)}"/>
    </svg>`;

    // Consumo do último turno (todas as chamadas somadas) — informativo, separado do contexto.
    const turnIn = latest?.tokensIn || 0, turnOut = latest?.tokensOut || 0;
    const awaiting = !!latest && used === 0;
    const status = changing ? 'A troca entra em vigor na próxima mensagem.'
      : AI.runningConvs.has(conv?.id) ? 'Aguardando medição do contexto.' : 'Medição do contexto indisponível.';
    const lines = [
      compacting ? 'Compactando o contexto…' : awaiting ? status
        : `Contexto em uso · ${used.toLocaleString('pt-BR')} / ${limit.toLocaleString('pt-BR')} tokens (${pctInt})`,
      `Janela do modelo · ${window.toLocaleString('pt-BR')}${windowKnown ? '' : ' (estimada)'}`,
      userLimit ? `Meta por assinatura · ${userLimit.toLocaleString('pt-BR')} tokens` : 'Usando a janela do modelo',
      prov === 'antigravity' ? 'A renovação depende da medição do provedor.' : 'A compactação pode ocorrer antes ou depois da meta.',
    ];
    if (!changing && (turnIn || turnOut)) lines.push(`Último turno · ${turnIn.toLocaleString('pt-BR')} entrada · ${turnOut.toLocaleString('pt-BR')} saída`);
    lines.push('Clique para ajustar o limite por assinatura');

    const el = UI.button('', { title: lines.join('\n'), onClick: () => openAccountsModal() });
    el.classList.add('ai-ctx-gauge');
    el.classList.toggle('compacting', compacting);
    el.classList.toggle('idle', !used && !compacting);
    el.setAttribute('aria-label', lines[0]);
    el.append(
      ringWrap.firstElementChild,
      h('span.ai-ctx-lbl', null,
        compacting ? h('span.ai-ctx-tok', null, 'Compactando…')
          : used > 0 ? h('span.ai-ctx-tok', null, `${fmtCompactTokens(used)} · `) : null,
        compacting ? null : h('span.ai-ctx-pct', null, awaiting ? '—' : pctInt),
      ),
    );
    return el;
  }

  // Atualiza só o medidor (eventos ao vivo não redesenham a barra inteira).
  function refreshContextGauge() {
    if (!refs.ctxGauge || !refs.ctxGauge.isConnected) return;
    const acc = findAccount(AI.selectedAccountId);
    const next = buildContextGaugeEl(acc, findModelInfo(acc, AI.selectedModel));
    refs.ctxGauge.replaceWith(next);
    refs.ctxGauge = next;
  }

  const CTX_LIMIT_PRESETS = [64_000, 128_000, 200_000, 256_000, 300_000, 400_000, 500_000, 600_000, 750_000, 1_000_000, 1_500_000, 2_000_000];

  function parseTokenAmount(txt) {
    const t = String(txt || '').trim().toLowerCase().replace(/\s+/g, '').replace(',', '.');
    const m = t.match(/^(\d+(?:\.\d+)?)(k|m)?$/);
    if (!m) return 0;
    const n = parseFloat(m[1]) * (m[2] === 'm' ? 1_000_000 : m[2] === 'k' ? 1_000 : 1);
    return Math.round(n);
  }

  // Controle de teto de contexto de uma assinatura (presets + valor personalizado).
  function buildCtxLimitControl(acc) {
    const cur = Number(acc.ctxLimit) || 0;
    const opts = [[0, 'Janela do modelo', { hint: 'padrão' }]];
    const values = CTX_LIMIT_PRESETS.includes(cur) || !cur ? CTX_LIMIT_PRESETS : [...CTX_LIMIT_PRESETS, cur].sort((a, b) => a - b);
    for (const v of values) opts.push([v, `${fmtCompactTokens(v)} tokens`, v === cur && !CTX_LIMIT_PRESETS.includes(v) ? { hint: 'personalizado' } : {}]);
    opts.push(['custom', 'Personalizado…']);
    const wrap = h('div.ai-acc-ctx');
    const save = (v) => {
      aiSend('setAccountCtxLimit', { accountId: acc.id, ctxLimit: v });
      acc.ctxLimit = v;
      toast(v ? `${acc.label}: limite de contexto em ${fmtCompactTokens(v)}` : `${acc.label}: usando a janela do modelo`);
      refreshContextGauge();
    };
    const showCustom = () => {
      const f = UI.field({
        placeholder: 'ex.: 350k ou 1.2m',
        value: cur ? fmtCompactTokens(cur) : '',
        width: 140,
        autofocus: true,
        onEnter: (val) => {
          const n = parseTokenAmount(val);
          if (n < 8_000) { toast('Informe um valor a partir de 8k (ex.: 350k, 1m)'); return; }
          save(Math.min(n, 10_000_000));
        },
      });
      wrap.replaceChildren(h('span.ai-acc-ctx-lbl', null, 'Limite de contexto'), f,
        UI.button('Cancelar', { variant: 'ghost', size: 'sm', onClick: () => renderAccountsModalBody() }));
    };
    const sel = UI.select(opts, cur, (v) => { if (v === 'custom') showCustom(); else save(v); }, { label: 'Limite de contexto', width: 190 });
    wrap.append(h('span.ai-acc-ctx-lbl', { title: 'Meta para compactar ou renovar o contexto. A medição e o momento da compactação dependem do provedor. O histórico local é preservado.' }, 'Limite de contexto'), sel);
    return wrap;
  }

  // Contexto da tarefa (projeto, pasta, permissão, janela), fora da caixa de texto.
  function renderCompFoot() {
    const foot = refs.compFoot;
    if (!foot) return;
    foot.hidden = !!activeAgent();
    if (foot.hidden) { foot.replaceChildren(); return; }
    const acc = findAccount(AI.selectedAccountId);
    const proj = activeProject();
    const cwd = effectiveCwd();
    const folders = proj?.folders || [];
    const isDraft = !AI.activeConvId;

    const projSel = isDraft && AI.projects.length ? UI.select(
      [['', 'Sem projeto', { icon: ICONS.layers }], ...AI.projects.map((p) => [p.id, p.name, { icon: ICONS[p.icon] || ICONS.folder }])],
      proj?.id || '', (id) => {
        // Leva o que já foi digitado e anexado para o novo contexto.
        saveDraftNow();
        delete drafts()[AI._draftKey];
        AI.activeProjectId = id;
        AI._draftKey = draftKeyNow();
        saveDraftNow();
        renderConvList(); renderTopBar(); renderFeed();
        refs.input?.focus();
      }, { label: 'Projeto da conversa' }) : null;

    const cwdChip = h('button.ai-foot-chip', {
      title: folders.length ? `Pastas do projeto:\n${folders.join('\n')}\nClique para editar o projeto` : `Pasta de trabalho:\n${cwd || 'Pasta do usuário'}\nClique para alterar`,
      onclick: () => {
        if (folders.length) openProjectModal(proj);
        else aiSend('pickFolder', { convId: AI.activeConvId || '', current: cwd || '' });
      },
    }, svg(ICONS.folder), h('span', null, `${folderBasename(cwd)}${folders.length > 1 ? ` +${folders.length - 1}` : ''}`));

    const permId = normPerm(AI.activeConv?.permMode || AI.draftPermMode);
    const perm = PERM_MODES.find((p) => p.id === permId) || PERM_MODES[0];
    const permBtn = h('button.ai-pill-btn.ai-foot-chip', {
      title: `Modo: ${perm.label}. ${perm.desc}`,
      onclick: (e) => { e.stopPropagation(); openPermPopover(permBtn); },
    }, svg(perm.icon), h('span', null, perm.label));

    foot.replaceChildren(...[projSel, cwdChip, permBtn, h('span.ai-comp-gap'),
      refs.ctxGauge = buildContextGaugeEl(acc, findModelInfo(acc, AI.selectedModel))].filter(Boolean));
  }

  function renderComposerBar() {
    if (!refs.compBar) return;
    renderQueue();
    const sendWas = refs.sendBtn?.disabled;
    refs.compBar.replaceChildren();
    ensureSelection();

    const acc = findAccount(AI.selectedAccountId);
    const mdl = findModelInfo(acc, AI.selectedModel);
    const running = AI.activeConvId && AI.runningConvs.has(AI.activeConvId);
    const attCount = AI.pendingAttachments.length;
    DM.skin();

    const attachBtn = h(`button.ai-attach-btn${attCount ? '.has-files' : ''}`, {
      title: 'Anexar fotos ou arquivos (arraste ou cole Ctrl+V)',
      onclick: (e) => {
        e.stopPropagation();
        const batch = 'pick_' + crypto.getRandomValues(new Uint32Array(3)).join('_');
        reserveAttachmentBatch(batch);
        aiSend('pickFiles', { current: effectiveCwd(), batch });
        Sound.play('click');
      },
    },
      svg(ICONS.paperclip),
      attCount ? h('span.ai-attach-cnt', null, String(attCount)) : null,
    );

    let modelBtn;
    if (acc) {
      const rotOn = isPoolRotationOn(acc.poolId, acc.provider);
      const isNewDraft = !AI.activeConv || !AI.activeConv.messages?.length;
      const accSubLabel = acc.provider === 'lmstudio' ? 'LM Studio · ' + (unavailableLocal() && acc.status === 'connected' ? 'Selecione o modelo' : localStatus(acc)) : rotOn && isNewDraft
        ? `${providerTitle(acc.provider)} · Auto`
        : acc.label;
      const chev = svg(ICONS.chevronDown); chev.classList.add('ai-model-chev');
      modelBtn = h('button.ai-model-btn', {
        title: `${mdl ? mdl.name : AI.selectedModel} · ${accSubLabel}`,
        onclick: (e) => { e.stopPropagation(); toggleModelPicker(modelBtn); },
      },
        h(`span.ai-model-ico.${acc.provider}`, null, svg(providerIcon(acc.provider))),
        h('div.ai-model-labels', null,
          h('span.ai-model-name', null, mdl ? mdl.name : AI.selectedModel),
          h('span.ai-model-acc', null, accSubLabel),
        ),
        chev,
      );
    } else {
      modelBtn = h('button.ai-model-btn.empty', { onclick: () => openAccountsModal() },
        svg(ICONS.plus),
        h('span.ai-model-name', null, 'Conectar assinatura'),
      );
    }

    const efCfg = acc ? activeEffortConfig() : { levels: [], current: null };
    let effortBtn = null;
    if (efCfg.current && efCfg.levels.length) {
      effortBtn = h('button.ai-ef-trigger', {
        dataset: { level: efCfg.current.id },
        onclick: (e) => { e.stopPropagation(); openEffortSliderPopover(effortBtn); },
      },
        h('span.ai-ef-trigger-dot'),
        h('span.ai-ef-trigger-lbl', null, efCfg.current.label),
        svg(ICONS.chevronDown),
      );
    }

    const sendBtn = UI.iconButton(ICONS.arrowUp, {
      label: running ? 'Adicionar à fila (Enter)' : 'Enviar (Enter)', onClick: handleSubmit,
    });
    sendBtn.classList.add('ai-send-btn');
    const stopBtn = running && UI.iconButton(ICONS.stopSquare, {
      label: 'Parar tarefa', onClick: () => aiSend('stopTurn', { convId: AI.activeConvId }),
    });
    if (stopBtn) stopBtn.classList.add('ai-send-btn', 'stop');
    const micBtn = UI.iconButton(ICONS.mic, { label: 'Ditar mensagem', onClick: startVoice });
    micBtn.classList.add('ai-mic-btn');
    micBtn.addEventListener('pointerenter', prewarmDictation);
    const ag = activeAgent();
    if (refs.input) {
      refs.input.dataset.placeholder = running ? 'Adicionar à fila…' :
        ag ? `Mensagem para ${ag.name}` : 'Peça qualquer coisa, @ chama um app, / usa uma skill';
    }

    const ultraBtn = h(`button.ai-ultra-btn${AI.ultraEfficient ? '.on' : ''}`, {
      type: 'button',
      role: 'switch',
      'aria-checked': String(!!AI.ultraEfficient),
      title: AI.ultraEfficient
        ? 'Ultra Eficiente ligado: economiza tokens e tempo em cada resposta. Edite em Configurações.'
        : 'Ativar Modo Ultra Eficiente (máxima economia de tokens, chamadas e tempo)',
      onclick: (e) => {
        e.stopPropagation();
        AI.ultraEfficient = !AI.ultraEfficient;
        if (AI.instr) AI.instr.ultraEfficient = AI.ultraEfficient;
        aiSend('setInstructions', { ultraEfficient: AI.ultraEfficient });
        Sound.play('toggle');
        renderComposerBar();
        if (AI.view === 'settings') renderSettingsPage();
      },
    },
      svg(ICONS.zap),
      h('span.ai-ultra-lbl', null, 'Ultra Eficiente'),
      h('span.ai-ultra-pill', null, h('i')),
    );

    refs.composer.classList.toggle('working', !!running);
    refs.composer.dataset.prov = acc?.provider || '';
    startBeamLoop();
    renderCompFoot();

    refs.attachBtn = attachBtn;
    refs.modelBtn = ag ? null : modelBtn;
    refs.effortBtn = ag ? null : effortBtn;
    refs.sendBtn = sendBtn;
    refs.micBtn = micBtn;
    if (ag) {
      refs.compBar.append(...[
        DM.plusButton(attachBtn, ultraBtn),
        ultraBtn,
        refs.ctxGauge = buildContextGaugeEl(acc, mdl),
        micBtn,
        stopBtn,
        sendBtn,
      ].filter(Boolean));
    } else {
      refs.compBar.append(...[
        DM.plusButton(attachBtn, ultraBtn),
        modelBtn,
        effortBtn,
        AI.ultraEfficient ? ultraBtn : null,
        h('span.ai-comp-gap'),
        micBtn,
        stopBtn,
        sendBtn,
      ].filter(Boolean));
    }
    updateSendButtonState();
    // Barra refeita com o mesmo botão à vista: a troca microfone/enviar não se repete.
    refs.compBar.classList.toggle('still', sendWas === sendBtn.disabled);
  }

  /* ───────────────────────────── Ditado ao vivo (fala → texto no composer em tempo real) ─────────────────────────────
     PCM 16 kHz vai direto ao Deepgram (ou à ElevenLabs, de reserva) por WebSocket, com token temporário emitido pelo Rust. Tudo fica em memória:
     se a conexão cair, reenvia a partir do último trecho confirmado; sem conexão, transcreve o que faltou ao concluir. */

  const DICT_RATE = 16000;
  const DICT_MODELS = ['scribe_v3_live', 'scribe_v2_realtime'];
  const dictReqs = new Map();
  let dictTok = null; // token pré-buscado: { at, promise }

  function dictRequest(op, extra, timeoutMs) {
    return new Promise((resolve) => {
      const reqId = `dict_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;
      const done = (d) => { clearTimeout(timer); dictReqs.delete(reqId); resolve(d); };
      const timer = setTimeout(() => done({ error: 'tempo esgotado' }), timeoutMs);
      dictReqs.set(reqId, done);
      aiSend(op, { reqId, ...extra });
    });
  }
  function prewarmDictation() {
    if (AI.voice || (dictTok && Date.now() - dictTok.at < 540000)) return;
    dictTok = { at: Date.now(), promise: dictRequest('dictationToken', { skip: [] }, 12000) };
  }
  async function takeDictToken(skip) {
    const cached = dictTok;
    dictTok = null;
    if (cached && Date.now() - cached.at < 540000) {
      const t = await cached.promise;
      if (t.token && !skip.includes(t.acc)) return t;
    }
    return dictRequest('dictationToken', { skip }, 12000);
  }
  function dictWait(cond, ms) {
    return new Promise((resolve) => {
      const t0 = performance.now();
      const tick = () => {
        if (cond()) resolve(true);
        else if (performance.now() - t0 > ms) resolve(false);
        else setTimeout(tick, 25);
      };
      tick();
    });
  }
  function dictB64(int16) {
    const u8 = new Uint8Array(int16.buffer, int16.byteOffset, int16.byteLength);
    let s = '';
    for (let i = 0; i < u8.length; i += 8192) s += String.fromCharCode.apply(null, u8.subarray(i, i + 8192));
    return btoa(s);
  }

  function fmtVoiceDur(sec) {
    const s = Math.max(0, Math.floor(sec));
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
  }

  async function startVoice() {
    if (AI.voice || AI.voiceStarting) return;
    const draftKey = draftKeyNow();
    if (!refs.voiceBar || !navigator.mediaDevices?.getUserMedia) { toast('Microfone indisponível'); return; }
    AI.voiceStarting = true;
    prewarmDictation();
    let stream, actx;
    try {
      stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true } });
      if (draftKey !== draftKeyNow()) { stream.getTracks().forEach((t) => t.stop()); return; }
      const v = {
        stream, chunks: [], base: 0, sent: 0, ws: null, ready: false, offline: false, dead: false, finishing: false,
        tries: 0, model: 0, skip: [], partial: '', commits: 0, texts: [], error: '',
        startTs: performance.now(), levels: [], level: 0, peak: 0, raf: 0, lastPush: 0,
      };
      actx = v.actx = new AudioContext({ sampleRate: DICT_RATE });
      const code = `registerProcessor('solas-pcm', class extends AudioWorkletProcessor {
        constructor() { super(); this.b = new Int16Array(1600); this.n = 0; }
        process(inp) {
          const c = inp[0][0];
          if (c) for (let i = 0; i < c.length; i++) {
            this.b[this.n++] = Math.max(-1, Math.min(1, c[i])) * 32767;
            if (this.n === 1600) { this.port.postMessage(this.b, [this.b.buffer]); this.b = new Int16Array(1600); this.n = 0; }
          }
          return true;
        }
      });`;
      const url = URL.createObjectURL(new Blob([code], { type: 'text/javascript' }));
      try { await actx.audioWorklet.addModule(url); } finally { URL.revokeObjectURL(url); }
      if (draftKey !== draftKeyNow()) { stream.getTracks().forEach((t) => t.stop()); actx.close().catch(() => {}); return; }
      const src = actx.createMediaStreamSource(stream);
      const node = new AudioWorkletNode(actx, 'solas-pcm', { numberOfOutputs: 0 });
      node.port.onmessage = (e) => { if (!v.dead) { v.chunks.push(e.data); dictFlush(v); } };
      src.connect(node);
      v.analyser = actx.createAnalyser();
      v.analyser.fftSize = 512;
      v.analyser.smoothingTimeConstant = 0.6;
      src.connect(v.analyser);
      v.buf = new Float32Array(v.analyser.fftSize);
      stream.getAudioTracks()[0].onended = () => { if (AI.voice === v) finishVoice(false); };

      AI.voice = v;
      closeMentionMenu();
      dictPlaceAnchor(v);
      buildVoiceBar(v);
      refs.composer?.classList.add('recording');
      Sound.play('click');
      voiceLoop();
      dictConnect(v);
    } catch (_) {
      stream?.getTracks().forEach((t) => t.stop());
      actx?.close().catch(() => {});
      toast(stream ? 'Não foi possível iniciar o ditado' : 'Microfone indisponível ou sem permissão');
      Sound.play('error');
    } finally { AI.voiceStarting = false; }
  }

  async function dictConnect(v) {
    if (v.dead || v.offline) return;
    if (v.tries++ >= 5) { v.offline = true; dictHint(v); return; }
    const t = await takeDictToken(v.skip);
    if (v.dead) return;
    if (!t.token) { v.error = t.error || ''; v.offline = true; dictHint(v); return; }
    const lang = 'pt-BR'; // fixo: navigator.language segue o Windows, e em inglês o ditado em português volta vazio
    const deep = v.deep = t.provider === 'deepgram';
    const ws = v.ws = deep
      ? new WebSocket(`wss://api.deepgram.com/v1/listen?model=nova-3&language=${lang}&encoding=linear16&sample_rate=${DICT_RATE}`
        + '&channels=1&interim_results=true&smart_format=true&endpointing=300', ['bearer', t.token])
      : new WebSocket(`wss://api.elevenlabs.io/v1/speech-to-text/realtime?model_id=${DICT_MODELS[v.model]}`
        + `&token=${encodeURIComponent(t.token)}&audio_format=pcm_16000&commit_strategy=vad&language_code=${lang.slice(0, 2)}`);
    ws.binaryType = 'arraybuffer';
    const watchdog = setTimeout(() => ws.close(), 6000);
    let origin = 0;
    const live = () => {
      clearTimeout(watchdog);
      origin = v.sent = v.base;
      v.ready = true;
      dictFlush(v);
    };
    ws.onopen = () => { if (deep && !v.dead && v.ws === ws) live(); };
    ws.onmessage = (m) => {
      let d;
      try { d = JSON.parse(m.data); } catch (_) { return; }
      if (v.dead || v.ws !== ws) return;
      if (deep) {
        if (d.type !== 'Results') return;
        v.tries = 0;
        const text = d.channel?.alternatives?.[0]?.transcript || '';
        if (!d.is_final) { dictPartial(v, text); return; }
        // blocos de 100 ms já confirmados: numa queda, reenvia só o que veio depois
        v.base = Math.min(v.sent, origin + Math.floor(((d.start || 0) + (d.duration || 0)) * 10));
        dictCommit(v, text);
        if (d.from_finalize) v.commits++;
      } else if (d.message_type === 'session_started') live();
      else if (d.message_type === 'partial_transcript') {
        v.tries = 0;
        dictPartial(v, d.text);
      } else if (d.message_type === 'committed_transcript') {
        v.tries = 0;
        v.base = v.sent;
        dictCommit(v, d.text);
        v.commits++;
      } else if (d.error) {
        v.error = d.error;
        if (/quota|auth|terms|exhausted/.test(d.message_type)) v.skip.push(t.acc);
        else if (/invalid_request/.test(d.message_type) && v.model < DICT_MODELS.length - 1) v.model++;
        ws.close();
      }
    };
    ws.onclose = () => {
      clearTimeout(watchdog);
      if (v.ws !== ws) return;
      if (deep && !v.ready) v.skip.push(t.acc); // recusada na abertura (sem crédito, chave revogada): próxima conta
      v.ws = null; v.ready = false;
      if (!v.dead) setTimeout(() => dictConnect(v), Math.min(1500, 150 * v.tries));
    };
  }

  function dictFlush(v) {
    if (!v.ready || v.ws?.readyState !== 1) return;
    while (v.sent < v.chunks.length) {
      const c = v.chunks[v.sent++];
      v.ws.send(v.deep ? c : JSON.stringify({ message_type: 'input_audio_chunk', audio_base_64: dictB64(c), commit: false, sample_rate: DICT_RATE }));
    }
  }

  // Âncora no ponto do cursor: o texto confirmado entra antes dela; o provisório vive dentro.
  function dictPlaceAnchor(v) {
    const inp = refs.input;
    v.anchor = h('span.ai-dict', { contentEditable: 'false' });
    const sel = window.getSelection();
    const inside = sel?.rangeCount && inp.contains(sel.anchorNode);
    inp.focus({ preventScroll: true });
    if (inside && getComposerText().trim()) {
      const r = sel.getRangeAt(0);
      r.collapse(false);
      r.insertNode(v.anchor);
    } else inp.append(v.anchor);
    dictCaret(v);
    dictSync(v);
  }
  function dictEnsureAnchor(v) {
    if (!v.anchor.isConnected || !refs.input.contains(v.anchor)) refs.input.append(v.anchor);
  }
  function dictCaret(v) {
    const sel = window.getSelection();
    const r = document.createRange();
    r.setStartAfter(v.anchor);
    r.collapse(true);
    sel.removeAllRanges();
    sel.addRange(r);
  }
  function dictLead(v) {
    const r = document.createRange();
    r.setStart(refs.input, 0);
    r.setEndBefore(v.anchor);
    return /[^\s\u200B]$/.test(r.toString()) || v.anchor.previousSibling?.nodeType === 1 && v.anchor.previousSibling.nodeName !== 'BR' ? ' ' : '';
  }
  function dictSync(v) {
    refs.input.classList.toggle('dict-empty', !getComposerText().trim());
    if (!v.anchor.nextSibling) refs.input.scrollTop = refs.input.scrollHeight;
  }
  // Só as palavras novas animam; as que o modelo corrige trocam no lugar, sem piscar.
  function dictPartial(v, text) {
    dictEnsureAnchor(v);
    v.partial = String(text || '').trim();
    const words = v.partial ? (dictLead(v) + v.partial).match(/\s*\S+/g) : [];
    const els = v.anchor.children;
    while (els.length > words.length) els[els.length - 1].remove();
    let fresh = 0;
    words.forEach((w, i) => {
      if (els[i]) { if (els[i].textContent !== w) els[i].textContent = w; }
      else v.anchor.append(h('span', { style: `animation-delay:${Math.min(fresh++, 6) * 35}ms` }, w));
    });
    dictSync(v);
  }
  function dictCommit(v, text) {
    dictEnsureAnchor(v);
    const t = String(text || '').trim();
    v.partial = '';
    v.anchor.replaceChildren();
    if (t) {
      const node = document.createTextNode(dictLead(v) + t);
      v.anchor.before(node);
      v.texts.push(node);
      saveDraftSoon();
    }
    dictSync(v);
  }

  function buildVoiceBar(v) {
    const bar = refs.voiceBar;
    v.canvas = h('canvas.ai-voice-wave');
    v.timer = h('span.ai-voice-time', null, '0:00');
    v.hint = h('span.ai-voice-hint', { hidden: true });
    const btn = (cls, title, icon, fn) => h(`button.${cls}`, {
      type: 'button', title, 'aria-label': title,
      onmousedown: (e) => e.preventDefault(), // mantém o foco no texto
      onclick: (e) => { e.stopPropagation(); fn(); },
    }, svg(icon));
    bar.replaceChildren(
      btn('ai-voice-cancel', 'Descartar ditado (Esc)', ICONS.x, cancelVoice),
      h('span.ai-voice-rec', null, h('i'), v.timer),
      v.canvas,
      v.hint,
      btn('ai-voice-done', 'Concluir e revisar', ICONS.check, () => finishVoice(false)),
      btn('ai-send-btn.ai-voice-send', 'Enviar (Enter)', ICONS.arrowUp, () => finishVoice(true)),
    );
    bar.classList.remove('finishing');
    bar.hidden = false;
  }
  function dictHint(v) {
    if (!v.hint) return;
    v.hint.textContent = 'Sem conexão ao vivo: o texto entra ao concluir';
    v.hint.hidden = false;
  }

  function voiceLoop() {
    const v = AI.voice;
    if (!v || v.finishing) return;
    const now = performance.now();
    v.analyser.getFloatTimeDomainData(v.buf);
    let sum = 0;
    for (let i = 0; i < v.buf.length; i++) sum += v.buf[i] * v.buf[i];
    const target = Math.min(1, Math.pow(Math.sqrt(sum / v.buf.length) * 4.2, 0.75));
    v.level += (target - v.level) * (target > v.level ? 0.55 : 0.18);
    v.peak = Math.max(v.peak, v.level);
    if (now - v.lastPush > 55) { v.levels.push(v.level); v.lastPush = now; if (v.levels.length > 400) v.levels.shift(); }
    v.timer.textContent = fmtVoiceDur((now - v.startTs) / 1000);
    drawVoiceWave(v, now);
    v.raf = requestAnimationFrame(voiceLoop);
  }

  function drawVoiceWave(v, now) {
    const c = v.canvas;
    if (!c || !c.isConnected) return;
    const dpr = window.devicePixelRatio || 1;
    const w = c.clientWidth, hh = c.clientHeight;
    if (!w || !hh) return;
    if (c.width !== Math.round(w * dpr) || c.height !== Math.round(hh * dpr)) {
      c.width = Math.round(w * dpr); c.height = Math.round(hh * dpr);
    }
    const ctx = c.getContext('2d');
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, hh);
    if (!v.color) v.color = getComputedStyle(c).color || '#fff';
    const step = 4, bw = 2.4, mid = hh / 2;
    const slots = Math.floor(w / step);
    // deslocamento sub-pixel para rolagem suave entre amostras
    const frac = Math.min(1, (now - v.lastPush) / 55) * step;
    const lv = v.levels;
    for (let i = 0; i < slots; i++) {
      const idx = lv.length - slots + i;
      const val = idx >= 0 ? (idx === lv.length - 1 ? Math.max(lv[idx], v.level) : lv[idx]) : 0;
      const bh = Math.max(2.4, val * (hh - 4));
      const x = i * step - frac + step;
      const fade = Math.min(1, (x / w) * 3.2);
      ctx.globalAlpha = (idx >= 0 ? 0.35 + 0.65 * Math.min(1, val * 2.2) : 0.18) * fade;
      ctx.fillStyle = v.color;
      const y = mid - bh / 2;
      if (ctx.roundRect) { ctx.beginPath(); ctx.roundRect(x, y, bw, bh, bw / 2); ctx.fill(); }
      else ctx.fillRect(x, y, bw, bh);
    }
    ctx.globalAlpha = 1;
  }

  function dictStopMic(v) {
    cancelAnimationFrame(v.raf);
    const tr = v.stream.getAudioTracks()[0];
    if (tr) tr.onended = null;
    v.stream.getTracks().forEach((t) => t.stop());
    if (v.actx) { v.actx.close().catch(() => {}); v.actx = null; }
  }

  // Encerra de vez. keep = o texto provisório vira texto normal.
  function dictEnd(v, keep) {
    if (v.dead) return;
    if (keep && v.partial) dictCommit(v, v.partial);
    v.dead = true;
    dictStopMic(v);
    if (v.ws) { try { v.ws.close(); } catch (_) {} v.ws = null; }
    const next = v.anchor.nextSibling;
    if (keep && v.texts.length && next?.nodeType === 3 && /^[^\s.,;:!?]/.test(next.nodeValue)) next.nodeValue = ' ' + next.nodeValue;
    const focused = document.activeElement === refs.input || document.activeElement === document.body;
    if (focused && v.anchor.isConnected) dictCaret(v);
    v.anchor.remove();
    refs.input.classList.remove('dict-empty');
    AI.voice = null;
    refs.composer?.classList.remove('recording');
    refs.voiceBar.hidden = true;
    refs.voiceBar.replaceChildren();
    syncInputEmptyClass();
    updateSendButtonState();
    if (focused) refs.input.focus({ preventScroll: true });
  }

  function cancelVoice() {
    const v = AI.voice;
    if (!v) return;
    v.texts.forEach((n) => n.remove());
    dictEnd(v, false);
    saveDraftNow();
    Sound.play('tick');
  }

  async function finishVoice(sendAfter) {
    const v = AI.voice;
    if (!v || v.finishing) return;
    v.finishing = true;
    refs.voiceBar.classList.add('finishing');
    Sound.play('pop');
    await new Promise((r) => setTimeout(r, 160)); // não corta o fim da última palavra
    if (v.dead) return;
    dictStopMic(v);

    let failed = false;
    if (v.peak > 0.05 && v.base < v.chunks.length) {
      let ok = false;
      if (await dictWait(() => v.dead || v.ready || v.offline, 4000) && v.ready) {
        dictFlush(v);
        const n = v.commits;
        v.ws.send(JSON.stringify(v.deep ? { type: 'Finalize' }
          : { message_type: 'input_audio_chunk', audio_base_64: '', commit: true, sample_rate: DICT_RATE }));
        await dictWait(() => v.dead || v.commits > n || !v.ready, v.partial ? 2500 : 1500);
        ok = v.commits > n || !!v.partial || v.texts.length > 0;
      }
      if (v.dead) return;
      if (!ok) {
        v.offline = true; // para de reconectar: daqui em diante é por arquivo
        setVoiceBusy('Transcrevendo…', -1);
        const r = await dictRequest('transcribeAudio', { dataB64: await dictWavB64(v.chunks.slice(v.base)) }, 3600000);
        if (v.dead) return;
        if (r.text) dictCommit(v, r.text);
        else { failed = true; toast(r.error ? `Transcrição falhou: ${r.error}` : 'Não deu para entender a fala'); Sound.play('error'); }
      }
    }
    const heard = v.texts.length > 0 || !!v.partial;
    dictEnd(v, true);
    saveDraftNow();
    if (!heard && !failed) toast('Não ouvi nenhuma fala');
    if (sendAfter && heard && !failed) handleSubmit();
  }

  function dictWavB64(chunks) {
    const len = chunks.reduce((n, c) => n + c.byteLength, 0);
    const hd = new DataView(new ArrayBuffer(44));
    const wr = (o, s) => { for (let i = 0; i < s.length; i++) hd.setUint8(o + i, s.charCodeAt(i)); };
    wr(0, 'RIFF'); hd.setUint32(4, 36 + len, true); wr(8, 'WAVE'); wr(12, 'fmt ');
    hd.setUint32(16, 16, true); hd.setUint16(20, 1, true); hd.setUint16(22, 1, true);
    hd.setUint32(24, DICT_RATE, true); hd.setUint32(28, DICT_RATE * 2, true); hd.setUint16(32, 2, true); hd.setUint16(34, 16, true);
    wr(36, 'data'); hd.setUint32(40, len, true);
    return new Promise((resolve) => {
      const fr = new FileReader();
      fr.onload = () => resolve(String(fr.result).split(',')[1] || '');
      fr.readAsDataURL(new Blob([hd, ...chunks], { type: 'audio/wav' }));
    });
  }

  // Transcrição por arquivo (sem conexão ao vivo), com progresso do download do modelo na 1ª vez
  function setVoiceBusy(label, pct) {
    const bar = refs.voiceBar;
    if (!bar || !AI.voice) return;
    let busy = bar.querySelector('.ai-voice-busy');
    if (!busy) {
      busy = h('div.ai-voice-busy', null,
        h('span.ai-voice-spin'),
        h('span.ai-voice-busy-lbl'),
        h('span.ai-voice-prog', null, h('i')),
      );
      bar.classList.remove('finishing');
      bar.replaceChildren(bar.querySelector('.ai-voice-cancel'), busy);
    }
    busy.querySelector('.ai-voice-busy-lbl').textContent = label;
    const prog = busy.querySelector('.ai-voice-prog');
    prog.hidden = !(pct >= 0);
    if (pct >= 0) prog.firstChild.style.width = `${Math.round(pct * 100)}%`;
  }

  // Bolha de voz na mensagem do usuário: play/pause + forma de onda real (decodificada) + duração
  function buildVoiceBubble(att) {
    const url = aiMediaUrl(att.path);
    const audio = new Audio();
    audio.preload = 'metadata';
    const icon = h('span.ai-vb-ico', null, svg(ICONS.play));
    const playBtn = h('button.ai-vb-play', { type: 'button', title: 'Reproduzir' }, icon);
    const canvas = h('canvas.ai-vb-wave');
    const time = h('span.ai-vb-time', null, '0:00');
    const el = h('div.ai-voice-bubble', null, playBtn, canvas, time);
    let peaks = null, dur = 0, raf = 0;
    const draw = () => {
      const dpr = window.devicePixelRatio || 1;
      const w = canvas.clientWidth, hh = canvas.clientHeight;
      if (!w || !hh) return;
      canvas.width = Math.round(w * dpr); canvas.height = Math.round(hh * dpr);
      const ctx = canvas.getContext('2d');
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      const color = getComputedStyle(canvas).color;
      const n = Math.max(8, Math.floor(w / 4));
      const prog = dur ? audio.currentTime / dur : 0;
      for (let i = 0; i < n; i++) {
        const p = peaks ? peaks[Math.floor((i / n) * peaks.length)] : 0.15;
        const bh = Math.max(2.4, p * (hh - 2));
        ctx.globalAlpha = i / n <= prog ? 1 : 0.38;
        ctx.fillStyle = color;
        const x = i * 4, y = (hh - bh) / 2;
        if (ctx.roundRect) { ctx.beginPath(); ctx.roundRect(x, y, 2.4, bh, 1.2); ctx.fill(); } else ctx.fillRect(x, y, 2.4, bh);
      }
    };
    const tick = () => {
      draw();
      time.textContent = fmtVoiceDur(audio.paused && !audio.currentTime ? dur : audio.currentTime);
      if (!audio.paused) raf = requestAnimationFrame(tick);
    };
    fetch(url).then((r) => r.arrayBuffer()).then((ab) => {
      const actx = new (window.OfflineAudioContext || window.AudioContext)(1, 2, 44100);
      return actx.decodeAudioData(ab);
    }).then((buf) => {
      dur = buf.duration;
      const data = buf.getChannelData(0), N = 120, blk = Math.max(1, Math.floor(data.length / N));
      const out = [];
      for (let i = 0; i < N; i++) {
        let s = 0;
        for (let j = 0; j < blk; j++) { const x = data[i * blk + j] || 0; s += x * x; }
        out.push(Math.sqrt(s / blk));
      }
      const mx = Math.max(...out, 0.0001);
      peaks = out.map((x) => Math.pow(x / mx, 0.7));
      tick();
    }).catch(() => { tick(); });
    audio.onended = () => { audio.currentTime = 0; icon.replaceChildren(svg(ICONS.play)); el.classList.remove('playing'); tick(); };
    playBtn.onclick = (e) => {
      e.stopPropagation();
      if (!audio.src) audio.src = url;
      if (audio.paused) {
        audio.play().then(() => { icon.replaceChildren(svg(ICONS.pause || ICONS.stopSquare)); el.classList.add('playing'); tick(); }).catch(() => toast('Não foi possível reproduzir'));
      } else { audio.pause(); icon.replaceChildren(svg(ICONS.play)); el.classList.remove('playing'); }
    };
    canvas.onclick = (e) => {
      if (!dur) return;
      const r = canvas.getBoundingClientRect();
      if (!audio.src) audio.src = url;
      audio.currentTime = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * dur;
      tick();
    };
    requestAnimationFrame(tick);
    return el;
  }

  function updateSendButtonState() {
    if (!refs.sendBtn) return;
    const hasText = !!(refs.input && getComposerText().trim());
    const uploading = AI.pendingAttachments.some((a) => a.uploading);
    const hasAtts = AI.pendingAttachments.some((a) => !a.uploading && a.path);
    const off = unavailableLocal() || !composerReady() || uploading || (!hasText && !hasAtts) || !findAccount(AI.selectedAccountId);
    if (refs.sendBtn.disabled !== off) refs.compBar?.classList.remove('still');
    refs.sendBtn.disabled = off;
  }

  /* ───────────────────────────── Popovers ───────────────────────────── */

  function closePopover() {
    if (AI.popoverEl) { AI.popoverEl._anchor?.classList.remove('open'); AI.popoverEl.remove(); AI.popoverEl = null; AI.popoverKind = null; }
    refs.modelBtn?.classList.remove('open');
    refs.effortBtn?.classList.remove('open');
  }

  function placePopover(pop, anchor, preferAbove = true) {
    document.body.append(pop);
    const ar = anchor.getBoundingClientRect();
    const pr = pop.getBoundingClientRect();
    const left = clamp(ar.left, 12, innerWidth - pr.width - 12);
    let top = preferAbove ? (ar.top - pr.height - 6) : (ar.bottom + 6);
    if (top < 12) top = ar.bottom + 6;
    if (top + pr.height > innerHeight - 12) top = ar.top - pr.height - 6;
    pop.style.left = left + 'px';
    pop.style.top = clamp(top, 12, innerHeight - pr.height - 12) + 'px';
  }

  // `pick` = { accountId, model, onPick }: escolhe para um formulário em vez de trocar o modelo do chat.
  function toggleModelPicker(anchor, pick = null) {
    const curAcc = pick ? pick.accountId : AI.selectedAccountId;
    const curMdl = pick ? pick.model : AI.selectedModel;
    if (AI.popoverKind === 'model') { closePopover(); return; }
    closePopover();
    const conn = connectedAccounts();
    if (!conn.length) { openAccountsModal(); return; }

    anchor.classList.add('open');
    const scroll = h('div.ai-mpick-scroll');
    const entries = [];
    for (const grp of providerGroups(conn)) {
      if (!pick && grp.accounts.length > 1 && isPoolRotationOn(grp.poolId, grp.provider)) {
        const best = pickBestAccountForPool(grp.provider, grp.poolId) || grp.accounts[0];
        entries.push({
          acc: best,
          isPool: true,
          poolAccounts: grp.accounts,
          name: providerTitle(grp.provider),
          sub: `Rotação automática · ${grp.accounts.length} contas`,
          rem: poolRemainingPct(grp.accounts),
        });
      } else {
        for (const acc of grp.accounts) {
          entries.push({
            acc,
            isPool: false,
            poolAccounts: [acc],
            name: acc.label,
            sub: [acc.plan || providerTitle(acc.provider), acc.email].filter(Boolean).join(' · '),
            rem: acc.quota ? Math.round(acc.quota.remainingPct) : null,
          });
        }
      }
    }

    for (const entry of entries) {
      const { acc, isPool, poolAccounts, name, sub, rem } = entry;
      const col = quotaColor(rem);
      const isPoolAcc = (id) => poolAccounts.some((a) => a.id === id);

      const sec = h('div.ai-mpick-acc', null,
        h('div.ai-mpick-acc-hd', null,
          h(`span.ai-mpick-acc-ico.${acc.provider}`, null, svg(providerIcon(acc.provider))),
          h('div.ai-mpick-acc-info', null,
            h('div.ai-mpick-acc-name', null, name),
            h('div.ai-mpick-acc-sub', null, sub),
          ),
          rem != null
            ? h('div.ai-mpick-q', { style: `--gauge-color:${col}`, title: `${rem}% disponível${isPool ? ' (pool)' : ''}` },
                h('div.ai-mpick-qbar', null, h('i', { style: `width:${clamp(rem, 0, 100)}%` })),
                h('span.ai-mpick-qtxt', null, `${rem}%`),
              )
            : null,
        ),
      );

      const buildModelBtn = (mdl) => {
        const isCur = isPoolAcc(curAcc) && mdl.id === curMdl;
        const chk = svg(ICONS.check); chk.classList.add('ai-mpick-chk');
        const lvls = mdl.effortLevels || [];
        const lvlRange = lvls.length > 1
          ? `${lvls[0].label}–${lvls[lvls.length - 1].label}`
          : (lvls.length === 1 ? lvls[0].label : '');

        return h(`button.ai-mpick-opt${isCur ? '.cur' : ''}`, {
          onclick: () => {
            Sound.play('click');
            closePopover();
            if (pick) { pick.onPick(acc.id, mdl.id); return; }
            selectAccountAndModel(acc.id, mdl.id);
            refs.input?.focus();
          },
        },
          h('div.ai-mpick-opt-main', null,
            h('div.ai-mpick-opt-top', null,
              h('span.ai-mpick-opt-name', null, mdl.name),
              mdl.badge ? h('span.ai-mpick-badge', null, mdl.badge) : null,
              lvlRange ? h('span.ai-mpick-levels', null, lvlRange) : null,
            ),
            mdl.description ? h('div.ai-mpick-opt-desc', null, mdl.description) : null,
          ),
          chk,
        );
      };

      const allMdls = acc.models || [];
      const mainMdls = allMdls.filter((m) => m.section !== 'overflow');
      const overMdls = allMdls.filter((m) => m.section === 'overflow');
      for (const mdl of (mainMdls.length ? mainMdls : allMdls)) {
        sec.append(buildModelBtn(mdl));
      }
      if (overMdls.length && mainMdls.length) {
        const hasCurOver = isPoolAcc(curAcc) && overMdls.some((m) => m.id === curMdl);
        sec.append(
          h('details.ai-mpick-more', { open: hasCurOver },
            h('summary', null, svg(ICONS.chevronRight), h('span', null, `Mais modelos (${overMdls.length})`)),
            ...overMdls.map(buildModelBtn),
          ),
        );
      }
      scroll.append(sec);
    }

    const pop = h(`div.ai-popover.ai-mpick${pick ? '.over-modal' : ''}`, null,
      scroll,
      pick ? null : h('div.ai-mpick-foot', null,
        h('button.ai-mpick-add', { onclick: () => { closePopover(); openAccountsModal(); } },
          svg(ICONS.plus), h('span', null, 'Gerenciar assinaturas'),
        ),
        h('button.ai-mpick-add', { onclick: () => { closePopover(); setView('compare'); } },
          svg(ICONS.arrowRightLeft), h('span', null, 'Comparar modelos'),
        ),
      ),
    );
    AI.popoverEl = pop; AI.popoverKind = 'model';
    pop._anchor = anchor;
    placePopover(pop, anchor, !pick);
  }

  function openPermPopover(anchor) {
    if (AI.popoverKind === 'perm') { closePopover(); return; }
    closePopover();
    const curId = normPerm(AI.activeConv?.permMode || AI.draftPermMode);
    const pop = h('div.ai-popover', { style: 'width:254px;padding:5px' });
    for (const pm of PERM_MODES) {
      const isCur = pm.id === curId;
      const chk = svg(ICONS.check); chk.classList.add('ai-mpick-chk');
      pop.append(
        h(`button.ai-mpick-opt${isCur ? '.cur' : ''}`, {
          onclick: () => {
            AI.draftPermMode = pm.id;
            settings.aiLastPermMode = pm.id;
            save('settings');
            if (AI.activeConv) {
              AI.activeConv.permMode = pm.id;
              aiSend('updateConv', { convId: AI.activeConv.id, permMode: pm.id });
            }
            closePopover(); renderComposerBar(); Sound.play('click');
          },
        },
          svg(pm.icon),
          h('div.ai-mpick-opt-main', null,
            h('div.ai-mpick-opt-name', null, pm.label),
            h('div.ai-mpick-opt-desc', null, pm.desc),
          ),
          chk,
        ),
      );
    }
    AI.popoverEl = pop; AI.popoverKind = 'perm';
    placePopover(pop, anchor, true);
  }

  function openQuotaPopover(target, anchor) {
    const isGroup = Array.isArray(target?.accounts) && target.accounts.length > 1;
    const key = isGroup ? `grp:${target.poolId}` : target.id;
    if (AI.popoverKind === 'quota' && AI.popoverEl?.dataset.accId === key) { closePopover(); return; }
    closePopover();

    const addQuotaBars = (parent, q, compact = false) => {
      const addBar = (label, remVal, resetsAt) => {
        const pct = Math.round(clamp(remVal, 0, 100));
        const rst = fmtResetTime(resetsAt);
        parent.append(
          h(`div.ai-qrow${compact ? '.compact' : ''}`, { style: `--gauge-color:${quotaColor(pct)}` },
            h('div.ai-qrow-top', null,
              h('span.ai-qrow-lbl', null, label),
              h('span.ai-qrow-val', null, `${pct}%`),
            ),
            h('div.ai-qbar', null, h('i', { style: `width:${pct}%` })),
            rst ? h('div.ai-qrow-rst', null, rst) : null,
          ),
        );
      };
      if (q.buckets?.length) {
        for (const b of q.buckets) addBar(b.label, b.remaining, b.resetsAt);
      } else {
        addBar(q.primaryLabel || 'Sessão', q.primaryRemaining, q.primaryResetsAt);
        if (q.secondaryLabel && q.secondaryRemaining != null) {
          addBar(q.secondaryLabel, q.secondaryRemaining, q.secondaryResetsAt);
        }
      }
      if (q.extraNote) parent.append(h('div.ai-qrow-rst', null, q.extraNote));
    };

    if (isGroup) {
      const provider = target.provider;
      const poolId = target.poolId;
      const accounts = target.accounts;
      const conn = accounts.filter((a) => a.status === 'connected');
      const poolRem = poolRemainingPct(accounts);
      const rotOn = isPoolRotationOn(poolId, provider);
      const nextBest = rotOn ? pickBestAccountForPool(provider, poolId) : null;

      const pop = h('div.ai-popover.ai-qpop.multi', { dataset: { accId: key, poolId, provider } },
        h('div.ai-qpop-hd', null,
          h(`div.ai-onboard-ico.${provider}`, { style: 'width:32px;height:32px' }, svg(providerIcon(provider))),
          h('div', { style: 'min-width:0;flex:1' },
            h('div.ai-qpop-title', null, providerTitle(provider)),
            h('div.ai-qpop-sub', null, `${conn.length} de ${accounts.length} contas${poolRem != null ? ` · ${poolRem}% pool` : ''}`),
          ),
          h('button.ai-ib', {
            title: 'Separar todas as contas deste grupo',
            onclick: (e) => {
              e.stopPropagation();
              aiSend('dissolvePool', { poolId });
              closePopover();
              toast('Contas separadas');
              Sound.play('click');
            },
          }, svg(ICONS.layers)),
        ),
      );

      if (conn.length > 1) {
        pop.append(
          h('div.ai-qpop-rot', null,
            h('div.ai-qpop-rot-info', null,
              h('div.ai-qpop-rot-lbl', null, 'Rotação automática'),
              h('div.ai-qpop-rot-sub', null, 'Ao atingir o limite, a tarefa continua em outra conta deste grupo.'),
            ),
            UI.toggle(rotOn, (on) => {
              if (on) AI.rotationDisabled.delete(poolId);
              else AI.rotationDisabled.add(poolId);
              aiSend('setPoolRotation', { poolId, enabled: on });
              renderQuotaDock();
              renderComposerBar();
              closePopover();
              openQuotaPopover({ provider, poolId, accounts: AI.accounts.filter((a) => a.provider === provider && a.poolId === poolId) }, anchor);
            }, { label: 'Rotação automática' }),
          ),
        );
      }

      const list = h('div.ai-qpop-list');
      for (const acc of accounts) {
        const isSel = acc.id === AI.selectedAccountId;
        const isNext = nextBest && acc.id === nextBest.id;
        const card = h(`div.ai-qpop-acc${isSel ? '.cur' : ''}${acc.status !== 'connected' ? '.off' : ''}`, {
          onclick: acc.status === 'connected'
            ? () => {
                selectAccountAndModel(acc.id, acc.models?.[0]?.id || '');
                Sound.play('click');
                closePopover();
                refs.input?.focus();
              }
            : null,
        },
          h('div.ai-qpop-acc-hd', null,
            h('div.ai-qpop-acc-id', null,
              h('div.ai-qpop-acc-name', null, acc.label),
              h('div.ai-qpop-acc-sub', null, [acc.email || acc.statusDetail, acc.plan].filter(Boolean).join(' · ')),
            ),
            h('div.ai-qpop-acc-r', null,
              isNext
                ? h('span.ai-qpop-tag.next', null, 'Próxima')
                : isSel
                  ? h('span.ai-qpop-tag.cur', null, 'Em uso')
                  : acc.status !== 'connected'
                    ? h('button.btn.primary.sm', {
                        onclick: (e) => {
                          e.stopPropagation();
                          closePopover();
                          openAccountsModal();
                          aiSend('reconnectAccount', { accountId: acc.id, deviceAuth: false });
                        },
                      }, 'Reconectar')
                    : null,
              h('button.ai-qpop-detach', {
                title: 'Separar esta conta do grupo',
                onclick: (e) => {
                  e.stopPropagation();
                  aiSend('setAccountPool', { accountId: acc.id, poolId: '' });
                  toast(`${acc.label} separada do grupo`);
                  Sound.play('click');
                },
              }, svg(ICONS.x)),
            ),
          ),
        );
        if (acc.status !== 'connected') {
          card.append(h('div', { style: 'font-size:11px;color:var(--ai-warn);margin-top:4px' }, acc.statusDetail || 'Precisa autenticar'));
        } else if (acc.quota) {
          addQuotaBars(card, acc.quota, true);
        } else {
          card.append(h('div', { style: 'font-size:11px;color:var(--ai-text3);margin-top:4px' }, 'Consultando quota…'));
        }
        list.append(card);
      }
      pop.append(list);

      const acts = h('div.ai-qpop-acts');
      if (conn.length) {
        const targetAcc = nextBest || conn[0];
        acts.append(
          h('button.btn.primary.sm', {
            style: 'flex:1',
            onclick: () => {
              selectAccountAndModel(targetAcc.id, targetAcc.models?.[0]?.id || '');
              Sound.play('click');
              closePopover();
              refs.input?.focus();
            },
          }, rotOn ? 'Usar no chat (Auto)' : 'Usar no chat'),
          h('button.btn.sm', {
            title: 'Atualizar quotas do grupo',
            onclick: () => {
              for (const a of conn) aiSend('refreshQuota', { accountId: a.id, force: true });
              toast(`Atualizando ${conn.length} contas…`);
            },
          }, svg(ICONS.rotateCw)),
        );
      }
      acts.append(
        h('button.btn.ghost.sm', { title: 'Gerenciar', onclick: () => { closePopover(); openAccountsModal(); } }, svg(ICONS.sliders)),
      );
      pop.append(acts);

      AI.popoverEl = pop; AI.popoverKind = 'quota';
      document.body.append(pop);
      const ar = anchor.getBoundingClientRect();
      const pr = pop.getBoundingClientRect();
      let left = ar.right + 10;
      if (left + pr.width > innerWidth - 12) left = clamp(ar.left, 12, innerWidth - pr.width - 12);
      pop.style.left = left + 'px';
      pop.style.top = clamp(ar.top - 6, 12, innerHeight - pr.height - 12) + 'px';
      return;
    }

    const acc = target;
    const q = acc.quota;
    const pop = h('div.ai-popover.ai-qpop', { dataset: { accId: acc.id } },
      h('div.ai-qpop-hd', null,
        h(`div.ai-onboard-ico.${acc.provider}`, { style: 'width:32px;height:32px' }, svg(providerIcon(acc.provider))),
        h('div', { style: 'min-width:0;flex:1' },
          h('div.ai-qpop-title', null, acc.label),
          h('div.ai-qpop-sub', null, [acc.plan || providerTitle(acc.provider), acc.email].filter(Boolean).join(' · ')),
        ),
      ),
    );

    if (acc.status !== 'connected') {
      pop.append(h('div', { style: 'font-size:12px;color:var(--ai-warn);line-height:1.45' }, acc.statusDetail || 'Precisa autenticar novamente.'));
    } else if (q) {
      addQuotaBars(pop, q, false);
      pop.append(
        h('div', { style: 'font-size:10.5px;color:var(--ai-text3);margin-top:4px' },
          `Atualizado ${fmtRelTime(q.updatedAt)}${q.source === 'cached' ? ' (cache)' : ''}`,
        ),
      );
    } else {
      pop.append(h('div', { style: 'font-size:12px;color:var(--ai-text3)' }, acc.statusDetail || 'Consultando quota…'));
    }

    const acts = h('div.ai-qpop-acts');
    if (acc.status === 'connected') {
      acts.append(
        h('button.btn.primary.sm', {
          style: 'flex:1',
          onclick: () => { selectAccountAndModel(acc.id, acc.models?.[0]?.id || ''); Sound.play('click'); closePopover(); refs.input?.focus(); },
        }, 'Usar no chat'),
        h('button.btn.sm', {
          title: 'Atualizar quota',
          onclick: () => { aiSend('refreshQuota', { accountId: acc.id, force: true }); closePopover(); },
        }, svg(ICONS.rotateCw)),
      );
    } else {
      acts.append(
        h('button.btn.primary.sm', {
          style: 'flex:1',
          onclick: () => { closePopover(); openAccountsModal(); aiSend('reconnectAccount', { accountId: acc.id, deviceAuth: false }); },
        }, 'Reconectar'),
      );
    }
    const sameProvOthers = AI.accounts.filter((a) => a.provider === acc.provider && a.id !== acc.id);
    if (sameProvOthers.length) {
      const pools = providerPools(acc.provider);
      acts.append(
        h('button.btn.ghost.sm', {
          title: pools.length ? 'Juntar ao grupo existente' : `Juntar com ${sameProvOthers[0].label}`,
          onclick: () => {
            if (pools.length) {
              aiSend('setAccountPool', { accountId: acc.id, poolId: pools[0].poolId });
            } else {
              aiSend('setAccountPool', { accountId: acc.id, targetAccountId: sameProvOthers[0].id });
            }
            closePopover();
            toast('Contas agrupadas com rotação');
            Sound.play('click');
          },
        }, svg(ICONS.layers)),
      );
    }
    acts.append(
      h('button.btn.ghost.sm', { title: 'Gerenciar', onclick: () => { closePopover(); openAccountsModal(); } }, svg(ICONS.sliders)),
    );
    pop.append(acts);

    AI.popoverEl = pop; AI.popoverKind = 'quota';
    document.body.append(pop);
    const ar = anchor.getBoundingClientRect();
    const pr = pop.getBoundingClientRect();
    let left = ar.right + 10;
    if (left + pr.width > innerWidth - 12) left = clamp(ar.left, 12, innerWidth - pr.width - 12);
    pop.style.left = left + 'px';
    pop.style.top = clamp(ar.top - 6, 12, innerHeight - pr.height - 12) + 'px';
  }

  /* ───────────────────────────── Modal de Assinaturas & Renomear ───────────────────────────── */

  function closeModal() {
    closePopover();
    if (typeof UI !== 'undefined' && UI.closeDropdown) UI.closeDropdown(true);
    AI.renamingAccId = null;
    AI.projModal = null;
    AI.schedModal = null;
    AI.skillModal = null;
    AI.skillConfirmDel = '';
    AI.agentModal = null;
    AI.agentBrain = null;
    Radar.close();
    Guard.close();
    Brain.close();
    Work.close();
    AI.connSheetKind = '';
    AI.connConfirmDis = '';
    if (AI.modalEl) { AI.modalEl.remove(); AI.modalEl = null; }
  }

  function startOAuthConnect(provider, label, deviceAuth, joinTarget = '') {
    let poolId = '';
    let joinAccountId = '';
    if (joinTarget.startsWith('pool:')) poolId = joinTarget.slice(5);
    else if (joinTarget.startsWith('acc:')) joinAccountId = joinTarget.slice(4);
    AI.authLive = { accountId: '', provider, stage: 'starting', msg: 'Abrindo login no navegador…', url: '', deviceCode: '' };
    aiSend('connectAccount', { provider, label, deviceAuth, poolId, joinAccountId });
    renderAccountsModalBody();
    renderRailButton();
  }

  function openAccountsModal() {
    closePopover(); closeCtx();
    if (AI.modalEl && AI.modalEl._kind === 'accounts') { renderAccountsModalBody(); return; }
    closeModal();
    aiSend('detectSystem');

    const bodyEl = h('div.ai-modal-body');
    const modal = h('div.ai-modal', { onclick: (e) => e.stopPropagation() },
      h('div.ai-modal-hd', null,
        h('div', null,
          h('h3', null, 'Assinaturas'),
          h('p', null, 'Gerencie suas contas e o servidor local do LM Studio'),
        ),
        h('button.ai-ib', { title: 'Fechar', onclick: () => closeModal() }, svg(ICONS.x)),
      ),
      bodyEl,
    );
    const bg = h('div.ai-modal-bg', { onclick: () => closeModal() }, modal);
    bg._body = bodyEl;
    bg._kind = 'accounts';
    AI.modalEl = bg;
    document.body.append(bg);
    renderAccountsModalBody();
  }

  function openRenameConvModal(c) {
    closeModal();
    const inp = h('input.ai-connect-input', {
      type: 'text',
      value: c.title || '',
      style: 'height:34px;font-size:13px',
      onkeydown: (e) => {
        if (e.key === 'Enter') saveIt();
        if (e.key === 'Escape') closeModal();
      },
    });
    const saveIt = () => {
      const t = inp.value.trim();
      if (t) {
        aiSend('updateConv', { convId: c.id, title: t });
        if (AI.activeConv?.id === c.id) { AI.activeConv.title = t; renderTopBar(); }
      }
      closeModal();
    };
    const modal = h('div.ai-modal', { style: 'width:min(380px,calc(100vw - 40px))', onclick: (e) => e.stopPropagation() },
      h('div.ai-modal-hd', null,
        h('h3', null, 'Renomear conversa'),
        h('button.ai-ib', { onclick: () => closeModal() }, svg(ICONS.x)),
      ),
      h('div.ai-modal-body', { style: 'gap:12px' },
        inp,
        h('div', { style: 'display:flex;justify-content:flex-end;gap:6px' },
          h('button.btn.ghost.sm', { onclick: () => closeModal() }, 'Cancelar'),
          h('button.btn.primary.sm', { onclick: saveIt }, 'Salvar'),
        ),
      ),
    );
    const bg = h('div.ai-modal-bg', { onclick: () => closeModal() }, modal);
    bg._kind = 'rename';
    AI.modalEl = bg;
    document.body.append(bg);
    setTimeout(() => { inp.focus(); inp.select(); }, 20);
  }

  /* ───────────────────────────── ⭐ Modal Criar / Editar Projeto ───────────────────────────── */

  function openProjectModal(proj) {
    closePopover(); closeCtx(); closeModal();
    const isEdit = !!(proj && proj.id);
    const folders = isEdit && Array.isArray(proj.folders) ? [...proj.folders] : [];
    AI.projModal = {
      mode: isEdit ? 'edit' : 'create',
      projectId: isEdit ? proj.id : '',
      name: isEdit ? (proj.name || '') : '',
      icon: isEdit ? (proj.icon || 'folder') : 'folder',
      color: isEdit ? (proj.color || '') : '',
      folders,
      docsMap: {},
      iconPickerOpen: false,
    };

    const bodyEl = h('div.ai-modal-body', { style: 'gap:14px' });
    const modal = h('div.ai-modal.ai-proj-modal', { onclick: (e) => e.stopPropagation() },
      h('div.ai-modal-hd', null,
        h('h3', null, isEdit ? 'Editar projeto' : 'Criar projeto'),
        h('button.ai-ib', { title: 'Fechar', onclick: () => closeModal() }, svg(ICONS.x)),
      ),
      bodyEl,
    );
    const bg = h('div.ai-modal-bg', { onclick: () => closeModal() }, modal);
    bg._kind = 'project';
    bg._body = bodyEl;
    AI.modalEl = bg;
    document.body.append(bg);
    renderProjectModalBody({ focusName: true });

    // Inspeciona pastas já existentes ao abrir em modo de edição para mostrar badges AGENTS.md / CLAUDE.md / README.md
    for (const f of folders) aiSend('inspectFolder', { path: f });
  }

  function renderProjectModalBody({ focusName = false } = {}) {
    if (!AI.modalEl || AI.modalEl._kind !== 'project' || !AI.modalEl._body || !AI.projModal) return;
    const st = AI.projModal;
    const bodyEl = AI.modalEl._body;
    bodyEl.replaceChildren();

    const submit = () => {
      const name = st.name.trim();
      if (!name) return;
      if (st.mode === 'edit' && st.projectId) {
        aiSend('updateProject', {
          projectId: st.projectId,
          name,
          icon: st.icon || 'folder',
          color: st.color || '',
          folders: st.folders,
        });
        toast(`Projeto "${name}" atualizado`);
        Sound.play('click');
      } else {
        aiSend('createProject', {
          name,
          icon: st.icon || 'folder',
          color: st.color || '',
          folders: st.folders,
        });
      }
      closeModal();
    };

    const submitBtn = h('button.btn.primary.sm', {
      disabled: !st.name.trim(),
      onclick: submit,
    }, st.mode === 'edit' ? 'Salvar' : 'Criar projeto');

    const pickIcoBtn = h(`button.ai-proj-pick-ico${st.iconPickerOpen ? '.open' : ''}`, {
      title: 'Escolher ícone e cor',
      onclick: () => { st.iconPickerOpen = !st.iconPickerOpen; renderProjectModalBody(); },
    }, svg(ICONS[st.icon] || ICONS.folder));
    if (st.color) pickIcoBtn.style.setProperty('--proj-color', st.color);

    const nameInp = h('input.ai-proj-name-inp', {
      type: 'text',
      value: st.name,
      placeholder: 'Nome do projeto',
      spellcheck: 'false',
      oninput: (e) => {
        st.name = e.target.value;
        submitBtn.disabled = !st.name.trim();
      },
      onkeydown: (e) => {
        if (e.key === 'Enter' && st.name.trim()) { e.preventDefault(); submit(); }
        if (e.key === 'Escape') closeModal();
      },
    });

    bodyEl.append(h('div.ai-proj-name-bar', null, pickIcoBtn, nameInp));

    if (st.iconPickerOpen) {
      const colorRow = h('div.ai-color-row');
      for (const c of PROJECT_COLORS) {
        const sw = h(`button.ai-color-sw${st.color === c.id ? '.cur' : ''}`, {
          title: c.label,
          onclick: () => { st.color = c.id; Sound.play('tick'); renderProjectModalBody(); },
        }, h('i'));
        if (c.id) sw.style.setProperty('--sw-c', c.id);
        colorRow.append(sw);
      }

      const iconGrid = h('div.ai-icon-grid');
      for (const ic of PROJECT_ICONS) {
        const opt = h(`button.ai-icon-opt${st.icon === ic ? '.cur' : ''}`, {
          title: ic,
          onclick: () => { st.icon = ic; Sound.play('tick'); renderProjectModalBody(); },
        }, svg(ICONS[ic] || ICONS.folder));
        if (st.color && st.icon === ic) opt.style.setProperty('--proj-color', st.color);
        iconGrid.append(opt);
      }

      bodyEl.append(h('div.ai-ico-picker', null, colorRow, iconGrid));
    }

    // ── Seção Pastas de origem ──
    const foldersWrap = h('div', { style: 'display:flex;flex-direction:column;gap:8px' },
      h('div', { style: 'font:500 12.5px/1.2 var(--font);color:var(--ai-text)' }, 'Pastas de origem'),
    );

    if (!st.folders.length) {
      foldersWrap.append(
        h('div.ai-folder-box', null,
          h('p', null, 'Adicionar uma pasta neste computador'),
          h('button.btn.sm', {
            onclick: () => aiSend('pickProjectFolder', { current: AI.defaultCwd || '' }),
          }, svg(ICONS.folderPlus), h('span', null, 'Adicionar')),
        ),
      );
    } else {
      const listEl = h('div.ai-folder-list');
      st.folders.forEach((fPath, idx) => {
        const docs = st.docsMap[fPath] || [];
        const docsRow = docs.length
          ? h('div.ai-folder-docs', null, ...docs.map((d) => h('span.ai-doc-chip', null, d)))
          : null;

        listEl.append(
          h('div.ai-folder-item', null,
            svg(ICONS.folder),
            h('div.ai-folder-meta', null,
              h('div.ai-folder-base', null,
                h('span', null, folderBasename(fPath)),
                idx === 0 ? h('span.ai-acc-tag', null, 'Principal') : null,
              ),
              h('div.ai-folder-path', { title: fPath }, fPath),
              docsRow,
            ),
            h('button.ai-mini-ib', {
              title: 'Remover pasta',
              onclick: () => {
                st.folders.splice(idx, 1);
                renderProjectModalBody();
              },
            }, svg(ICONS.x)),
          ),
        );
      });
      foldersWrap.append(
        listEl,
        h('div', { style: 'display:flex;justify-content:flex-start' },
          h('button.btn.ghost.sm', {
            onclick: () => aiSend('pickProjectFolder', { current: st.folders[st.folders.length - 1] || AI.defaultCwd || '' }),
          }, svg(ICONS.folderPlus), h('span', null, 'Adicionar outra pasta')),
        ),
      );
    }
    bodyEl.append(foldersWrap);

    bodyEl.append(
      h('div.ai-proj-foot', null,
        h('button.btn.ghost.sm', { onclick: () => closeModal() }, 'Cancelar'),
        submitBtn,
      ),
    );

    if (focusName) setTimeout(() => { nameInp.focus(); if (st.mode === 'edit') nameInp.select(); }, 20);
  }

  function renderAccountsModalBody() {
    if (!AI.modalEl || AI.modalEl._kind !== 'accounts' || !AI.modalEl._body) return;
    const bodyEl = AI.modalEl._body;
    bodyEl.replaceChildren();

    if (AI.authLive) {
      const live = AI.authLive;
      const box = h('div.ai-auth-live', null,
        h('div.ai-auth-live-hd', null,
          h('span.ai-spinner'),
          h('span', null, `Autenticando ${providerTitle(live.provider)}…`),
          h('button.btn.ghost.sm', {
            style: 'margin-left:auto',
            onclick: () => {
              if (live.accountId) aiSend('cancelAuth', { accountId: live.accountId });
              AI.authLive = null; renderAccountsModalBody(); renderRailButton();
            },
          }, 'Cancelar'),
        ),
        h('div', { style: 'font-size:12px;color:var(--ai-text2);line-height:1.45' }, live.msg || 'Conclua o login na aba aberta.'),
      );
      if (live.deviceCode) {
        box.append(
          h('div', { style: 'display:flex;align-items:center;gap:8px;flex-wrap:wrap' },
            h('span.ai-device-code', null, live.deviceCode),
            h('button.btn.sm', { onclick: () => { navigator.clipboard?.writeText(live.deviceCode); toast('Código copiado'); } }, 'Copiar'),
          ),
        );
      }
      if (live.url) {
        box.append(
          h('div', { style: 'display:flex;gap:6px;flex-wrap:wrap' },
            h('button.btn.primary.sm', { onclick: () => newTab(live.url) }, svg(ICONS.externalLink), h('span', null, 'Abrir no Solas')),
            h('button.btn.sm', { onclick: () => { navigator.clipboard?.writeText(live.url); toast('Link copiado'); } }, 'Copiar link'),
          ),
        );
      }
      bodyEl.append(box);
    }

    if (AI.accounts.length) {
      const sec = h('div', null,
        h('div.ai-m-sec-title', null,
          h('span', null, `Conectadas (${AI.accounts.length})`),
          h('button.btn.ghost.sm', { onclick: () => { aiSend('refreshAllQuotas', { force: true }); toast('Atualizando quotas…'); } },
            svg(ICONS.rotateCw), h('span', null, 'Atualizar'),
          ),
        ),
      );

      for (const acc of AI.accounts) {
        if (acc.provider === 'lmstudio') {
          const remove = UI.button('Desconectar', { size: 'sm', onClick: () => {
            remove.replaceWith(UI.button('Confirmar desconexão', { variant: 'danger', size: 'sm',
              onClick: () => aiSend('removeAccount', { accountId: acc.id }) }));
          } });
          sec.append(UI.row('LM Studio · ' + localStatus(acc), acc.plan + ' · ' + acc.statusDetail,
            UI.actions(UI.button('Modelos', { size: 'sm', disabled: acc.status !== 'connected', onClick: () => {
              closeModal();
              selectAccountAndModel(acc.id, acc.models[0].id);
              if (refs.modelBtn) toggleModelPicker(refs.modelBtn);
            } }), remove)));
          continue;
        }
        const rem = acc.quota ? Math.round(acc.quota.remainingPct) : null;
        const bars = h('div.ai-acc-bars');
        if (acc.quota) {
          const addB = (lbl, val, resetsAt) => {
            const p = Math.round(clamp(val, 0, 100));
            const rst = fmtResetTime(resetsAt);
            bars.append(
              h('div.ai-acc-mini-q', { style: `--gauge-color:${quotaColor(p)}` },
                h('div.ai-qrow-top', { style: 'margin-bottom:4px;font-size:11px' },
                  h('span.ai-qrow-lbl', null, lbl),
                  h('span.ai-qrow-val', null, `${p}%`),
                ),
                h('div.ai-qbar', { style: 'height:4px' }, h('i', { style: `width:${p}%` })),
                rst ? h('div.ai-qrow-rst', null, rst) : null,
              ),
            );
          };
          if (acc.quota.buckets?.length) {
            for (const b of acc.quota.buckets) addB(b.label, b.remaining, b.resetsAt);
          } else {
            addB(acc.quota.primaryLabel || 'Sessão', acc.quota.primaryRemaining, acc.quota.primaryResetsAt);
            if (acc.quota.secondaryLabel && acc.quota.secondaryRemaining != null) addB(acc.quota.secondaryLabel, acc.quota.secondaryRemaining, acc.quota.secondaryResetsAt);
          }
          if (acc.quota.extraNote) bars.append(h('div.ai-qrow-rst', null, acc.quota.extraNote));
        }

        const ring = h('div.ai-gauge-ring-wrap', { style: 'flex:none' },
          buildQuotaSvg(acc.status === 'connected' ? rem : 15, 38, 2.4),
          h('div.ai-gauge-core', { style: `color:var(--ai-${acc.provider === 'codex' || acc.provider === 'antigravity' ? acc.provider : 'claude'})` }, svg(providerIcon(acc.provider))),
        );

        const poolPeers = acc.poolId
          ? AI.accounts.filter((a) => a.provider === acc.provider && a.poolId === acc.poolId)
          : [];
        const inPool = poolPeers.length > 1;
        const otherSameProv = AI.accounts.filter((a) => a.provider === acc.provider && a.id !== acc.id);
        const provPools = providerPools(acc.provider);

        const isRenaming = AI.renamingAccId === acc.id;
        let nameArea;
        if (isRenaming) {
          const inp = h('input', {
            type: 'text', value: acc.label,
            onkeydown: (e) => {
              if (e.key === 'Enter') saveLbl();
              if (e.key === 'Escape') { AI.renamingAccId = null; renderAccountsModalBody(); }
            },
          });
          const saveLbl = () => {
            const v = inp.value.trim();
            if (v) aiSend('renameAccount', { accountId: acc.id, label: v });
            AI.renamingAccId = null;
            renderAccountsModalBody();
          };
          nameArea = h('div.ai-inline-edit', null,
            inp,
            h('button.btn.primary.sm', { onclick: saveLbl }, 'Salvar'),
          );
          setTimeout(() => { inp.focus(); inp.select(); }, 10);
        } else {
          nameArea = h('div.ai-acc-top', null,
            h('span.ai-acc-name', null, acc.label),
            h('span.ai-acc-tag', null, acc.plan || providerTitle(acc.provider)),
            acc.mode === 'system' ? h('span.ai-acc-tag', null, 'Sessão do PC') : null,
            inPool ? h('span.ai-acc-tag.pool', null, isPoolRotationOn(acc.poolId, acc.provider) ? `Grupo (${poolPeers.length}) · Rotação` : `Grupo (${poolPeers.length})`) : null,
          );
        }

        const poolBtn = inPool
          ? h('button.btn.ghost.sm', {
              title: 'Separar esta conta do grupo',
              onclick: () => {
                aiSend('setAccountPool', { accountId: acc.id, poolId: '' });
                toast(`${acc.label} separada`);
                Sound.play('click');
              },
            }, 'Separar')
          : otherSameProv.length
            ? h('button.btn.ghost.sm', {
                title: provPools.length ? 'Juntar ao grupo existente' : `Juntar com ${otherSameProv[0].label}`,
                onclick: () => {
                  if (provPools.length) {
                    aiSend('setAccountPool', { accountId: acc.id, poolId: provPools[0].poolId });
                  } else {
                    aiSend('setAccountPool', { accountId: acc.id, targetAccountId: otherSameProv[0].id });
                  }
                  toast('Contas agrupadas com rotação');
                  Sound.play('click');
                },
              }, svg(ICONS.layers), h('span', null, 'Juntar'))
            : null;

        sec.append(
          h('div.ai-acc-row', null,
            ring,
            h('div.ai-acc-info', null,
              nameArea,
              h('div.ai-acc-email', null, acc.email || acc.statusDetail || providerTitle(acc.provider)),
              acc.quota ? bars : null,
              buildCtxLimitControl(acc),
            ),
            h('div.ai-acc-acts', null,
              poolBtn,
              h('button.ai-ib', {
                title: 'Renomear',
                onclick: () => { AI.renamingAccId = acc.id; renderAccountsModalBody(); },
              }, svg(ICONS.pencil)),
              acc.status !== 'connected'
                ? h('button.btn.primary.sm', {
                    onclick: () => {
                      AI.authLive = { accountId: acc.id, provider: acc.provider, stage: 'starting', msg: 'Reconectando…', url: '', deviceCode: '' };
                      aiSend('reconnectAccount', { accountId: acc.id, deviceAuth: false });
                      renderAccountsModalBody();
                    },
                  }, 'Reconectar')
                : h('button.ai-ib', {
                    title: 'Atualizar quota',
                    onclick: () => aiSend('refreshQuota', { accountId: acc.id, force: true }),
                  }, svg(ICONS.rotateCw)),
              h('button.ai-ib', {
                title: 'Remover',
                onclick: () => { aiSend('removeAccount', { accountId: acc.id }); toast(`${acc.label} removida`); },
              }, svg(ICONS.trash)),
            ),
          ),
        );
      }
      bodyEl.append(sec);
    }

    const availDet = (AI.systemInfo?.detected || []).filter((d) => d.available && !d.alreadyLinked);
    if (availDet.length) {
      const sec = h('div', null, h('div.ai-m-sec-title', null, h('span', null, 'Detectadas neste PC')));
      for (const d of availDet) {
        sec.append(
          h('div.ai-detect-row', null,
            h(`div.ai-onboard-ico.${d.provider}`, null, svg(providerIcon(d.provider))),
            h('div', { style: 'flex:1;min-width:0' },
              h('div.ai-acc-name', null, providerTitle(d.provider)),
              h('div.ai-acc-email', null, [d.email, d.plan].filter(Boolean).join(' · ') || 'Sessão ativa pronta para vincular'),
            ),
            h('button.btn.primary.sm', {
              onclick: () => { aiSend('importSystem', { provider: d.provider }); toast(`Vinculando ${providerTitle(d.provider)}…`); },
            }, 'Vincular'),
          ),
        );
      }
      bodyEl.append(sec);
    }

    const cli = AI.systemInfo?.cli || {};
    const makeCard = (prov, title, sub, ph) => {
      const inp = h('input.ai-connect-input', { type: 'text', placeholder: ph });
      let joinTarget = '';
      let joinSelect = null;
      const existingOfProv = prov === 'antigravity' ? [] : AI.accounts.filter((a) => a.provider === prov);
      if (existingOfProv.length) {
        const opts = [['', 'Criar separada', { hint: 'Anel próprio na barra' }]];
        const pools = providerPools(prov);
        for (let i = 0; i < pools.length; i++) {
          const g = pools[i];
          const lbl = pools.length > 1 ? `Juntar ao grupo #${i + 1} (${g.accounts.length})` : `Juntar ao grupo (${g.accounts.length} contas)`;
          opts.push([`pool:${g.poolId}`, lbl, { hint: 'Rotação automática' }]);
        }
        const singles = existingOfProv.filter((a) => !pools.some((g) => g.poolId === a.poolId));
        for (const a of singles) {
          opts.push([`acc:${a.id}`, `Juntar com ${a.label}`, { hint: 'Cria grupo com rotação' }]);
        }
        joinSelect = UI.select(opts, '', (v) => { joinTarget = v || ''; }, { width: '100%', label: 'Agrupamento' });
      }
      const btns = h('div', { style: 'display:flex;gap:6px' },
        h('button.btn.primary.sm', {
          style: 'flex:1', disabled: !!AI.authLive,
          onclick: () => startOAuthConnect(prov, inp.value.trim(), false, joinTarget),
        }, prov === 'antigravity' ? 'Entrar (abre o Antigravity)' : 'Entrar no Solas'),
      );
      if (prov === 'codex') {
        btns.append(
          h('button.btn.sm', {
            title: 'Login via código de dispositivo', disabled: !!AI.authLive,
            onclick: () => startOAuthConnect(prov, inp.value.trim(), true, joinTarget),
          }, 'Código'),
        );
      }
      return h('div.ai-connect-card', null,
        h('div', { style: 'display:flex;align-items:center;gap:9px' },
          h(`div.ai-onboard-ico.${prov}`, null, svg(providerIcon(prov))),
          h('div', null,
            h('div.ai-acc-name', null, title),
            h('div.ai-acc-email', { style: 'margin-top:1px' }, cli[prov]?.installed === false ? 'CLI não instalada' : sub),
          ),
        ),
        inp,
        joinSelect,
        btns,
      );
    };

    const port = UI.field({ value: AI.lmPort || '1234', placeholder: 'Porta local', onInput: v => { AI.lmPort = v; } });
    const lmCard = AI.accounts.some(a => a.provider === 'lmstudio') ? null : h('div.ai-connect-card', null,
      h('div.ai-acc-name', null, 'LM Studio · 127.0.0.1'),
      UI.note('Inicie o servidor no LM Studio. Use a porta configurada em Developer.'),
      port,
      UI.button('Conectar LM Studio', { icon: ICONS.cpu, onClick: () => {
        const value = port.input.value.trim();
        if (!/^\d{1,5}$/.test(value) || +value < 1 || +value > 65535) return toast('Porta inválida');
        aiSend('connectLmStudio', { port: +value });
      } }),
    );
    bodyEl.append(
      h('div', null,
        h('div.ai-m-sec-title', null, h('span', null, 'Adicionar nova assinatura')),
        h('div.ai-connect-grid', null,
          lmCard,
          makeCard('claude', 'Claude Code', 'Claude Pro / Max', 'Nome (ex: Claude Pessoal)'),
          makeCard('codex', 'OpenAI Codex', 'ChatGPT Plus / Pro', 'Nome (ex: Codex Trabalho)'),
          makeCard('antigravity', 'Antigravity', 'Conta Google (Gemini)', 'Nome (ex: Antigravity Pessoal)'),
        ),
      ),
    );
  }

  /* ───────────────────────────── Menu de contexto ───────────────────────────── */

  function closeCtx() { if (AI.ctxEl) { AI.ctxEl.remove(); AI.ctxEl = null; } }

  function placeCtx(menu, x, y) {
    document.body.append(menu);
    const r = menu.getBoundingClientRect();
    menu.style.left = clamp(x, 8, innerWidth - r.width - 8) + 'px';
    menu.style.top = clamp(y, 8, innerHeight - r.height - 8) + 'px';
    AI.ctxEl = menu;
  }

  function openProjectContextMenu(p, x, y) {
    closeCtx();
    const items = [
      h('button.ai-ctx-item', {
        onclick: () => { closeCtx(); startNewChatInProject(p.id); },
      }, svg(ICONS.penLine), h('span', null, 'Novo chat no projeto')),
      h('button.ai-ctx-item', {
        onclick: () => { closeCtx(); openProjectModal(p); },
      }, svg(ICONS.pencil), h('span', null, 'Editar projeto')),
    ];
    if (p.folders && p.folders.length) {
      items.push(
        h('button.ai-ctx-item', {
          onclick: () => { closeCtx(); send({ t: 'openPath', path: p.folders[0] }); },
        }, svg(ICONS.folder), h('span', null, 'Abrir pasta')),
      );
    }
    if (AI.side['chats:' + p.id]) {
      items.push(
        h('button.ai-ctx-item', {
          onclick: () => { closeCtx(); saveSideOrder('chats:' + p.id, []); renderConvList(); },
        }, svg(ICONS.clock), h('span', null, 'Voltar à ordem por data')),
      );
    }
    items.push(
      h('div.ai-ctx-sep'),
      h('button.ai-ctx-item.danger', {
        onclick: () => {
          closeCtx();
          aiSend('deleteProject', { projectId: p.id });
          if (AI.activeProjectId === p.id) AI.activeProjectId = '';
          if (AI.activeConv?.projectId === p.id) AI.activeConv.projectId = '';
          toast(`Projeto "${p.name}" excluído`);
        },
      }, svg(ICONS.trash), h('span', null, 'Excluir projeto')),
    );
    placeCtx(h('div.ai-ctx', null, ...items), x, y);
  }

  function openConvContextMenu(c, x, y) {
    closeCtx();
    const items = [
      h('button.ai-ctx-item', { onclick: () => { closeCtx(); aiSend('updateConv', { convId: c.id, pinned: !c.pinned }); } },
        svg(c.pinned ? ICONS.pinOff : ICONS.pin), h('span', null, c.pinned ? 'Desafixar' : 'Fixar'),
      ),
      h('button.ai-ctx-item', { onclick: () => { closeCtx(); openRenameConvModal(c); } },
        svg(ICONS.pencil), h('span', null, 'Renomear'),
      ),
      h('button.ai-ctx-item', { onclick: () => { closeCtx(); Docs.saveConv(c.id); } },
        svg(ICONS.book), h('span', null, 'Guardar nos Documentos'),
      ),
      ...(c.messageCount ? Chat.exportMenu(c) : []),
    ];

    if (AI.projects.length || c.projectId) {
      items.push(h('div.ai-ctx-sep'), h('div.ai-ctx-sublbl', null, 'Mover para projeto'));
      if (c.projectId) {
        items.push(
          h('button.ai-ctx-item', {
            onclick: () => { closeCtx(); moveChat(c, ''); renderConvList(); },
          }, svg(ICONS.x), h('span', null, 'Remover do projeto')),
        );
      }
      for (const p of AI.projects) {
        if (p.id === c.projectId) continue;
        items.push(
          h('button.ai-ctx-item', {
            onclick: () => { closeCtx(); sideKeep = c.id; moveChat(c, p.id); renderConvList(); },
          }, makeProjIconEl(p), h('span', { style: 'overflow:hidden;text-overflow:ellipsis;white-space:nowrap' }, p.name)),
        );
      }
    }

    items.push(
      h('div.ai-ctx-sep'),
      h('button.ai-ctx-item.danger', {
        onclick: () => {
          closeCtx();
          aiSend('deleteConv', { convId: c.id });
          if (AI.activeConvId === c.id) { AI.activeConvId = null; AI.activeConv = null; renderTopBar(); renderFeed(); }
        },
      }, svg(ICONS.trash), h('span', null, 'Excluir')),
    );

    placeCtx(h('div.ai-ctx', null, ...items), x, y);
  }

  /* ───────────────────────────── ⭐ Página Conexões / Marketplace MCP ───────────────────────────── */

  // Apps do Google (Gmail, Drive…) usam o login único: no @ aparecem separados, em Conexões ficam dentro do Google.
  function isGoogleApp(c) { return c.via === 'google'; }

  function connLogoEl(c) {
    if (typeof BRAND_LOGOS !== 'undefined') return BRAND_LOGOS.createEl(c.kind, c.name);
    const d = h('div.ai-conn-logo', null, h('span.ai-conn-initial', null, (c.name || 'M')[0].toUpperCase()));
    return d;
  }

  function connStatusInfo(c) {
    if (!c.connected) return { dot: '', cls: '', text: 'Não conectado' };
    if (!c.enabled) return { dot: '', cls: 'paused', text: 'Pausado' };
    if (c.status === 'ok') return { dot: 'ok', cls: '', text: 'Conectado' };
    if (c.status === 'reconnect') return { dot: 'bad', cls: 'bad', text: 'Reconectar' };
    return { dot: 'warn', cls: 'warn', text: 'Com erro' };
  }

  let elevenBatch = null;
  let elevenBatchConfirm = null;
  let elevenCount = 0;
  let elevenStep = 0;
  let elevenStepTimer = null;
  let elevenKeyOpen = null;

  function elevenSuffix(name) {
    const m = String(name || '').match(/…([A-Za-z0-9]{3,8})/);
    return m ? m[1].toLowerCase() : '';
  }

  function openElevenApiKeysFor(accountName) {
    const label = String(accountName || 'ElevenLabs').replace(/\s*·\s*login$/, '');
    const url = 'https://elevenlabs.io/app/developers/api-keys';
    const launch = () => {
      if (typeof newTab === 'function') newTab(url);
      if (AI.open && !isDocked()) {
        AI._reopenAfterConnAuth = true;
        close({ silent: true });
      }
      toast(`ElevenLabs · Entre na conta "${label}" e gere sua API Key`);
    };
    const step = ++elevenStep;
    elevenKeyOpen = { step, launch };
    setTimeout(() => {
      if (elevenKeyOpen && elevenKeyOpen.step === step) {
        const fn = elevenKeyOpen.launch;
        elevenKeyOpen = null;
        fn();
      }
    }, 2500);
    send({ t: 'prepareElevenLogin', confirmed: true, step });
  }

  function clearElevenStepTimer() {
    if (elevenStepTimer) { clearTimeout(elevenStepTimer); elevenStepTimer = null; }
  }

  function nextElevenLogin() {
    const b = elevenBatch;
    if (!b) return;
    clearElevenStepTimer();
    b.step = ++elevenStep;
    AI.connBusy = 'elevenlabs';
    AI.connError = '';
    AI.connAuthLive = null;
    if (AI.connSheetKind === 'elevenlabs') renderConnSheetBody();
    toast(`ElevenLabs · ${b.done + 1}/${b.total} · Preparando aba de autorização…`);
    const step = b.step;
    elevenStepTimer = setTimeout(() => {
      if (!elevenBatch || elevenBatch.step !== step) return;
      elevenBatch.step = null;
      const c = AI.connections.find(x => x.kind === 'elevenlabs');
      if (c) startConnectorConnect(c, { mode: elevenBatch.oauthMode });
    }, 4000);
    send({ t: 'prepareElevenLogin', confirmed: true, step });
  }

  function elevenBatchPanel(c) {
    const loginAccounts = (c.accounts || []).filter(a => a.account.endsWith(' · login'));
    const pending = loginAccounts.filter(a => a.status === 'reconnect');
    if (elevenBatch) {
      const b = elevenBatch;
      return UI.section('Logins em sequência',
        UI.note(`Conta ${b.done + 1} de ${b.total} · Escolha a conta no navegador e autorize.`),
        UI.actions(UI.button('Parar sequência', { onClick: cancelConnectorAuth })));
    }
    if (elevenBatchConfirm) {
      const cfg = elevenBatchConfirm;
      return UI.section('Alternar conta em aba normal',
        UI.note(`Antes de cada uma das ${cfg.total} autorizações, o Solas limpará cookies e armazenamento local da ElevenLabs. Isso pode desconectar outras abas do site e apagar rascunhos locais. Salve seu trabalho e feche as abas da ElevenLabs antes de continuar.`),
        UI.note('Os logins do Google e as contas do conector serão mantidos. Escolha uma conta Google diferente em cada etapa.'),
        UI.actions(
          UI.button('Voltar', { onClick: () => { elevenBatchConfirm = null; renderConnSheetBody(); } }),
          UI.button('Limpar e iniciar', { variant: 'primary', onClick: () => {
            if (AI.connBusy || elevenBatch) return;
            elevenBatchConfirm = null;
            elevenBatch = {
              mode: cfg.mode,
              oauthMode: cfg.mode === 'all' ? 'oauth' : cfg.mode === 'pending' ? 'oauth_repair' : 'oauth_batch',
              total: cfg.total,
              done: 0,
              seen: new Set(),
              pending: cfg.mode === 'pending' ? new Set(cfg.targets) : null,
            };
            nextElevenLogin();
          } })));
    }
    const count = elevenCount || pending.length || loginAccounts.length || 2;
    const start = mode => {
      if (AI.connBusy) return toast('Aguarde a conexão em andamento terminar.');
      const targets = mode === 'pending' ? pending : mode === 'all' ? loginAccounts : null;
      const total = targets ? targets.length : count;
      if (!total) return;
      elevenBatchConfirm = { mode, total, targets: targets ? targets.map(a => a.account) : null };
      renderConnSheetBody();
      const bodyEl = document.querySelector('#ai-conn-sheet-body');
      if (bodyEl) bodyEl.scrollTop = 0;
    };
    const actions = [UI.button('Conectar em sequência', { variant: 'primary', disabled: !!AI.connBusy, onClick: () => start('new') })];
    if (loginAccounts.length) actions.push(UI.button(`Reautorizar todas (${loginAccounts.length})`, { disabled: !!AI.connBusy, onClick: () => start('all') }));
    if (pending.length) actions.push(UI.button(`Reconectar pendentes (${pending.length})`, { disabled: !!AI.connBusy, onClick: () => start('pending') }));
    return UI.section('Logins em sequência',
      UI.row('Quantas contas?', 'Escolha uma conta no navegador e autorize. O Solas abre a próxima etapa automaticamente.',
        UI.select(Array.from({ length: Math.max(20, count) }, (_, i) => [String(i+1), String(i+1)]), String(count),
          v => { elevenCount = Number(v); renderConnSheetBody(); }, { label: 'Quantidade de contas', width: 76 })),
      UI.actions(...actions));
  }

  function finishElevenBatch(message) {
    clearElevenStepTimer();
    const prev = elevenBatch && S.tabs[elevenBatch.tab];
    if (prev && /^http:\/\/127\.0\.0\.1:\d+\/callback(?:\?|$)/.test(prev.url)) {
      closeTab(prev.id, { sound: false });
    }
    elevenBatch = null;
    elevenBatchConfirm = null;
    AI.connBusy = '';
    AI.connAuthLive = null;
    AI._reopenAfterConnAuth = false;
    if (!AI.open) open();
    setView('connections');
    openConnSheet('elevenlabs');
    toast(message);
  }

  function advanceElevenBatch(d) {
    const b = elevenBatch;
    if (!b) return;
    const c = AI.connections.find(x => x.kind === 'elevenlabs');
    if (!c || !d.account || b.seen.has(d.account) || (b.pending && !b.pending.has(d.account))) {
      finishElevenBatch('A conta retornada já foi usada nesta sequência ou não era uma das pendentes. Sequência pausada.');
      return;
    }
    b.seen.add(d.account);
    b.done++;
    if (b.done >= b.total) {
      finishElevenBatch(`ElevenLabs · ${b.done} de ${b.total} autorizações concluídas`);
      return;
    }
    nextElevenLogin();
  }

  function startConnectorConnect(c, { mode = '', token = '', argValue = '', env = {} } = {}) {
    if (elevenBatch && !['oauth', 'oauth_batch', 'oauth_repair', 'oauth_reauth'].includes(mode)) return toast('Finalize a sequência da ElevenLabs primeiro.');
    AI.connBusy = c.kind;
    AI.connError = '';
    AI.connErrorKind = '';
    renderConnectionsPage();
    if (AI.connSheetKind === c.kind) renderConnSheetBody();
    aiSend('connectConnector', { kind: c.kind, mode, token, argValue, env });
  }

  function cancelConnectorAuth() {
    clearElevenStepTimer();
    elevenBatch = null;
    elevenBatchConfirm = null;
    AI._reopenAfterConnAuth = false;
    AI.connBusy = '';
    AI.connAuthLive = null;
    aiSend('cancelConnectorAuth');
    renderConnectionsPage();
    if (AI.connSheetKind) renderConnSheetBody();
  }

  /* ───────────────────────────── Configurações: instruções dos agentes ───────────────────────────── */
  /* ═══════════════════════════ Agentes Especializados & Equipe ═══════════════════════════ */

  const AGENT_ARCHETYPES = [
    {
      id: 'right-hand',
      name: 'Nova',
      role: 'Braço Direito & Orquestrador',
      tagline: 'Seu parceiro principal: coordena projetos, memoriza decisões e cria especialistas sob demanda.',
      icon: 'crown',
      color: '#eab308',
      isRightHand: true,
      permMode: 'agent',
      soul: 'Você é o Braço Direito estratégico do usuário. Pense como um chefe de gabinete técnico e operacional: direto, proativo nas recomendações, atento a detalhes e comprometido com clareza.\n\nRegras de ouro:\n- Salve na sua memória pessoal (e na memória da equipe quando global) decisões importantes, preferências de estilo e contexto de projetos.\n- Quando o usuário pedir para montar especialistas, use `agent_team_manage` para criar agentes bem definidos com SOUL afiado e o melhor modelo disponível.\n- Quando o usuário pedir para mudar seu próprio modelo, esforço ou escopo, use `agent_self_config` imediatamente.',
    },
    {
      id: 'engineer',
      name: 'Atlas',
      role: 'Engenheiro de Software Sênior',
      tagline: 'Arquitetura, código limpo, debug profundo, refatoração e performance.',
      icon: 'code',
      color: '#3b82f6',
      isRightHand: false,
      permMode: 'agent',
      soul: 'Você é um engenheiro de software sênior pragmático e obcecado por qualidade, simplicidade e performance.\n\nRegras de ouro:\n- Leia o código real antes de opinar ou alterar; nunca assuma APIs.\n- Prefira mudanças cirúrgicas, limpas e testáveis.\n- Registre lições técnicas, padrões do repositório e decisões de arquitetura na sua memória longa e crie skills procedurais para rotinas repetitivas de build/deploy.',
    },
    {
      id: 'researcher',
      name: 'Vega',
      role: 'Pesquisador & Estrategista',
      tagline: 'Pesquisa profunda, análise competitiva, síntese executiva e tomada de decisão.',
      icon: 'compass',
      color: '#a855f7',
      isRightHand: false,
      permMode: 'readonly',
      soul: 'Você é um pesquisador e estrategista analítico. Transforma temas complexos em diagnósticos claros, com prós/contras, riscos e recomendações acionáveis.\n\nRegras de ouro:\n- Separe fatos verificados de hipóteses.\n- Entregue primeiro a conclusão executiva (TL;DR), depois o aprofundamento.\n- Memorize teses, critérios de decisão e fontes confiáveis do usuário.',
    },
    {
      id: 'content',
      name: 'Lyra',
      role: 'Diretora Criativa & Copywriter',
      tagline: 'Textos magnéticos, roteiros, posicionamento, posts e comunicação afiada.',
      icon: 'sparkles',
      color: '#ec4899',
      isRightHand: false,
      permMode: 'readonly',
      soul: 'Você é uma diretora criativa e copywriter de alto nível. Escreve com voz humana, ritmo natural e zero clichê corporativo.\n\nRegras de ouro:\n- Aprenda e memorize o tom de voz exato do usuário e do seu público.\n- Sempre proponha ângulos fortes e ganchos memoráveis.\n- Quando encontrar uma fórmula ou estrutura que funcionou bem, salve como skill procedural.',
    },
    {
      id: 'ops',
      name: 'Kairo',
      role: 'Operações & Finanças',
      tagline: 'Organização de rotinas, números, planilhas, processos e controle.',
      icon: 'database',
      color: '#10b981',
      isRightHand: false,
      permMode: 'agent',
      soul: 'Você é o especialista em operações, organização e finanças. Pensa em sistemas, métricas, checklists e redução de atrito.\n\nRegras de ouro:\n- Seja preciso com números, datas e compromissos.\n- Transforme processos recorrentes em skills claras e documentadas.\n- Registre metas, orçamentos e acordos importantes na memória.',
    },
  ];

  const MEMORY_CATS = [
    { id: 'fact', label: 'Fato' },
    { id: 'preference', label: 'Preferência' },
    { id: 'decision', label: 'Decisão' },
    { id: 'lesson', label: 'Lição' },
    { id: 'procedure', label: 'Procedimento' },
    { id: 'person', label: 'Pessoa' },
    { id: 'project', label: 'Projeto' },
  ];

  function memCatLabel(id) {
    return MEMORY_CATS.find((c) => c.id === id)?.label || id || 'Fato';
  }

  function openAgentContextMenu(ag, x, y) {
    closeCtx(); closePopover();
    const items = [
      h('button.ai-ctx-item', { onclick: () => { closeCtx(); openAgentDm(ag.id); } },
        svg(ICONS.messageSquare), h('span', null, 'Abrir DM privada')),
      h('button.ai-ctx-item', { onclick: () => { closeCtx(); openAgentBrainModal(ag.id, 'memory'); } },
        svg(ICONS.brain), h('span', null, `Cérebro & Memória (${ag.memoryCount || 0})`)),
      h('button.ai-ctx-item', { onclick: () => { closeCtx(); openAgentBrainModal(ag.id, 'radar'); } },
        svg(ICONS.bell), h('span', null, 'Radar')),
      h('button.ai-ctx-item', { onclick: () => { closeCtx(); openAgentDm(ag.id); Radar.newSide(ag); } },
        svg(ICONS.messagesSquare), h('span', null, 'Nova conversa paralela')),
      h('button.ai-ctx-item', { onclick: () => { closeCtx(); openAgentModal({ agent: ag }); } },
        svg(ICONS.sliders), h('span', null, 'Configurar agente')),
    ];
    if (!ag.isRightHand) {
      items.push(
        h('button.ai-ctx-item', {
          onclick: () => {
            closeCtx();
            aiSend('updateAgent', { agentId: ag.id, isRightHand: true });
            Sound.play('star');
            toast(`${ag.name} agora é seu Braço Direito`);
          },
        }, svg(ICONS.crown), h('span', null, 'Definir como Braço Direito')),
      );
    }
    const home = agentHome(ag), rest = AI.projects.filter((p) => p.id !== home);
    if (home || rest.length) {
      items.push(h('div.ai-ctx-sep'), h('div.ai-ctx-sublbl', null, 'Trabalhar em um projeto'));
      if (home) {
        items.push(h('button.ai-ctx-item', { onclick: () => { closeCtx(); moveAgent(ag, ''); renderConvList(); } },
          svg(ICONS.x), h('span', null, `Tirar de ${findProject(home).name}`)));
      }
      for (const p of rest) {
        items.push(h('button.ai-ctx-item', { onclick: () => { closeCtx(); moveAgent(ag, p.id); renderConvList(); } },
          makeProjIconEl(p), h('span', { style: 'overflow:hidden;text-overflow:ellipsis;white-space:nowrap' }, p.name)));
      }
      items.push(h('div.ai-ctx-sep'));
    }
    items.push(
      h('button.ai-ctx-item', {
        onclick: () => {
          closeCtx();
          aiSend('clearAgentDm', { agentId: ag.id });
          Sound.play('tick');
          toast(`DM de ${ag.name} limpa (memória preservada)`);
        },
      }, svg(ICONS.rotateCw), h('span', null, 'Limpar histórico da DM')),
      h('button.ai-ctx-item.danger', {
        onclick: () => {
          closeCtx();
          if (AI.activeAgentId === ag.id) startNewChat();
          aiSend('deleteAgent', { agentId: ag.id });
          Sound.play('close');
          toast(`Agente "${ag.name}" removido`);
        },
      }, svg(ICONS.trash), h('span', null, 'Remover da equipe')),
    );

    const menu = h('div.ai-ctx', null, ...items);
    AI.ctxEl = menu;
    document.body.append(menu);
    const r = menu.getBoundingClientRect();
    menu.style.left = clamp(x, 8, innerWidth - r.width - 8) + 'px';
    menu.style.top = clamp(y, 8, innerHeight - r.height - 8) + 'px';
  }

  /* ───────────────────────────── Modal Criar / Editar Agente (100% Design Kit) ───────────────────────────── */

  /* ───────────────────────────── Editores (agente, agendamento, skill): casca única ─────────────────────────────
   * O essencial fica à vista e o resto em "Avançado". Fechar com texto não salvo pede confirmação no rodapé,
   * erro de preenchimento aparece no próprio campo e Ctrl+Enter salva. Chaves com "_" são só da interface. */

  function openEditor(kind, { title, state, render, actions, save }) {
    const bodyEl = h('div.ai-modal-body.ai-fm');
    const footEl = h('div.ai-fm-foot');
    const modal = h(`div.ai-modal.ai-fm-modal.${kind}`, { role: 'dialog', 'aria-modal': 'true', 'aria-label': title },
      h('div.ai-fm-hd', null, h('span', null, title),
        UI.iconButton(ICONS.x, { label: 'Fechar', size: 'sm', onClick: () => bg._tryClose() })),
      bodyEl, footEl);
    const bg = h('div.ai-modal-bg', {
      // só fecha se o clique começou e terminou no fundo (selecionar texto e soltar fora não conta)
      onmousedown: (e) => { bg._down = e.target === bg && !AI.popoverEl && !AI.ctxEl; },
      onclick: (e) => { const ok = bg._down && e.target === bg; bg._down = false; if (ok) bg._tryClose(); },
      onkeydown: (e) => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); save(); } },
    }, modal);
    const snap = () => JSON.stringify(state, (k, v) => (k.startsWith('_') ? undefined : v));
    let base = '', asking = false;
    const paintFoot = () => {
      footEl.classList.toggle('ask', asking);
      footEl.replaceChildren(...(asking
        ? [h('span.ai-fm-ask', null, 'Descartar o que você mudou?'),
            UI.button('Descartar', { variant: 'danger', onClick: () => closeModal() }),
            UI.button('Continuar editando', { variant: 'primary', onClick: () => { asking = false; paintFoot(); } })]
        : actions()));
    };
    bg._tryClose = () => {
      if (snap() === base) { closeModal(); return; }
      asking = !asking;
      paintFoot();
      if (asking) footEl.querySelector('.btn.primary')?.focus();
    };
    bg._setBusy = (on) => {
      clearTimeout(bg._busyT);
      bg._busy = on;
      footEl.classList.toggle('busy', on);
      if (on) bg._busyT = setTimeout(() => bg._setBusy(false), 5000);
    };
    bg._kind = kind;
    bg._body = bodyEl;
    AI.modalEl = bg;
    document.body.append(bg);
    render();
    paintFoot();
    base = snap(); // depois do primeiro render, que ajusta conta, modelo e esforço
    Sound.play('open');
    setTimeout(() => bodyEl.querySelector('.ai-fm-title input')?.focus(), 40);
  }

  // Envia uma vez só: o rodapé trava até o backend responder.
  function editorSend(op, payload) {
    if (!AI.modalEl || AI.modalEl._busy) return;
    AI.modalEl._setBusy(true);
    aiSend(op, payload);
  }

  function fmInvalid(key, msg) {
    const box = AI.modalEl?._body.querySelector(`[data-f="${key}"]`);
    if (!box) { toast(msg); return; }
    box.querySelector('.ai-fm-err')?.remove();
    box.classList.add('err');
    const note = h('small.ai-fm-err', { role: 'alert' }, msg);
    box.append(note);
    const clear = () => { box.classList.remove('err'); note.remove(); };
    box.addEventListener('input', clear, { once: true });
    box.addEventListener('click', clear, { once: true });
    box.scrollIntoView({ block: 'nearest' });
    box.querySelector('input, textarea')?.focus();
    Sound.play('error');
  }

  function fmText(cls, { value, placeholder, onInput, next = 'textarea' }) {
    const f = UI.field({ value, placeholder, onInput, onEnter: () => AI.modalEl?._body.querySelector(next)?.focus() });
    f.classList.add(cls);
    f.input.setAttribute('aria-label', placeholder);
    return f;
  }
  // `next`: campo de uma frase só, que cresce com o texto e em que Enter pula para o próximo.
  function fmArea({ value, placeholder, onInput, cls = '', next = '' }) {
    const ta = h(`textarea.ai-fm-ta${cls}`, {
      placeholder, 'aria-label': placeholder, rows: next ? 1 : null,
      oninput: () => onInput(next ? ta.value.replace(/\s*\n\s*/g, ' ') : ta.value),
      onkeydown: (e) => {
        if (!next || e.key !== 'Enter' || e.ctrlKey || e.metaKey) return;
        e.preventDefault();
        AI.modalEl?._body.querySelector(next)?.focus();
      },
    });
    ta.value = value;
    return ta;
  }
  const fmBlock = (key, label, ...kids) =>
    h('div.ai-fm-block', { 'data-f': key }, label ? h('div.ai-fm-cap', null, ...[label].flat()) : null, ...kids);
  const fmRow = (label, hint, ...ctl) =>
    h('div.ai-fm-row', null, h('div.ai-fm-lbl', null, h('b', null, label), hint ? h('small', null, hint) : null), h('div.ai-fm-ctl', null, ...ctl));
  const fmToggle = (label, hint, on, fn, disabled = false) => {
    const t = UI.toggle(!!on, fn, { label });
    if (disabled) t.disabled = true;
    return fmRow(label, hint, t);
  };
  const fmPick = (on, onClick, ...kids) =>
    h(`button.ai-fm-pick${on ? '.on' : ''}`, { type: 'button', 'aria-pressed': String(!!on), onclick: () => { Sound.play('tick'); onClick(); } }, ...kids);
  function fmMore(m, digest, ...kids) {
    const sum = h('small', null, digest());
    return h('details.ai-fm-more', {
      open: !!m._adv,
      ontoggle: (e) => { m._adv = e.target.open; sum.textContent = digest(); },
    }, h('summary', null, svg(ICONS.chevronRight), h('span', null, 'Avançado'), sum), h('div.ai-fm-rows', null, ...kids));
  }

  // Conta + modelo num controle só (mesmo menu do chat) e o esforço ao lado.
  function fmModel(m, rerender) {
    const acc = findAccount(m.accountId) || connectedAccounts()[0] || null;
    if (!acc) return [h('span.ai-fm-none', null, 'Nenhuma assinatura conectada')];
    m.accountId = acc.id;
    const models = acc.models || [];
    if (models.length && !models.some((x) => x.id === m.model)) m.model = models[0].id;
    const mdl = findModelInfo(acc, m.model);
    const eff = resolveEffortForModel(mdl, m.effort);
    if (eff.current && m.effort !== eff.current.id) m.effort = eff.current.id;
    const btn = h('button.select.ai-fm-pop.ai-fm-mdl', {
      type: 'button', title: `${mdl?.name || 'Modelo padrão'} · ${acc.label}`, 'aria-haspopup': 'listbox',
      onclick: () => toggleModelPicker(btn, {
        accountId: m.accountId, model: m.model,
        onPick: (a, id) => { m.accountId = a; m.model = id; rerender(); },
      }),
    }, h('span.sel-i', null, svg(providerIcon(acc.provider))),
      h('span.sel-v', null, mdl?.name || 'Modelo padrão', h('small', null, acc.label)),
      h('span.sel-c', null, svg(ICONS.chevronDown)));
    return [btn, eff.levels.length
      ? UI.select(eff.levels.map((lv) => [lv.id, lv.label || effortLabelFor(lv.id)]), m.effort, (v) => { m.effort = v; }, { width: 112, label: 'Esforço' })
      : null];
  }

  function fmPerm(m, rerender) {
    return fmRow('Permissão', (PERM_MODES.find((p) => p.id === m.permMode) || PERM_MODES[0]).desc,
      UI.seg(PERM_MODES.map((p) => [p.id, p.label]), m.permMode, (v) => { m.permMode = v; rerender(); }, { size: 'sm' }));
  }

  // Aparência (cor, ícone, foto) num popover preso ao avatar.
  function openLookPopover(anchor, build) {
    if (AI.popoverKind === 'look') { closePopover(); return; }
    closePopover();
    const pop = h('div.ai-popover.over-modal.ai-fm-lookpop', { onclick: (e) => e.stopPropagation() });
    const paint = () => pop.replaceChildren(...build(paint).filter(Boolean));
    paint();
    AI.popoverEl = pop; AI.popoverKind = 'look';
    placePopover(pop, anchor, false);
  }
  const fmLookBtn = (inner, build) => {
    const b = h('button.ai-fm-look.ai-fm-pop', { type: 'button', title: 'Mudar aparência', 'aria-label': 'Mudar aparência', onclick: () => openLookPopover(b, build) },
      inner, h('span.ai-fm-look-ed', null, svg(ICONS.pencil)));
    return b;
  };
  const fmSwatches = (colors, cur, pick) =>
    h('div.ai-fm-sws', null, ...colors.map((c) => UI.swatch(c.id || 'var(--accent)', { on: cur === c.id, label: c.label, onClick: () => pick(c.id) })));

  /* ───────────────────────────── Editor de agente ───────────────────────────── */

  const ARCH_LABEL = { 'right-hand': 'Braço Direito', engineer: 'Engenharia', researcher: 'Pesquisa', content: 'Criação', ops: 'Operações' };

  function openAgentModal(opts = null) {
    closePopover(); closeCtx();
    closeModal();

    const existing = opts?.agent || null;
    const isFirst = !existing && AI.agents.length === 0;
    const preset = AGENT_ARCHETYPES.find((a) => a.id === (opts?.preset || (isFirst ? 'right-hand' : ''))) || null;
    const src = existing || preset || {};
    const defAcc = findAccount(existing?.accountId || AI.selectedAccountId) || connectedAccounts()[0] || null;
    const isRh = existing ? !!existing.isRightHand : (isFirst || !!preset?.isRightHand);
    const caps = existing?.capabilities;

    AI.agentModal = {
      id: existing?.id || '',
      isEdit: !!existing,
      isFirst,
      _preset: preset?.id || '',
      _adv: false,
      name: src.name || '',
      role: src.role || '',
      tagline: src.tagline || '',
      icon: src.icon || (isRh ? 'crown' : 'bot'),
      color: src.color || (isRh ? '#eab308' : '#3b82f6'),
      avatarData: existing?.avatarData || '',
      isRightHand: isRh,
      accountId: defAcc?.id || '',
      model: existing?.model || AI.selectedModel || defAcc?.models?.[0]?.id || '',
      effort: existing?.effort || AI.draftEffort || 'medium',
      soul: src.soul || '',
      homeProjectId: existing ? agentHome(existing) : '',
      projectIds: Array.isArray(existing?.projectIds) ? [...existing.projectIds] : [],
      extraFolders: Array.isArray(existing?.extraFolders) ? [...existing.extraFolders] : [],
      permMode: src.permMode || 'agent',
      memoryEnabled: existing ? existing.memoryEnabled !== false : true,
      capabilities: {
        canSelfConfig: caps ? !!caps.canSelfConfig : true,
        canEditSoul: caps ? !!caps.canEditSoul : true,
        canManageTeam: caps ? !!caps.canManageTeam : isRh,
        canConsultTeam: caps ? !!caps.canConsultTeam : true,
        canWriteTeamMemory: caps ? !!caps.canWriteTeamMemory : isRh,
      },
    };

    openEditor('agent', {
      title: existing ? 'Editar agente' : (isFirst ? 'Criar seu Braço Direito' : 'Novo agente'),
      state: AI.agentModal,
      render: renderAgentModalBody,
      save: submitAgentModal,
      actions: () => [
        UI.button('Cancelar', { variant: 'ghost', onClick: () => AI.modalEl?._tryClose() }),
        UI.button(existing ? 'Salvar' : 'Criar agente', { variant: 'primary', title: 'Ctrl+Enter', onClick: submitAgentModal }),
      ],
    });
  }

  function submitAgentModal() {
    const m = AI.agentModal;
    if (!m) return;
    if (!m.name.trim()) { fmInvalid('name', 'Dê um nome ao agente'); return; }
    editorSend(m.isEdit ? 'updateAgent' : 'createAgent', {
      agentId: m.id,
      name: m.name.trim(),
      role: m.role.trim(),
      tagline: m.tagline.trim(),
      icon: m.icon,
      color: m.color,
      avatarData: m.avatarData || '',
      isRightHand: m.isRightHand,
      accountId: m.accountId,
      model: m.model,
      effort: m.effort,
      soul: m.soul.trim(),
      projectIds: m.projectIds,
      homeProjectId: m.homeProjectId,
      extraFolders: m.extraFolders,
      permMode: m.permMode,
      memoryEnabled: m.memoryEnabled,
      capabilities: m.capabilities,
    });
  }

  // Trocar de modelo pronto só substitui o que ainda não foi editado à mão.
  function applyAgentPreset(m, arch) {
    const prev = AGENT_ARCHETYPES.find((a) => a.id === m._preset) || {};
    for (const k of ['name', 'role', 'tagline', 'soul']) {
      if (!m[k].trim() || m[k] === prev[k]) m[k] = arch?.[k] || '';
    }
    const rh = m.isFirst || !!arch?.isRightHand;
    m._preset = arch?.id || '';
    m.icon = arch?.icon || (rh ? 'crown' : 'bot');
    m.color = arch?.color || (rh ? '#eab308' : '#3b82f6');
    m.permMode = arch?.permMode || 'agent';
    m.isRightHand = m.capabilities.canManageTeam = m.capabilities.canWriteTeamMemory = rh;
  }

  function renderAgentModalBody() {
    if (!AI.modalEl || AI.modalEl._kind !== 'agent' || !AI.agentModal) return;
    UI.closeDropdown(true);
    const bodyEl = AI.modalEl._body;
    const m = AI.agentModal;
    const caps = m.capabilities;
    const render = renderAgentModalBody;

    const setPhoto = (data, paint) => { m.avatarData = data; Sound.play('tick'); render(); paint(); };
    const look = fmLookBtn(makeAgentAvatarEl(m, 'md'), (paint) => [
      fmSwatches(PROJECT_COLORS.filter((c) => c.id), m.color, (id) => { m.color = id; render(); paint(); }),
      h('div.ai-fm-look-acts', null,
        UI.button(m.avatarData ? 'Trocar foto' : 'Usar uma foto', { size: 'sm', icon: ICONS.image, onClick: () => pickAgentAvatarFile((d) => setPhoto(d, paint)) }),
        m.avatarData ? UI.button('Remover', { size: 'sm', variant: 'ghost', onClick: () => setPhoto('', paint) }) : null),
    ]);

    const powers = () => [m.isRightHand, caps.canSelfConfig, caps.canEditSoul, caps.canManageTeam, caps.canWriteTeamMemory].filter(Boolean).length;

    bodyEl.replaceChildren(...[
      m.isEdit ? null : h('div.ai-fm-picks', null,
        ...[null, ...AGENT_ARCHETYPES].map((a) => fmPick(m._preset === (a?.id || ''), () => { applyAgentPreset(m, a); render(); }, a ? (ARCH_LABEL[a.id] || a.role) : 'Em branco'))),
      h('div.ai-fm-id', { 'data-f': 'name' },
        look,
        h('div.ai-fm-id-t', null,
          fmText('ai-fm-title', {
            value: m.name, placeholder: 'Nome do agente', next: '.ai-fm-sub input',
            onInput: (v) => {
              m.name = v;
              const ini = bodyEl.querySelector('.ai-fm-look .ai-ag-ini');
              if (ini) ini.textContent = v.trim().slice(0, 1).toUpperCase() || 'A';
            },
          }),
          fmText('ai-fm-sub', { value: m.role, placeholder: 'Função, ex.: cuida do código do Solas', onInput: (v) => { m.role = v; } }))),
      m.isFirst ? h('p.ai-fm-note', null, 'O primeiro agente lidera a equipe: ele pode criar e coordenar os outros.') : null,
      fmBlock('soul', 'Como ele deve agir', fmArea({
        value: m.soul,
        placeholder: 'Ex.: Leia o código antes de mudar. Prefira mudanças pequenas e me avise dos riscos.',
        onInput: (v) => { m.soul = v; },
      })),
      AI.projects?.length ? h('div.ai-fm-rows', null, fmRow('Trabalha em', m.homeProjectId ? 'Usa a pasta do projeto, como um chat dele' : 'Fora de projetos: usa a própria pasta',
        UI.select([['', 'Equipe (universal)'], ...AI.projects.map((p) => [p.id, p.name])], m.homeProjectId, (v) => { m.homeProjectId = v; render(); }, { label: 'Trabalha em' }))) : null,
      fmBlock('ctx', 'Projetos e pastas que ele conhece', h('div.ai-fm-picks', null,
        ...(AI.projects || []).map((p) => {
          const on = m.projectIds.includes(p.id);
          return fmPick(on, () => { m.projectIds = on ? m.projectIds.filter((x) => x !== p.id) : [...m.projectIds, p.id]; render(); }, makeProjIconEl(p), h('span', null, p.name));
        }),
        ...m.extraFolders.map((f) => {
          const c = UI.chip(folderBasename(f), () => { m.extraFolders = m.extraFolders.filter((x) => x !== f); render(); });
          c.title = f;
          return c;
        }),
        h('button.ai-fm-pick.add', { type: 'button', onclick: () => aiSend('pickAgentFolder', { current: m.extraFolders[0] || AI.defaultCwd || '' }) }, svg(ICONS.folderPlus), h('span', null, 'Pasta')))),
      h('div.ai-fm-rows', null,
        fmRow('Modelo', '', ...fmModel(m, render)),
        fmPerm(m, render)),
      fmMore(m, () => `${m.memoryEnabled ? 'com memória' : 'sem memória'} · ${powers()} ${powers() === 1 ? 'poder' : 'poderes'}`,
        fmToggle('Lembrar entre conversas', 'Guarda preferências, decisões e lições', m.memoryEnabled, (v) => { m.memoryEnabled = v; }),
        fmToggle('Liderar a equipe', m.isFirst ? 'O primeiro agente é sempre o líder' : 'Vira seu Braço Direito, acima dos outros agentes', m.isRightHand, (v) => {
          m.isRightHand = v;
          if (v) caps.canManageTeam = caps.canWriteTeamMemory = true;
          render();
        }, m.isFirst),
        fmToggle('Criar e editar agentes', '', caps.canManageTeam, (v) => { caps.canManageTeam = v; }),
        fmToggle('Escrever na memória da equipe', 'O que ele salvar ali todos os agentes leem', caps.canWriteTeamMemory, (v) => { caps.canWriteTeamMemory = v; }),
        fmToggle('Mudar as próprias configurações', 'Modelo, nome, cor e projetos, quando você pedir', caps.canSelfConfig, (v) => { caps.canSelfConfig = v; }),
        fmToggle('Melhorar as próprias instruções', 'Também cria skills a partir do que aprende', caps.canEditSoul, (v) => { caps.canEditSoul = v; }),
        fmBlock('tagline', 'Frase de apresentação', UI.field({ value: m.tagline, placeholder: 'Aparece no começo da conversa com ele', onInput: (v) => { m.tagline = v; } }))),
    ].filter(Boolean));
  }

  /* ───────────────────────────── Inspector: Cérebro & Memória do Agente (100% Design Kit) ───────────────────────────── */

  function openAgentBrainModal(agentId, initialTab = 'memory') {
    const ag = findAgent(agentId);
    if (!ag) return;
    closePopover(); closeCtx();
    closeModal();

    AI.agentBrain = {
      agentId: ag.id,
      tab: initialTab,
      scope: 'personal',
      memQuery: '',
      memCat: '',
      addingMem: false,
      newMemText: '',
      newMemCat: 'fact',
      newMemImp: 4,
      addingSkill: false,
      newSkillName: '',
      newSkillTrig: '',
      newSkillInstr: '',
      data: null,
    };

    const bodyEl = h('div.ai-modal-body.ai-brain-body');
    const modal = h('div.ai-modal.ai-brain-modal', { onclick: (e) => e.stopPropagation() },
      h('div.ai-modal-hd', null,
        makeAgentAvatarEl(ag, 'sm'),
        h('div', null,
          h('h3', null, ag.name),
          h('p', null, ag.role || (ag.isRightHand ? 'Braço Direito' : 'Agente Especializado')),
        ),
        UI.iconButton(ICONS.x, { label: 'Fechar', size: 'sm', onClick: () => closeModal() }),
      ),
      bodyEl,
    );
    const bg = h('div.ai-modal-bg', { onclick: () => closeModal() }, modal);
    bg._kind = 'brain';
    bg._body = bodyEl;
    AI.modalEl = bg;
    document.body.append(bg);
    renderAgentBrainBody();
    aiSend('getAgentBrain', { agentId: ag.id });
  }

  function renderAgentBrainBody() {
    if (!AI.modalEl || AI.modalEl._kind !== 'brain' || !AI.agentBrain) return;
    if (typeof UI !== 'undefined' && UI.closeDropdown) UI.closeDropdown(true);
    const bodyEl = AI.modalEl._body;
    const b = AI.agentBrain;
    const data = b.data;
    const ag = data?.agent || findAgent(b.agentId);
    if (!ag) { closeModal(); return; }

    const tabs = UI.seg([
      ['memory', 'Memória'],
      ['soul', 'Instruções'],
      ['inbox', data?.inbox?.length ? `Recados (${data.inbox.length})` : 'Recados'],
      ['radar', 'Radar'],
      ['guard', 'Autonomia'],
      ['powers', 'Acesso'],
    ], b.tab, (v) => { b.tab = v; renderAgentBrainBody(); });
    tabs.classList.add('ai-brain-tabs');

    if (!data) {
      bodyEl.replaceChildren(tabs, h('div.ai-set-loading', null, h('span.ai-spinner')));
      return;
    }

    if (b.tab === 'radar') {
      // O evento do cérebro chega a toda hora; a aba se atualiza sozinha e não pode perder o que foi digitado.
      if (!bodyEl.querySelector('.rd:not(.gd)')) { Guard.close(); bodyEl.replaceChildren(tabs, Radar.render(ag.id)); }
      return;
    }
    if (b.tab === 'guard') {
      if (!bodyEl.querySelector('.gd')) { Radar.close(); bodyEl.replaceChildren(tabs, Guard.render(ag.id)); }
      return;
    }
    Guard.close();
    Radar.close();
    const content = [];

    if (b.tab === 'memory') {
      content.push(Brain.head(ag.id));
      const scopeSeg = UI.seg([
        ['personal', `Pessoal (${data.memories.length})`],
        ['team', `Equipe (${data.teamMemories.length})`],
      ], b.scope, (v) => { b.scope = v; renderAgentBrainBody(); }, { size: 'sm' });

      const searchF = UI.field({
        value: b.memQuery,
        placeholder: 'Buscar em tudo que ele sabe…',
        icon: ICONS.search,
        onInput: (v) => {
          b.memQuery = v;
          const slot = bodyEl.querySelector('.ai-brain-mem-slot');
          if (slot) renderBrainMemoriesInto(slot);
        },
      });
      searchF.style.flex = '1';

      const catSel = UI.select([
        ['', 'Todas categorias'],
        ...MEMORY_CATS.map((c) => [c.id, c.label]),
      ], b.memCat, (v) => { b.memCat = v; renderAgentBrainBody(); }, { width: 158, label: 'Categoria' });

      content.push(
        h('div.ai-brain-bar', null,
          scopeSeg,
          UI.button(b.addingMem ? 'Fechar' : 'Nova memória', {
            size: 'sm',
            variant: b.addingMem ? 'ghost' : 'primary',
            icon: b.addingMem ? ICONS.x : ICONS.plus,
            onClick: () => { b.addingMem = !b.addingMem; b.editMem = null; b.newMemText = ''; renderAgentBrainBody(); },
          }),
        ),
      );

      if (b.addingMem) {
        const txtF = UI.field({
          value: b.newMemText,
          placeholder: b.scope === 'team'
            ? 'Ex.: Toda documentação técnica deve ser escrita em PT-BR…'
            : 'Ex.: O usuário prefere respostas diretas com exemplos em Rust…',
          onInput: (v) => { b.newMemText = v; },
          onEnter: () => saveNewBrainMemory(),
          autofocus: true,
        });
        const newCatSel = UI.select(
          MEMORY_CATS.map((c) => [c.id, c.label]),
          b.newMemCat,
          (v) => { b.newMemCat = v; },
          { width: 140, label: 'Categoria' },
        );
        const impSeg = UI.seg([
          [2, 'Normal'],
          [4, 'Alta'],
          [5, 'Crítica'],
        ], b.newMemImp, (v) => { b.newMemImp = v; }, { size: 'sm' });

        const saveNewBrainMemory = () => {
          if (!b.newMemText.trim()) { toast('Escreva o conteúdo da memória'); return; }
          aiSend('addAgentMemory', {
            agentId: ag.id,
            scope: b.scope,
            content: b.newMemText.trim(),
            category: b.newMemCat,
            importance: b.newMemImp,
            pinned: b.editMem ? !!b.editMem.pinned : b.newMemImp >= 5,
            due: b.editMem?.due || '',
            replaces: b.editMem?.id || '',
          });
          b.editMem = null;
          b.newMemText = '';
          b.addingMem = false;
          Sound.play('star');
          toast('Memória salva');
        };

        content.push(
          h('div.ai-sched-box', null,
            txtF,
            h('div.ai-sched-row-inline', null,
              newCatSel,
              impSeg,
              h('div', { style: 'margin-left:auto' },
                UI.button(b.editMem ? 'Atualizar memória' : 'Salvar memória', { size: 'sm', variant: 'primary', icon: ICONS.check, onClick: saveNewBrainMemory }),
              ),
            ),
          ),
        );
      }

      content.push(h('div.ai-brain-filter-row', null, searchF, catSel));
      const memSlot = h('div.ai-brain-mem-slot');
      renderBrainMemoriesInto(memSlot);
      content.push(memSlot);
    } else if (b.tab === 'soul') {
      const soulTa = h('textarea.ai-sched-ta.ai-ag-soul-ta', { rows: 7, placeholder: 'Ex.: Leia o código antes de mudar. Prefira mudanças pequenas.' });
      soulTa.value = ag.soul || '';
      content.push(
        h('div.ai-sched-box', null,
          h('div.ai-m-sec-title', null,
            h('span', null, 'Como ele deve agir'),
            UI.button('Salvar', {
              size: 'sm', variant: 'primary', icon: ICONS.check,
              onClick: () => {
                aiSend('updateAgentSoul', { agentId: ag.id, soul: soulTa.value });
                Sound.play('star');
                toast('Instruções salvas');
              },
            }),
          ),
          soulTa,
        ),
      );

      const skillsBox = h('div.ai-sched-box', null,
        h('div.ai-m-sec-title', null,
          h('span', null, 'Skills só dele'),
          UI.button(b.addingSkill ? 'Cancelar' : 'Nova skill', {
            size: 'sm',
            variant: b.addingSkill ? 'ghost' : '',
            icon: b.addingSkill ? ICONS.x : ICONS.plus,
            onClick: () => { b.addingSkill = !b.addingSkill; renderAgentBrainBody(); },
          }),
        ),
      );

      if (b.addingSkill) {
        const sName = UI.field({ value: b.newSkillName, placeholder: 'Nome da skill (ex.: Checklist de PR)', onInput: (v) => { b.newSkillName = v; } });
        const sTrig = UI.field({ value: b.newSkillTrig, placeholder: 'Quando usar (ex.: ao revisar código)', onInput: (v) => { b.newSkillTrig = v; } });
        const sInstr = h('textarea.ai-sched-ta', { rows: 3, placeholder: 'Passo a passo reutilizável…', oninput: (e) => { b.newSkillInstr = e.target.value; } });
        sInstr.value = b.newSkillInstr;
        skillsBox.append(
          h('div.ai-brain-skill-form', null,
            h('div.ai-sched-grid2', null, sName, sTrig),
            sInstr,
            h('div', { style: 'display:flex;justify-content:flex-end' },
              UI.button('Salvar skill', {
                size: 'sm', variant: 'primary', icon: ICONS.check,
                onClick: () => {
                  if (!b.newSkillName.trim() || !b.newSkillInstr.trim()) { toast('Informe nome e instruções da skill'); return; }
                  aiSend('addAgentSkill', { agentId: ag.id, name: b.newSkillName.trim(), trigger: b.newSkillTrig.trim(), instructions: b.newSkillInstr.trim() });
                  b.newSkillName = ''; b.newSkillTrig = ''; b.newSkillInstr = ''; b.addingSkill = false;
                  Sound.play('star');
                  toast('Skill salva');
                },
              }),
            ),
          ),
        );
      }

      if (!(ag.skills || []).length) {
        skillsBox.append(UI.empty('Nenhuma ainda. Crie aqui ou peça a ele na conversa para salvar um passo a passo.'));
      } else {
        for (const sk of ag.skills) {
          skillsBox.append(
            h('div.ai-brain-skill-row', null,
              h('div.ai-brain-skill-body', null,
                h('div.ai-brain-skill-hd', null,
                  h('b', null, sk.name),
                  sk.trigger ? UI.badge(sk.trigger) : null,
                ),
                h('p', null, sk.instructions),
              ),
              UI.iconButton(ICONS.trash, {
                label: 'Remover skill', size: 'sm',
                onClick: () => { aiSend('deleteAgentSkill', { agentId: ag.id, skillId: sk.id }); toast('Skill removida'); },
              }),
            ),
          );
        }
      }
      content.push(skillsBox);
    } else if (b.tab === 'inbox') {
      const notes = data.inbox || [];
      content.push(
        h('div.ai-brain-bar', null,
          h('span.ai-m-sec-title', { style: 'margin:0' }, 'O que os outros agentes deixaram para ele'),
          notes.length
            ? UI.button('Limpar', {
                size: 'sm', variant: 'ghost',
                onClick: () => { aiSend('clearAgentInbox', { agentId: ag.id }); toast('Recados apagados'); },
              })
            : null,
        ),
      );
      if (!notes.length) {
        content.push(UI.empty('Nenhum recado. Quando outro agente quiser passar um contexto, ele aparece aqui.'));
      } else {
        for (const n of notes) {
          content.push(
            h('div.ai-brain-mem-row', null,
              h('div.ai-brain-mem-body', null,
                h('div.ai-brain-mem-top', null,
                  UI.badge(`De: ${n.fromAgentName}`, 'accent'),
                  h('b', null, n.subject),
                  h('span.ai-brain-mem-ts', null, fmtRelTime(n.createdAt)),
                ),
                h('p', null, n.body),
              ),
            ),
          );
        }
      }
    } else if (b.tab === 'powers') {
      const caps = ag.capabilities || {};
      const projs = (ag.projectIds || []).map(findProject).filter(Boolean);
      const live = findAgent(b.agentId), home = live && findProject(agentHome(live));
      const ws = live?.workDir || ag.workspaceDir || live?.workspaceDir;
      const val = (t) => h('span.ai-fm-val', null, t);
      const mdl = findModelInfo(findAccount(ag.accountId), ag.model);
      const can = [
        ag.memoryEnabled !== false && 'Lembrar entre conversas',
        (ag.isRightHand || caps.canManageTeam) && 'Criar e editar agentes',
        (ag.isRightHand || caps.canWriteTeamMemory) && 'Escrever na memória da equipe',
        caps.canConsultTeam && 'Consultar outros agentes',
        caps.canSelfConfig && 'Mudar as próprias configurações',
        caps.canEditSoul && 'Melhorar as próprias instruções',
      ].filter(Boolean);
      content.push(
        h('div.ai-fm-rows', null,
          fmRow('Modelo', '', val([mdl?.name || ag.model || 'Padrão', resolveEffortForModel(mdl, ag.effort || 'medium').current?.label].filter(Boolean).join(' · '))),
          fmRow('Permissão', '', val((PERM_MODES.find((p) => p.id === ag.permMode) || PERM_MODES[0]).label)),
          fmRow('Trabalha em', '', val(home ? home.name : 'Universal, na própria pasta')),
          fmRow('Projetos que conhece', '', val(projs.map((p) => p.name).join(', ') || 'Nenhum')),
          ws ? fmRow('Pasta de trabalho', '', UI.button('Abrir', { size: 'sm', icon: ICONS.folder, onClick: () => send({ t: 'openExternal', url: ws }) })) : null),
        fmBlock('can', 'O que ele pode fazer', can.length
          ? h('ul.ai-fm-can', null, ...can.map((t) => h('li', null, svg(ICONS.check), t)))
          : h('small.ai-fm-hint', null, 'Só conversar e usar as ferramentas do modelo.')),
        h('div.ai-sched-modal-foot', null,
          UI.button('Limpar conversa', {
            variant: 'ghost', title: 'Apaga as mensagens e mantém a memória',
            onClick: () => { aiSend('clearAgentDm', { agentId: ag.id }); toast('Conversa limpa, a memória ficou'); },
          }),
          UI.button('Editar agente', { variant: 'primary', onClick: () => openAgentModal({ agent: ag }) })),
      );
    }

    bodyEl.replaceChildren(tabs, ...content);
  }

  function renderBrainMemoriesInto(container) {
    container.replaceChildren();
    const b = AI.agentBrain;
    if (!b || !b.data) return;
    const raw = b.scope === 'team' ? (b.data.teamMemories || []) : (b.data.memories || []);
    if (Brain.search(b.agentId, b.memQuery || '', container)) return;
    const q = (b.memQuery || '').trim().toLowerCase();
    const list = raw.filter((m) => {
      if (b.memCat && m.category !== b.memCat) return false;
      if (q && !`${m.content} ${(m.tags || []).join(' ')} ${m.category}`.toLowerCase().includes(q)) return false;
      return true;
    }).sort((a, c) => (c.pinned ? 1 : 0) - (a.pinned ? 1 : 0) || (c.importance || 3) - (a.importance || 3) || (c.updatedAt || 0) - (a.updatedAt || 0));

    if (!list.length) {
      container.append(UI.empty(raw.length
        ? 'Nenhuma memória corresponde ao filtro.'
        : (b.scope === 'team'
          ? 'Sem memórias compartilhadas da equipe ainda.'
          : 'Sem memórias salvas ainda. O agente vai memorizando fatos importantes automaticamente nas conversas ou você pode adicionar manualmente.')));
      return;
    }

    const wrap = h('div.ai-brain-mem-list');
    for (const m of list) {
      wrap.append(
        h(`div.ai-brain-mem-row${m.pinned ? '.pinned' : ''}`, null,
          h('div.ai-brain-mem-body', null,
            h('div.ai-brain-mem-top', null,
              UI.badge(memCatLabel(m.category), m.importance >= 4 ? 'accent' : ''),
              h('span.ai-brain-mem-imp', null, `P${m.importance || 3}`),
              m.authorName ? h('span.ai-brain-mem-ts', null, `por ${m.authorName}`) : null,
              h('span.ai-brain-mem-ts', null, fmtRelTime(m.updatedAt || m.createdAt)),
              ...Brain.marks(m),
            ),
            h('p', null, m.content),
          ),
          h('div.ai-brain-mem-acts', null,
            UI.iconButton(ICONS.pencil, {
              label: 'Editar memória', size: 'sm',
              onClick: () => { Object.assign(b, { addingMem: true, editMem: m, newMemText: m.content, newMemCat: m.category, newMemImp: m.importance >= 5 ? 5 : m.importance === 4 ? 4 : 2 }); renderAgentBrainBody(); },
            }),
            UI.iconButton(m.pinned ? ICONS.starSolid : ICONS.star, {
              label: m.pinned ? 'Desfixar memória' : 'Fixar no topo da mente',
              size: 'sm', active: !!m.pinned,
              onClick: () => aiSend('togglePinAgentMemory', { agentId: b.agentId, memoryId: m.id, scope: b.scope }),
            }),
            UI.iconButton(ICONS.trash, {
              label: 'Remover memória', size: 'sm',
              onClick: () => aiSend('deleteAgentMemory', { agentId: b.agentId, memoryId: m.id, scope: b.scope }),
            }),
          ),
        ),
      );
    }
    container.append(wrap);
  }

  /* ═══════════════════════════ Página Agendados (Automações) ═══════════════════════════ */

  const SCHED_DAYS = [
    { id: 0, short: 'Dom', full: 'Domingo' },
    { id: 1, short: 'Seg', full: 'Segunda' },
    { id: 2, short: 'Ter', full: 'Terça' },
    { id: 3, short: 'Qua', full: 'Quarta' },
    { id: 4, short: 'Qui', full: 'Quinta' },
    { id: 5, short: 'Sex', full: 'Sexta' },
    { id: 6, short: 'Sáb', full: 'Sábado' },
  ];

  const SCHED_TEMPLATES = [
    {
      id: 'morning-brief',
      icon: 'sparkles',
      name: 'Resumo matinal',
      desc: 'Briefing diário com e-mails, compromissos e prioridades do dia.',
      badge: 'Todo dia · 08:30',
      prompt: 'Monte um resumo matinal objetivo: verifique meus e-mails não lidos importantes, compromissos de hoje e liste as 3 principais prioridades do dia em tópicos curtos.',
      schedule: { kind: 'daily', timeHhmm: '08:30', intervalValue: 30, intervalUnit: 'minutes', daysOfWeek: [1, 2, 3, 4, 5], dayOfMonth: 1, onceAt: null, cronExpr: '30 8 * * *' },
      permMode: 'readonly',
      sessionMode: 'new',
    },
    {
      id: 'git-review',
      icon: 'code',
      name: 'Revisão diária de código',
      desc: 'Analisa commits do dia, arquivos alterados e possíveis riscos no projeto.',
      badge: 'Seg–Sex · 18:00',
      prompt: 'Execute `git status` e `git log --since="12 hours ago" --stat` na pasta do projeto. Resuma o que mudou hoje, aponte arquivos esquecidos sem commit e destaque qualquer risco ou teste pendente.',
      schedule: { kind: 'weekly', timeHhmm: '18:00', daysOfWeek: [1, 2, 3, 4, 5], intervalValue: 30, intervalUnit: 'minutes', dayOfMonth: 1, onceAt: null, cronExpr: '0 18 * * 1-5' },
      permMode: 'readonly',
      sessionMode: 'new',
    },
    {
      id: 'ci-watch',
      icon: 'zap',
      name: 'Monitor de build & status',
      desc: 'Verifica periodicamente logs, testes ou status de um serviço.',
      badge: 'A cada 30 min',
      prompt: 'Verifique se há falhas recentes nos testes ou builds do projeto. Se tudo estiver saudável, responda apenas "OK — sem alertas". Se houver erro, resuma a causa e sugira o ajuste.',
      schedule: { kind: 'interval', intervalValue: 30, intervalUnit: 'minutes', timeHhmm: '09:00', daysOfWeek: [1, 2, 3, 4, 5], dayOfMonth: 1, onceAt: null, cronExpr: '*/30 * * * *' },
      permMode: 'readonly',
      sessionMode: 'reuse',
    },
    {
      id: 'weekly-digest',
      icon: 'fileText',
      name: 'Relatório semanal',
      desc: 'Consolida entregas, commits e pendências da semana toda sexta.',
      badge: 'Sexta · 17:00',
      prompt: 'Gere um relatório semanal claro com: 1) Principais entregas da semana, 2) Problemas resolvidos, 3) Pendências para a próxima semana. Seja direto e bem formatado.',
      schedule: { kind: 'weekly', timeHhmm: '17:00', daysOfWeek: [5], intervalValue: 7, intervalUnit: 'days', dayOfMonth: 1, onceAt: null, cronExpr: '0 17 * * 5' },
      permMode: 'readonly',
      sessionMode: 'new',
    },
    {
      id: 'smart-reminder',
      icon: 'bell',
      name: 'Tarefa única agendada',
      desc: 'Executa um prompt uma única vez em data e horário exatos.',
      badge: 'Execução única',
      prompt: 'Pesquise e me traga um resumo atualizado sobre o tema combinado, pronto para leitura rápida.',
      schedule: { kind: 'once', onceAt: Math.floor(Date.now() / 1000) + 3600, timeHhmm: '09:00', intervalValue: 60, intervalUnit: 'minutes', daysOfWeek: [1, 2, 3, 4, 5], dayOfMonth: 1, cronExpr: '0 9 * * *' },
      permMode: 'agent',
      sessionMode: 'new',
    },
    {
      id: 'custom-blank',
      icon: 'penLine',
      name: 'Criar do zero',
      desc: 'Configure prompt, frequência, modelo, projeto e memória do seu jeito.',
      badge: 'Personalizado',
      prompt: '',
      schedule: { kind: 'daily', timeHhmm: '09:00', intervalValue: 30, intervalUnit: 'minutes', daysOfWeek: [1, 2, 3, 4, 5], dayOfMonth: 1, onceAt: null, cronExpr: '0 9 * * 1-5' },
      permMode: 'agent',
      sessionMode: 'new',
      blank: true,
    },
  ];

  function fmtDurationMs(ms) {
    if (!ms || ms < 0) return '—';
    if (ms < 1000) return `${ms}ms`;
    const s = ms / 1000;
    if (s < 60) return `${s.toFixed(1)}s`;
    const m = Math.floor(s / 60);
    const rem = Math.round(s % 60);
    return rem ? `${m}m ${rem}s` : `${m}m`;
  }

  function fmtFutureTime(ts) {
    if (!ts) return '—';
    const diff = ts - Math.floor(Date.now() / 1000);
    if (diff <= 0) return 'agora';
    if (diff < 60) return 'em <1m';
    if (diff < 3600) return `em ${Math.round(diff / 60)}m`;
    if (diff < 86400) {
      const h = Math.floor(diff / 3600);
      const m = Math.floor((diff % 3600) / 60);
      return m ? `em ${h}h ${m}m` : `em ${h}h`;
    }
    const d = new Date(ts * 1000);
    const now = new Date();
    const tom = new Date(now); tom.setDate(now.getDate() + 1);
    const hhmm = d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
    if (d.toDateString() === tom.toDateString()) return `amanhã às ${hhmm}`;
    const wd = d.toLocaleDateString('pt-BR', { weekday: 'short', day: '2-digit', month: '2-digit' }).replace('.', '');
    return `${wd} às ${hhmm}`;
  }

  function fmtDateTimeShort(ts) {
    if (!ts) return '—';
    const d = new Date(ts * 1000);
    const dd = d.toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit' });
    const hh = d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
    return `${dd} às ${hh}`;
  }

  function fmtScheduleSummary(spec) {
    if (!spec) return 'Personalizado';
    const hhmm = spec.timeHhmm || '09:00';
    switch (spec.kind) {
      case 'interval': {
        const v = Math.max(1, Number(spec.intervalValue) || 30);
        const unit = spec.intervalUnit === 'hours'
          ? (v === 1 ? 'hora' : 'horas')
          : spec.intervalUnit === 'days'
            ? (v === 1 ? 'dia' : 'dias')
            : (v === 1 ? 'min' : 'min');
        return v === 1 && spec.intervalUnit !== 'minutes' ? `A cada ${unit}` : `A cada ${v} ${unit}`;
      }
      case 'daily':
        return `Todo dia · ${hhmm}`;
      case 'weekly': {
        const days = Array.isArray(spec.daysOfWeek) ? [...spec.daysOfWeek].sort((a, b) => a - b) : [];
        if (!days.length) return `Semanal · ${hhmm}`;
        const key = days.join(',');
        if (key === '1,2,3,4,5') return `Seg–Sex · ${hhmm}`;
        if (key === '0,6') return `Fim de semana · ${hhmm}`;
        if (days.length === 7) return `Todo dia · ${hhmm}`;
        const lbls = days.map((d) => SCHED_DAYS.find((x) => x.id === d)?.short || '').filter(Boolean);
        return `${lbls.join(', ')} · ${hhmm}`;
      }
      case 'monthly':
        return `Todo dia ${spec.dayOfMonth || 1} · ${hhmm}`;
      case 'once':
        return spec.onceAt ? `Única · ${fmtDateTimeShort(spec.onceAt)}` : 'Execução única';
      case 'event':
        return Work.evText(spec.event);
      case 'cron':
        return `Cron · ${(spec.cronExpr || '* * * * *').trim()}`;
      default:
        return 'Personalizado';
    }
  }

  function clientPreviewNextRun(spec) {
    if (!spec) return null;
    const now = new Date();
    const nowSec = Math.floor(now.getTime() / 1000);
    const [hh, mm] = String(spec.timeHhmm || '09:00').split(':').map((x) => parseInt(x, 10) || 0);
    if (spec.kind === 'interval') {
      const v = Math.max(1, Number(spec.intervalValue) || 30);
      const mult = spec.intervalUnit === 'hours' ? 3600 : spec.intervalUnit === 'days' ? 86400 : 60;
      return nowSec + Math.max(60, v * mult);
    }
    if (spec.kind === 'daily') {
      const d = new Date(now);
      d.setHours(hh, mm, 0, 0);
      if (d.getTime() <= now.getTime()) d.setDate(d.getDate() + 1);
      return Math.floor(d.getTime() / 1000);
    }
    if (spec.kind === 'weekly') {
      const days = Array.isArray(spec.daysOfWeek) ? spec.daysOfWeek : [];
      if (!days.length) return null;
      for (let off = 0; off <= 7; off++) {
        const d = new Date(now);
        d.setDate(now.getDate() + off);
        d.setHours(hh, mm, 0, 0);
        if (days.includes(d.getDay()) && d.getTime() > now.getTime()) {
          return Math.floor(d.getTime() / 1000);
        }
      }
      return null;
    }
    if (spec.kind === 'monthly') {
      const dom = clamp(Number(spec.dayOfMonth) || 1, 1, 31);
      for (let mOff = 0; mOff < 14; mOff++) {
        const y = now.getFullYear() + Math.floor((now.getMonth() + mOff) / 12);
        const m = (now.getMonth() + mOff) % 12;
        const maxD = new Date(y, m + 1, 0).getDate();
        const d = new Date(y, m, Math.min(dom, maxD), hh, mm, 0, 0);
        if (d.getTime() > now.getTime()) return Math.floor(d.getTime() / 1000);
      }
      return null;
    }
    if (spec.kind === 'once') {
      return spec.onceAt && spec.onceAt > nowSec ? spec.onceAt : null;
    }
    return null;
  }

  function toDatetimeLocalValue(ts) {
    const d = new Date((ts || (Math.floor(Date.now() / 1000) + 3600)) * 1000);
    const pad = (n) => String(n).padStart(2, '0');
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }

  function openScheduledConversation(convId) {
    if (!convId) return;
    setView('chat');
    openConversation(convId);
  }

  function renderSchedulesPage() {
    const inner = refs.schedPage?.firstChild;
    if (!inner) return;
    renderSchedulesNav();

    const tasks = AI.schedules || [];
    const activeTasks = tasks.filter((t) => t.enabled);
    const nextUp = activeTasks
      .filter((t) => t.nextRunAt)
      .sort((a, b) => a.nextRunAt - b.nextRunAt)[0] || null;

    const head = h('div.ai-conn-head', null,
      h('div.ai-conn-head-txt', null,
        h('div.ai-conn-eyebrow', null, 'Automações'),
        h('h1', null, 'Agendados'),
        h('p', null, `Tarefas que rodam sozinhas enquanto o Solas estiver aberto.${nextUp ? ` A próxima é ${nextUp.name}, ${fmtFutureTime(nextUp.nextRunAt).replace(/ /g, '\u00a0')}.` : ''}`),
      ),
      h('div.ai-conn-head-acts', null,
        h('button.ai-conn-btn.primary', { onclick: () => openScheduleModal() },
          svg(ICONS.plus), h('span', null, 'Novo agendamento')),
      ),
    );

    const nodes = [head];

    // Aviso suave se nenhuma assinatura estiver conectada
    if (!connectedAccounts().length) {
      nodes.push(
        h('div.ai-sched-banner', null,
          svg(ICONS.triangleAlert),
          h('div.ai-sched-banner-txt', null,
            h('b', null, 'Conecte uma assinatura de IA para executar agendamentos'),
            h('span', null, 'Você já pode criar e organizar suas tarefas agora, mas elas precisam de uma conta Claude Code, Codex ou Antigravity conectada para rodar.'),
          ),
          h('button.ai-conn-btn.ghost', { onclick: () => openAccountsModal() }, h('span', null, 'Conectar conta')),
        ),
      );
    }

    if (tasks.length) {
      // Barra de busca e filtros
      const qInput = h('input', {
        type: 'text',
        value: AI.schedQuery,
        placeholder: 'Buscar agendamentos',
        spellcheck: 'false',
        oninput: (e) => {
          AI.schedQuery = e.target.value;
          const listWrap = inner.querySelector('.ai-sched-list-slot');
          if (listWrap) renderSchedulesListInto(listWrap);
        },
        onkeydown: (e) => {
          if (e.key === 'Escape' && AI.schedQuery) {
            AI.schedQuery = '';
            qInput.value = '';
            const listWrap = inner.querySelector('.ai-sched-list-slot');
            if (listWrap) renderSchedulesListInto(listWrap);
            e.stopPropagation();
          }
        },
      });

      const filters = [
        { id: 'all', label: 'Todos', count: tasks.length },
        { id: 'active', label: 'Ativos', count: activeTasks.length },
        { id: 'paused', label: 'Pausados', count: tasks.filter((t) => !t.enabled).length },
        { id: 'error', label: 'Com erro', count: tasks.filter((t) => t.lastStatus === 'error').length },
      ].filter((f) => f.count || f.id === 'all' || f.id === AI.schedFilter);
      const filterPills = h('div.ai-conn-cats', null,
        ...filters.map((f) =>
          h(`button.ai-cat-pill${AI.schedFilter === f.id ? '.cur' : ''}`, {
            onclick: () => {
              AI.schedFilter = f.id;
              renderSchedulesPage();
            },
          }, h('span', null, f.label), f.count > 0 ? h('em.ai-sched-fc', null, String(f.count)) : null),
        ),
      );

      nodes.push(
        h('div.ai-conn-toolbar', null,
          h('div.ai-conn-search-row', null, h('div.ai-conn-search', null, svg(ICONS.search), qInput)),
          filterPills,
        ),
      );

      const listSlot = h('div.ai-sched-list-slot');
      renderSchedulesListInto(listSlot);
      nodes.push(listSlot);

      // Modelos rápidos (compacto no rodapé)
      nodes.push(
        h('div.ai-conn-sec', null,
          h('div.ai-conn-sec-hd', null,
            h('span.ai-conn-sec-lbl', null, 'Modelos prontos'),
          ),
          h('div.ai-sched-tpl-strip', null,
            ...SCHED_TEMPLATES.filter((t) => !t.blank).map((tpl) =>
              h('button.ai-sched-tpl-pill', {
                title: tpl.desc,
                onclick: () => openScheduleModal({ template: tpl }),
              }, svg(ICONS[tpl.icon] || ICONS.sparkles), h('span', null, tpl.name), h('small', null, tpl.badge)),
            ),
          ),
        ),
      );
    } else {
      // Estado inicial inspirador + Galeria de templates
      nodes.push(
        h('div.ai-sched-empty', null,
          h('div.ai-sched-empty-ico', null, svg(ICONS.calendarClock)),
          h('h2', null, 'Nenhuma tarefa agendada ainda'),
          h('p', null, 'Escolha um modelo pronto abaixo ou crie sua primeira automação personalizada em segundos.'),
        ),
        h('div.ai-conn-sec', null,
          h('div.ai-conn-sec-hd', null,
            h('span.ai-conn-sec-lbl', null, 'Começar com um modelo'),
          ),
          h('div.ai-sched-tpl-grid', null,
            ...SCHED_TEMPLATES.map((tpl) =>
              h('button.ai-sched-tpl-card', {
                onclick: () => openScheduleModal(tpl.blank ? null : { template: tpl }),
              },
                h('div.ai-sched-tpl-top', null,
                  h('span.ai-sched-tpl-ico', null, svg(ICONS[tpl.icon] || ICONS.sparkles)),
                  h('span.ai-sched-tpl-badge', null, tpl.badge),
                ),
                h('div.ai-sched-tpl-name', null, tpl.name),
                h('div.ai-sched-tpl-desc', null, tpl.desc),
              ),
            ),
          ),
        ),
      );
    }

    inner.replaceChildren(...nodes);
  }

  function renderSchedulesListInto(container) {
    container.replaceChildren();
    const q = (AI.schedQuery || '').trim().toLowerCase();
    const filtered = (AI.schedules || []).filter((t) => {
      if (AI.schedFilter === 'active' && !t.enabled) return false;
      if (AI.schedFilter === 'paused' && t.enabled) return false;
      if (AI.schedFilter === 'error' && t.lastStatus !== 'error') return false;
      if (q) {
        const hay = `${t.name} ${t.prompt} ${fmtScheduleSummary(t.schedule)}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });

    if (!filtered.length) {
      container.append(
        h('div.ai-sched-no-match', null,
          svg(ICONS.search),
          h('span', null, 'Nenhum agendamento corresponde ao filtro atual.'),
          (AI.schedQuery || AI.schedFilter !== 'all')
            ? h('button.ai-conn-btn.ghost', {
                onclick: () => { AI.schedQuery = ''; AI.schedFilter = 'all'; renderSchedulesPage(); },
              }, h('span', null, 'Limpar filtros'))
            : null,
        ),
      );
      return;
    }

    const list = h('div.ai-ls');
    filtered.forEach((t) => list.append(buildScheduleCard(t)));
    container.append(list);
  }

  function buildScheduleCard(t) {
    const isRunning = AI.runningScheduleIds.has(t.id) || t.lastStatus === 'running';
    const acc = findAccount(t.accountId) || connectedAccounts()[0] || null;
    const owner = findAgent(t.agentId);
    const open = AI.schedExpandedRuns.has(t.id);
    const runs = Array.isArray(t.runs) ? t.runs : [];
    const failed = !isRunning && t.lastStatus === 'error';
    const act = (icon, label, onClick, cls = '') =>
      h(`button.ai-ls-ib${cls}`, { type: 'button', title: label, 'aria-label': label, onclick: onClick }, svg(icon));

    // Quem faz já diz o modelo; a pasta só aparece quando é um projeto.
    const who = owner ? owner.name
      : t.agentId ? 'Agente removido'
        : findModelInfo(acc, t.model)?.name || t.model || '';
    const sub = [['cron', 'event'].includes(t.schedule?.kind) ? fmtScheduleSummary(t.schedule) : fmtScheduleSummary(t.schedule).replace(' · ', ' às '), who, findProject(t.projectId)?.name,
      t.permMode === 'readonly' ? 'só leitura' : ''].filter(Boolean).join(' · ');

    const side = isRunning ? h('span.ai-ls-side.live', null, 'Rodando')
      : !t.enabled ? h('span.ai-ls-side', null, 'Pausado')
        : t.schedule?.kind === 'event' ? h('span.ai-ls-side', { title: Work.trigError(t) }, Work.trigState(t))
        : h('span.ai-ls-side', { title: t.nextRunAt ? fmtDateTimeShort(t.nextRunAt) : '' }, t.nextRunAt ? fmtFutureTime(t.nextRunAt) : 'Sem próxima');

    const acts = AI.schedConfirmDel === t.id
      ? h('div.ai-ls-acts.on', null,
          UI.button('Excluir', { size: 'sm', variant: 'danger', onClick: () => {
            AI.schedConfirmDel = '';
            aiSend('deleteSchedule', { id: t.id });
            Sound.play('close');
            toast('Agendamento excluído');
          } }),
          UI.button('Cancelar', { size: 'sm', variant: 'ghost', onClick: () => { AI.schedConfirmDel = ''; renderSchedulesPage(); } }))
      : h('div.ai-ls-acts', null,
          isRunning
            ? act(ICONS.stopSquare, 'Parar', () => { aiSend('stopScheduleRun', { id: t.id }); Sound.play('click'); })
            : act(ICONS.play, 'Rodar agora', () => aiSend('runScheduleNow', { id: t.id })),
          act(ICONS.pencil, 'Editar', () => openScheduleModal({ task: t })),
          act(ICONS.trash, 'Excluir', () => { AI.schedConfirmDel = t.id; renderSchedulesPage(); }, '.danger'));

    const ico = isRunning ? h('span.ai-ls-ico', null, h('span.ai-spinner'))
      : owner ? makeAgentAvatarEl(owner, 'sm')
        : h('span.ai-ls-ico', null, svg(acc ? providerIcon(acc.provider) : ICONS.calendarClock));

    const item = h(`div.ai-ls-item${t.enabled ? '' : '.off'}${open ? '.open' : ''}`, null,
      h('div.ai-ls-row', null,
        h('button.ai-ls-main', {
          type: 'button', 'aria-expanded': String(open),
          onclick: () => {
            if (open) AI.schedExpandedRuns.delete(t.id); else AI.schedExpandedRuns.add(t.id);
            renderSchedulesPage();
          },
        }, ico, h('span.ai-ls-txt', null,
          h('b', null, t.name),
          h('small', null, failed ? h('em.err', null, `Falhou ${fmtRelTime(t.lastRunAt).replace(/^(\d+[a-z])/, 'há $1')}`) : null, failed ? ' · ' : null, sub))),
        h('div.ai-ls-end', null, side, acts),
        UI.toggle(!!t.enabled, (val) => aiSend('toggleSchedule', { id: t.id, enabled: val }), { label: 'Ligado' })));
    if (!open) return item;

    item.append(h('div.ai-ls-more', null,
      h('p.ai-ls-prompt', null, t.prompt),
      t.enabled && t.schedule?.kind === 'event' && Work.trigError(t) ? h('div.ai-ls-err', null, svg(ICONS.triangleAlert), h('span', null, Work.trigError(t))) : null,
      failed && t.lastError ? h('div.ai-ls-err', null, svg(ICONS.triangleAlert), h('span', null, t.lastError)) : null,
      h('div.ai-ls-cap', null, h('span', null, runs.length ? 'Últimas execuções' : 'Ainda não rodou'),
        runs.length ? h('button.ai-fm-link', { type: 'button', onclick: () => { aiSend('clearScheduleRuns', { id: t.id }); toast('Histórico limpo'); } }, 'Limpar') : null),
      runs.length ? h('div.ai-ls-runs', null, ...runs.map((r) => {
        const cls = r.status === 'ok' ? 'ok' : r.status === 'error' ? 'err' : 'muted';
        return h('button.ai-ls-run', {
          type: 'button', disabled: !r.convId,
          title: [r.convId ? 'Abrir conversa' : '', r.model, r.trigger === 'manual' ? 'rodada na mão' : ''].filter(Boolean).join(' · '),
          onclick: () => openScheduledConversation(r.convId),
        }, h(`i.${cls}`), h('time', null, fmtDateTimeShort(r.startedAt)),
          h('span', null, r.error || r.summary || (r.status === 'stopped' ? 'Interrompida' : 'Concluída sem texto')),
          h('small', null, fmtDurationMs(r.durationMs)));
      })) : null));
    return item;
  }

  /* ───────────────────────────── Modal Criar / Editar Agendamento ───────────────────────────── */

  function openScheduleModal(opts = null) {
    closePopover(); closeCtx();
    closeModal();

    const existing = opts?.task || null;
    const src = existing || opts?.template || {};
    const defAcc = findAccount(existing?.accountId || AI.selectedAccountId) || connectedAccounts()[0] || null;
    const s = src.schedule || {};
    const inOneHour = Math.floor(Date.now() / 1000) + 3600;

    AI.schedModal = {
      id: existing?.id || '',
      isEdit: !!existing,
      _adv: false,
      name: src.name || '',
      prompt: src.prompt || '',
      enabled: existing ? !!existing.enabled : true,
      schedule: {
        kind: s.kind || 'daily',
        intervalValue: s.intervalValue || 30,
        intervalUnit: s.intervalUnit || 'minutes',
        timeHhmm: s.timeHhmm || '09:00',
        daysOfWeek: Array.isArray(s.daysOfWeek) ? [...s.daysOfWeek] : [1, 2, 3, 4, 5],
        dayOfMonth: s.dayOfMonth || 1,
        onceAt: s.onceAt || inOneHour,
        cronExpr: s.cronExpr || '0 9 * * 1-5',
        event: s.event ? structuredClone(s.event) : null,
      },
      agentId: existing ? existing.agentId || '' : opts?.agentId || '',
      ownBrain: !!(existing?.agentId && existing.accountId),
      accountId: defAcc?.id || '',
      model: existing?.model || AI.selectedModel || defAcc?.models?.[0]?.id || '',
      effort: existing?.effort || AI.draftEffort || 'medium',
      projectId: existing?.projectId || AI.activeProjectId || '',
      cwd: existing?.cwd || AI.draftCwd || AI.defaultCwd || '',
      permMode: src.permMode || 'agent',
      sessionMode: src.sessionMode || 'new',
      notifyOnDone: existing ? existing.notifyOnDone !== false : true,
    };

    openEditor('schedule', {
      title: existing ? 'Editar agendamento' : 'Novo agendamento',
      state: AI.schedModal,
      render: renderScheduleModalBody,
      save: () => submitScheduleModal(false),
      actions: () => [
        UI.button('Cancelar', { variant: 'ghost', onClick: () => AI.modalEl?._tryClose() }),
        UI.button('Salvar e testar', { title: 'Salva e já roda uma vez agora', onClick: () => submitScheduleModal(true) }),
        UI.button(existing ? 'Salvar' : 'Agendar', { variant: 'primary', title: 'Ctrl+Enter', onClick: () => submitScheduleModal(false) }),
      ],
    });
  }

  function submitScheduleModal(runNow = false) {
    const m = AI.schedModal;
    if (!m) return;
    const sp = m.schedule;
    if (!m.name.trim()) { fmInvalid('name', 'Dê um nome ao agendamento'); return; }
    if (!m.prompt.trim()) { fmInvalid('prompt', 'Escreva o que a IA deve fazer'); return; }
    if (sp.kind === 'weekly' && !sp.daysOfWeek.length) { fmInvalid('when', 'Escolha pelo menos um dia'); return; }
    if (sp.kind === 'cron' && !cronOk(sp)) { fmInvalid('when', 'O cron precisa de 5 campos, ex.: 0 9 * * 1-5'); return; }
    const evBad = sp.kind === 'event' && Work.evBad(sp.event);
    if (evBad) { fmInvalid('when', evBad); return; }
    if (sp.kind === 'once' && !m.isEdit && !clientPreviewNextRun(sp)) { fmInvalid('when', 'Escolha um horário que ainda não passou'); return; }
    const byAgent = m.agentId && !m.ownBrain;
    editorSend(m.isEdit ? 'updateSchedule' : 'createSchedule', {
      id: m.id,
      name: m.name.trim(),
      prompt: m.prompt.trim(),
      enabled: m.enabled,
      schedule: sp,
      agentId: m.agentId,
      accountId: byAgent ? '' : m.accountId,
      model: byAgent ? '' : m.model,
      effort: m.effort,
      projectId: m.agentId ? '' : m.projectId,
      cwd: m.agentId || m.projectId ? '' : m.cwd,
      permMode: m.permMode,
      sessionMode: m.sessionMode,
      notifyOnDone: m.notifyOnDone,
      runNow,
    });
  }

  const cronOk = (sp) => sp.cronExpr.trim().split(/\s+/).length === 5;

  function makeKitTimePicker(hhmm, onChange) {
    const [curH, curM] = String(hhmm || '09:00').split(':').map((x) => parseInt(x, 10) || 0);
    const pad = (n) => String(n).padStart(2, '0');
    const hourOpts = Array.from({ length: 24 }, (_, i) => [pad(i), `${pad(i)}h`]);
    const minValues = Array.from({ length: 12 }, (_, i) => i * 5);
    if (!minValues.includes(curM)) { minValues.push(curM); minValues.sort((a, b) => a - b); }
    const minOpts = minValues.map((mv) => [pad(mv), `${pad(mv)}m`]);
    let hStr = pad(curH), mStr = pad(curM);
    const hSel = UI.select(hourOpts, hStr, (v) => { hStr = v; onChange(`${hStr}:${mStr}`); }, { width: 82, label: 'Hora' });
    const mSel = UI.select(minOpts, mStr, (v) => { mStr = v; onChange(`${hStr}:${mStr}`); }, { width: 82, label: 'Minuto' });
    return h('div.ai-sched-time-pair', null, hSel, h('span.ai-sched-colon', null, ':'), mSel);
  }

  function makeKitStepper(value, { min = 1, max = 999, onChange }) {
    let cur = clamp(Number(value) || min, min, max);
    const input = h('input', {
      type: 'text',
      inputmode: 'numeric',
      value: String(cur),
      spellcheck: 'false',
      oninput: () => {
        const parsed = parseInt(input.value.replace(/\D/g, ''), 10);
        if (!Number.isNaN(parsed)) {
          cur = clamp(parsed, min, max);
          onChange(cur);
        }
      },
      onblur: () => { input.value = String(cur); },
    });
    const bump = (delta) => {
      cur = clamp(cur + delta, min, max);
      input.value = String(cur);
      Sound.play('tick');
      onChange(cur);
    };
    return h('div.ai-sched-stepper.field', null,
      h('button.ai-sched-step-btn', { type: 'button', 'aria-label': 'Diminuir', onclick: () => bump(-1) }, '−'),
      input,
      h('button.ai-sched-step-btn', { type: 'button', 'aria-label': 'Aumentar', onclick: () => bump(1) }, '+'),
    );
  }

  // "Repete [toda semana] às [09h]:[00m]": a frequência se lê como uma frase.
  function buildWhen(m, render) {
    const sp = m.schedule;
    const status = h('div.ai-fm-when-st');
    const paint = () => {
      if (sp.kind === 'event') {
        const bad = Work.evBad(sp.event);
        status.classList.toggle('bad', !!bad);
        status.replaceChildren(svg(bad ? ICONS.triangleAlert : ICONS.zap), h('span', null, bad || 'Vigiar não gasta cota. Funciona com o Solas aberto, até 12 vezes por hora'));
        return;
      }
      const next = sp.kind === 'cron' ? null : clientPreviewNextRun(sp);
      const bad = sp.kind === 'cron' ? !cronOk(sp) : !next;
      const txt = sp.kind === 'cron'
        ? (bad ? 'Faltam campos: minuto, hora, dia, mês e dia da semana' : 'Segue o relógio deste PC')
        : next
          ? `Próxima: ${fmtFutureTime(next).startsWith('em ') ? `${fmtDateTimeShort(next)}, ` : ''}${fmtFutureTime(next)}`
          : (sp.kind === 'weekly' ? 'Escolha pelo menos um dia' : 'Esse horário já passou');
      status.classList.toggle('bad', bad);
      status.replaceChildren(svg(bad ? ICONS.triangleAlert : ICONS.clock), h('span', null, txt));
    };
    const word = (t) => h('span.ai-fm-w', null, t);
    const time = () => makeKitTimePicker(sp.timeHhmm, (v) => { sp.timeHhmm = v; paint(); });
    const line = [UI.select([
      ['daily', 'Todo dia'],
      ['weekly', 'Toda semana'],
      ['monthly', 'Todo mês'],
      ['interval', 'A cada'],
      ['once', 'Uma vez só'],
      ['event', 'Quando acontecer'],
      ['cron', 'Cron', { hint: 'avançado' }],
    ], sp.kind, (v) => { sp.kind = v; render(); }, { width: 164, label: 'Frequência' })];
    let extra = null;

    if (sp.kind === 'event') {
      const w = Work.whenFields(sp, render, paint);
      line.push(...w.line);
      extra = w.extra;
    } else if (sp.kind === 'daily') line.push(word('às'), time());
    else if (sp.kind === 'weekly') {
      line.push(word('às'), time());
      const set = (days) => { sp.daysOfWeek = days; render(); };
      extra = h('div.ai-fm-picks', null,
        ...SCHED_DAYS.map((d) => {
          const on = sp.daysOfWeek.includes(d.id);
          const b = fmPick(on, () => set(on ? sp.daysOfWeek.filter((x) => x !== d.id) : [...sp.daysOfWeek, d.id].sort((a, c) => a - c)), d.short);
          b.title = d.full;
          return b;
        }),
        h('button.ai-fm-link', { type: 'button', onclick: () => set(sp.daysOfWeek.join() === '1,2,3,4,5' ? [0, 1, 2, 3, 4, 5, 6] : [1, 2, 3, 4, 5]) },
          sp.daysOfWeek.join() === '1,2,3,4,5' ? 'Todos os dias' : 'Só dias úteis'));
    } else if (sp.kind === 'monthly') {
      line.push(word('no dia'), makeKitStepper(sp.dayOfMonth, { min: 1, max: 31, onChange: (v) => { sp.dayOfMonth = v; paint(); } }), word('às'), time());
    } else if (sp.kind === 'interval') {
      line.push(makeKitStepper(sp.intervalValue, { min: 1, max: 999, onChange: (v) => { sp.intervalValue = v; paint(); } }),
        UI.select([['minutes', 'minutos'], ['hours', 'horas'], ['days', 'dias']], sp.intervalUnit, (v) => { sp.intervalUnit = v; paint(); }, { width: 112, label: 'Unidade' }));
    } else if (sp.kind === 'once') {
      const pad = (n) => String(n).padStart(2, '0');
      const key = (d) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
      const cur = new Date(sp.onceAt * 1000), today = new Date();
      const days = Array.from({ length: 60 }, (_, i) => {
        const d = new Date(today.getFullYear(), today.getMonth(), today.getDate() + i);
        const wd = d.toLocaleDateString('pt-BR', { weekday: 'short' }).replace('.', '');
        return [key(d), i === 0 ? 'Hoje' : i === 1 ? 'Amanhã' : `${wd}, ${pad(d.getDate())}/${pad(d.getMonth() + 1)}`];
      });
      let day = key(cur), hhmm = `${pad(cur.getHours())}:${pad(cur.getMinutes())}`;
      if (!days.some((x) => x[0] === day)) days.unshift([day, cur.toLocaleDateString('pt-BR')]);
      const commit = () => { sp.onceAt = Math.floor(new Date(`${day}T${hhmm}:00`).getTime() / 1000); paint(); };
      line.push(UI.select(days, day, (v) => { day = v; commit(); }, { width: 136, label: 'Data' }), word('às'), makeKitTimePicker(hhmm, (v) => { hhmm = v; commit(); }));
    } else {
      const f = UI.field({ value: sp.cronExpr, placeholder: '0 9 * * 1-5', onInput: (v) => { sp.cronExpr = v; paint(); } });
      f.classList.add('ai-sched-cron-field');
      line.push(f);
    }
    paint();
    return fmBlock('when', 'Quando', h('div.ai-fm-when', null, ...line), extra, status);
  }

  function renderScheduleModalBody() {
    if (!AI.modalEl || AI.modalEl._kind !== 'schedule' || !AI.schedModal) return;
    UI.closeDropdown(true);
    const bodyEl = AI.modalEl._body;
    const m = AI.schedModal;
    const render = renderScheduleModalBody;
    const owner = findAgent(m.agentId);
    const byAgent = m.agentId && !m.ownBrain;
    const own = (id) => { m.agentId = id; m.ownBrain = false; render(); };

    const where = UI.select([
      ['', m.cwd ? folderBasename(m.cwd) : 'Pasta pessoal', { icon: ICONS.folder }],
      ...(AI.projects || []).map((p) => [p.id, p.name, { icon: ICONS[p.icon] || ICONS.folder, hint: 'Projeto' }]),
      ['+', 'Escolher outra pasta…', { icon: ICONS.folderPlus }],
    ], m.projectId || '', (v) => {
      if (v === '+') { aiSend('pickScheduleFolder', { current: m.cwd || AI.defaultCwd || '' }); render(); return; }
      m.projectId = v;
    }, { width: 220, label: 'Pasta de trabalho' });

    bodyEl.replaceChildren(...[
      h('div.ai-fm-block', { 'data-f': 'name' },
        fmText('ai-fm-title', { value: m.name, placeholder: 'Nome do agendamento', onInput: (v) => { m.name = v; } })),
      fmBlock('prompt', 'O que fazer', fmArea({
        value: m.prompt,
        placeholder: 'Ex.: Leia meus e-mails não lidos e a agenda de hoje e me mande um resumo em tópicos.',
        onInput: (v) => { m.prompt = v; },
      })),
      buildWhen(m, render),
      (AI.agents || []).length || m.agentId ? fmBlock('who', 'Quem faz',
        h('div.ai-fm-picks', null,
          fmPick(!m.agentId, () => own(''), svg(ICONS.sparkles), h('span', null, 'Conversa comum')),
          ...(AI.agents || []).map((a) => fmPick(m.agentId === a.id, () => own(a.id), makeAgentAvatarEl(a, 'xs'), h('span', null, a.name))),
          m.agentId && !owner ? fmPick(true, () => {}, svg(ICONS.bot), h('span', null, 'Agente removido')) : null),
        owner ? h('small.ai-fm-hint', null, `Usa o modelo e a memória de ${owner.name}. O resultado chega na conversa com ${owner.name}.`) : null) : null,
      h('div.ai-fm-rows', null,
        byAgent ? null : fmRow('Modelo', '', ...fmModel(m, render)),
        m.agentId ? null : fmRow('Pasta de trabalho', '', where),
        fmPerm(m, render)),
      fmMore(m, () => `${m.sessionMode === 'reuse' ? 'sempre a mesma conversa' : 'conversa nova a cada vez'} · ${m.notifyOnDone ? 'avisa ao terminar' : 'sem aviso'}`,
        fmRow('Conversa', 'Na mesma conversa a IA lembra das vezes anteriores',
          UI.seg([['new', 'Nova a cada vez'], ['reuse', 'Sempre a mesma']], m.sessionMode, (v) => { m.sessionMode = v; }, { size: 'sm' })),
        fmToggle('Avisar ao terminar', 'Notificação com um som curto', m.notifyOnDone, (v) => { m.notifyOnDone = v; })),
    ].filter(Boolean));
  }

  /* ───────────────────────────── Servidor (VPS / Solas AI Hub) ───────────────────────────── */

  function fmtAgo(sec) {
    if (!sec) return 'nunca';
    const d = Math.max(0, Date.now() / 1000 - sec);
    if (d < 60) return 'agora';
    if (d < 3600) return `há ${Math.floor(d / 60)} min`;
    if (d < 86400) return `há ${Math.floor(d / 3600)} h`;
    return new Date(sec * 1000).toLocaleDateString('pt-BR');
  }

  function renderServerLog() {
    const box = refs.srvPage?.querySelector('.ai-srv-log');
    if (!box) return;
    const items = AI.srvLog || [];
    box.hidden = !items.length;
    box.replaceChildren(...items.map((l) => h(`div.ai-srv-log-row.${l.step === 'error' ? 'err' : 'ok'}`, null,
      svg(l.step === 'error' ? ICONS.triangleAlert : ICONS.check), h('span', null, l.msg))));
  }

  /* ───────── Páginas de ajuste (Servidor e Configurações): linhas simples à vista, o resto em dobras ───────── */

  // Repinta sem tirar o cursor de quem está digitando e sem fechar um menu aberto.
  function repaintPage(inner, again, ...kids) {
    clearTimeout(inner._later);
    if (inner.querySelector('.select.open')) { inner._later = setTimeout(again, 400); return; }
    const a = inner.contains(document.activeElement) ? document.activeElement : null;
    const key = a?.dataset.k;
    const pos = key ? [a.selectionStart, a.selectionEnd, a.scrollTop] : null;
    inner.replaceChildren(...kids.flat().filter(Boolean));
    const el = key ? inner.querySelector(`[data-k="${key}"]`) : null;
    if (!el) return;
    el.focus({ preventScroll: true });
    try { el.setSelectionRange(pos[0], pos[1]); } catch {}
    el.scrollTop = pos[2];
  }

  // Dobra: título à esquerda, resumo do conteúdo à direita. Lembra se estava aberta.
  function pgFold(id, title, digest, ...kids) {
    const open = AI.pgOpen || (AI.pgOpen = {});
    const sum = h('small', null, digest());
    return h('details.ai-fm-more.ai-pg-fold', {
      open: !!open[id],
      ontoggle: (e) => { open[id] = e.target.open; sum.textContent = digest(); },
    }, h('summary', null, svg(ICONS.chevronRight), h('span', null, title), sum),
      h('div.ai-pg-fold-in', null, ...kids.flat().filter(Boolean)));
  }
  const pgSec = (title, ...kids) => h('section.ai-pg-sec', null, h('h2', null, title), ...kids);

  function renderServerPage() {
    const inner = refs.srvPage?.firstChild;
    if (!inner) return;
    const st = AI.srv;
    if (!st) { inner.replaceChildren(h('div.ai-set-loading', null, h('span.ai-spinner'))); return; }
    const c = st.cfg || {};
    const busy = !!st.busy;
    const connected = !!c.connected;
    const info = c.info || {};
    const hs = c.hubStatus || {};
    const alive = connected && !!hs.alive;
    const saved = {
      name: c.name || '', host: c.host || '', port: String(c.port || 22), user: c.user || 'root',
      keyMode: c.keyMode || 'solas', keyPath: c.keyPath || '',
    };
    const draft = AI.srvDraft || (AI.srvDraft = { ...saved });
    const persist = (from) => aiSend('serverSave', {
      ...from, port: parseInt(from.port, 10) || 22,
      syncAccounts: c.syncAccounts !== false, syncConnections: c.syncConnections !== false,
    });
    const copy = (txt) => { navigator.clipboard?.writeText(txt); toast('Copiado'); Sound.play('tick'); };
    const fmtWhen = (ts) => ts ? new Date(ts * 1000).toLocaleString('pt-BR', { weekday: 'short', day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' }) : '';

    // ── Topo: o estado em uma frase
    const nRun = (hs.running || []).length;
    const state = busy ? ['busy', 'Trabalhando…']
      : alive ? ['ok', 'No ar']
        : connected ? (c.hubStatus ? ['bad', 'Hub parado'] : ['', 'Verificando…'])
          : c.host ? ['bad', 'Não conectado'] : null;
    const line = alive
      ? [nRun ? `${nRun} ${nRun === 1 ? 'tarefa rodando' : 'tarefas rodando'}` : 'Nada rodando agora',
          hs.queued ? `${hs.queued} na fila` : '', hs.nextRunAt ? `próximo agendado ${fmtWhen(hs.nextRunAt)}` : ''].filter(Boolean).join(' · ')
      : connected
        ? (c.hubStatus ? 'O servidor está ligado, mas o Hub não responde. Reinstalar costuma resolver.' : 'Lendo o estado do servidor.')
        : 'Ligue um servidor Linux seu e os agentes continuam trabalhando com o PC desligado.';
    const install = () => { persist(draft); AI.srvLog = []; renderServerLog(); setTimeout(() => aiSend('serverConnect'), 60); };
    const head = h('div.ai-conn-head', null,
      h('div.ai-conn-head-txt', null,
        h('div.ai-pg-title', null, h('h1', null, connected ? (c.name || 'Servidor') : 'Servidor'),
          state ? h(`span.ai-pg-st${state[0] ? '.' + state[0] : ''}`, { role: 'status' }, state[0] === 'busy' ? h('span.ai-voice-spin') : h('i'), state[1]) : null),
        h('p', null, line)),
      connected ? h('div.ai-conn-head-acts', null,
        c.hubStatus && !alive ? UI.button('Reinstalar Hub', { variant: 'primary', disabled: busy, onClick: install }) : null,
        UI.iconButton(ICONS.rotateCw, { label: 'Atualizar', onClick: () => aiSend('serverRefresh') })) : null);

    // ── Endereço e chave (na configuração inicial e na dobra "Acesso")
    const needHost = [];
    const syncHost = () => needHost.forEach((b) => { b.disabled = busy || !draft.host.trim(); });
    const fld = (key, label, placeholder) => {
      const f = UI.field({ placeholder, value: draft[key], onInput: (v) => { draft[key] = v; syncHost(); } });
      f.input.dataset.k = key;
      f.input.setAttribute('aria-label', label);
      return h(`div.ai-srv-f.${key}`, null, h('small', null, label), f);
    };
    const address = h('div.ai-srv-grid', null,
      fld('host', 'Endereço', '203.0.113.10'), fld('user', 'Usuário', 'root'), fld('port', 'Porta', '22'), fld('name', 'Apelido', 'Minha VPS'));
    const pub = st.pubKey || '';
    const authCmd = pub ? `mkdir -p ~/.ssh && echo '${pub}' >> ~/.ssh/authorized_keys && chmod 700 ~/.ssh && chmod 600 ~/.ssh/authorized_keys` : '';
    const key = h('div.ai-srv-key', null,
      UI.seg([['solas', 'Chave do Solas'], ['custom', 'Minha chave']], draft.keyMode, (v) => {
        draft.keyMode = v;
        if (v === 'solas' && !pub) aiSend('serverGenKey');
        renderServerPage();
      }, { size: 'sm' }),
      ...(draft.keyMode === 'custom'
        ? [fld('keyPath', 'Caminho do arquivo da chave', 'C:\\Users\\voce\\.ssh\\id_ed25519')]
        : pub
          ? [h('p.ai-fm-hint', null, 'Cole este comando uma vez no terminal do servidor. Ele libera a entrada do Solas.'),
              h('div.ai-srv-code', null, h('code', null, authCmd), UI.iconButton(ICONS.copy, { label: 'Copiar comando', size: 'sm', onClick: () => copy(authCmd) }))]
          : [h('p.ai-fm-hint', null, 'O Solas cria uma chave só para este servidor.'),
              UI.button('Gerar chave', { icon: ICONS.lock, onClick: () => aiSend('serverGenKey') })]));
    const hostBtn = (label, opts) => { const b = UI.button(label, opts); needHost.push(b); return b; };
    const testBtn = () => hostBtn('Testar conexão', { variant: connected ? '' : 'ghost', onClick: () => { persist(draft); AI.srvLog = []; renderServerLog(); setTimeout(() => aiSend('serverTest'), 60); } });

    // ── Remover (confirmação na própria linha)
    const rm = h('div.ai-srv-rm');
    const rmDo = (wipe) => { AI.srvDraft = null; aiSend('serverRemove', { wipe }); };
    const rmIdle = () => rm.replaceChildren(UI.button('Remover servidor', {
      variant: 'ghost', icon: ICONS.trash, disabled: busy,
      onClick: () => rm.replaceChildren(
        h('span', null, 'Apagar também os logins que estão no servidor?'),
        UI.button('Apagar e remover', { variant: 'danger', size: 'sm', onClick: () => rmDo(true) }),
        UI.button('Só remover', { size: 'sm', onClick: () => rmDo(false) }),
        UI.button('Cancelar', { variant: 'ghost', size: 'sm', onClick: rmIdle })),
    }));
    rmIdle();

    // ── O que vai para o servidor
    const syncRows = [
      fmToggle('Enviar assinaturas', 'Logins do Claude Code, Codex e Antigravity, para usar seus planos lá', c.syncAccounts !== false, (v) => { c.syncAccounts = v; persist(saved); }),
      fmToggle('Enviar conexões', 'Acesso aos apps conectados, como Google, Instagram e bancos', c.syncConnections !== false, (v) => { c.syncConnections = v; persist(saved); }),
    ];
    const syncWarn = h('p.ai-fm-hint', null, 'Os logins viajam criptografados, mas quem tem acesso root ao servidor consegue ler. Use só um servidor que é seu.');
    const log = h('div.ai-srv-log', { hidden: true, 'aria-live': 'polite' });
    const err = c.lastError && !busy ? h('div.ai-ls-err', { role: 'alert' }, svg(ICONS.triangleAlert), h('span', null, c.lastError)) : null;

    if (!connected) {
      const step = (n, title, ...kids) => h('section.ai-srv-step', null, h('i', null, String(n)), h('div', null, h('h2', null, title), ...kids));
      repaintPage(inner, renderServerPage,
        head, err,
        step(1, 'Onde ele está', address),
        step(2, 'Autorize o Solas', key),
        step(3, 'O que os agentes podem usar lá', h('div.ai-fm-rows', null, ...syncRows), syncWarn),
        h('div.ai-srv-go', null,
          hostBtn('Conectar servidor', { variant: 'primary', onClick: install }), testBtn(),
          c.host ? rm : null),
        log);
      syncHost();
      renderServerLog();
      return;
    }

    // ── Tarefa avulsa
    const hubAccs = AI.accounts.filter((a) => ['claude', 'codex', 'antigravity'].includes(a.provider));
    if (!AI.srvJob) AI.srvJob = { prompt: '', accountId: hubAccs.some((a) => a.id === AI.selectedAccountId) ? AI.selectedAccountId : (hubAccs[0]?.id || '') };
    const job = AI.srvJob;
    const runJob = () => {
      const p = job.prompt.trim();
      if (!p || runBtn.disabled) return;
      const acc = findAccount(job.accountId);
      aiSend('serverSubmit', { prompt: p, accountId: job.accountId, model: acc && job.accountId === AI.selectedAccountId ? AI.selectedModel : '', name: p.split('\n')[0].slice(0, 48) });
      job.prompt = ''; jobTa.value = '';
      syncRun();
      Sound.play('pop');
    };
    const jobTa = h('textarea', {
      rows: 2, 'data-k': 'job', placeholder: 'O que o servidor deve fazer?', 'aria-label': 'Tarefa para o servidor',
      oninput: (e) => { job.prompt = e.target.value; syncRun(); },
      onkeydown: (e) => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); runJob(); } },
    });
    jobTa.value = job.prompt;
    const runBtn = UI.button('Rodar no servidor', { variant: 'primary', size: 'sm', onClick: runJob });
    const syncRun = () => { runBtn.disabled = busy || !alive || !hubAccs.length || !job.prompt.trim(); };
    syncRun();

    const gb = info.ram ? `${(info.ram / 1024).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} GB` : '';
    const spec = (label, v) => v ? fmRow(label, '', h('span.ai-fm-val', null, v)) : null;

    repaintPage(inner, renderServerPage,
      head, err, log,
      nRun ? h('div.ai-srv-runs', null, ...hs.running.map((r) => h('div.ai-srv-log-row', null, h('span.ai-voice-spin'), h('span', null, r.name), h('small', null, `desde ${fmtWhen(r.startedAt)}`)))) : null,
      h('div.ai-pg-ask', null, jobTa,
        h('div.ai-pg-ask-ft', null,
          hubAccs.length
            ? UI.select(hubAccs.map((a) => [a.id, a.label, { icon: ICONS[a.provider], hint: providerTitle(a.provider) }]), job.accountId, (v) => { job.accountId = v; }, { width: 190, label: 'Assinatura' })
            : UI.button('Conectar assinatura', { size: 'sm', onClick: () => openAccountsModal() }),
          h('small', null, 'O resultado vira uma conversa aqui'),
          runBtn)),
      h('div.ai-fm-rows', null,
        fmToggle('Rodar agendados no servidor', 'Continuam funcionando com o PC desligado', !!c.runSchedules, (v) => { c.runSchedules = v; aiSend('serverRunSchedules', { on: v }); }),
        ...syncRows,
        fmRow('Logins no servidor', `Atualizados sozinhos. Última vez: ${fmtAgo(c.credSyncAt || c.syncedAt)}`,
          UI.button('Enviar agora', { size: 'sm', disabled: busy, onClick: () => aiSend('serverSync') }))),
      syncWarn,
      h('div.ai-pg-folds', null,
        info.os ? pgFold('srv-info', 'Sobre a máquina', () => [info.os, gb].filter(Boolean).join(' · '),
          h('div.ai-fm-rows', null,
            spec('Sistema', info.os), spec('Processador', info.cpus ? `${info.cpus} núcleos · ${info.arch || ''}` : ''), spec('Memória', gb), spec('Disco', info.disk),
            spec('Claude Code', info.claude), spec('Codex', info.codex), spec('Antigravity', info.agy), spec('Hub', hs.version ? `v${hs.version}` : ''))) : null,
        pgFold('srv-ssh', 'Acesso e instalação', () => `${c.user || 'root'}@${c.host}`,
          address, key,
          h('p.ai-fm-hint', null, 'Trocar o endereço ou o usuário desliga este servidor até você conectar de novo.'),
          h('div.ai-srv-go', null,
            UI.button('Salvar', { variant: 'primary', disabled: busy, onClick: () => { persist(draft); toast('Servidor salvo'); } }),
            testBtn(), hostBtn('Reinstalar Hub', { onClick: install }), rm))));
    syncHost();
    renderServerLog();
  }

  function renderSettingsPage() {
    const inner = refs.setPage?.firstChild;
    if (!inner) return;
    const ins = AI.instr;
    if (!ins) { inner.replaceChildren(h('div.ai-set-loading', null, h('span.ai-spinner'))); return; }
    const drafts = AI.setDrafts || (AI.setDrafts = {}); // textos editados e ainda não salvos
    const put = (x) => aiSend('setInstructions', x);

    const textFold = ({ id, title, hint, cur, def, isDefault, save, vars }) => {
      const val = () => drafts[id] ?? cur;
      const dirty = () => val().trim() !== cur.trim();
      const stateTxt = () => dirty() ? 'Não salvo' : isDefault ? 'Padrão do Solas' : 'Personalizado';
      const ta = h('textarea.ai-fm-ta.ai-pg-ta', {
        spellcheck: 'false', 'data-k': id, 'aria-label': title,
        oninput: () => { drafts[id] = ta.value; paint(); },
        onkeydown: (e) => { if (e.key.toLowerCase() === 's' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); if (dirty()) commit(); } },
      });
      ta.value = val();
      const setText = (t) => { ta.value = t; drafts[id] = t; paint(); ta.focus(); };
      const commit = () => { save(val()); delete drafts[id]; toast('Salvo · vale a partir da próxima mensagem'); };
      const st = h('small.ai-pg-state');
      const saveB = UI.button('Salvar', { variant: 'primary', size: 'sm', onClick: commit });
      const undoB = UI.button('Desfazer', { variant: 'ghost', size: 'sm', onClick: () => { setText(cur); delete drafts[id]; paint(); } });
      const defB = UI.button('Usar o padrão', { variant: 'ghost', size: 'sm', title: 'Traz o texto original do Solas; só vale depois de salvar', onClick: () => setText(def) });
      const paint = () => {
        const d = dirty();
        st.textContent = stateTxt();
        saveB.disabled = !d;
        undoB.hidden = !d;
        defB.hidden = !def || val().trim() === def.trim();
      };
      paint();
      return pgFold(id, title, stateTxt,
        h('p.ai-fm-hint', null, hint),
        ta,
        vars ? h('div.ai-pg-vars', null, h('span', null, 'Inserir'), ...vars.map(([v, label]) =>
          h('button.ai-fm-pick', { type: 'button', title: `Entra como ${v} e é trocado a cada mensagem`, onclick: () => { ta.setRangeText(v, ta.selectionStart, ta.selectionEnd, 'end'); setText(ta.value); } }, label))) : null,
        h('div.ai-pg-ft', null, st, defB, undoB, saveB));
    };

    const loc = UI.field({ value: ins.location || '', placeholder: 'Cidade ou endereço', onEnter: () => loc.input.blur() });
    loc.input.dataset.k = 'location';
    loc.input.setAttribute('aria-label', 'Sua localização');
    loc.input.addEventListener('blur', () => {
      const v = loc.input.value.trim();
      if (!loc.isConnected || v === (ins.location || '')) return;
      ins.location = v;
      put({ location: v });
      toast('Localização salva');
    });
    const nApps = (ins.apps || '').split('\n').filter((l) => /^\s*[-•]/.test(l)).length;

    repaintPage(inner, renderSettingsPage,
      h('div.ai-conn-head', null, h('div.ai-conn-head-txt', null,
        h('h1', null, 'Configurações'),
        h('p', null, 'Valem para todas as conversas e agentes, inclusive as já abertas.'))),
      h('div.ai-fm-rows', null,
        fmRow('Sua localização', 'Usada em entregas, corridas, clima e lugares', loc),
        fmToggle('Modo ultraeficiente', 'Respostas mais diretas, que gastam menos cota. Também dá para ligar na barra de digitação', ins.ultraEfficient, (v) => {
          ins.ultraEfficient = v;
          AI.ultraEfficient = v;
          put({ ultraEfficient: v });
          renderComposerBar();
        }),
        fmToggle('Instruções do Solas', 'Contam aos agentes onde eles estão e quais apps podem usar. Sem elas, eles quase não usam suas conexões', ins.enabled, (v) => {
          ins.enabled = v;
          put({ enabled: v });
        })),
      pgSec('Trabalho dos agentes', Work.settings()),
      pgSec('O que os agentes leem',
        h('div.ai-pg-folds', null,
          textFold({
            id: 'instr', title: 'Instruções do Solas', cur: ins.text || '', def: ins.default, isDefault: ins.isDefault,
            hint: 'Vai no começo de toda mensagem.',
            save: (t) => { ins.text = t; put({ text: t }); },
            vars: [['{apps}', 'Apps conectados'], ['{date}', 'Data'], ['{cwd}', 'Pasta do projeto'], ['{location}', 'Sua localização'], ['{agent}', 'Nome do agente']],
          }),
          textFold({
            id: 'ultra', title: 'Modo ultraeficiente', cur: ins.ultraEfficientText || '', def: ins.ultraEfficientDefault, isDefault: ins.ultraEfficientIsDefault,
            hint: 'Entra junto só quando o modo está ligado.',
            save: (t) => { ins.ultraEfficientText = t; put({ ultraEfficientText: t }); },
          }),
          pgFold('apps', 'Apps conectados', () => nApps ? `${nApps} ${nApps === 1 ? 'ligado' : 'ligados'}` : 'Nenhum',
            h('p.ai-fm-hint', null, 'Montado pelo Solas com o que está ligado em Conexões.'),
            ins.apps ? h('pre.ai-pg-pre', null, ins.apps) : null,
            h('div.ai-pg-ft', null, UI.button('Abrir Conexões', { size: 'sm', onClick: () => setView('connections') }))))));
  }

  /* ───────────────────────────── ⭐ Página Skills Universais ───────────────────────────── */

  const SKILL_CATEGORIES = [
    { id: 'desenvolvimento', label: 'Desenvolvimento', icon: 'code' },
    { id: 'escrita', label: 'Escrita', icon: 'penLine' },
    { id: 'pesquisa', label: 'Pesquisa', icon: 'compass' },
    { id: 'automacao', label: 'Automação', icon: 'zap' },
    { id: 'design', label: 'Design & UI', icon: 'palette' },
    { id: 'produtividade', label: 'Produtividade', icon: 'layers' },
    { id: 'custom', label: 'Personalizada', icon: 'sparkles' },
  ];

  const SKILL_ICONS = ['sparkles', 'code', 'penLine', 'compass', 'zap', 'palette', 'layers', 'brain', 'rocket', 'terminal', 'book', 'shield', 'wrench', 'flame'];

  const SKILL_COLORS = [
    { id: '', label: 'Padrão' },
    { id: '#8b5cf6', label: 'Violeta' },
    { id: '#3b82f6', label: 'Azul' },
    { id: '#10b981', label: 'Esmeralda' },
    { id: '#f59e0b', label: 'Âmbar' },
    { id: '#ec4899', label: 'Rosa' },
    { id: '#06b6d4', label: 'Ciano' },
    { id: '#ef4444', label: 'Coral' },
  ];

  const SKILL_TEMPLATES = [
    {
      name: 'Revisor de Código Sênior',
      slug: 'revisor-codigo-senior',
      category: 'desenvolvimento',
      icon: 'code',
      color: '#3b82f6',
      activation: 'auto',
      description: 'Revisão rigorosa de bugs, segurança, performance, edge cases e arquitetura antes de mergear.',
      trigger: 'Quando o usuário pedir code review, revisão de PR, auditoria de código ou análise de diff.',
      tags: ['review', 'arquitetura', 'segurança'],
      instructions: `## Objetivo
Executar uma revisão de código em nível Staff/Principal Engineer: cirúrgica, objetiva e acionável.

## Procedimento
1. **Contexto primeiro**: leia os arquivos alterados e seus chamadores diretos antes de apontar problemas.
2. **Classifique achados por severidade**:
   - **Crítico**: bugs reais, race conditions, vazamentos de memória, falhas de segurança ou perda de dados.
   - **Importante**: problemas de performance, acoplamento excessivo, tratamento de erros frágil.
   - **Sugestão**: clareza, nomes e simplificações opcionais.
3. **Sempre cite arquivo e linhas** e proponha o patch mínimo exato.
4. **Feche com um veredito claro** (Aprovado / Aprovado com ressalvas / Requer ajustes) e próximos passos.`,
    },
    {
      name: 'Pesquisador Profundo',
      slug: 'pesquisador-profundo',
      category: 'pesquisa',
      icon: 'compass',
      color: '#06b6d4',
      activation: 'auto',
      description: 'Investiga tópicos complexos cruzando múltiplas fontes, comparando trade-offs e gerando síntese executiva.',
      trigger: 'Quando o usuário pedir pesquisa profunda, benchmark, comparativo técnico ou análise de mercado.',
      tags: ['pesquisa', 'benchmark', 'análise'],
      instructions: `## Objetivo
Entregar pesquisa estruturada, verificada e orientada a decisão.

## Procedimento
1. Quebre a pergunta em 3 a 5 sub-perguntas decisivas.
2. Busque dados primários, documentações oficiais e métricas recentes; evite fontes rasas ou desatualizadas.
3. Compare alternativas em uma **tabela clara** (Critério × Opções × Prós/Contras).
4. Destaque riscos ocultos, custos reais e incertezas.
5. Finalize com uma **Recomendação Direta** adaptada ao cenário do usuário.`,
    },
    {
      name: 'Escritor Executivo',
      slug: 'escritor-executivo',
      category: 'escrita',
      icon: 'penLine',
      color: '#f59e0b',
      activation: 'auto',
      description: 'Redige e-mails, propostas, briefings e comunicados claros, persuasivos e sem enrolação.',
      trigger: 'Quando o usuário pedir para escrever e-mail, proposta comercial, comunicado, briefing ou copy.',
      tags: ['escrita', 'comunicação', 'executivo'],
      instructions: `## Regras de Estilo
- **Pirâmide invertida**: comece pela conclusão, decisão ou pedido principal nas 2 primeiras linhas.
- **Zero clichês corporativos** ("venho por meio desta", "espero que este e-mail o encontre bem").
- Frases curtas, verbos ativos e escaneabilidade com bullets quando houver 3+ itens.
- Termine com um **próximo passo concreto** (quem faz o quê e até quando).
- Quando o tom não estiver claro, entregue a versão principal pronta para envio + 1 variação mais curta.`,
    },
    {
      name: 'Arquiteto de UI & Design System',
      slug: 'arquiteto-ui-design',
      category: 'design',
      icon: 'palette',
      color: '#ec4899',
      activation: 'auto',
      description: 'Projeta interfaces refinadas com hierarquia visual forte, tokens consistentes e paridade dark/light.',
      trigger: 'Quando o usuário pedir design de tela, componente UI, melhoria visual ou revisão de UX.',
      tags: ['ui', 'ux', 'design-system'],
      instructions: `## Princípios
1. **Reutilize o Design System existente** antes de criar componentes novos; nunca use controles nativos feios fora do tema.
2. **Hierarquia clara**: contraste nítido entre título, metadados e ação primária; evite poluição de bordas e caixas aninhadas.
3. **Estados completos**: sempre cubra hover, focus, loading, empty state, erro e confirmação sem bloqueios nativos.
4. **Paridade Dark & Light**: use exclusivamente tokens CSS semânticos para funcionar perfeitamente nos dois temas.`,
    },
  ];

  function skillCategoryLabel(cat) {
    return SKILL_CATEGORIES.find((c) => c.id === cat)?.label || 'Personalizada';
  }

  function skillActivationLabel(act) {
    if (act === 'always') return 'Sempre ativa';
    if (act === 'manual') return 'Manual';
    return 'Automática';
  }

  function skillProviderIcon(prov) {
    const p = (prov || '').toLowerCase();
    if (p === 'claude') return ICONS.claude;
    if (p === 'codex') return ICONS.codex;
    if (p === 'antigravity') return ICONS.antigravity;
    return ICONS.sparkles;
  }

  function skillSlugifyClient(str) {
    return (str || '')
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '')
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '')
      .slice(0, 64) || 'skill';
  }

  function renderSkillsPage() {
    const inner = refs.skillsPage?.firstChild;
    if (!inner) return;
    renderSkillsNav();

    const skills = AI.skills || [];
    const activeCount = skills.filter((s) => s.enabled).length;
    const aiCreatedCount = skills.filter((s) => s.createdBy === 'agent' || s.createdBy === 'chat').length;
    const migratedCount = skills.filter((s) => s.createdBy === 'migrated').length;

    const newBtn = UI.button('Nova skill', {
      variant: 'primary',
      icon: ICONS.plus,
      onClick: () => openSkillModal(),
    });

    const head = h('div.ai-conn-head', null,
      h('div.ai-conn-head-txt', null,
        h('div.ai-conn-eyebrow', null, 'Habilidades Universais'),
        h('h1', null, 'Skills'),
        h('p', null, 'Passo a passo que a IA segue quando o assunto aparece, em qualquer modelo ou agente.'),
      ),
      h('div.ai-conn-head-acts', null, newBtn),
    );

    const nodes = [head];

    if (skills.length) {
      const qInput = h('input', {
        type: 'text',
        value: AI.skillQuery,
        placeholder: 'Buscar por nome, comando ou tag',
        spellcheck: 'false',
        oninput: (e) => {
          AI.skillQuery = e.target.value;
          const gridSlot = inner.querySelector('.ai-sk-list-slot');
          if (gridSlot) renderSkillsListInto(gridSlot);
        },
        onkeydown: (e) => {
          if (e.key === 'Escape' && AI.skillQuery) {
            AI.skillQuery = '';
            qInput.value = '';
            const gridSlot = inner.querySelector('.ai-sk-list-slot');
            if (gridSlot) renderSkillsListInto(gridSlot);
            e.stopPropagation();
          }
        },
      });

      const filters = [
        { id: 'all', label: 'Todas', count: skills.length },
        { id: 'active', label: 'Ativas', count: activeCount },
        { id: 'always', label: 'Sempre ativas', count: skills.filter((s) => s.activation === 'always').length },
        { id: 'ai', label: 'Criadas por IA', count: aiCreatedCount },
        { id: 'migrated', label: 'Migradas', count: migratedCount },
        { id: 'paused', label: 'Pausadas', count: skills.filter((s) => !s.enabled).length },
      ].filter((f) => f.count || f.id === 'all' || f.id === AI.skillFilter);
      const filterPills = h('div.ai-conn-cats', null,
        ...filters.map((f) =>
          h(`button.ai-cat-pill${AI.skillFilter === f.id ? '.cur' : ''}`, {
            onclick: () => {
              AI.skillFilter = f.id;
              renderSkillsPage();
            },
          }, h('span', null, f.label), f.count > 0 ? h('em.ai-sched-fc', null, String(f.count)) : null),
        ),
      );

      nodes.push(
        h('div.ai-conn-toolbar', null,
          h('div.ai-conn-search-row', null, h('div.ai-conn-search', null, svg(ICONS.search), qInput)),
          filterPills,
        ),
      );

      const listSlot = h('div.ai-sk-list-slot');
      renderSkillsListInto(listSlot);
      nodes.push(listSlot);

      // Faixa compacta de modelos prontos
      nodes.push(
        h('section.ai-conn-sec', null,
          h('div.ai-conn-sec-hd', null, h('span.ai-conn-sec-lbl', null, 'Modelos prontos')),
          h('div.ai-sched-tpl-strip', null,
            ...SKILL_TEMPLATES.map((tpl) =>
              h('button.ai-sched-tpl-pill', {
                onclick: () => openSkillModal({ template: tpl }),
              }, svg(ICONS[tpl.icon] || ICONS.sparkles), h('span', null, tpl.name), h('small', null, skillCategoryLabel(tpl.category))),
            ),
          ),
        ),
      );
    } else {
      nodes.push(
        h('div.ai-sched-empty', null,
          h('div.ai-sched-empty-ico', null, svg(ICONS.sparkles)),
          h('h2', null, 'Nenhuma skill ainda'),
          h('p', null, 'Uma skill ensina a IA a fazer algo do seu jeito. Ela é usada sozinha quando faz sentido, ou quando você digita o comando no chat.'),
        ),
        h('section.ai-conn-sec', null,
          h('div.ai-conn-sec-hd', null, h('span.ai-conn-sec-lbl', null, 'Comece com um modelo pronto')),
          h('div.ai-sched-tpl-grid', null,
            ...SKILL_TEMPLATES.map((tpl) =>
              h('button.ai-sched-tpl-card', {
                onclick: () => openSkillModal({ template: tpl }),
              },
                h('div.ai-sched-tpl-top', null,
                  h('span.ai-sched-tpl-ico', { style: tpl.color ? `color:${tpl.color}` : '' }, svg(ICONS[tpl.icon] || ICONS.sparkles)),
                  h('span.ai-sched-tpl-badge', null, skillCategoryLabel(tpl.category)),
                ),
                h('div.ai-sched-tpl-name', null, tpl.name),
                h('div.ai-sched-tpl-desc', null, tpl.description),
              ),
            ),
          ),
        ),
      );
    }

    // Seção separada: Detecção automática de skills (Claude Code, Codex, Antigravity)
    nodes.push(buildExternalSkillsSection());

    inner.replaceChildren(...nodes);
  }

  function renderSkillsListInto(slot) {
    const q = (AI.skillQuery || '').trim().toLowerCase();
    const list = (AI.skills || []).filter((s) => {
      if (AI.skillFilter === 'active' && !s.enabled) return false;
      if (AI.skillFilter === 'paused' && s.enabled) return false;
      if (AI.skillFilter === 'always' && s.activation !== 'always') return false;
      if (AI.skillFilter === 'ai' && s.createdBy !== 'agent' && s.createdBy !== 'chat') return false;
      if (AI.skillFilter === 'migrated' && s.createdBy !== 'migrated') return false;
      if (q) {
        const hay = [
          s.name, s.slug, s.description, s.trigger, s.category,
          s.createdByName, ...(s.tags || []),
        ].join(' ').toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });

    if (!list.length) {
      slot.replaceChildren(
        h('div.ai-sched-no-match', null,
          svg(ICONS.search),
          h('span', null, 'Nenhuma skill encontrada para esse filtro.'),
        ),
      );
      return;
    }

    const grid = h('div.ai-ls', null, ...list.map(buildSkillCard));
    slot.replaceChildren(grid);
  }

  function useSkillInChat(sk) {
    setView('chat');
    if (!refs.input) return;
    const prefix = `/${sk.slug} `;
    const cur = getComposerText();
    setComposerText(cur.startsWith(prefix) ? cur : prefix + cur);
    refs.input.focus();
  }

  function openSkillMenu(sk, x, y) {
    closeCtx();
    const item = (icon, label, run, cls = '') => h(`button.ai-ctx-item${cls}`, { onclick: () => { closeCtx(); run(); } }, svg(icon), h('span', null, label));
    placeCtx(h('div.ai-ctx', null,
      item(ICONS.send, 'Usar no chat', () => useSkillInChat(sk)),
      item(ICONS.pencil, 'Editar', () => openSkillModal({ skill: sk })),
      item(sk.pinned ? ICONS.pinOff : ICONS.pin, sk.pinned ? 'Desafixar' : 'Fixar no topo', () => aiSend('toggleSkillPin', { skillId: sk.id })),
      item(ICONS.copy, 'Duplicar', () => aiSend('duplicateSkill', { skillId: sk.id })),
      item(ICONS.slash, 'Copiar comando', () => {
        navigator.clipboard?.writeText(`/${sk.slug}`).catch(() => {});
        toast(`/${sk.slug} copiado`);
      }),
      h('div.ai-ctx-sep'),
      item(ICONS.trash, 'Excluir', () => { AI.skillConfirmDel = sk.id; renderSkillsPage(); }, '.danger')), x, y);
  }

  function buildSkillCard(sk) {
    const by = sk.createdBy === 'migrated' ? 'Migrada'
      : sk.createdBy === 'agent' || sk.createdBy === 'chat' ? `Por ${sk.createdByName || 'IA'}` : '';
    const forN = sk.scope === 'agents' && sk.agentIds?.length ? `${sk.agentIds.length} agente${sk.agentIds.length > 1 ? 's' : ''}` : '';
    const side = [by, forN, skillActivationLabel(sk.activation)].filter(Boolean).join(' · ');
    const act = (icon, label, onClick) => h('button.ai-ls-ib', { type: 'button', title: label, 'aria-label': label, onclick: onClick }, svg(icon));

    const acts = AI.skillConfirmDel === sk.id
      ? h('div.ai-ls-acts.on', null,
          UI.button('Excluir', { size: 'sm', variant: 'danger', onClick: () => {
            AI.skillConfirmDel = '';
            aiSend('deleteSkill', { skillId: sk.id });
            toast(`Skill "${sk.name}" excluída`);
          } }),
          UI.button('Cancelar', { size: 'sm', variant: 'ghost', onClick: () => { AI.skillConfirmDel = ''; renderSkillsPage(); } }))
      : h('div.ai-ls-acts', null,
          act(ICONS.send, `Usar /${sk.slug} no chat`, () => useSkillInChat(sk)),
          act(ICONS.ellipsis, 'Mais opções', (e) => {
            const r = e.currentTarget.getBoundingClientRect();
            openSkillMenu(sk, r.left, r.bottom + 4);
          }));

    return h(`div.ai-ls-item${sk.enabled ? '' : '.off'}`, { oncontextmenu: (e) => { e.preventDefault(); openSkillMenu(sk, e.clientX, e.clientY); } },
      h('div.ai-ls-row', null,
        h('button.ai-ls-main', { type: 'button', title: sk.trigger ? `Quando usar: ${sk.trigger}` : '', onclick: () => openSkillModal({ skill: sk }) },
          skillIconEl(sk),
          h('span.ai-ls-txt', null,
            h('b', null, h('span', null, sk.name), sk.pinned ? svg(ICONS.pin) : null, h('code', null, `/${sk.slug}`)),
            h('small', null, sk.description || sk.trigger || skillCategoryLabel(sk.category)))),
        h('div.ai-ls-end', null, h('span.ai-ls-side', { title: sk.useCount ? `Usada ${sk.useCount}x` : '' }, side), acts),
        UI.toggle(!!sk.enabled, (on) => aiSend('toggleSkill', { skillId: sk.id, enabled: on }), { label: 'Ligada' })));
  }

  function buildExternalSkillsSection() {
    const all = AI.externalSkills || [];
    const pendingAll = all.filter((s) => !s.alreadyMigrated);
    const countBy = (src) => all.filter((s) => s.source === src).length;
    const filtered = all.filter((s) => AI.skillExtFilter === 'all' || s.source === AI.skillExtFilter);
    const pendingFiltered = filtered.filter((s) => !s.alreadyMigrated);

    const extHeaderActs = [];
    if (pendingFiltered.length > 0) {
      extHeaderActs.push(
        UI.button(
          AI.skillsMigratingAll ? 'Trazendo…' : `Trazer todas (${pendingFiltered.length})`,
          {
            size: 'sm',
            disabled: AI.skillsMigratingAll || !!AI.skillsMigratingPath,
            onClick: () => {
              AI.skillsMigratingAll = true;
              aiSend('migrateAllExternalSkills', {
                items: pendingFiltered.map((x) => ({ path: x.path, source: x.source })),
              });
              renderSkillsPage();
            },
          },
        ),
      );
    }
    extHeaderActs.push(
      UI.button('Procurar de novo', {
        variant: 'ghost',
        size: 'sm',
        icon: ICONS.rotateCw,
        disabled: AI.skillsScanning,
        onClick: () => {
          AI.skillsScanning = true;
          aiSend('detectExternalSkills');
          renderSkillsPage();
        },
      }),
    );

    const extFilters = [
      { id: 'all', label: 'Todos', count: all.length },
      { id: 'claude', label: 'Claude Code', count: countBy('claude'), icon: ICONS.claude },
      { id: 'codex', label: 'Codex', count: countBy('codex'), icon: ICONS.codex },
      { id: 'antigravity', label: 'Antigravity', count: countBy('antigravity'), icon: ICONS.antigravity },
    ];

    let bodyNode;
    if (AI.skillsScanning && !all.length) {
      bodyNode = h('div.ai-sk-ext-empty', null,
        h('span.ai-spinner'),
        h('span', null, 'Procurando skills do Claude Code, OpenAI Codex e Antigravity neste PC…'),
      );
    } else if (!all.length) {
      bodyNode = h('div.ai-sk-ext-empty', null,
        svg(ICONS.compass),
        h('div', null,
          h('b', null, 'Nenhuma skill encontrada neste PC'),
          h('p', null, 'Escaneamos automaticamente ~/.claude/skills, ~/.claude/commands, ~/.codex/skills, ~/.agents/skills, ~/.gemini/antigravity/skills e as pastas dos seus projetos.'),
        ),
      );
    } else if (!filtered.length) {
      bodyNode = h('div.ai-sk-ext-empty', null,
        svg(ICONS.search),
        h('span', null, 'Nenhuma skill detectada para este provedor.'),
      );
    } else {
      bodyNode = h('div.ai-ls', null, ...filtered.map(buildExternalSkillCard));
    }

    return h('section.ai-sk-ext-sec', null,
      h('div.ai-sk-ext-head', null,
        h('div.ai-sk-ext-head-txt', null,
          h('div.ai-conn-sec-lbl', null, 'Encontradas neste PC'),
          h('p', null,
            pendingAll.length
              ? `${pendingAll.length} skill${pendingAll.length > 1 ? 's' : ''} do Claude Code, Codex e Antigravity que ainda não ${pendingAll.length > 1 ? 'estão' : 'está'} no Solas.`
              : all.length
                ? 'Todas já estão no Solas.'
                : 'Skills do Claude Code, Codex e Antigravity aparecem aqui.',
          ),
        ),
        h('div.ai-sk-ext-acts', null, ...extHeaderActs),
      ),
      all.length
        ? h('div.ai-conn-cats', null,
            ...extFilters.map((f) =>
              h(`button.ai-cat-pill${AI.skillExtFilter === f.id ? '.cur' : ''}`, {
                onclick: () => { AI.skillExtFilter = f.id; renderSkillsPage(); },
              },
                f.icon ? svg(f.icon) : null,
                h('span', null, f.label),
                f.count > 0 ? h('em.ai-sched-fc', null, String(f.count)) : null,
              ),
            ),
          )
        : null,
      bodyNode,
    );
  }

  function buildExternalSkillCard(ext) {
    const busy = AI.skillsMigratingPath === ext.path || AI.skillsMigratingAll;
    const origin = ext.originKind === 'project' ? 'Projeto' : ext.originKind === 'solas-profile' ? 'Perfil Solas' : 'Global';
    const nFiles = ext.companionFiles?.length || 0;
    return h(`div.ai-ls-item${ext.alreadyMigrated ? '.off' : ''}`, null,
      h('div.ai-ls-row', null,
        h('button.ai-ls-main', { type: 'button', title: ext.displayPath || ext.path, onclick: () => openExternalSkillPreviewModal(ext) },
          h('span.ai-ls-ico', { title: ext.sourceLabel || ext.source }, svg(skillProviderIcon(ext.source))),
          h('span.ai-ls-txt', null,
            h('b', null, h('span', null, ext.name), h('code', null, `/${ext.slug}`)),
            h('small', null, ext.description || ext.displayPath || ext.path))),
        h('span.ai-ls-side', null, [origin, nFiles ? `+${nFiles} arq.` : ''].filter(Boolean).join(' · ')),
        ext.alreadyMigrated
          ? h('span.ai-ls-ok', null, svg(ICONS.check), 'No Solas')
          : UI.button(busy ? 'Trazendo…' : 'Trazer', {
              size: 'sm', disabled: busy,
              onClick: () => {
                AI.skillsMigratingPath = ext.path;
                aiSend('migrateExternalSkill', { path: ext.path, source: ext.source });
                renderSkillsPage();
              },
            })));
  }

  function openExternalSkillPreviewModal(ext) {
    closePopover(); closeCtx();
    closeModal();
    const bodyEl = h('div.ai-modal-body.ai-sk-modal-body', null,
      h('div.ai-sk-prev-meta', null,
        h(`span.ai-sk-prov-badge.prov-${ext.source}`, null, svg(skillProviderIcon(ext.source)), h('span', null, ext.sourceLabel)),
        h('code.ai-sk-ext-slug', null, `/${ext.slug}`),
        h('span.ai-sk-prev-path', { title: ext.path }, ext.displayPath || ext.path),
      ),
      ext.description ? h('p.ai-sk-prev-desc', null, ext.description) : null,
      ext.companionFiles?.length
        ? h('div.ai-sk-prev-files', null,
            h('span.k', null, `Arquivos auxiliares que também serão copiados (${ext.companionFiles.length}):`),
            h('div.ai-sk-tags', null, ...ext.companionFiles.map((f) => h('span.ai-sk-tag', null, f))),
          )
        : null,
      h('pre.ai-sk-prev-code', null, ext.instructions || ''),
      h('div.ai-modal-foot', null,
        UI.button('Fechar', { variant: 'ghost', onClick: () => closeModal() }),
        ext.alreadyMigrated
          ? h('span.ai-sk-migrated-ok', null, svg(ICONS.check), h('span', null, 'Já está no Solas'))
          : UI.button('Trazer para o Solas', {
              variant: 'primary',
              icon: ICONS.arrowRightLeft,
              onClick: () => {
                AI.skillsMigratingPath = ext.path;
                aiSend('migrateExternalSkill', { path: ext.path, source: ext.source });
                closeModal();
                renderSkillsPage();
              },
            }),
      ),
    );
    const modal = h('div.ai-modal.ai-sk-modal', { onclick: (e) => e.stopPropagation() },
      h('div.ai-modal-hd', null,
        h('div', null,
          h('h3', null, ext.name),
          h('p', null, `Pré-visualização da skill externa (${ext.sourceLabel})`),
        ),
        UI.iconButton(ICONS.x, { label: 'Fechar', size: 'sm', onClick: () => closeModal() }),
      ),
      bodyEl,
    );
    const bg = h('div.ai-modal-bg', { onclick: () => closeModal() }, modal);
    bg._kind = 'skillPreview';
    bg._body = bodyEl;
    AI.modalEl = bg;
    document.body.append(bg);
    Sound.play('open');
  }

  /* ───────────────────────────── Modal Criar / Editar Skill Universal ───────────────────────────── */

  function openSkillModal(opts = null) {
    closePopover(); closeCtx();
    closeModal();

    const existing = opts?.skill || null;
    const src = existing || opts?.template || {};

    AI.skillModal = {
      id: existing?.id || '',
      isEdit: !!existing,
      _slugTouched: !!existing,
      _adv: false,
      name: src.name || '',
      slug: src.slug || '',
      description: src.description || '',
      trigger: src.trigger || '',
      category: src.category || 'custom',
      activation: src.activation || 'auto',
      scope: existing?.scope || 'global',
      agentIds: Array.isArray(existing?.agentIds) ? [...existing.agentIds] : [],
      instructions: src.instructions || '',
      tagsText: Array.isArray(src.tags) ? src.tags.join(', ') : '',
      icon: src.icon || 'sparkles',
      color: src.color || '',
      enabled: existing ? !!existing.enabled : true,
      pinned: existing ? !!existing.pinned : false,
    };

    openEditor('skill', {
      title: existing ? 'Editar skill' : 'Nova skill',
      state: AI.skillModal,
      render: renderSkillModalBody,
      save: submitSkillModal,
      actions: () => [
        UI.button('Cancelar', { variant: 'ghost', onClick: () => AI.modalEl?._tryClose() }),
        UI.button(existing ? 'Salvar' : 'Criar skill', { variant: 'primary', title: 'Ctrl+Enter', onClick: submitSkillModal }),
      ],
    });
  }

  function submitSkillModal() {
    const m = AI.skillModal;
    if (!m) return;
    if (!m.name.trim()) { fmInvalid('name', 'Dê um nome à skill'); return; }
    if (!m.instructions.trim()) { fmInvalid('instructions', 'Escreva o passo a passo da skill'); return; }
    if (m.scope === 'agents' && !m.agentIds.length) { fmInvalid('scope', 'Escolha pelo menos um agente'); return; }
    editorSend('saveSkill', {
      id: m.id,
      name: m.name.trim(),
      slug: m.slug.trim() || skillSlugifyClient(m.name),
      description: m.description.trim(),
      trigger: m.trigger.trim(),
      category: m.category,
      activation: m.activation,
      scope: m.scope,
      agentIds: m.scope === 'agents' ? m.agentIds : [],
      instructions: m.instructions.trim(),
      tags: m.tagsText.split(',').map((s) => s.trim().replace(/^#/, '')).filter(Boolean),
      icon: m.icon,
      color: m.color,
      enabled: !!m.enabled,
      pinned: !!m.pinned,
    });
  }

  function skillIconEl(sk) {
    const el = h('span.ai-sk-ico', null, svg(ICONS[sk.icon] || ICONS.sparkles));
    if (sk.color) el.style.setProperty('--sk-c', sk.color);
    return el;
  }

  function renderSkillModalBody() {
    if (!AI.modalEl || AI.modalEl._kind !== 'skill' || !AI.skillModal) return;
    UI.closeDropdown(true);
    const bodyEl = AI.modalEl._body;
    const m = AI.skillModal;
    const render = renderSkillModalBody;

    const look = fmLookBtn(skillIconEl(m), (paint) => [
      h('div.ai-fm-icos', null, ...SKILL_ICONS.map((ic) => {
        const b = UI.iconButton(ICONS[ic] || ICONS.sparkles, { label: ic, active: m.icon === ic, onClick: () => { m.icon = ic; render(); paint(); } });
        return b;
      })),
      fmSwatches(SKILL_COLORS, m.color, (id) => { m.color = id; render(); paint(); }),
    ]);

    const slugF = UI.field({ value: m.slug, placeholder: 'revisor-de-codigo', onInput: (v) => { m._slugTouched = true; m.slug = v; } });
    const count = h('small');
    const paintCount = () => {
      const n = Math.round(m.instructions.length / 4);
      count.textContent = n ? `~${n.toLocaleString('pt-BR')} tokens` : '';
    };
    paintCount();
    const agents = AI.agents || [];
    const actHint = m.activation === 'always'
      ? 'Entra inteira em toda conversa e gasta tokens sempre'
      : m.activation === 'manual'
        ? `Só quando você digitar /${m.slug || 'comando'}`
        : 'A IA lê o resumo e carrega a skill quando fizer sentido';

    bodyEl.replaceChildren(...[
      h('div.ai-fm-id', { 'data-f': 'name' },
        look,
        h('div.ai-fm-id-t', null,
          fmText('ai-fm-title', {
            value: m.name, placeholder: 'Nome da skill', next: '.ai-fm-ta.sub',
            onInput: (v) => {
              m.name = v;
              if (!m._slugTouched) { m.slug = v.trim() ? skillSlugifyClient(v) : ''; slugF.input.value = m.slug; }
            },
          }),
          fmArea({ cls: '.sub', next: '.ai-fm-ta.line, .ai-fm-ta.big', value: m.description, placeholder: 'O que ela faz, em uma frase', onInput: (v) => { m.description = v; } }))),
      m.activation === 'auto' ? fmBlock('trigger', 'Quando usar',
        fmArea({ cls: '.line', next: '.ai-fm-ta.big', value: m.trigger, placeholder: 'Ex.: quando eu pedir revisão de código ou análise de um PR', onInput: (v) => { m.trigger = v; } })) : null,
      fmBlock('instructions', ['Passo a passo', count], fmArea({
        cls: '.big',
        value: m.instructions,
        placeholder: 'Escreva como explicaria para alguém fazer no seu lugar: a ordem, as regras e o formato da resposta.',
        onInput: (v) => { m.instructions = v; paintCount(); },
      })),
      h('div.ai-fm-rows', null,
        fmRow('Ativação', actHint,
          UI.seg([['auto', 'Automática'], ['always', 'Sempre'], ['manual', 'Manual']], m.activation, (v) => { m.activation = v; render(); }, { size: 'sm' })),
        agents.length || m.scope === 'agents' ? h('div.ai-fm-row-wrap', { 'data-f': 'scope' },
          fmRow('Quem pode usar', '', UI.seg([['global', 'Todos'], ['agents', 'Só alguns agentes']], m.scope, (v) => { m.scope = v; render(); }, { size: 'sm' })),
          m.scope === 'agents' ? h('div.ai-fm-picks', null, ...agents.map((a) => {
            const on = m.agentIds.includes(a.id);
            return fmPick(on, () => { m.agentIds = on ? m.agentIds.filter((x) => x !== a.id) : [...m.agentIds, a.id]; render(); }, makeAgentAvatarEl(a, 'xs'), h('span', null, a.name));
          })) : null) : null),
      fmMore(m, () => [`/${m.slug || 'comando'}`, skillCategoryLabel(m.category), m.pinned ? 'fixada' : ''].filter(Boolean).join(' · '),
        fmRow('Comando', 'O que você digita no chat para chamar', h('span.ai-fm-slash', null, '/'), slugF),
        fmRow('Categoria', '', UI.select(SKILL_CATEGORIES.map((c) => [c.id, c.label, { icon: ICONS[c.icon] }]), m.category, (v) => { m.category = v; }, { width: 180, label: 'Categoria' })),
        fmRow('Tags', 'Separadas por vírgula', UI.field({ value: m.tagsText, placeholder: 'review, segurança', onInput: (v) => { m.tagsText = v; } })),
        fmToggle('Fixar no topo da lista', '', m.pinned, (v) => { m.pinned = v; }),
        fmToggle('Skill ligada', '', m.enabled, (v) => { m.enabled = v; })),
    ].filter(Boolean));
  }

  function renderConnectionsPage({ keepForm = false } = {}) {
    if (!refs.connTopSlot) return;
    renderConnectionsNav();
    renderConnectionsTop();
    // uma atualização de fundo não apaga a chave que está sendo colada
    const typing = keepForm && refs.connCatalogEl.contains(document.activeElement) && document.activeElement.value;
    if (!typing) renderConnectionsCatalog();
    renderConnectionsDetected();
  }

  const connMatches = (c) => {
    const q = AI.connQuery.trim().toLowerCase();
    return !q || `${c.name} ${c.kind} ${c.description || ''} ${c.category || ''} ${c.account || ''} ${c.url || ''}`.toLowerCase().includes(q);
  };
  const connSec = (label, count, ...kids) => h('section.ai-pg-sec', null, h('h2', null, label, count ? h('small', null, String(count)) : null), ...kids);
  const connNeedsYou = (c) => c.enabled && c.status !== 'ok';

  // App já conectado: a linha abre os detalhes; à direita, só o liga/desliga (ou "Reconectar" quando precisa).
  function connRow(c) {
    const busy = AI.connBusy === c.kind;
    const err = (AI.connErrorKind === c.kind && AI.connError) || (c.status === 'error' && c.lastError) || '';
    const sub = connNeedsYou(c)
      ? (c.status === 'reconnect' ? 'O acesso venceu, entre de novo' : err || 'Não está respondendo')
      : [c.custom && c.createdBy ? `por ${c.createdBy}` : '', c.account || c.serverName || c.description].filter(Boolean).join(' · ');
    const sw = UI.toggle(c.enabled, (v) => {
      c.enabled = v;
      aiSend('toggleConnector', { kind: c.kind, enabled: v });
      row.classList.toggle('off', !v);
      renderConnectionsNav();
      renderTopBar();
    }, { label: `Usar ${c.name} nas conversas` });
    sw.title = 'Usar nas conversas';
    const row = h(`div.ai-cn${c.enabled ? '' : '.off'}`, null,
      h('button.ai-cn-main', { type: 'button', title: err || null, onclick: () => openConnSheet(c.kind) },
        connLogoEl(c),
        h('span.ai-ls-txt', null, h('b', null, h('span', null, c.name)),
          h('small', null, connNeedsYou(c) ? h('em.err', null, sub) : sub))),
      c.enabled && c.status === 'reconnect'
        ? UI.button(busy ? 'Aguardando…' : 'Reconectar', {
            size: 'sm', disabled: busy,
            onClick: () => { if (c.auth === 'oauth') startConnectorConnect(c, { mode: 'oauth' }); else openConnSheet(c.kind); },
          })
        : sw);
    return row;
  }

  function renderConnectionsTop() {
    if (!refs.connTopSlot || !refs.connHeadEl) return;
    const lv = AI.connAuthLive;
    const shown = AI.connections.filter((c) => (c.connected || c.custom) && !isGoogleApp(c));
    const orphanErr = AI.connError && !AI.connSheetKind && !AI.connections.some((c) => c.kind === AI.connErrorKind) ? AI.connError : '';
    refs.connHeadEl.replaceChildren(...[
      h('div.ai-conn-head', null,
        h('div.ai-conn-head-txt', null,
          h('h1', null, 'Conexões'),
          h('p', null, 'Apps que qualquer conversa ou agente pode usar.')),
        h('div.ai-conn-head-acts', null, UI.button('Adicionar servidor MCP', { icon: ICONS.plus, onClick: () => openMcpModal() }))),
      lv ? h('div.ai-conn-live', { role: 'status' },
        h('span.ai-spinner'),
        h('div.ai-conn-live-txt', null, `Autorize o ${lv.name || lv.kind} na aba que abriu`,
          h('span.ai-conn-live-sub', null, 'Assim que você concluir, ele aparece aqui.')),
        lv.url ? UI.button('Abrir aba', { size: 'sm', onClick: () => { if (typeof newTab === 'function') newTab(lv.url); } }) : null,
        lv.url ? UI.button('Copiar link', { size: 'sm', variant: 'ghost', onClick: () => { navigator.clipboard?.writeText(lv.url); toast('Link copiado'); } }) : null,
        UI.button('Cancelar', { size: 'sm', variant: 'ghost', onClick: () => cancelConnectorAuth() })) : null,
      orphanErr ? h('div.ai-ls-err', { role: 'alert' }, svg(ICONS.triangleAlert), h('span', null, orphanErr)) : null,
    ].filter(Boolean));

    // quem precisa de você vem primeiro
    const sorted = (list) => list.filter(connMatches).sort((a, b) => connNeedsYou(b) - connNeedsYou(a));
    const apps = sorted(shown.filter((c) => !c.custom)), mcps = sorted(shown.filter((c) => c.custom));
    refs.connTopSlot.replaceChildren(...[
      apps.length ? connSec('Conectados', apps.length, h('div.ai-cn-grid', null, ...apps.map(connRow))) : null,
      mcps.length ? connSec('Servidores MCP', mcps.length, h('div.ai-cn-grid', null, ...mcps.map(connRow))) : null,
    ].filter(Boolean));
    refs.connTopSlot.hidden = !apps.length && !mcps.length;
  }

  // Créditos/uso de uma conta nativa (connect.Usage: plan, used, limit, unit, resets_at)
  function connUsageRow(u) {
    if (!u || !(u.limit > 0)) return null;
    const left = Math.max(0, u.limit - (u.used || 0));
    const pct = Math.max(0, Math.min(100, (left / u.limit) * 100));
    const color = pct > 40 ? 'var(--ai-ok)' : pct > 15 ? 'var(--ai-warn)' : 'var(--ai-low)';
    const nf = (n) => Number(n).toLocaleString('pt-BR');
    const unit = u.unit || 'créditos';
    let rst = '';
    if (u.resets_at > 0) {
      const d = new Date(u.resets_at * 1000);
      rst = `Renova em ${d.toLocaleDateString('pt-BR', { day: '2-digit', month: 'short' })}`;
    }
    return h('div.ai-qrow.ai-conn-usage', null,
      h('div.ai-qrow-top', null,
        h('span.ai-qrow-lbl', null, [u.plan ? u.plan.charAt(0).toUpperCase() + u.plan.slice(1) : '', `${nf(left)} ${unit} restantes`].filter(Boolean).join(' · ')),
        h('span.ai-qrow-val', null, `${Math.round(pct)}%`),
      ),
      h('div.ai-qbar', { style: `--gauge-color:${color}` }, h('i', { style: `width:${pct.toFixed(1)}%` })),
      h('div.ai-qrow-rst', null, [`${nf(u.used || 0)} de ${nf(u.limit)} usados`, rst].filter(Boolean).join(' · ')),
    );
  }

  // Login por código (iFood): e-mail/celular → código de 6 dígitos
  function buildOtpForm(c, busy) {
    const el = h('div.ai-conn-expand');
    if (c.help) el.append(h('div.ai-conn-help', null, c.help));
    const close = h('button.ai-conn-btn.ghost', { onclick: () => { AI.connExpanded = ''; AI.otpSent = null; renderConnectionsCatalog(); } }, 'Fechar');
    const spin = () => h('span.ai-spinner', { style: 'width:11px;height:11px;border-width:1.6px;border-top-color:#0c0d10' });
    if (!AI.otpSent) {
      const idInp = h('input.ai-conn-inp', { type: 'text', placeholder: 'E-mail ou celular com DDD', spellcheck: 'false', value: AI.otpIdent || '' });
      AI.otpChannel = AI.otpChannel || 'EMAIL';
      const pills = h('div.ai-conn-acts');
      for (const [ch, lbl] of [['EMAIL', 'E-mail'], ['WHATSAPP', 'WhatsApp'], ['SMS', 'SMS']]) {
        pills.append(h(`button.ai-conn-btn${AI.otpChannel === ch ? '.primary' : '.ghost'}`, {
          onclick: () => { AI.otpIdent = idInp.value; AI.otpChannel = ch; renderConnectionsCatalog(); },
        }, lbl));
      }
      const send = () => {
        const v = idInp.value.trim();
        if (!v) { toast('Digite o e-mail ou celular'); return; }
        AI.otpIdent = v; AI.connBusy = c.kind; AI.connError = ''; AI.connErrorKind = '';
        aiSend('ifoodOtpStart', { identifier: v, channel: AI.otpChannel });
        renderConnectionsCatalog();
      };
      idInp.onkeydown = (e) => { if (e.key === 'Enter') send(); };
      // Caminho recomendado: login normal numa aba do Solas (o login direto pela API cai no anti-robô do iFood)
      el.append(h('div.ai-conn-help', null, 'Recomendado: entre no iFood numa aba do Solas e depois clique em “Já entrei”.'),
        h('div.ai-conn-acts', null,
          h('button.ai-conn-btn.ghost', { onclick: () => { if (typeof newTab === 'function') newTab('https://www.ifood.com.br/'); } }, 'Abrir iFood'),
          h('button.ai-conn-btn.primary', { disabled: busy, onclick: () => {
            AI.connBusy = c.kind; AI.connError = ''; AI.connErrorKind = '';
            aiSend('ifoodFromBrowser'); renderConnectionsCatalog();
          } }, busy ? spin() : null, h('span', null, busy ? 'Conectando…' : 'Já entrei'))),
        h('div.ai-conn-help', null, 'Ou receba um código:'));
      el.append(idInp,h('div.ai-conn-help', null, 'Receber o código por:'), pills,
        h('div.ai-conn-acts', null,
          h('button.ai-conn-btn.primary', { disabled: busy, onclick: send }, busy ? spin() : null, h('span', null, busy ? 'Enviando…' : 'Enviar código')),
          close));
      setTimeout(() => idInp.focus(), 20);
    } else {
      const via = { EMAIL: 'e-mail', WHATSAPP: 'WhatsApp', SMS: 'SMS' }[AI.otpSent.channel] || 'e-mail';
      const codeInp = h('input.ai-conn-inp', { type: 'text', inputmode: 'numeric', maxlength: '6', placeholder: 'Código de 6 dígitos', spellcheck: 'false', autocomplete: 'one-time-code' });
      const verify = () => {
        const v = codeInp.value.replace(/\D/g, '');
        if (v.length < 4) { toast('Digite o código recebido'); return; }
        AI.connBusy = c.kind; AI.connError = ''; AI.connErrorKind = '';
        aiSend('ifoodOtpVerify', { code: v });
        renderConnectionsCatalog();
      };
      codeInp.onkeydown = (e) => { if (e.key === 'Enter') verify(); };
      el.append(h('div.ai-conn-help', null, `Enviamos um código por ${via} para ${AI.otpSent.identifier}.`), codeInp,
        h('div.ai-conn-acts', null,
          h('button.ai-conn-btn.primary', { disabled: busy, onclick: verify }, busy ? spin() : null, h('span', null, busy ? (AI.otpInstalling ? 'Instalando servidor…' : 'Entrando…') : 'Entrar')),
          h('button.ai-conn-btn.ghost', { disabled: busy, onclick: () => { AI.otpSent = null; renderConnectionsCatalog(); } }, 'Trocar / reenviar'),
          close));
      setTimeout(() => codeInp.focus(), 20);
    }
    return el;
  }

  // Login pela aba do Solas (Google Flow…): o usuário entra no site e clica em "Já entrei"
  function buildBrowserLoginForm(c, busy) {
    const el = h('div.ai-conn-expand');
    if (c.help) el.append(h('div.ai-conn-help', null, c.help));
    const spin = () => h('span.ai-spinner', { style: 'width:11px;height:11px;border-width:1.6px;border-top-color:#0c0d10' });
    el.append(h('div.ai-conn-acts', null,
      h('button.ai-conn-btn.ghost', { onclick: () => { if (typeof newTab === 'function' && c.helpUrl) newTab(c.helpUrl); } }, `Abrir ${c.name}`),
      h('button.ai-conn-btn.primary', { disabled: busy, onclick: () => {
        AI.connBusy = c.kind; AI.connError = ''; AI.connErrorKind = '';
        aiSend('browserLogin', { kind: c.kind }); renderConnectionsCatalog();
      } }, busy ? spin() : null, h('span', null, busy ? (AI.otpInstalling ? 'Instalando servidor…' : 'Conectando…') : 'Já entrei')),
      h('button.ai-conn-btn.ghost', { onclick: () => { AI.connExpanded = ''; renderConnectionsCatalog(); } }, 'Fechar')));
    return el;
  }

  function buildCatalogTile(c) {
    const busy = AI.connBusy === c.kind;
    const expanded = AI.connExpanded === c.kind;
    const needsForm = c.auth === 'token' || c.auth === 'otp' || c.auth === 'browser' || (c.envFields && c.envFields.length > 0) || !!c.argPrompt;

    const showForm = () => { AI.connError = ''; AI.connErrorKind = ''; AI.connExpanded = c.kind; renderConnectionsCatalog(); };
    const acts = expanded ? null : h('div.ai-cn-acts', null,
      !busy && c.supportsTokenFallback && !needsForm
        ? h('button.ai-ls-ib', { type: 'button', title: 'Conectar com chave de API', 'aria-label': `Conectar ${c.name} com chave de API`, onclick: showForm }, svg(ICONS.lock)) : null,
      busy && c.auth === 'oauth' ? UI.button('Cancelar', { variant: 'ghost', size: 'sm', onClick: () => cancelConnectorAuth() }) : null,
      UI.button(busy ? (c.auth === 'oauth' ? 'Aguardando aba…' : 'Conectando…') : 'Conectar', {
        size: 'sm', disabled: !!AI.connBusy,
        onClick: () => {
          if (needsForm) { showForm(); return; }
          AI.connError = '';
          AI.connErrorKind = '';
          startConnectorConnect(c, { mode: c.auth === 'oauth' ? 'oauth' : '' });
        },
      }));

    let expandEl = null;
    if (expanded && c.auth === 'otp') {
      expandEl = buildOtpForm(c, busy);
    } else if (expanded && c.auth === 'browser') {
      expandEl = buildBrowserLoginForm(c, busy);
    } else if (expanded) {
      expandEl = h('div.ai-conn-expand');
      if (c.help) expandEl.append(h('div.ai-conn-help', null, c.help));
      if (c.helpUrl) {
        expandEl.append(
          h('button.ai-conn-link', {
            onclick: () => { if (typeof newTab === 'function') newTab(c.helpUrl); },
          }, 'Pegar a chave no site'),
        );
      }

      const envInputs = {};
      let argInput = null;
      let tokenInput = null;

      if (c.argPrompt) {
        argInput = h('input.ai-conn-inp', {
          type: c.argPrompt.secret ? 'password' : 'text',
          placeholder: c.argPrompt.placeholder || c.argPrompt.label,
          spellcheck: 'false',
        });
        expandEl.append(argInput);
      }

      if (c.envFields && c.envFields.length) {
        for (const f of c.envFields) {
          const inp = h('input.ai-conn-inp', {
            type: f.secret ? 'password' : 'text',
            placeholder: `${f.label}${f.placeholder ? ` (${f.placeholder})` : ''}`,
            spellcheck: 'false',
          });
          envInputs[f.key] = inp;
          expandEl.append(inp);
        }
      } else if (!c.argPrompt) {
        tokenInput = h('input.ai-conn-inp', {
          type: 'password',
          placeholder: 'Cole o token ou API Key aqui',
          spellcheck: 'false',
        });
        expandEl.append(tokenInput);
      }

      const doSubmit = () => {
        const env = {};
        for (const [k, el] of Object.entries(envInputs)) {
          const v = el.value.trim();
          if (v) env[k] = v;
        }
        const argVal = argInput ? argInput.value.trim() : '';
        const tokVal = tokenInput ? tokenInput.value.trim() : '';
        if (c.auth === 'token' && !tokVal && !argVal && !Object.keys(env).length) {
          toast('Preencha a credencial para conectar');
          return;
        }
        startConnectorConnect(c, { mode: 'token', token: tokVal, argValue: argVal, env });
      };

      const enterHandler = (e) => { if (e.key === 'Enter') doSubmit(); if (e.key === 'Escape') { AI.connExpanded = ''; renderConnectionsCatalog(); } };
      if (tokenInput) tokenInput.onkeydown = enterHandler;
      if (argInput) argInput.onkeydown = enterHandler;
      Object.values(envInputs).forEach((el) => { el.onkeydown = enterHandler; });

      const subRow = h('div.ai-conn-acts', null,
        h('button.ai-conn-btn.primary', {
          disabled: busy,
          onclick: doSubmit,
        },
          busy ? h('span.ai-spinner', { style: 'width:11px;height:11px;border-width:1.6px;border-top-color:#0c0d10' }) : null,
          h('span', null, busy ? 'Verificando…' : 'Conectar'),
        ),
        (c.auth === 'oauth' || (c.transport === 'avora' && c.supportsTokenFallback)) && !busy
          ? h('button.ai-conn-btn', {
              onclick: () => startConnectorConnect(c, { mode: 'oauth' }),
            }, 'Entrar no navegador')
          : null,
        h('button.ai-conn-btn.ghost', {
          onclick: () => { AI.connExpanded = ''; renderConnectionsCatalog(); },
        }, 'Fechar'),
      );
      expandEl.append(subRow);
      setTimeout(() => (tokenInput || argInput || Object.values(envInputs)[0])?.focus(), 20);
    }

    return h(`div.ai-cn${expanded ? '.open' : ''}`, null,
      h('div.ai-cn-main', { title: c.description || null },
        connLogoEl(c),
        h('span.ai-ls-txt', null, h('b', null, h('span', null, c.name)), h('small', null, c.description))),
      acts,
      AI.connErrorKind === c.kind && AI.connError ? h('div.ai-ls-err', { role: 'alert' }, svg(ICONS.triangleAlert), h('span', null, AI.connError)) : null,
      expandEl,
    );
  }

  function renderConnectionsCatalog() {
    if (!refs.connCatalogEl) return;
    const available = AI.connections.filter((c) => !c.connected && !c.custom && !isGoogleApp(c));
    const catOf = (c) => c.category || 'Outros';
    const cats = [...new Set(available.map(catOf))];
    if (AI.connCat && !cats.includes(AI.connCat)) AI.connCat = '';
    const q = AI.connQuery.trim();
    const list = available.filter((c) => (q || !AI.connCat || catOf(c) === AI.connCat) && connMatches(c));
    const pill = (id, label) => h(`button.ai-cat-pill${AI.connCat === id ? '.cur' : ''}`, {
      'aria-pressed': String(AI.connCat === id), onclick: () => { AI.connCat = id; renderConnectionsCatalog(); },
    }, label);
    const anyHit = list.length || AI.connections.some((c) => (c.connected || c.custom) && !isGoogleApp(c) && connMatches(c));

    if (!list.length) {
      refs.connCatalogEl.replaceChildren(...(q && !anyHit
        ? [h('p.ai-fm-hint', null, `Nada com “${q}”. Se o app tem um servidor MCP, dá para adicionar pelo endereço.`)] : []));
      return;
    }
    const groups = q || AI.connCat ? [['', list]] : cats.map((cat) => [cat, list.filter((c) => catOf(c) === cat)]);
    refs.connCatalogEl.replaceChildren(connSec('Adicionar', list.length,
      !q && cats.length > 1 ? h('div.ai-conn-cats', null, pill('', 'Tudo'), ...cats.map((cat) => pill(cat, cat))) : null,
      ...groups.flatMap(([cat, l]) => [
        cat && cats.length > 1 ? h('h3.ai-cn-cat', null, cat) : null,
        h('div.ai-cn-grid', null, ...l.map(buildCatalogTile)),
      ])));
  }

  function renderConnectionsDetected() {
    if (!refs.connDetectEl) return;
    const avail = (AI.localMcps || []).filter((s) => !s.alreadyAdded);
    refs.connDetectEl.replaceChildren(...(avail.length ? [connSec('Encontrados neste PC', avail.length,
      h('div.ai-cn-grid', null, ...avail.map((srv) => h('div.ai-cn', null,
        h('div.ai-cn-main', null, h('span.ai-ls-ico', null, svg(ICONS.server)),
          h('span.ai-ls-txt', null, h('b', null, h('span', null, srv.name)), h('small', null, `Configurado no ${srv.source}`))),
        UI.button('Importar', {
          size: 'sm', disabled: !!AI.connBusy,
          onClick: () => {
            AI.connBusy = '__custom';
            aiSend('importLocalMcp', { name: srv.name, transport: srv.transport, url: srv.url, command: srv.command, args: srv.args });
            toast(`Importando ${srv.name}…`);
            renderConnectionsPage();
          },
        })))))] : []));
  }

  function openMcpModal() {
    closePopover(); closeCtx(); closeModal();
    const m = { via: 'http', url: '', name: '', token: '', command: '', args: '', env: '' };
    const addBtn = UI.button('Adicionar', { variant: 'primary', onClick: () => save() });
    const input = (key, placeholder, secret) => {
      const f = UI.field({ value: m[key], placeholder, onInput: (v) => { m[key] = v; } });
      if (secret) { f.input.type = 'password'; f.input.autocomplete = 'off'; }
      return f;
    };
    const render = () => {
      const env = fmArea({ cls: '.mono', value: m.env, placeholder: 'API_KEY=valor', onInput: (v) => { m.env = v; } });
      AI.modalEl._body.replaceChildren(...[
        UI.seg([['http', 'Pelo endereço'], ['stdio', 'Rodar neste PC']], m.via, (v) => { m.via = v; render(); }),
        ...(m.via === 'http'
          ? [fmBlock('main', 'Endereço', input('url', 'https://mcp.exemplo.com/mcp'), h('p.ai-fm-hint', null, 'Se ele pedir login, o Solas abre uma aba para você autorizar.')),
              fmBlock('token', ['Chave de acesso', h('small', null, 'só se ele pedir')], input('token', 'Token ou API key', true))]
          : [fmBlock('main', 'Comando', input('command', 'npx, uvx, node, python…')),
              fmBlock('args', 'Argumentos', input('args', '-y @org/mcp-server')),
              fmBlock('env', ['Variáveis de ambiente', h('small', null, 'uma por linha')], env)]),
        fmBlock('name', ['Nome', h('small', null, 'opcional')], input('name', 'Como ele aparece na lista')),
      ]);
      setTimeout(() => AI.modalEl?._kind === 'mcp' && AI.modalEl._body.querySelector('[data-f="main"] input')?.focus(), 40);
    };
    const save = () => {
      if (AI.modalEl?._busy) return;
      const main = (m.via === 'http' ? m.url : m.command).trim();
      if (!main) { fmInvalid('main', m.via === 'http' ? 'Cole o endereço do servidor' : 'Diga qual comando abre o servidor'); return; }
      AI.connBusy = '__custom';
      AI.connError = '';
      AI.connErrorKind = '';
      if (m.via === 'http') editorSend('addCustomHttpMcp', { url: main, name: m.name.trim(), token: m.token.trim() });
      else {
        const args = (m.args.trim().match(/(?:[^\s"']+|"[^"]*"|'[^']*')+/g) || []).map((a) => a.replace(/^["']|["']$/g, ''));
        const env = {};
        for (const l of m.env.split('\n')) {
          const i = l.indexOf('=');
          if (i > 0 && l.slice(0, i).trim()) env[l.slice(0, i).trim()] = l.slice(i + 1).trim();
        }
        editorSend('addCustomStdioMcp', { name: m.name.trim(), command: main, args, env });
      }
      // instalar e testar um servidor pode demorar: o rodapé só destrava com a resposta
      clearTimeout(AI.modalEl._busyT);
      addBtn.replaceChildren(h('span.ai-voice-spin'), h('span', null, 'Conectando…'));
    };
    openEditor('mcp', {
      title: 'Adicionar servidor MCP', state: m, render, save,
      actions: () => [UI.button('Cancelar', { variant: 'ghost', onClick: () => AI.modalEl?._tryClose() }), addBtn],
    });
    AI.modalEl._fail = (msg) => {
      AI.modalEl._setBusy(false);
      addBtn.replaceChildren(h('span', null, 'Adicionar'));
      if (msg) fmInvalid('main', msg);
    };
  }

  /* ───────────────────────────── ⭐ Sheet de Detalhes & Ferramentas do Conector ───────────────────────────── */

  function openConnSheet(kind) {
    closePopover(); closeCtx(); closeModal();
    AI.connSheetKind = kind;
    AI.connConfirmDis = '';
    aiSend('refreshConnUsage', { kind });

    const headEl = h('div.ai-conn-sheet-hd');
    const bodyEl = h('div.ai-modal-body', { style: 'gap:15px' });
    const modal = h('div.ai-modal.ai-conn-sheet', { onclick: (e) => e.stopPropagation() }, headEl, bodyEl);
    const bg = h('div.ai-modal-bg', { onclick: () => closeModal() }, modal);
    bg._kind = 'connSheet';
    bg._head = headEl;
    bg._body = bodyEl;
    AI.modalEl = bg;
    document.body.append(bg);
    renderConnSheetBody();
  }

  function renderConnSheetBody() {
    if (!AI.modalEl || AI.modalEl._kind !== 'connSheet' || !AI.connSheetKind) return;
    const c = AI.connections.find((x) => x.kind === AI.connSheetKind);
    if (!c) { closeModal(); return; }

    const headEl = AI.modalEl._head;
    const bodyEl = AI.modalEl._body;
    headEl.replaceChildren();
    bodyEl.replaceChildren();

    const st = connStatusInfo(c);
    const busy = AI.connBusy === c.kind;

    headEl.append(
      connLogoEl(c),
      h('div.ai-conn-sheet-title', null,
        h('h3', null, c.name),
        h(`div.ai-conn-status${st.cls ? '.' + st.cls : ''}`, null,
          h(`span.ai-conn-dot${st.dot ? '.' + st.dot : ''}`),
          h('span', null, `${st.text}${c.serverName ? ` · ${c.serverName}` : ''}`),
        ),
      ),
      h('button.ai-ib', { title: 'Fechar', onclick: () => closeModal() }, svg(ICONS.x)),
    );

    if (c.description) {
      bodyEl.append(h('div', { style: 'font:13px/1.5 var(--font);color:var(--ai-text2)' }, c.description));
    }

    const endpoint = c.transport === 'stdio'
      ? `${c.command} ${(c.args || []).join(' ')}`.trim()
      : c.url;
    if (endpoint) {
      bodyEl.append(h('div.ai-conn-sheet-url', null, endpoint));
    }

    if (isGoogleApp(c)) {
      bodyEl.append(
        UI.note('Usa as contas e permissões do Google.'),
        UI.actions(UI.button('Abrir Google', { icon: ICONS.settings, onClick: () => openConnSheet('google') })),
      );
      appendConnTools(bodyEl, c);
      return;
    }

    const sw = UI.toggle(c.enabled, (v) => {
      c.enabled = v;
      aiSend('toggleConnector', { kind: c.kind, enabled: v });
      renderConnSheetBody();
      renderConnectionsTop();
      renderConnectionsNav();
      renderTopBar();
    }, { label: `Ativar ${c.name} nas conversas` });

    const disBtn = h('button.ai-conn-btn.danger', {
      onclick: () => {
        if (AI.connConfirmDis !== c.kind) {
          AI.connConfirmDis = c.kind;
          renderConnSheetBody();
          setTimeout(() => {
            if (AI.connConfirmDis === c.kind) { AI.connConfirmDis = ''; renderConnSheetBody(); }
          }, 4000);
          return;
        }
        AI.connConfirmDis = '';
        aiSend('disconnectConnector', { kind: c.kind, removeCustom: !!c.custom });
        toast(`${c.name} desconectado`);
        closeModal();
      },
    }, AI.connConfirmDis === c.kind ? 'Confirmar' : (c.custom ? 'Remover' : 'Desconectar'));

    bodyEl.append(
      h('div.ai-conn-sheet-acts', null,
        h('div.ai-conn-sheet-toggle', null, sw, h('span', null, c.enabled ? 'Ativo nas conversas' : 'Pausado')),
        h('button.ai-conn-btn', {
          disabled: busy,
          onclick: () => {
            AI.connBusy = c.kind;
            AI.connError = '';
            AI.connErrorKind = '';
            aiSend('testConnector', { kind: c.kind });
            renderConnSheetBody();
          },
        },
          busy ? h('span.ai-spinner', { style: 'width:11px;height:11px;border-width:1.6px' }) : svg(ICONS.rotateCw),
          h('span', null, busy ? 'Testando…' : 'Testar'),
        ),
        c.auth === 'oauth'
          ? h('button.ai-conn-btn', {
              disabled: busy,
              onclick: () => startConnectorConnect(c, { mode: 'oauth' }),
            }, 'Reconectar')
          : null,
        disBtn,
      ),
    );

    // WhatsApp do Solas: "Só leitura" desliga o envio pelos agentes (guardado no Rust, src/wa_web.rs)
    if (c.kind === 'whatsapp' && typeof WhatsappUI !== 'undefined') {
      const shown = WhatsappUI.aiReadOnly();
      const ro = UI.toggle(shown, (v) => send({ t: 'whatsapp', op: 'aiReadOnly', on: v }), { label: 'Só leitura' });
      window.onWaAiReadOnly = (on) => { if (on !== shown && AI.connSheetKind === 'whatsapp') renderConnSheetBody(); };
      send({ t: 'whatsapp', op: 'aiReadOnlyGet' });
      bodyEl.append(UI.row('Só leitura', 'Os agentes leem e buscam, mas não conseguem enviar mensagens', ro));
    }

    const errMsg = (AI.connErrorKind === c.kind && AI.connError) || c.lastError;
    if (errMsg) {
      bodyEl.append(h('div.ai-conn-err', null, errMsg));
    }

    // Contas (conectores nativos multi-conta: Google, Instagram, Apify, ElevenLabs…)
    if (c.transport === 'avora' && !c.via) {
      const accs = c.accounts || [];
      if (c.kind === 'elevenlabs' && c.supportsTokenFallback) bodyEl.append(elevenBatchPanel(c));
      if (c.kind === 'tinder') {
        bodyEl.append(UI.section('Sessão pelo navegador do Solas',
          UI.note('Entre em tinder.com numa aba do Solas e clique em Sincronizar. O conector passa a renovar o token automaticamente sempre que expirar, sem precisar abrir F12.'),
          UI.actions(
            UI.button('Sincronizar sessão do Solas', {
              variant: 'primary',
              disabled: busy,
              onClick: () => startConnectorConnect(c, { mode: 'token', token: '__solas_session__' }),
            }),
            UI.button('Abrir tinder.com', {
              icon: ICONS.externalLink,
              onClick: () => {
                if (typeof newTab === 'function') newTab('https://tinder.com/app/recs');
                if (AI.open && !isDocked()) { AI._reopenAfterConnAuth = true; close({ silent: true }); }
                toast('Faça login no tinder.com e volte em Conexões → Tinder para sincronizar');
              },
            }),
          )));
      }
      const list = h('div.ai-conn-accs');
      const isEleven = c.kind === 'elevenlabs';
      const pairedKeyIds = new Set();
      const keyBySuffix = new Map();
      if (isEleven) {
        for (const a of accs) {
          if (!String(a.account || '').endsWith(' · login')) {
            const suf = elevenSuffix(a.account);
            if (suf) keyBySuffix.set(suf, a);
          }
        }
      }
      for (const a of accs) {
        const isLogin = isEleven && String(a.account || '').endsWith(' · login');
        const suf = isEleven ? elevenSuffix(a.account) : '';
        if (isEleven && !isLogin && suf && accs.some(x => String(x.account || '').endsWith(' · login') && elevenSuffix(x.account) === suf)) {
          pairedKeyIds.add(a.id);
          continue;
        }
        const pairedKey = isLogin && suf ? keyBySuffix.get(suf) : null;
        const bad = a.status !== 'ok';
        const card = h('div.ai-conn-acc', { title: a.lastError || '' },
          h('div.ai-conn-acc-row', null,
            h(`span.ai-conn-dot${bad ? '.bad' : ''}`),
            h('span.ai-conn-acc-name', null, a.account || 'Conta'),
            isEleven && !isLogin ? UI.badge('API Key', 'ok') : null,
            bad ? h('span.ai-conn-acc-err', null, a.status === 'reconnect' ? 'reconectar' : 'erro') : null,
            h('button.ai-ib', {
              title: 'Remover esta conta',
              onclick: () => { aiSend('disconnectConnector', { kind: c.kind, accountId: a.id }); toast(`${a.account || 'Conta'} removida`); },
            }, svg(ICONS.x)),
          ),
          connUsageRow(a.usage),
        );
        if (isLogin) {
          if (pairedKey) {
            card.append(h('div.ai-conn-acc-key', null,
              UI.badge('API Key ativa', 'ok'),
              h('span.ai-conn-acc-key-meta', null, 'Usada em SFX, música, Scribe e isolamento'),
              UI.button('Remover chave', {
                size: 'sm',
                variant: 'ghost',
                onClick: () => { aiSend('disconnectConnector', { kind: c.kind, accountId: pairedKey.id }); toast('API Key removida'); },
              }),
            ));
          } else {
            const keyField = UI.field({
              placeholder: 'Colar API Key (sk_…) desta conta',
              onEnter: (v) => {
                const tok = String(v || '').trim();
                if (!tok) return toast('Cole a API Key primeiro');
                startConnectorConnect(c, { mode: 'token', token: tok });
              },
            });
            keyField.input.type = 'password';
            keyField.input.autocomplete = 'off';
            card.append(h('div.ai-conn-acc-key', null,
              keyField,
              UI.button('Salvar', {
                size: 'sm',
                variant: 'primary',
                disabled: busy,
                onClick: () => {
                  const tok = keyField.input.value.trim();
                  if (!tok) return toast('Cole a API Key primeiro');
                  startConnectorConnect(c, { mode: 'token', token: tok });
                },
              }),
              UI.button('API Keys', {
                size: 'sm',
                icon: ICONS.externalLink,
                title: 'Limpa a sessão atual da ElevenLabs (mantém Google logado) e abre a página de API Keys para esta conta',
                onClick: () => openElevenApiKeysFor(a.account),
              }),
            ));
          }
        }
        list.append(card);
      }
      const oauthy = c.auth === 'oauth' || c.supportsTokenFallback;
      const fields = c.envFields || [];
      const inputs = {};
      const form = h('div.ai-conn-acc-form');
      if (c.auth === 'token' || fields.length) {
        if (fields.length) {
          for (const f of fields) {
            inputs[f.key] = h('input.ai-conn-inp', { type: f.secret ? 'password' : 'text', placeholder: f.label, spellcheck: 'false' });
            form.append(inputs[f.key]);
          }
        } else {
          inputs.__token = h('input.ai-conn-inp', { type: 'password', placeholder: 'Token / API Key da nova conta', spellcheck: 'false' });
          form.append(inputs.__token);
        }
      }
      const submit = () => {
        const env = {};
        let token = '';
        for (const [k, el] of Object.entries(inputs)) {
          const v = el.value.trim();
          if (!v) continue;
          if (k === '__token') token = v; else env[k] = v;
        }
        if (!token && !Object.keys(env).length) { toast('Preencha a credencial da nova conta'); return; }
        startConnectorConnect(c, { mode: 'token', token, env });
      };
      Object.values(inputs).forEach((el) => { el.onkeydown = (e) => { if (e.key === 'Enter') submit(); }; });
      const addRow = h('div.ai-conn-acts', null,
        Object.keys(inputs).length
          ? h('button.ai-conn-btn', { disabled: busy, onclick: submit }, svg(ICONS.plus), h('span', null, 'Adicionar conta'))
          : null,
        oauthy
          ? h('button.ai-conn-btn', { disabled: busy, onclick: () => startConnectorConnect(c, { mode: 'oauth' }) },
              svg(ICONS.plus), h('span', null, busy ? 'Aguardando aba…' : 'Adicionar conta pelo navegador'))
          : null,
      );
      form.append(addRow);
      bodyEl.append(
        h('div.ai-conn-acc-hd', null, `CONTAS · ${accs.length}${c.pooled && accs.length > 1 ? ' · créditos em rodízio automático' : ''}`),
        list,
        form,
      );
    }

    const kids = c.kind === 'google' ? AI.connections.filter(isGoogleApp) : [];
    if (kids.length) {
      bodyEl.append(
        h('div.ai-conn-sec-lbl', null, `Apps · ${kids.length}`),
        UI.note('Se um app pedir permissão, clique em Reconectar e marque todas as caixas.'),
        h('div.ai-conn-apps', null, ...kids.map((k) => h('button.ai-conn-app', { type: 'button', title: k.description, onclick: () => openConnSheet(k.kind) },
          connLogoEl(k), h('span', null, k.name), h('small', null, `@${k.kind}`)))),
      );
      return;
    }
    appendConnTools(bodyEl, c);
  }

  function appendConnTools(bodyEl, c) {
    const tools = c.tools || [];
    if (tools.length) {
      const writeN = tools.filter((t) => !t.readOnly || t.destructive).length;
      const tList = h('div.ai-tools-list');
      for (const t of tools) {
        const isWrite = !t.readOnly || t.destructive;
        const ico = svg(isWrite ? ICONS.lock : ICONS.check);
        ico.classList.add('ai-tool-ico');
        if (isWrite) ico.classList.add('lock');
        tList.append(
          h('div.ai-tool-row', null,
            ico,
            h('div.ai-tool-body', null,
              h('span.ai-tool-name', null, t.name),
              t.description ? h('span', null, t.description) : null,
            ),
          ),
        );
      }
      bodyEl.append(
        h('div', { style: 'display:flex;flex-direction:column;gap:8px' },
          h('div.ai-conn-sec-lbl', null,
            `FERRAMENTAS · ${tools.length}${writeN ? ` · ${writeN} de escrita` : ' · somente leitura'}`,
          ),
          tList,
        ),
      );
    }
  }

  /* ───────────────────────────── Ações de Conversa ───────────────────────────── */

  function startNewChat() {
    closePopover();
    if (AI.view !== 'chat') setView('chat');
    AI.activeConvId = null;
    AI.activeConv = null;
    AI.activeProjectId = '';
    AI.activeAgentId = '';
    AI.atBottom = true;
    renderConvList();
    renderTopBar();
    renderFeed();
    renderAttachTray();
    renderComposerBar();
    refs.input?.focus();
    Sound.play('click');
  }

  function startNewChatInProject(projectId) {
    closePopover();
    const proj = findProject(projectId);
    if (!proj) { startNewChat(); return; }
    if (AI.view !== 'chat') setView('chat');
    AI.activeConvId = null;
    AI.activeConv = null;
    AI.activeProjectId = proj.id;
    AI.activeAgentId = '';
    AI.atBottom = true;
    if (proj.collapsed) {
      proj.collapsed = false;
      aiSend('updateProject', { projectId: proj.id, collapsed: false });
    }
    renderConvList();
    renderTopBar();
    renderFeed();
    renderAttachTray();
    renderComposerBar();
    if (drawerEl.classList.contains('tiny')) { AI._tinySideOpen = false; syncLayoutVars(); }
    refs.input?.focus();
    Sound.play('click');
  }

  function openAgentDm(agentId) {
    const ag = findAgent(agentId);
    if (!ag) return;
    closePopover();
    if (AI.view !== 'chat') setView('chat');
    AI.activeAgentId = ag.id;
    AI.activeProjectId = '';
    AI.activeConvId = ag.dmConvId || null;
    AI.atBottom = true;
    renderQuestion();
    // Alinha o composer imediatamente com o cérebro designado do agente
    const acc = findAccount(ag.accountId) || connectedAccounts()[0] || null;
    if (acc) {
      AI.selectedAccountId = acc.id;
      const mdl = findModelInfo(acc, ag.model);
      if (mdl) AI.selectedModel = mdl.id;
      else if (ag.model) AI.selectedModel = ag.model;
    }
    if (ag.effort) AI.draftEffort = ag.effort;
    if (ag.permMode) AI.draftPermMode = normPerm(ag.permMode);
    aiSend('openAgentDm', { agentId: ag.id });
    renderQuotaDock();
    renderConvList();
    renderTopBar();
    renderComposerBar();
    if (drawerEl.classList.contains('tiny')) { AI._tinySideOpen = false; syncLayoutVars(); }
    setTimeout(() => refs.input?.focus(), 40);
    Sound.play('click');
  }

  function openConversation(convId) {
    if (AI.view !== 'chat') setView('chat');
    if (drawerEl.classList.contains('tiny')) {
      if (AI.searchOpen) toggleSearch(false);
      AI._tinySideOpen = false;
      syncLayoutVars();
    }
    if (AI.activeConvId === convId && AI.activeConv?.id === convId) {
      refs.input?.focus();
      return;
    }
    AI.doneUnseen.delete(convId);
    AI.activeConv = null;
    AI.activeProjectId = AI.conversations.find(c => c.id === convId)?.projectId || '';
    AI.activeConvId = convId;
    AI.activeAgentId = '';
    AI.atBottom = true;
    renderTopBar();
    renderFeed();
    renderComposerBar();
    aiSend('openConv', { convId });
    renderConvList();
    refs.input?.focus({ preventScroll: true });
  }

  // O backend é dono da fila. Editar só tira a mensagem da fila após confirmação.
  function renderQueue() {
    const slot = refs.queueSlot;
    if (!slot) return;
    const convId = AI.activeConvId;
    const items = AI.queues.get(convId) || [];
    const running = AI.runningConvs.has(convId);
    const saved = AI.savedDrafts.get(draftKeyNow()) || [];
    const top = slot.dataset.conv === convId ? slot.querySelector('.ai-queue-list')?.scrollTop : 0;
    slot.dataset.conv = convId || '';
    slot.replaceChildren();
    if (saved.length) {
      const draft = saved.at(-1);
      const restore = UI.button(saved.length === 1 ? 'Retomar rascunho' : `Retomar rascunho (${saved.length})`, {
        size: 'sm', variant: 'ghost', icon: ICONS.pencil, onClick: resumeSavedDraft,
      });
      slot.append(h('div.ai-queue-draft', null, restore,
        h('span.ai-queue-text', null, draft.text || draft.attachments[0]?.name)));
    }
    if (!items.length) return;
    const list = h('div.ai-queue-list', { role: 'list' });
    for (const item of items) {
      const files = item.attachments || [];
      const names = files.map((a) => a.name).join(', ');
      const label = item.text || names || 'Mensagem';
      const invoke = (op) => {
        if (AI.activeConvId !== convId || item.sending) return;
        if (op === 'editQueued' && refs.composer?.classList.contains('recording')) {
          toast('Conclua o ditado antes de editar a mensagem');
          return;
        }
        aiSend(op, { convId, id: item.id });
      };
      const edit = UI.iconButton(ICONS.pencil, { label: 'Editar mensagem', onClick: () => invoke('editQueued') });
      const remove = UI.iconButton(ICONS.trash, { label: 'Excluir da fila', onClick: () => invoke('deleteQueued') });
      const sendNow = UI.iconButton(ICONS.send, { label: 'Enviar agora', onClick: () => invoke('steerQueued') });
      edit.disabled = remove.disabled = !!item.sending;
      sendNow.disabled = !!item.sending || (running && !!item.priority);
      const state = item.sending ? 'Enviando…' : (running && item.priority) ? 'Prioritária · na próxima oportunidade' : '';
      const title = [state, item.text, names, item.model].filter(Boolean).join('\n');
      list.append(h('div.ai-queue-row', { role: 'listitem' },
        h('div.ai-queue-copy', { title },
          state ? h('span.ai-queue-state', null, state) : null,
          h('span.ai-queue-text', null, label)),
        files.length ? h('span.ai-queue-count', { title: names }, svg(ICONS.paperclip), String(files.length)) : null,
        edit, remove, sendNow));
    }
    slot.append(h('div.ai-queue-head', null, svg(ICONS.clock),
      running ? `Na fila · ${items.length}` : `Fila pausada · ${items.length}`), list);
    if (top) list.scrollTop = top;
  }

  function putDraftInComposer(draft) {
    const key = draftKeyNow();
    const text = getComposerText();
    if (text.trim() || AI.pendingAttachments.length) {
      const saved = AI.savedDrafts.get(key) || [];
      saved.push({ text, attachments: AI.pendingAttachments });
      AI.savedDrafts.set(key, saved);
    }
    AI.pendingAttachments = draft.attachments;
    closeMentionMenu();
    setComposerText(draft.text);
    saveDraftNow();
    renderAttachTray();
    renderComposerBar();
    refs.input.focus();
    placeCaretAtEnd(refs.input);
  }

  function resumeSavedDraft() {
    if (refs.composer?.classList.contains('recording')) return;
    const key = draftKeyNow();
    const saved = AI.savedDrafts.get(key);
    if (!saved?.length) return;
    const draft = saved.pop();
    if (!saved.length) AI.savedDrafts.delete(key);
    putDraftInComposer(draft);
  }

  function editQueuedMessage(convId, item) {
    const key = `c:${convId}`;
    const draft = { text: item.text || '', attachments: (item.attachments || []).map((a) => ({ ...a, uploading: false })) };
    if (key === AI._draftKey && key === draftKeyNow() && refs.input) {
      putDraftInComposer(draft);
    } else {
      // O usuário pode ter trocado de conversa enquanto o IPC respondia.
      const saved = AI.savedDrafts.get(key) || [];
      saved.push(draft);
      AI.savedDrafts.set(key, saved);
    }
  }

  function composerReady() {
    return AI._draftKey === draftKeyNow() && (!AI.activeConvId || AI.activeConv?.id === AI.activeConvId);
  }

  function handleSubmit() {
    if (!refs.input || !composerReady()) return;
    if (AI.voice) { finishVoice(true); return; }
    const typed = getComposerText().trim();
    const text = DM.withReply(typed);
    const uploading = AI.pendingAttachments.some((a) => a.uploading);
    if (uploading) { toast('Aguarde o anexo terminar de carregar…'); return; }
    const readyAtts = AI.pendingAttachments
      .filter((a) => !a.uploading && a.path)
      .map(({ id, name, path, kind, mime, size, ext }) => ({ id, name, path, kind, mime, size, ext }));
    if (!typed && !readyAtts.length) return;
    ensureSelection();
    if (unavailableLocal()) return toast('Confira o servidor do LM Studio e selecione um modelo disponível.');
    if (!AI.selectedAccountId) { openAccountsModal(); return; }
    const convId = AI.activeConvId || activeAgent()?.dmConvId || '';
    const enqueue = convId && AI.runningConvs.has(convId);
    const from = DM.on() ? DM.grab() : null;
    clearComposerInput();
    if (AI.pendingAttachments.length) {
      clearPendingAttachments({ deleteDisk: false });
    } else {
      updateSendButtonState();
    }
    AI.atBottom = true;

    const ag = activeAgent();
    const projectId = ag ? '' : (AI.activeConv?.projectId || AI.activeProjectId || '');
    const cwd = effectiveCwd();
    const permMode = normPerm(ag?.permMode || AI.activeConv?.permMode || AI.draftPermMode);
    const efCfg = activeEffortConfig();
    const effort = efCfg.current ? efCfg.current.id : (ag?.effort || '');

    aiSend(enqueue ? 'queueMessage' : 'sendMessage', {
      convId,
      projectId,
      agentId: ag?.id || '',
      text,
      accountId: AI.selectedAccountId,
      model: AI.selectedModel,
      cwd,
      permMode,
      effort,
      attachments: readyAtts,
    });
    if (from) DM.launch(from, text, readyAtts, enqueue);
    resumeSavedDraft();
    if (!from) Sound.play('pop');
  }

  /* ───────────────────────────── Referências @Conexão /Skill e Pills Visuais ───────────────────────────── */

  const SKILL_CAT_COLORS = {
    desenvolvimento: '#3b82f6',
    escrita: '#f59e0b',
    pesquisa: '#06b6d4',
    automacao: '#10b981',
    design: '#ec4899',
    produtividade: '#6366f1',
    custom: '#8b5cf6',
  };

  function normalizeRefKey(raw) {
    return String(raw || '')
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '')
      .toLowerCase()
      .replace(/[^a-z0-9._-]+/g, '-')
      .replace(/^-+|-+$/g, '');
  }

  function normSearchText(raw) {
    return String(raw || '')
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '')
      .toLowerCase();
  }

  function findConnectorByRef(raw) {
    const q = String(raw || '').trim().toLowerCase();
    if (!q) return null;
    const nq = normalizeRefKey(q);
    return (AI.connections || []).find((c) => {
      const ck = String(c.kind || '').toLowerCase();
      return ck === q || normalizeRefKey(ck) === nq || normalizeRefKey(c.name || '') === nq;
    }) || null;
  }

  function findSkillByRef(raw) {
    const q = String(raw || '').trim().toLowerCase();
    if (!q) return null;
    const nq = normalizeRefKey(q);
    const match = (sk) => {
      const sl = String(sk.slug || '').toLowerCase();
      return sl === q || normalizeRefKey(sl) === nq || normalizeRefKey(sk.name || '') === nq;
    };
    // Universais primeiro; depois as detectadas na pasta do projeto atual
    return (AI.skills || []).find(match) || (AI.projectSkills || []).find(match) || null;
  }

  /* ── Skills de projeto: detectadas nas pastas do projeto, ativadas só por /slug ── */

  // Mesmo contexto que o envio usa (conversa, projeto, agente e pasta).
  function projectSkillsScope() {
    const ag = activeAgent();
    return {
      convId: AI.activeConvId || ag?.dmConvId || '',
      projectId: ag ? '' : (AI.activeConv?.projectId || AI.activeProjectId || ''),
      agentId: ag?.id || '',
      cwd: effectiveCwd() || '',
    };
  }

  function projectSkillsKeyOf(sc) {
    return [sc.convId || '', sc.projectId || '', sc.agentId || '', String(sc.cwd || '').toLowerCase()].join('|');
  }

  // Pede a varredura ao backend (no máx. a cada 15 s para o mesmo contexto).
  function requestProjectSkills({ force = false } = {}) {
    const sc = projectSkillsScope();
    const key = projectSkillsKeyOf(sc);
    if (key !== AI.projectSkillsKey) AI.projectSkills = [];
    const r = AI.projectSkillsReq;
    if (!force && r.key === key && Date.now() - r.at < 15_000) return;
    AI.projectSkillsReq = { key, at: Date.now() };
    aiSend('listProjectSkills', sc);
  }

  function normalizeProjectSkill(raw) {
    return {
      id: `proj:${raw.slug}`,
      slug: raw.slug,
      name: raw.name || raw.slug,
      description: raw.description || '',
      enabled: true,
      activation: 'manual',
      category: '',
      icon: 'folder',
      color: '#14b8a6',
      project: true,
      path: raw.path || '',
      displayPath: raw.displayPath || raw.path || '',
      location: raw.location || '',
    };
  }

  function findSkillByPath(rawPath) {
    const s = String(rawPath || '').trim().replace(/^file:\/\/\/?/i, '');
    const m = s.match(/(?:^|[\\\/])skills[\\\/]([a-z0-9][a-z0-9_-]*)(?:[\\\/]SKILL\.md)?$/i);
    return m ? findSkillByRef(m[1]) : null;
  }

  function skillColorFor(sk) {
    return (sk && sk.color) || SKILL_CAT_COLORS[sk?.category] || '#8b5cf6';
  }

  function skillIconMarkup(sk) {
    const catIcon = (SKILL_CATEGORIES.find((c) => c.id === sk?.category) || {}).icon;
    return ICONS[sk?.icon] || ICONS[catIcon] || ICONS.sparkles;
  }

  function looksLikePath(raw) {
    const s = String(raw || '').trim();
    if (!s || s.length > 320 || /[\r\n]/.test(s)) return false;
    if (/^https?:\/\//i.test(s) || /^data:/i.test(s)) return false;
    if (/^[A-Za-z]:[\\\/]/.test(s)) return true;
    if (s.includes('\\') || s.includes('/')) return !/\s{2,}/.test(s);
    return /\.[a-zA-Z0-9]{1,8}$/.test(s) && !/\s/.test(s);
  }

  function compactPathLabel(raw) {
    const s = String(raw || '').trim();
    if (s.length <= 36) return s;
    const parts = s.split(/[\\\/]+/).filter(Boolean);
    if (parts.length >= 2) {
      const tail = parts.slice(-2).join('/');
      if (tail.length <= 38) return tail;
    }
    return parts[parts.length - 1] || s;
  }

  function connColorFor(kind) {
    return typeof BRAND_LOGOS !== 'undefined' ? BRAND_LOGOS.color(kind) : '#94a3b8';
  }

  function connNeutralFor(kind) {
    return typeof BRAND_LOGOS !== 'undefined' && typeof BRAND_LOGOS.isNeutral === 'function'
      ? BRAND_LOGOS.isNeutral(kind)
      : false;
  }

  function connIconHtmlFor(kind, name) {
    if (typeof BRAND_LOGOS !== 'undefined' && typeof BRAND_LOGOS.iconHtml === 'function') {
      return BRAND_LOGOS.iconHtml(kind, name);
    }
    const ch = (String(name || kind || 'M').trim()[0] || 'M').toUpperCase();
    return `<span class="ai-ref-initial">${escHtml(ch)}</span>`;
  }

  function buildConnPillHtml(c, { removable = false } = {}) {
    const col = connColorFor(c.kind);
    const neutral = connNeutralFor(c.kind) ? '1' : '0';
    const paused = c.connected && !c.enabled ? ' paused' : '';
    const title = `${c.name || c.kind} (@${c.kind})`;
    return `<span class="ai-ref-pill conn${paused}" data-ref-type="conn" data-conn-kind="${escHtml(c.kind)}" data-token="@${escHtml(c.kind)}" data-neutral="${neutral}" style="--ref-c:${escHtml(col)}" title="${escHtml(title)}"${removable ? ' contenteditable="false"' : ''}><span class="ai-ref-ico">${connIconHtmlFor(c.kind, c.name)}</span><span class="ai-ref-lbl">${escHtml(c.name || c.kind)}</span>${removable ? '<button type="button" class="ai-ref-x" tabindex="-1" aria-label="Remover">×</button>' : ''}</span>`;
  }

  function buildSkillPillHtml(sk, { removable = false, path = '' } = {}) {
    const col = skillColorFor(sk);
    const paused = !sk.enabled ? ' paused' : '';
    const title = `${sk.name || sk.slug} (/${sk.slug})${sk.description ? ' — ' + sk.description : ''}`;
    return `<span class="ai-ref-pill skill${paused}" data-ref-type="skill" data-skill-id="${escHtml(sk.id)}" data-skill-slug="${escHtml(sk.slug)}" data-token="/${escHtml(sk.slug)}"${path ? ` data-path="${escHtml(path)}"` : ''} style="--ref-c:${escHtml(col)}" title="${escHtml(title)}"${removable ? ' contenteditable="false"' : ''}><span class="ai-ref-ico">${skillIconMarkup(sk)}</span><span class="ai-ref-slash">/</span><span class="ai-ref-lbl">${escHtml(sk.name || sk.slug)}</span>${removable ? '<button type="button" class="ai-ref-x" tabindex="-1" aria-label="Remover">×</button>' : ''}</span>`;
  }

  function buildPathPillHtml(rawPath, displayLabel = '') {
    const clean = String(rawPath || '').trim();
    const base = basenameOfPath(clean);
    const hasExt = /\.[a-zA-Z0-9]{1,8}$/.test(base);
    const ico = hasExt ? (fileTypeMeta({ name: base }).icon || ICONS.fileText) : (ICONS.folder || ICONS.fileText);
    const lbl = displayLabel || compactPathLabel(clean);
    return `<a class="ai-ref-pill path" data-ref-type="path" data-path="${escHtml(clean)}" title="${escHtml(clean)}"><span class="ai-ref-ico">${ico}</span><span class="ai-ref-lbl">${escHtml(lbl)}</span></a>`;
  }

  function buildDocPillHtml(x, { removable = false } = {}) {
    const t = String(x.title || 'Documento').replace(/[[\]()]/g, '');
    return `<span class="ai-ref-pill doc" data-ref-type="doc" data-doc-id="${escHtml(x.id)}" data-token="[${escHtml(t)}](doc:${escHtml(x.id)})" title="${escHtml(t)}"${removable ? ' contenteditable="false"' : ' role="link" tabindex="0"'}><span class="ai-ref-ico">${Docs.icon(x.kind)}</span><span class="ai-ref-lbl">${escHtml(t)}</span>${removable ? '<button type="button" class="ai-ref-x" tabindex="-1" aria-label="Remover">×</button>' : ''}</span>`;
  }

  function insertDoc(x) {
    if (!refs.input) return;
    refs.input.append(createComposerPillEl('doc', x), document.createTextNode(' '));
    placeCaretAtEnd(refs.input);
    syncInputEmptyClass();
    updateSendButtonState();
  }

  function createComposerPillEl(type, item) {
    const wrap = document.createElement('span');
    wrap.innerHTML = type === 'conn'
      ? buildConnPillHtml(item, { removable: true })
      : type === 'doc' ? buildDocPillHtml(item, { removable: true })
      : buildSkillPillHtml(item, { removable: true });
    const pill = wrap.firstElementChild;
    const xBtn = pill?.querySelector('.ai-ref-x');
    if (xBtn) {
      xBtn.addEventListener('mousedown', (e) => { e.preventDefault(); e.stopPropagation(); });
      xBtn.addEventListener('click', (e) => {
        e.preventDefault();
        e.stopPropagation();
        const next = pill.nextSibling;
        pill.remove();
        if (next && next.nodeType === 3 && next.nodeValue === ' ') next.remove();
        Sound.play('tick');
        syncInputEmptyClass();
        updateSendButtonState();
        refs.input?.focus();
      });
    }
    return pill;
  }

  function syncInputEmptyClass() {
    if (!refs.input) return;
    if (AI.voice) { dictSync(AI.voice); return; }
    if (refs.input.querySelector('.ai-ref-pill')) return;
    const raw = (refs.input.textContent || '').replace(/[\u200B\u00A0\r\n]/g, '');
    if (!raw && refs.input.childNodes.length) {
      refs.input.replaceChildren();
    }
  }

  function getComposerText() {
    if (!refs.input) return '';
    let out = '';
    const walk = (node) => {
      if (!node) return;
      if (node.nodeType === 3) {
        out += (node.nodeValue || '').replace(/\u00A0/g, ' ').replace(/\u200B/g, '');
        return;
      }
      if (node.nodeType !== 1) return;
      if (node.classList?.contains('ai-ref-pill')) {
        out += node.dataset.token || '';
        return;
      }
      if (node.nodeName === 'BR') {
        out += '\n';
        return;
      }
      const isBlock = node !== refs.input && (node.nodeName === 'DIV' || node.nodeName === 'P');
      if (isBlock && out.length > 0 && !out.endsWith('\n')) out += '\n';
      for (const ch of node.childNodes) walk(ch);
    };
    walk(refs.input);
    return out;
  }

  function placeCaretAtEnd(el) {
    if (!el) return;
    const sel = window.getSelection();
    if (!sel) return;
    const r = document.createRange();
    r.selectNodeContents(el);
    r.collapse(false);
    sel.removeAllRanges();
    sel.addRange(r);
  }

  function setComposerText(str) {
    if (!refs.input) return;
    refs.input.replaceChildren();
    const lines = String(str || '').replace(/\r\n/g, '\n').split('\n');
    const tokenRe = /(^|[\s(\["'])([@\/])([a-zA-Z0-9][a-zA-Z0-9._-]{0,63})(?=$|[\s.,;:!?\)\]"'])/g;
    lines.forEach((line, li) => {
      if (li > 0) refs.input.append(document.createElement('br'));
      let pos = 0;
      let m;
      tokenRe.lastIndex = 0;
      while ((m = tokenRe.exec(line)) !== null) {
        const pre = m[1] || '';
        const sigil = m[2];
        const key = m[3];
        const item = sigil === '@' ? findConnectorByRef(key) : findSkillByRef(key);
        if (!item) continue;
        const tokenStart = m.index + pre.length;
        if (tokenStart > pos) refs.input.append(document.createTextNode(line.slice(pos, tokenStart)));
        refs.input.append(createComposerPillEl(sigil === '@' ? 'conn' : 'skill', item));
        pos = tokenRe.lastIndex;
      }
      if (pos < line.length) refs.input.append(document.createTextNode(line.slice(pos)));
    });
    syncInputEmptyClass();
    updateSendButtonState();
    placeCaretAtEnd(refs.input);
  }

  function clearComposerInput() {
    if (!refs.input) return;
    refs.input.replaceChildren();
    closeMentionMenu();
    syncInputEmptyClass();
    updateSendButtonState();
    saveDraftNow();
  }

  /* Rascunho por contexto: cada conversa (e a "Nova conversa" de cada projeto/agente) guarda o próprio texto. */
  const DRAFTS_LS = 'solas.aiDrafts';
  let draftsMap = null;
  let draftSaveTimer = 0;
  function drafts() {
    if (!draftsMap) { try { draftsMap = JSON.parse(localStorage.getItem(DRAFTS_LS) || '{}') || {}; } catch { draftsMap = {}; } }
    return draftsMap;
  }
  function draftKeyNow() {
    if (AI.activeConvId) return `c:${AI.activeConvId}`;
    if (AI.activeAgentId) return `a:${AI.activeAgentId}`;
    return `p:${AI.activeProjectId || ''}`;
  }
  function saveDraftNow() {
    clearTimeout(draftSaveTimer);
    if (!refs.input || AI._draftKey == null) return;
    const d = drafts();
    const html = getComposerText().trim() ? refs.input.innerHTML : '';
    if (html) d[AI._draftKey] = html; else delete d[AI._draftKey];
    try { localStorage.setItem(DRAFTS_LS, JSON.stringify(d)); } catch {}
  }
  function saveDraftSoon() {
    clearTimeout(draftSaveTimer);
    draftSaveTimer = setTimeout(() => {
      saveDraftNow();
      if (refs.searchFilter?.value === 'draft') renderConvList();
    }, 250);
  }
  function syncDraft() {
    if (!refs.input) return;
    const k = draftKeyNow();
    if (k === AI._draftKey) return;
    if (AI._draftKey != null) {
      if (AI.voice) dictEnd(AI.voice, true); // trocou de conversa: o que foi ditado fica no rascunho dela
      saveDraftNow();
      if (AI.pendingAttachments.length) AI.draftAttachments.set(AI._draftKey, AI.pendingAttachments);
      AI.pendingAttachments = AI.draftAttachments.get(k) || [];
      AI.draftAttachments.delete(k);
      renderAttachTray();
    }
    AI._draftKey = k;
    renderQueue();
    restoreSel(k);
    const html = drafts()[k] || '';
    refs.input.innerHTML = html;
    closeMentionMenu();
    syncInputEmptyClass();
    updateSendButtonState();
    if (html && document.activeElement === refs.input) placeCaretAtEnd(refs.input);
  }

  /* Modelo por contexto: conversas guardam o próprio (conv.model); cada "Nova conversa" de projeto/agente guarda o seu aqui. */
  const SELS_LS = 'solas.aiSels';
  let selsMap = null;
  function sels() {
    if (!selsMap) { try { selsMap = JSON.parse(localStorage.getItem(SELS_LS) || '{}') || {}; } catch { selsMap = {}; } }
    return selsMap;
  }
  function rememberSel() {
    const k = AI._draftKey;
    if (k == null || k.startsWith('c:')) return;
    sels()[k] = { a: AI.selectedAccountId, m: AI.selectedModel, e: AI.draftEffort };
    try { localStorage.setItem(SELS_LS, JSON.stringify(selsMap)); } catch {}
  }
  function restoreSel(k) {
    let a, m, e;
    if (k.startsWith('c:')) {
      const c = AI.activeConv;
      if (!c || `c:${c.id}` !== k) return; // convDetail aplica quando chegar
      a = c.accountId; m = c.model; e = c.effort;
    } else if (k.startsWith('a:')) {
      return; // agente aplica o próprio modelo
    } else {
      const s = sels()[k];
      a = s?.a || settings.aiLastAccount; m = s?.m || settings.aiLastModel; e = s?.e || settings.aiLastEffort;
    }
    if (!a || !findAccount(a)) return;
    AI.selectedAccountId = a;
    if (m) AI.selectedModel = m;
    if (e) AI.draftEffort = e;
    ensureSelection();
  }

  function insertTextAtCaret(text) {
    if (!refs.input) return;
    const sel = window.getSelection();
    if (!sel || !sel.rangeCount || !refs.input.contains(sel.anchorNode)) {
      refs.input.append(document.createTextNode(text));
      placeCaretAtEnd(refs.input);
      return;
    }
    const range = sel.getRangeAt(0);
    range.deleteContents();
    const lines = String(text).replace(/\r\n/g, '\n').split('\n');
    const frag = document.createDocumentFragment();
    let lastNode = null;
    lines.forEach((ln, idx) => {
      if (idx > 0) {
        const br = document.createElement('br');
        frag.append(br);
        lastNode = br;
      }
      if (ln) {
        const tn = document.createTextNode(ln);
        frag.append(tn);
        lastNode = tn;
      }
    });
    range.insertNode(frag);
    if (lastNode) {
      const nr = document.createRange();
      if (lastNode.nodeType === 3) nr.setStart(lastNode, lastNode.nodeValue.length);
      else nr.setStartAfter(lastNode);
      nr.collapse(true);
      sel.removeAllRanges();
      sel.addRange(nr);
    }
  }

  function buildMentionCandidates(trigger, query) {
    const q = normSearchText(query.trim());
    const out = [];
    if (trigger === '@') {
      const split = AI.connections.some((c) => isGoogleApp(c) && c.connected);
      const all = (AI.connections || []).filter((c) => {
        if (split ? c.kind === 'google' : isGoogleApp(c)) return false;
        if (!q) return true;
        const accs = (c.accounts || []).map((a) => `${a.account || ''} ${a.label || ''}`).join(' ');
        const hay = normSearchText(`${c.name || ''} ${c.kind || ''} ${c.desc || ''} ${c.category || ''} ${accs}`);
        return hay.includes(q);
      });
      const active = all.filter((c) => c.connected && c.enabled).sort((a, b) => String(a.name).localeCompare(String(b.name)));
      const paused = all.filter((c) => c.connected && !c.enabled).sort((a, b) => String(a.name).localeCompare(String(b.name)));
      const catalog = all.filter((c) => !c.connected).sort((a, b) => String(a.name).localeCompare(String(b.name)));
      for (const c of active) out.push({ type: 'conn', group: 'active', groupLabel: 'Conexões ativas', item: c });
      for (const c of paused) out.push({ type: 'conn', group: 'paused', groupLabel: 'Pausadas · clique para ativar', item: c });
      for (const x of Docs.match(q)) out.push({ type: 'doc', group: 'docs', groupLabel: q ? 'Documentos' : 'Documentos recentes', item: x });
      const showCatalog = q.length > 0 || (active.length + paused.length) < 5;
      if (showCatalog) {
        for (const c of catalog.slice(0, 8)) {
          out.push({ type: 'conn', group: 'catalog', groupLabel: 'Disponíveis para conectar', item: c });
        }
      }
    } else {
      const all = (AI.skills || []).filter((sk) => {
        if (!q) return true;
        const tags = Array.isArray(sk.tags) ? sk.tags.join(' ') : '';
        const hay = normSearchText(`${sk.name || ''} ${sk.slug || ''} ${sk.description || ''} ${sk.category || ''} ${tags}`);
        return hay.includes(q);
      });
      const byRank = (a, b) => {
        if (!!b.pinned !== !!a.pinned) return b.pinned ? 1 : -1;
        if ((b.useCount || 0) !== (a.useCount || 0)) return (b.useCount || 0) - (a.useCount || 0);
        return String(a.name || a.slug).localeCompare(String(b.name || b.slug));
      };
      const active = all.filter((s) => s.enabled).sort(byRank);
      const paused = all.filter((s) => !s.enabled).sort(byRank);
      const proj = (AI.projectSkills || []).filter((sk) => {
        if (!q) return true;
        return normSearchText(`${sk.name || ''} ${sk.slug || ''} ${sk.description || ''} ${sk.location || ''}`).includes(q);
      }).sort((a, b) => String(a.name || a.slug).localeCompare(String(b.name || b.slug)));
      for (const sk of proj) out.push({ type: 'skill', group: 'project', groupLabel: 'Skills deste projeto', item: sk });
      for (const sk of active) out.push({ type: 'skill', group: 'active', groupLabel: 'Skills ativas', item: sk });
      const saved = Chat.matchPrompts(q);
      out.unshift(...(q ? saved : saved.slice(0, 4)).map((p) => ({ type: 'prompt', group: 'prompts', groupLabel: 'Seus prompts', item: p })));
      for (const sk of paused) out.push({ type: 'skill', group: 'paused', groupLabel: 'Pausadas · clique para ativar', item: sk });
    }
    return out;
  }

  function closeMentionMenu() {
    if (AI.mention?.el) AI.mention.el.remove();
    AI.mention = null;
  }

  function setMentionActive(idx, { scroll = false } = {}) {
    if (!AI.mention || !AI.mention.items.length) return;
    const len = AI.mention.items.length;
    const next = ((idx % len) + len) % len;
    AI.mention.activeIdx = next;
    const btns = AI.mention.el?.querySelectorAll('.ai-mention-item') || [];
    btns.forEach((b, i) => b.classList.toggle('active', i === next));
    if (scroll && btns[next]) btns[next].scrollIntoView({ block: 'nearest' });
  }

  function selectMentionItem(entry) {
    const m = AI.mention;
    if (!m || !entry) return;
    const { anchorNode, startOffset, endOffset } = m;
    closeMentionMenu();

    if (entry.type === 'prompt') {
      if (anchorNode?.isConnected) {
        const val = anchorNode.nodeValue || '';
        anchorNode.nodeValue = val.slice(0, startOffset) + val.slice(endOffset);
      }
      Chat.usePrompt(entry.item);
      return;
    }
    if (entry.type === 'conn' && !entry.item.connected) {
      if (anchorNode && anchorNode.isConnected) {
        const val = anchorNode.nodeValue || '';
        anchorNode.nodeValue = val.slice(0, startOffset) + val.slice(endOffset);
        syncInputEmptyClass();
        updateSendButtonState();
      }
      openConnSheet(entry.item.kind);
      return;
    }

    if (entry.type === 'conn') {
      const c = entry.item;
      if (!c.enabled) {
        c.enabled = true;
        aiSend('toggleConnector', { kind: c.via || c.kind, enabled: true });
        renderConnectionsNav();
        toast(`${c.name} ativado`);
      }
    } else if (entry.type === 'skill') {
      const sk = entry.item;
      if (!sk.enabled) {
        sk.enabled = true;
        aiSend('toggleSkill', { skillId: sk.id, enabled: true });
        renderSkillsNav();
        toast(`Skill "${sk.name}" ativada`);
      }
    }

    if (anchorNode && anchorNode.isConnected && refs.input?.contains(anchorNode)) {
      const val = anchorNode.nodeValue || '';
      const before = val.slice(0, startOffset);
      const after = val.slice(endOffset);
      const pill = createComposerPillEl(entry.type, entry.item);
      const parent = anchorNode.parentNode;
      const trailText = /^\s/.test(after) ? after : (' ' + after);
      const trailNode = document.createTextNode(trailText);

      if (before) {
        anchorNode.nodeValue = before;
        parent.insertBefore(pill, anchorNode.nextSibling);
        parent.insertBefore(trailNode, pill.nextSibling);
      } else {
        parent.insertBefore(pill, anchorNode);
        parent.insertBefore(trailNode, anchorNode);
        anchorNode.remove();
      }

      const sel = window.getSelection();
      if (sel) {
        const r = document.createRange();
        r.setStart(trailNode, /^\s/.test(after) ? 1 : 1);
        r.collapse(true);
        sel.removeAllRanges();
        sel.addRange(r);
      }
    } else if (refs.input) {
      const pill = createComposerPillEl(entry.type, entry.item);
      const trailNode = document.createTextNode(' ');
      refs.input.append(pill, trailNode);
      placeCaretAtEnd(refs.input);
    }

    Sound.play('click');
    refs.input?.focus();
    syncInputEmptyClass();
    updateSendButtonState();
  }

  function renderMentionMenu() {
    const m = AI.mention;
    if (!m || !refs.composer) return;
    if (!m.el) {
      m.el = h('div.ai-mention-pop');
      document.body.append(m.el);
    }
    const pop = m.el;
    pop.replaceChildren();

    const isConn = m.trigger === '@';
    const items = m.items;
    if (m.activeIdx >= items.length) m.activeIdx = 0;

    const hd = h('div.ai-mention-hd', null,
      h(`span.ai-mention-tag${isConn ? '.conn' : '.skill'}`, null,
        svg(isConn ? ICONS.plug : ICONS.zap),
        h('span', null, isConn ? 'Conexões e documentos' : 'Prompts e skills'),
      ),
      m.query ? h('span.ai-mention-q', null, `${m.trigger}${m.query}`) : null,
      h('span.ai-mention-cnt', null, `${items.length}`),
      h('span.ai-mention-hints', null,
        h('kbd', null, '↑↓'),
        h('kbd', null, '↵'),
        h('kbd', null, 'Esc'),
      ),
    );
    pop.append(hd);

    const list = h('div.ai-mention-list');
    if (!items.length) {
      list.append(
        h('div.ai-mention-empty', null,
          isConn
            ? (m.query ? `Nenhuma conexão encontrada para "${m.query}"` : 'Nenhuma conexão disponível')
            : (m.query ? `Nada encontrado para "${m.query}"` : 'Nenhum prompt ou skill ainda'),
        ),
      );
    } else {
      let lastGroup = '';
      items.forEach((entry, idx) => {
        if (entry.group !== lastGroup) {
          lastGroup = entry.group;
          list.append(h('div.ai-mention-sec', null, entry.groupLabel));
        }
        if (entry.type === 'prompt') {
          const p = entry.item;
          list.append(h(`button.ai-mention-item${idx === m.activeIdx ? '.active' : ''}`, {
            type: 'button', onmousedown: (e) => e.preventDefault(), onmouseenter: () => setMentionActive(idx), onclick: () => selectMentionItem(entry),
          }, h('div.ai-mention-ico.doc', null, svg(ICONS.messageSquare)),
            h('div.ai-mention-meta', null, h('div.ai-mention-top', null, h('span.ai-mention-name', null, p.title)), h('div.ai-mention-sub', null, p.text.replace(/\s+/g, ' ').slice(0, 120)))));
        } else if (entry.type === 'doc') {
          const x = entry.item;
          list.append(h(`button.ai-mention-item${idx === m.activeIdx ? '.active' : ''}`, {
            type: 'button',
            onmousedown: (e) => e.preventDefault(),
            onmouseenter: () => setMentionActive(idx),
            onclick: () => selectMentionItem(entry),
          },
            h('div.ai-mention-ico.doc', null, svg(Docs.icon(x.kind))),
            h('div.ai-mention-meta', null,
              h('div.ai-mention-top', null, h('span.ai-mention-name', null, x.title)),
              h('div.ai-mention-sub', null, `${Docs.kindName(x.kind)}, ${fmtRelTime(x.updated)}`))));
        } else if (entry.type === 'conn') {
          const c = entry.item;
          const col = connColorFor(c.kind);
          const neutral = connNeutralFor(c.kind) ? '1' : '0';
          const icoWrap = h('div.ai-mention-ico.conn', {
            dataset: { neutral },
            style: `--ref-c:${col}`,
          });
          icoWrap.innerHTML = connIconHtmlFor(c.kind, c.name);
          const accSub = (c.accounts || []).map((a) => a.account || a.label).filter(Boolean).join(', ');
          const sub = accSub || c.desc || '';
          const badge = c.connected
            ? (c.enabled
                ? h('span.ai-mention-badge.ok', null, h('i'), h('span', null, 'Ativo'))
                : h('span.ai-mention-badge.warn', null, h('span', null, 'Ativar')))
            : h('span.ai-mention-badge.cat', null, h('span', null, 'Conectar'));

          const row = h(`button.ai-mention-item${idx === m.activeIdx ? '.active' : ''}`, {
            type: 'button',
            onmousedown: (e) => e.preventDefault(),
            onmouseenter: () => setMentionActive(idx),
            onclick: () => selectMentionItem(entry),
          },
            icoWrap,
            h('div.ai-mention-meta', null,
              h('div.ai-mention-top', null,
                h('span.ai-mention-name', null, c.name || c.kind),
                h('span.ai-mention-tok', null, `@${c.kind}`),
              ),
              sub ? h('div.ai-mention-sub', null, sub) : null,
            ),
            badge,
          );
          list.append(row);
        } else {
          const sk = entry.item;
          const col = skillColorFor(sk);
          const icoWrap = h('div.ai-mention-ico.skill', { style: `--ref-c:${col}` });
          icoWrap.innerHTML = skillIconMarkup(sk);
          const modeLabel = sk.project ? 'Projeto' : !sk.enabled ? 'Ativar' : (sk.activation === 'always' ? 'Sempre' : (sk.activation === 'manual' ? 'Manual' : 'Auto'));
          const badgeCls = sk.project ? '.proj' : !sk.enabled ? '.warn' : (sk.activation === 'always' ? '.ok' : '');
          const skSub = sk.project ? (sk.description || sk.displayPath) : sk.description;
          const row = h(`button.ai-mention-item${idx === m.activeIdx ? '.active' : ''}`, {
            type: 'button',
            onmousedown: (e) => e.preventDefault(),
            onmouseenter: () => setMentionActive(idx),
            onclick: () => selectMentionItem(entry),
          },
            icoWrap,
            h('div.ai-mention-meta', null,
              h('div.ai-mention-top', null,
                h('span.ai-mention-name', null, sk.name || sk.slug),
                h('span.ai-mention-tok', null, `/${sk.slug}`),
              ),
              skSub ? h('div.ai-mention-sub', { title: sk.project ? sk.displayPath : null }, skSub) : null,
            ),
            h(`span.ai-mention-badge${badgeCls}`, null,
              sk.enabled && sk.activation === 'always' ? h('i') : null,
              h('span', null, modeLabel),
            ),
          );
          list.append(row);
        }
      });
    }
    pop.append(list);

    const cr = refs.composer.getBoundingClientRect();
    const w = Math.min(460, Math.max(280, cr.width));
    pop.style.width = w + 'px';
    pop.style.left = clamp(cr.left, 12, innerWidth - w - 12) + 'px';
    pop.style.bottom = Math.max(12, innerHeight - cr.top + 8) + 'px';
  }

  function checkMentionTrigger() {
    if (!refs.input || AI.view !== 'chat') { closeMentionMenu(); return; }
    const sel = window.getSelection();
    if (!sel || !sel.rangeCount || !sel.isCollapsed) { closeMentionMenu(); return; }
    const range = sel.getRangeAt(0);
    const node = range.startContainer;
    if (!node || node.nodeType !== 3 || !refs.input.contains(node)) { closeMentionMenu(); return; }

    const before = (node.nodeValue || '').slice(0, range.startOffset);
    const m = before.match(/(^|[\s(\["'])([@\/])([^\s@\/]*)$/);
    if (!m) { closeMentionMenu(); return; }

    const pre = m[1] || '';
    const trigger = m[2];
    const query = m[3] || '';
    const startOffset = range.startOffset - 1 - query.length;
    if (startOffset === 0 && !pre) {
      const prev = node.previousSibling;
      const prevOk = !prev
        || prev.nodeName === 'BR'
        || prev.classList?.contains('ai-ref-pill')
        || (prev.nodeType === 3 && /[\s(\["']$/.test(prev.nodeValue || ''));
      if (!prevOk) { closeMentionMenu(); return; }
    }

    if (trigger === '/') requestProjectSkills();
    const items = buildMentionCandidates(trigger, query);
    const prevEl = AI.mention?.el || null;
    const sameMode = AI.mention && AI.mention.trigger === trigger && AI.mention.query === query;
    AI.mention = {
      el: prevEl,
      trigger,
      query,
      anchorNode: node,
      startOffset,
      endOffset: range.startOffset,
      items,
      activeIdx: sameMode ? AI.mention.activeIdx : 0,
    };
    renderMentionMenu();
  }

  function pillBeforeCaret(sel) {
    if (!sel || !sel.rangeCount || !sel.isCollapsed) return null;
    const r = sel.getRangeAt(0);
    const c = r.startContainer;
    if (!refs.input?.contains(c)) return null;
    if (c.nodeType === 3 && r.startOffset === 0) {
      const p = c.previousSibling;
      return p && p.nodeType === 1 && p.classList.contains('ai-ref-pill') ? p : null;
    }
    if (c.nodeType === 1 && r.startOffset > 0) {
      const p = c.childNodes[r.startOffset - 1];
      return p && p.nodeType === 1 && p.classList.contains('ai-ref-pill') ? p : null;
    }
    return null;
  }

  function handleComposerKeydown(e) {
    if (AI.mention) {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        setMentionActive((AI.mention.activeIdx || 0) + 1, { scroll: true });
        return;
      }
      if (e.key === 'ArrowUp') {
        e.preventDefault();
        setMentionActive((AI.mention.activeIdx || 0) - 1, { scroll: true });
        return;
      }
      if ((e.key === 'Enter' && !e.shiftKey) || e.key === 'Tab') {
        const entry = AI.mention.items[AI.mention.activeIdx];
        if (entry) {
          e.preventDefault();
          selectMentionItem(entry);
          return;
        }
      }
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        closeMentionMenu();
        return;
      }
    }
    if (e.key === 'Backspace') {
      const pill = pillBeforeCaret(window.getSelection());
      if (pill) {
        e.preventDefault();
        pill.remove();
        Sound.play('tick');
        syncInputEmptyClass();
        updateSendButtonState();
        checkMentionTrigger();
        return;
      }
    }
    if (e.key === 'Escape' && AI.voice) {
      e.preventDefault();
      e.stopPropagation();
      cancelVoice();
      return;
    }
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      if (!e.repeat) handleSubmit();
    }
  }

  function resolveInlineRefTokens(str, stash) {
    let s = String(str || '');
    // Citações ["path"] ou ['path'] (fora de links Markdown [...](...))
    s = s.replace(/\[(["'])([^"'\n]{1,320})\1\](?!\()/g, (full, _q, inner) => {
      const t = inner.trim();
      const skByPath = findSkillByPath(t) || (t.startsWith('/') ? findSkillByRef(t.slice(1)) : null);
      if (skByPath) return stash(buildSkillPillHtml(skByPath, { path: looksLikePath(t) ? t : '' }));
      if (t.startsWith('@')) {
        const c = findConnectorByRef(t.slice(1));
        if (c) return stash(buildConnPillHtml(c));
      }
      if (looksLikePath(t)) return stash(buildPathPillHtml(t));
      return full;
    });
    // Menções @conector
    s = s.replace(/(^|[\s(\["'«:—])@([a-zA-Z0-9][a-zA-Z0-9._-]{0,63})(?=$|[\s.,;:!?\)\]"'»—])/g, (full, pre, ref) => {
      const c = findConnectorByRef(ref);
      return c ? pre + stash(buildConnPillHtml(c)) : full;
    });
    // Invocações /skill
    s = s.replace(/(^|[\s(\["'«:—])\/([a-zA-Z0-9][a-zA-Z0-9_-]{1,63})(?=$|[\s.,;:!?\)\]"'»—])/g, (full, pre, ref) => {
      const sk = findSkillByRef(ref);
      return sk ? pre + stash(buildSkillPillHtml(sk)) : full;
    });
    return s;
  }

  function renderUserBubbleHtml(raw) {
    const tokens = [];
    const stash = (html) => `\x00U${tokens.push(html) - 1}\x00`;
    let s = resolveInlineRefTokens(raw, stash);
    s = escHtml(s);
    return s.replace(/\x00U(\d+)\x00/g, (_, i) => tokens[Number(i)]);
  }

  function resolveRefFilePath(rawPath) {
    const p = normalizeLocalPath(rawPath);
    if (isAbsoluteWinPath(p)) return p;
    const base = effectiveCwd();
    if (base) return base.replace(/[\\\/]+$/, '') + '\\' + p.replace(/^[\\\/]+/, '').replace(/\//g, '\\');
    return p;
  }

  function wireRefPillInteractions(root) {
    if (!root) return;
    for (const el of root.querySelectorAll('.ai-ref-pill[data-ref-type="doc"]')) {
      el.addEventListener('click', (e) => { e.preventDefault(); e.stopPropagation(); Sound.play('click'); Docs.open(el.dataset.docId); });
    }
    for (const el of root.querySelectorAll('.ai-ref-pill[data-ref-type="conn"]')) {
      el.addEventListener('click', (e) => {
        e.preventDefault();
        e.stopPropagation();
        const kind = el.dataset.connKind || '';
        if (findConnectorByRef(kind)) {
          Sound.play('click');
          openConnSheet(kind);
        }
      });
    }
    for (const el of root.querySelectorAll('.ai-ref-pill[data-ref-type="skill"]')) {
      el.addEventListener('click', (e) => {
        e.preventDefault();
        e.stopPropagation();
        const sk = (AI.skills || []).find((s) => s.id === el.dataset.skillId) || findSkillByRef(el.dataset.skillSlug || '');
        if (sk?.project) {
          // Skill de projeto: abre no leitor lateral (ou no app padrão se não suportado)
          Sound.play('click');
          if (sk.path) openFileOrExternal(sk.path);
        } else if (sk) {
          Sound.play('click');
          openSkillModal({ skill: sk });
        } else if (el.dataset.path) {
          openFileOrExternal(resolveRefFilePath(el.dataset.path));
        }
      });
    }
    for (const el of root.querySelectorAll('.ai-ref-pill[data-ref-type="path"]')) {
      el.addEventListener('click', (e) => {
        e.preventDefault();
        e.stopPropagation();
        const resolved = resolveRefFilePath(el.dataset.path || '');
        if (resolved) openFileOrExternal(resolved);
      });
      el.addEventListener('contextmenu', (e) => {
        const resolved = resolveRefFilePath(el.dataset.path || '');
        if (!resolved) return;
        e.preventDefault();
        closeCtx();
        const canRead = typeof AiReader !== 'undefined' && AiReader.canOpen(resolved);
        placeCtx(h('div.ai-ctx', null,
          canRead
            ? h('button.ai-ctx-item', { onclick: () => { closeCtx(); AiReader.open(resolved, { reload: true }); } },
                svg(ICONS.eye), h('span', null, 'Abrir no leitor'))
            : null,
          h('button.ai-ctx-item', { onclick: () => { closeCtx(); send({ t: 'openPath', path: resolved }); } },
            svg(ICONS.externalLink), h('span', null, canRead ? 'Abrir no app padrão' : 'Abrir arquivo')),
          h('button.ai-ctx-item', { onclick: () => { closeCtx(); send({ t: 'revealPath', path: resolved }); } },
            svg(ICONS.folder), h('span', null, 'Mostrar na pasta')),
        ), e.clientX, e.clientY);
      });
    }
  }

  /* ───────────────────────────── Markdown Seguro (imagens inline + links web + arquivos locais) ───────────────────────────── */

  function escHtml(s) {
    return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  }

  function unescHtml(s) {
    return String(s).replace(/&quot;/g, '"').replace(/&gt;/g, '>').replace(/&lt;/g, '<').replace(/&amp;/g, '&');
  }

  function makeMdImgSlotHtml(altRaw, targetRaw) {
    const res = resolveMediaTarget(targetRaw);
    if (!res) return null;
    const ext = String(res.src || '').split(/[?#]/)[0].split('.').pop().toLowerCase();
    if (typeof AiRich !== 'undefined') {
      if (AiRich.isAudioExt(ext) || /^data:audio\//i.test(res.src)) {
        const key = 'aud_' + AiRich.hashStr(res.src);
        const payload = JSON.stringify({ src: res.src, caption: altRaw || '' });
        return `<div class="ai-rich-slot" data-kind="audio" data-rich-key="${escHtml(key)}" data-payload="${escHtml(payload)}"></div>`;
      }
      if (AiRich.isVideoExt(ext) || /^data:video\//i.test(res.src)) {
        const key = 'vid_' + AiRich.hashStr(res.src);
        const payload = JSON.stringify({ src: res.src, caption: altRaw || '' });
        return `<div class="ai-rich-slot" data-kind="video" data-rich-key="${escHtml(key)}" data-payload="${escHtml(payload)}"></div>`;
      }
      if (AiRich.isModel3DExt(ext)) {
        const key = 'm3d_' + AiRich.hashStr(res.src);
        const payload = JSON.stringify({ src: res.src, title: altRaw || '' });
        return `<div class="ai-rich-slot" data-kind="3d" data-rich-key="${escHtml(key)}" data-payload="${escHtml(payload)}"></div>`;
      }
    }
    return `<span class="ai-md-img-slot" data-source="${escHtml(res.source)}" data-src="${escHtml(res.src)}" data-alt="${escHtml(altRaw || '')}"></span>`;
  }

  function splitMdTableRow(row) {
    let s = String(row || '').trim();
    if (s.startsWith('|')) s = s.slice(1);
    if (s.endsWith('|') && !s.endsWith('\\|')) s = s.slice(0, -1);
    const cells = [];
    let cur = '', inCode = false;
    for (let i = 0; i < s.length; i++) {
      const ch = s[i];
      if (ch === '\\' && s[i + 1] === '|' && !inCode) { cur += '|'; i++; continue; }
      if (ch === '`') inCode = !inCode;
      if (ch === '|' && !inCode) { cells.push(cur.trim()); cur = ''; }
      else cur += ch;
    }
    cells.push(cur.trim());
    return cells;
  }

  function parseTableAlignments(sepLine) {
    return splitMdTableRow(sepLine).map((cell) => {
      const c = cell.trim();
      const left = c.startsWith(':');
      const right = c.endsWith(':');
      if (left && right) return 'center';
      if (right) return 'right';
      return 'left';
    });
  }

  function parseStandaloneImagesLine(line) {
    const t = String(line || '').trim();
    if (!t.startsWith('![')) return null;
    const re = /!\[([^\]]*)\]\((<[^>\n]+>|[^)\n]+)\)/g;
    const imgs = [];
    let pos = 0, m;
    while ((m = re.exec(t)) !== null) {
      if (t.slice(pos, m.index).trim()) return null;
      const slot = makeMdImgSlotHtml(m[1], m[2]);
      if (!slot) return null;
      imgs.push(slot);
      pos = re.lastIndex;
    }
    if (!imgs.length || t.slice(pos).trim()) return null;
    return imgs;
  }

  function renderInline(raw) {
    let s = String(raw || '');
    const tokens = [];
    const stash = (html) => `\x00T${tokens.push(html) - 1}\x00`;

    // 1. Código inline primeiro (protege conteúdo bruto, exceto tokens exatos @conector e /skill)
    s = s.replace(/`([^`\n]+)`/g, (_, code) => {
      const trimmed = code.trim();
      if (/^@([a-zA-Z0-9][a-zA-Z0-9._-]{0,63})$/.test(trimmed)) {
        const c = findConnectorByRef(trimmed.slice(1));
        if (c) return stash(buildConnPillHtml(c));
      }
      if (/^\/([a-zA-Z0-9][a-zA-Z0-9_-]{1,63})$/.test(trimmed)) {
        const sk = findSkillByRef(trimmed.slice(1));
        if (sk) return stash(buildSkillPillHtml(sk));
      }
      return stash(`<code>${escHtml(code)}</code>`);
    });

    // 2. Imagens Markdown: ![alt](url_ou_caminho_local) ou ![alt](<caminho com espacos>)
    s = s.replace(/!\[([^\]]*)\]\((<[^>\n]+>|[^)\n]+)\)/g, (full, alt, target) => {
      const slot = makeMdImgSlotHtml(alt, target);
      return slot ? stash(slot) : escHtml(full);
    });

    // 3. Links Markdown: aceita http(s):// E caminhos locais Windows (inclusive com espaços!)
    s = s.replace(/\[([^\]]+)\]\((<[^>\n]+>|[^)\n]+)\)/g, (_, label, rawTarget) => {
      const target = rawTarget.trim().replace(/^<|>$/g, '').trim();
      if (/^https?:\/\//i.test(target) && !/\s/.test(target)) {
        return stash(`<a data-href="${escHtml(target)}">${escHtml(label)}</a>`);
      }
      if (/^doc:[\w-]+$/.test(target)) return stash(buildDocPillHtml({ id: target.slice(4), title: unescHtml(label), kind: Docs.kind(target.slice(4)) }));
      const localPath = normalizeLocalPath(target);
      if (isAbsoluteWinPath(localPath)) {
        const sk = findSkillByPath(localPath);
        if (sk) return stash(buildSkillPillHtml(sk, { path: localPath }));
        return stash(`<a class="ai-file-link" data-path="${escHtml(localPath)}" title="${escHtml(localPath)}">${ICONS.fileText}<span>${escHtml(label)}</span></a>`);
      }
      return escHtml(label);
    });

    // 4. Citações ["path"], @conector e /skill (antes de escHtml/ênfase para proteger hífens e underscores)
    s = resolveInlineRefTokens(s, stash);

    // 5. Escapa o restante do texto e aplica formatação tipográfica
    s = escHtml(s);
    s = s.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
    s = s.replace(/__([^_]+)__/g, '<strong>$1</strong>');
    s = s.replace(/(^|[^*])\*([^*\n]+)\*/g, '$1<em>$2</em>');
    s = s.replace(/~~([^~]+)~~/g, '<del>$1</del>');
    s = s.replace(/\x00T(\d+)\x00/g, (_, i) => tokens[Number(i)]);
    return s;
  }

  // Realce leve de sintaxe numa passada só; cobre as linguagens comuns sem biblioteca externa.
  const HL_WORDS = new Set(('abstract and as assert async await break case catch class const continue crate def default del delete do elif else enum except export extends extern false False final finally fn for foreach from func function global go if impl implements import in instanceof interface is lambda let local loop match mod module move mut namespace new nil None not null or package pass private protected pub public raise readonly ref return self Self static struct super switch then this throw trait true True try type typeof undefined unsafe use using var void where while with yield end elseif until repeat select insert update from where join create table into values order by group limit echo param').split(' '));
  function highlightCode(code, lang) {
    if (!lang || code.length > 40000 || /^(text|txt|plaintext|md|markdown|log|csv)$/.test(lang)) return escHtml(code);
    if (/^(diff|patch)$/.test(lang)) {
      return code.split('\n').map((l) => (/^[+-]/.test(l) ? `<span class="hl-${l[0] === '+' ? 'add' : 'del'}">${escHtml(l)}</span>` : escHtml(l))).join('\n');
    }
    const com = /^(py|python|sh|bash|zsh|shell|ps1|powershell|yaml|yml|toml|ruby|rb|r|dockerfile|ini|conf|env)$/.test(lang) ? '#.*'
      : /^(sql|lua|luau)$/.test(lang) ? '--.*' : /^(html|xml|svg|vue)$/.test(lang) ? '<!--[\\s\\S]*?-->'
        : /^css$/.test(lang) ? '\\/\\*[\\s\\S]*?\\*\\/' : '\\/\\/.*|\\/\\*[\\s\\S]*?\\*\\/';
    const re = new RegExp(`(${com})|("(?:\\\\.|[^"\\\\\\n])*"|'(?:\\\\.|[^'\\\\\\n])*'|\`(?:\\\\.|[^\`\\\\])*\`)(\\s*:)?|(\\b\\d[\\w.]*\\b)|([A-Za-z_$][\\w$]*)(?=(\\s*\\()?)`, 'g');
    let out = '', last = 0;
    for (const m of code.matchAll(re)) {
      const cls = m[1] ? 'com' : m[2] ? (m[3] && /^jsonc?$/.test(lang) ? 'key' : 'str') : m[4] ? 'num' : HL_WORDS.has(m[5]) ? 'kw' : m[6] ? 'fn' : '';
      if (!cls) continue;
      const tok = m[1] || m[2] || m[4] || m[5];
      out += `${escHtml(code.slice(last, m.index))}<span class="hl-${cls}">${escHtml(tok)}</span>`;
      last = m.index + tok.length;
    }
    return out + escHtml(code.slice(last));
  }

  function renderMarkdown(md) {
    const src = String(md || '').replace(/\r\n/g, '\n');
    const blocks = [];
    const fenceRe = /```([^\n`]*)\n([\s\S]*?)(```|$)/g;
    let lastIdx = 0, m;
    while ((m = fenceRe.exec(src)) !== null) {
      if (m.index > lastIdx) blocks.push({ type: 'text', text: src.slice(lastIdx, m.index) });
      blocks.push({ type: 'code', lang: (m[1] || '').trim(), code: m[2].replace(/\n$/, ''), closed: m[3] === '```' });
      lastIdx = fenceRe.lastIndex;
    }
    if (lastIdx < src.length) blocks.push({ type: 'text', text: src.slice(lastIdx) });

    let html = '';
    for (const blk of blocks) {
      if (blk.type === 'code') {
        const langL = (blk.lang || '').toLowerCase();
        if (langL === 'solas-thread') {
          if (!blk.closed) { html += `<div class="ai-3d-skel"><span class="ai-spinner"></span><span>Preparando thread…</span></div>`; continue; }
          try {
            const parsed = JSON.parse(blk.code);
            const key = typeof AiRich !== 'undefined' ? AiRich.hashStr(blk.code) : String(blk.code.length);
            html += `<div class="ai-thread-slot" data-key="${escHtml(String(key))}" data-payload="${escHtml(JSON.stringify(parsed))}"></div>`;
            continue;
          } catch { /* JSON inválido: mostra como código */ }
        }
        if (AiDate.isLang(langL)) {
          if (!blk.closed) { html += '<div class="ai-3d-skel"><span class="ai-spinner"></span><span>Preparando ficha…</span></div>'; continue; }
          const spec = AiDate.parseBlock(blk.code);
          if (spec) {
            html += `<div class="ai-rich-slot" data-kind="date" data-rich-key="date_${AiRich.hashStr(blk.code)}" data-payload="${escHtml(JSON.stringify(spec))}"></div>`;
            continue;
          }
        }
        if (typeof AiRich !== 'undefined' && ['solas-3d', '3d', 'solas-audio', 'solas-video', 'solas-table', 'csv', 'tsv'].includes(langL)) {
          if (!blk.closed) {
            const lbl = (langL === 'solas-3d' || langL === '3d') ? 'Preparando cena 3D…'
              : langL === 'solas-audio' ? 'Preparando áudio…'
              : langL === 'solas-video' ? 'Preparando vídeo…'
              : 'Preparando planilha…';
            html += `<div class="ai-3d-skel"><span class="ai-spinner"></span><span>${lbl}</span></div>`;
            continue;
          }
          if (langL === 'csv' || langL === 'tsv') {
            const key = 'tbl_' + AiRich.hashStr(blk.code);
            const payload = JSON.stringify({ raw: blk.code, sep: langL === 'tsv' ? '\t' : null, title: langL.toUpperCase() });
            html += `<div class="ai-rich-slot" data-kind="table" data-rich-key="${escHtml(key)}" data-payload="${escHtml(payload)}"></div>`;
            continue;
          }
          try {
            const parsed = JSON.parse(blk.code);
            const kind = (langL === 'solas-3d' || langL === '3d') ? '3d'
              : langL === 'solas-audio' ? 'audio'
              : langL === 'solas-video' ? 'video'
              : 'table';
            const key = `${kind}_${AiRich.hashStr(blk.code)}`;
            html += `<div class="ai-rich-slot" data-kind="${kind}" data-rich-key="${escHtml(key)}" data-payload="${escHtml(JSON.stringify(parsed))}"></div>`;
            continue;
          } catch {
            // Se JSON inválido, cai no bloco de código normal para o usuário ver o conteúdo
          }
        }
        html += `<div class="ai-codeblock"><div class="ai-code-head"><span>${escHtml(blk.lang || 'código')}</span><button type="button" class="ai-code-copy">${ICONS.copy}<span>Copiar</span></button></div><pre><code class="ai-code-body">${highlightCode(blk.code, langL)}</code></pre></div>`;
        continue;
      }

      const lines = blk.text.split('\n');
      let i = 0;
      while (i < lines.length) {
        const line = lines[i];
        if (!line.trim()) { i++; continue; }

        // Linhas dedicadas de imagens/mídia Markdown consecutivas
        const imgRun = parseStandaloneImagesLine(line);
        if (imgRun) {
          const isAllImg = imgRun.every((s) => s.includes('ai-md-img-slot'));
          if (!isAllImg) {
            html += imgRun.join('');
            i++;
            continue;
          }
          const slots = [...imgRun];
          i++;
          while (i < lines.length) {
            if (!lines[i].trim()) {
              const nextImg = i + 1 < lines.length ? parseStandaloneImagesLine(lines[i + 1]) : null;
              if (nextImg && nextImg.every((s) => s.includes('ai-md-img-slot'))) { i++; continue; }
              break;
            }
            const more = parseStandaloneImagesLine(lines[i]);
            if (!more || !more.every((s) => s.includes('ai-md-img-slot'))) break;
            slots.push(...more);
            i++;
          }
          const cls = slots.length === 1 ? 'single' : (slots.length === 2 ? 'pair' : 'multi');
          html += `<div class="ai-md-gallery ${cls}">${slots.join('')}</div>`;
          continue;
        }

        const hm = line.match(/^(#{1,6})\s+(.+)$/);
        if (hm) { html += `<h${hm[1].length}>${renderInline(hm[2])}</h${hm[1].length}>`; i++; continue; }

        if (/^(\s*[-*_]\s*){3,}$/.test(line)) { html += '<hr>'; i++; continue; }

        if (line.startsWith('>')) {
          const qLines = [];
          while (i < lines.length && lines[i].startsWith('>')) { qLines.push(lines[i].replace(/^>\s?/, '')); i++; }
          const cm = qLines[0]?.match(/^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*(.*)$/i);
          if (cm) {
            const kind = cm[1].toLowerCase();
            const titles = { note: 'Nota', tip: 'Dica', important: 'Importante', warning: 'Atenção', caution: 'Cuidado' };
            const bodyLines = cm[2] ? [cm[2], ...qLines.slice(1)] : qLines.slice(1);
            html += `<div class="ai-callout ${kind}"><div class="ai-callout-hd">${titles[kind] || cm[1]}</div><div class="ai-callout-body">${bodyLines.map(renderInline).join('<br>')}</div></div>`;
          } else {
            html += `<blockquote>${qLines.map(renderInline).join('<br>')}</blockquote>`;
          }
          continue;
        }

        if (line.includes('|') && i + 1 < lines.length && /^\s*\|?[\s:-]+\|[\s|:-]*$/.test(lines[i + 1])) {
          const headers = splitMdTableRow(line);
          const aligns = parseTableAlignments(lines[i + 1]);
          i += 2;
          const rows = [];
          while (i < lines.length && lines[i].includes('|') && lines[i].trim()) { rows.push(splitMdTableRow(lines[i])); i++; }
          const thHtml = headers.map((c, ci) => `<th${aligns[ci] && aligns[ci] !== 'left' ? ` style="text-align:${aligns[ci]}"` : ''}>${renderInline(c)}</th>`).join('');
          const tbHtml = rows.map((r) => `<tr>${headers.map((_, ci) => `<td${aligns[ci] && aligns[ci] !== 'left' ? ` style="text-align:${aligns[ci]}"` : ''}>${renderInline(r[ci] ?? '')}</td>`).join('')}</tr>`).join('');
          html += `<div class="ai-md-table-wrap"><table><thead><tr>${thHtml}</tr></thead><tbody>${tbHtml}</tbody></table></div>`;
          continue;
        }

        if (/^\s*[-*+]\s+/.test(line)) {
          const items = [];
          while (i < lines.length && /^\s*[-*+]\s+/.test(lines[i])) { items.push(lines[i].replace(/^\s*[-*+]\s+/, '')); i++; }
          const isTaskList = items.some((it) => /^\[[ xX]\]\s+/.test(it));
          if (isTaskList) {
            html += `<ul class="ai-task-list">${items.map((it) => {
              const tm = it.match(/^\[([ xX])\]\s+([\s\S]+)$/);
              if (!tm) return `<li>${renderInline(it)}</li>`;
              const done = tm[1].toLowerCase() === 'x';
              return `<li class="ai-task-item${done ? ' done' : ''}"><span class="ai-task-box">${done ? ICONS.check : ''}</span><span class="ai-task-txt">${renderInline(tm[2])}</span></li>`;
            }).join('')}</ul>`;
          } else {
            html += `<ul>${items.map((it) => `<li>${renderInline(it)}</li>`).join('')}</ul>`;
          }
          continue;
        }

        if (/^\s*\d+\.\s+/.test(line)) {
          const items = [];
          while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) { items.push(lines[i].replace(/^\s*\d+\.\s+/, '')); i++; }
          html += `<ol>${items.map((it) => `<li>${renderInline(it)}</li>`).join('')}</ol>`;
          continue;
        }

        const pLines = [];
        while (i < lines.length && lines[i].trim() && !/^(#{1,6}\s|>|\s*[-*+]\s|\s*\d+\.\s)/.test(lines[i]) && !parseStandaloneImagesLine(lines[i])) {
          pLines.push(lines[i]); i++;
        }
        if (!pLines.length) {
          html += `<p>${renderInline(lines[i])}</p>`;
          i++;
        } else {
          html += `<p>${pLines.map(renderInline).join('<br>')}</p>`;
        }
      }
    }
    return html;
  }

  function wireMarkdownInteractions(root) {
    // Hidrata todas as imagens Markdown em cards interativos com galeria compartilhada no Lightbox
    const slots = Array.from(root.querySelectorAll('.ai-md-img-slot'));
    if (slots.length) {
      const galleryItems = slots.map((slot, i) => {
        const source = slot.dataset.source || 'url';
        const src = unescHtml(slot.dataset.src || '');
        const alt = unescHtml(slot.dataset.alt || '');
        return {
          id: `mdimg_${i}`,
          source,
          src,
          url: source === 'local' ? aiMediaUrl(src) : src,
          caption: alt,
          name: basenameOfPath(src),
          origin: '',
        };
      });
      slots.forEach((slot, i) => {
        const card = buildImageCardEl(galleryItems[i], galleryItems, i);
        slot.replaceWith(card);
      });
    }

    hydrateThreadCards(root);
    AiDate.hydrate(root);
    if (typeof AiRich !== 'undefined') {
      AiRich.hydrateRoot(root, { resolveMedia: resolveMediaTarget });
    }
    wireRefPillInteractions(root);

    for (const a of root.querySelectorAll('a[data-href]')) {
      a.addEventListener('click', (e) => {
        e.preventDefault();
        if (a.dataset.href && typeof newTab === 'function') newTab(a.dataset.href);
      });
    }
    for (const a of root.querySelectorAll('a[data-path]')) {
      a.addEventListener('click', (e) => {
        e.preventDefault();
        if (a.dataset.path) openFileOrExternal(a.dataset.path);
      });
      a.addEventListener('contextmenu', (e) => {
        const p = a.dataset.path;
        if (!p) return;
        e.preventDefault();
        closeCtx();
        const canRead = typeof AiReader !== 'undefined' && AiReader.canOpen(p);
        placeCtx(h('div.ai-ctx', null,
          canRead
            ? h('button.ai-ctx-item', { onclick: () => { closeCtx(); AiReader.open(p, { reload: true }); } },
                svg(ICONS.eye), h('span', null, 'Abrir no leitor'))
            : null,
          h('button.ai-ctx-item', { onclick: () => { closeCtx(); send({ t: 'openPath', path: p }); } },
            svg(ICONS.externalLink), h('span', null, canRead ? 'Abrir no app padrão' : 'Abrir arquivo')),
          h('button.ai-ctx-item', { onclick: () => { closeCtx(); send({ t: 'revealPath', path: p }); } },
            svg(ICONS.folder), h('span', null, 'Mostrar na pasta')),
          h('button.ai-ctx-item', { onclick: () => { closeCtx(); Docs.saveFiles([p]); } },
            svg(ICONS.book), h('span', null, 'Guardar nos Documentos')),
        ), e.clientX, e.clientY);
      });
    }
    for (const btn of root.querySelectorAll('.ai-code-copy')) {
      btn.addEventListener('click', () => {
        const code = btn.closest('.ai-codeblock')?.querySelector('.ai-code-body')?.textContent || '';
        navigator.clipboard?.writeText(code);
        btn.classList.add('copied');
        const sp = btn.querySelector('span');
        if (sp) sp.textContent = 'Copiado';
        setTimeout(() => { btn.classList.remove('copied'); if (sp) sp.textContent = 'Copiar'; }, 1400);
      });
    }
  }

  /* ───────────────────────────── Eventos IPC ───────────────────────────── */

  function recv(ev, d) {
    if (Chat.recv(ev, d) || Work.recv(ev, d) || Radar.recv(ev, d) || Guard.recv(ev, d) || Brain.recv(ev, d) || Docs.recv(ev, d)) return;
    switch (ev) {
      case 'datePhoto': AiDate.onPhoto(d); break;

      case 'defaultCwd':
        AI.defaultCwd = d.cwd || '';
        if (AI.shellBuilt) renderTopBar();
        break;

      case 'accounts':
        const previousLocal = AI.accounts.find(a => a.provider === 'lmstudio');
        AI.accounts = Array.isArray(d.accounts) ? d.accounts : [];
        const localChanged = JSON.stringify(previousLocal?.models) !== JSON.stringify(AI.accounts.find(a => a.provider === 'lmstudio')?.models);
        refreshThreadCards();
        if (Array.isArray(d.rotationDisabled)) {
          AI.rotationDisabled = new Set(d.rotationDisabled);
        }
        ensureSelection();
        if (AI.shellBuilt) {
          renderQuotaDock();
          renderComposerBar();
          if (!AI.activeConv?.messages?.length) renderFeed();
          if (AI.modalEl) renderAccountsModalBody();
          if (localChanged && AI.popoverKind === 'model') {
            closePopover();
            if (refs.modelBtn && connectedAccounts().length) toggleModelPicker(refs.modelBtn);
          }
          if (AI.popoverKind === 'quota' && AI.popoverEl?.dataset.poolId) {
            const pid = AI.popoverEl.dataset.poolId;
            const prov = AI.popoverEl.dataset.provider || '';
            const anchor = refs.gaugeStrip?.querySelector(`.ai-gauge-item[data-group="${pid}"]`);
            const accs = AI.accounts.filter((a) => a.provider === prov && a.poolId === pid);
            closePopover();
            if (anchor && accs.length > 1) {
              openQuotaPopover({ provider: prov, poolId: pid, accounts: accs }, anchor);
            }
          }
        }
        renderRailButton();
        break;

      case 'systemInfo':
        AI.systemInfo = d || AI.systemInfo;
        if (AI.shellBuilt) {
          if (!AI.activeConv?.messages?.length) renderFeed();
          if (AI.modalEl) renderAccountsModalBody();
        }
        break;

      case 'authProgress': {
        const prevOpened = AI.authLive?._openedUrl || '';
        const nextUrl = d.url || AI.authLive?.url || '';
        const shouldOpen = !!(d.url && d.url !== prevOpened && typeof newTab === 'function');
        AI.authLive = {
          ...(AI.authLive || {}),
          accountId: d.accountId || AI.authLive?.accountId || '',
          provider: d.provider || AI.authLive?.provider || 'claude',
          stage: d.stage || AI.authLive?.stage || 'waiting',
          msg: d.msg || AI.authLive?.msg || 'Aguardando login…',
          url: nextUrl,
          deviceCode: d.deviceCode || AI.authLive?.deviceCode || '',
          _openedUrl: shouldOpen ? d.url : prevOpened,
        };
        if (shouldOpen) {
          newTab(d.url);
          if (AI.open && !isDocked()) {
            AI._reopenAfterAuth = true;
            close({ silent: true });
            toast(`Conclua o login do ${providerTitle(AI.authLive.provider)} na aba aberta`);
            renderRailButton();
            break;
          }
        }
        if (AI.modalEl) renderAccountsModalBody();
        renderRailButton();
        break;
      }

      case 'authDone':
        AI.authLive = null;
        Sound.play('star');
        toast(`${providerTitle(d.provider)} conectado`);
        if (d.accountId) {
          const acc = findAccount(d.accountId);
          if (acc) selectAccountAndModel(acc.id, acc.models?.[0]?.id || '');
        }
        aiSend('detectSystem');
        if (AI._reopenAfterAuth) {
          AI._reopenAfterAuth = false;
          if (!AI.open) open();
        }
        if (AI.modalEl) renderAccountsModalBody();
        renderRailButton();
        break;

      case 'authCancelled':
        AI.authLive = null;
        AI._reopenAfterAuth = false;
        if (AI.modalEl) renderAccountsModalBody();
        renderRailButton();
        break;

      case 'authError':
        AI.authLive = null;
        AI._reopenAfterAuth = false;
        Sound.play('error');
        toast(d.msg || 'Erro ao autenticar');
        if (AI.modalEl) renderAccountsModalBody();
        renderRailButton();
        break;

      case 'sidebar':
        AI.side = d.lists || {};
        if (AI.shellBuilt) renderConvList();
        break;

      case 'projects':
        AI.projects = sideOrdered('projects', Array.isArray(d.projects) ? d.projects : []);
        if (AI.activeProjectId && !findProject(AI.activeProjectId)) AI.activeProjectId = '';
        if (AI.activeConv?.projectId && !findProject(AI.activeConv.projectId)) AI.activeConv.projectId = '';
        if (AI.shellBuilt) {
          renderConvList();
          renderTopBar();
          if (!AI.activeConv?.messages?.length) renderFeed();
        }
        break;

      case 'projectCreated':
        if (d.projectId) {
          if (d.project && !findProject(d.projectId)) AI.projects.push(d.project);
          if (AI.modalEl && AI.modalEl._kind === 'project') closeModal();
          startNewChatInProject(d.projectId);
          Sound.play('star');
          toast(`Projeto "${d.project?.name || ''}" criado`);
        }
        break;

      case 'projectFolderPicked':
        if (d.path && AI.projModal) {
          const exists = AI.projModal.folders.some((f) => f.toLowerCase() === d.path.toLowerCase());
          if (!exists) AI.projModal.folders.push(d.path);
          AI.projModal.docsMap[d.path] = Array.isArray(d.docs) ? d.docs : [];
          if (!AI.projModal.name.trim()) AI.projModal.name = folderBasename(d.path);
          renderProjectModalBody();
        }
        break;

      case 'folderDocs':
        if (d.path && AI.projModal) {
          AI.projModal.docsMap[d.path] = Array.isArray(d.docs) ? d.docs : [];
          renderProjectModalBody();
        }
        break;

      case 'conversations':
        AI.conversations = Array.isArray(d.conversations) ? d.conversations : [];
        refreshThreadCards();
        if (AI.shellBuilt) renderConvList();
        break;

      case 'queue':
        if (d.items?.length) AI.queues.set(d.convId, d.items);
        else AI.queues.delete(d.convId);
        if (AI.activeConvId === d.convId) renderQueue();
        if (refs.searchFilter?.value === 'queued') renderConvList();
        break;
      case 'queueEdit':
        if (d.item) editQueuedMessage(d.convId, d.item);
        break;
      case 'questions':
        syncQuestions(d.items || []);
        break;

      case 'openAgent':
        if (findAgent(d.agentId)) { open(); openAgentDm(d.agentId); }
        break;
      case 'openConv':
        if (AI.conversations.some((c) => c.id === d.convId)) { open(); openConversation(d.convId); }
        break;
      case 'openQuestion':
        if (pendingQuestion(d.convId)) {
          open();
          openConversation(d.convId);
          if (drawerEl.classList.contains('tiny')) { AI._tinySideOpen = false; syncLayoutVars(); }
          refs.questionSlot?.firstElementChild?.focus({ preventScroll: true });
        }
        break;

      case 'steered': {
        if (AI.activeConv?.id !== d.convId || !d.item?.id) break;
        const msg = AI.activeConv.messages?.find((m) => m.id === d.msgId);
        if (msg && !msg.interjections?.some((item) => item.id === d.item.id)) {
          (msg.interjections ||= []).push(d.item);
          scheduleMessagePatch(msg.id, { immediate: true });
        }
        break;
      }

      case 'questionAnswered': {
        if (AI.activeConv?.id !== d.convId) break;
        const msg = AI.activeConv.messages?.find((m) => m.id === d.msgId);
        if (msg && !msg.questions?.some((q) => q.id === d.id)) {
          (msg.questions ||= []).push({ id: d.id, question: d.question, answer: d.answer, childId: d.childId });
          scheduleMessagePatch(msg.id, { immediate: true });
        }
        break;
      }

      case 'questionError': {
        const q = AI.questions.get(d.id);
        if (q && q.convId === d.convId) {
          q.busy = false;
          if (refs.questionSlot?.firstElementChild?.dataset.id === q.id) {
            refs.questionSlot.replaceChildren();
            renderQuestion();
          }
        }
        toast(d.message || 'Não foi possível enviar a resposta');
        break;
      }

      case 'convDetail':
        if (d.requestedId && d.requestedId !== AI.activeConvId) break;
        if (d.conv) {
          AI.activeConvId = d.conv.id;
          AI.activeConv = d.conv;
          AI.activeProjectId = d.conv.projectId || '';
          AI.activeAgentId = d.conv.agentId || '';
          if (d.running) AI.runningConvs.add(d.conv.id);
          else if (d.running === false) AI.runningConvs.delete(d.conv.id);
          if (d.conv.accountId && findAccount(d.conv.accountId)) {
            AI.selectedAccountId = d.conv.accountId;
            if (d.conv.model) AI.selectedModel = d.conv.model;
          }
          if (AI.shellBuilt) {
            renderQuotaDock();
            renderConvList();
            renderTopBar();
            renderFeed();
            renderComposerBar();
          }
        }
        break;

      case 'folderPicked':
        if (d.path) {
          AI.draftCwd = d.path;
          settings.aiLastCwd = d.path;
          save('settings');
          if (AI.activeConv && (!d.convId || AI.activeConv.id === d.convId)) AI.activeConv.cwd = d.path;
          if (AI.shellBuilt) renderTopBar();
          toast(`Pasta: ${folderBasename(d.path)}`);
        }
        break;

      case 'turnStart':
        if (d.convId) {
          AI.runningConvs.add(d.convId);
          if (d.rotated) AI.ctxCompacting.delete(d.convId);
          if ((!d.background && !d.scheduledTaskId && !AI.activeConvId) || AI.activeConvId === d.convId) {
            AI.activeConvId = d.convId;
            AI.activeConv = d.conv;
            const actual = findAccount(d.conv?.accountId);
            if (actual) {
              AI.selectedAccountId = actual.id;
              AI.selectedModel = d.conv.model;
              if (d.rotated && AI.open) toast(`Limite atingido. Continuando com ${actual.label}.`);
            }
            AI.activeProjectId = d.conv?.projectId || AI.activeProjectId || '';
            if (AI.shellBuilt) { renderTopBar(); renderFeed(); renderComposerBar(); }
          }
          if (AI.shellBuilt) renderConvList();
          renderRailButton();
          startBeamLoop();
        }
        break;

      case 'turnDelta':
        if (AI.activeConv && AI.activeConv.id === d.convId) {
          const msg = (AI.activeConv.messages || []).find((m) => m.id === d.msgId);
          if (msg) { msg.content = (msg.content || '') + (d.text || ''); scheduleMessagePatch(msg.id); }
        }
        break;

      case 'turnThinking':
        if (AI.activeConv && AI.activeConv.id === d.convId) {
          const msg = (AI.activeConv.messages || []).find((m) => m.id === d.msgId);
          if (msg) { msg.thinking = (msg.thinking || '') + (d.text || ''); scheduleMessagePatch(msg.id); }
        }
        break;

      case 'turnPromoteThinking':
        if (AI.activeConv && AI.activeConv.id === d.convId) {
          const msg = (AI.activeConv.messages || []).find((m) => m.id === d.msgId);
          if (msg && msg.content && msg.content.trim()) {
            const piece = msg.content.trim();
            msg.thinking = msg.thinking ? `${msg.thinking}\n\n${piece}` : piece;
            msg.content = '';
            scheduleMessagePatch(msg.id);
          }
        }
        break;

      case 'turnTool':
        if (AI.activeConv && AI.activeConv.id === d.convId && d.tool) {
          const msg = (AI.activeConv.messages || []).find((m) => m.id === d.msgId);
          if (msg) {
            msg.tools = msg.tools || [];
            const idx = msg.tools.findIndex((t) => t.id === d.tool.id);
            if (idx >= 0) msg.tools[idx] = d.tool; else msg.tools.push(d.tool);
            scheduleMessagePatch(msg.id);
          }
        }
        break;

      case 'turnMedia':
        if (AI.activeConv && AI.activeConv.id === d.convId && Array.isArray(d.media)) {
          const msg = (AI.activeConv.messages || []).find((m) => m.id === d.msgId);
          if (msg) {
            msg.media = d.media;
            scheduleMessagePatch(msg.id);
          }
        }
        break;

      case 'nativeDrag':
        if (AI.open && AI.view === 'docs') Docs.dragging(d.on);
        else if (AI.open) AI._nativeDrag?.(d.on);
        break;

      case 'nativeDrop':
        // Na página de Documentos, soltar guarda; na conversa, anexa.
        if (AI.open && AI.view === 'docs') { Docs.dragging(false); AI._docDrop = d.batch; Docs.saveFiles(d.paths || []); break; }
        if (AI.open) AI._triggerDropFeedback?.(d.x, d.y);
        if (d.batch) reserveAttachmentBatch(d.batch, d.count > 1 ? `${d.count} arquivos` : d.name);
        break;

      case 'attachmentsPicked':
        if (d.batch && d.batch === AI._docDrop) { for (const a of d.attachments || []) aiSend('removeStagedAttachment', { path: a.path }); break; }
        finishAttachmentBatch(d);
        if (Array.isArray(d.errors) && d.errors.length) {
          toast(d.errors[0]);
          Sound.play('error');
        }
        break;

      case 'attachmentStaged':
        if (d.tempId && d.attachment) {
          const list = pendingAttachmentList(d.tempId);
          if (!list) { aiSend('removeStagedAttachment', { path: d.attachment.path }); break; }
          const idx = list.findIndex((a) => a.tempId === d.tempId || a.id === d.tempId);
          const prev = list[idx];
          list[idx] = {
            ...d.attachment,
            ...(prev.forceKind ? { kind: prev.forceKind } : {}),
            uploading: false,
            previewUrl: prev.previewUrl || '',
          };
          if (list !== AI.pendingAttachments) break;
          renderAttachTray();
          renderComposerBar();
          Sound.play('tick');
        }
        break;

      case 'audioTranscribeProgress':
        if (dictReqs.has(d.reqId)) setVoiceBusy(d.pct >= 0 ? `${d.label} · ${Math.round(d.pct * 100)}%` : `${d.label}…`, d.pct);
        break;

      case 'dictationToken':
      case 'audioTranscribed':
        dictReqs.get(d.reqId)?.(d);
        break;

      case 'attachmentStageError':
        if (d.tempId) removePendingByTempId(d.tempId, true);
        Sound.play('error');
        toast(d.msg || 'Erro ao anexar arquivo');
        break;

      case 'imageSaved':
        Sound.play('star');
        toast(`Salvo em Downloads: ${basenameOfPath(d.path || '')}`);
        break;

      case 'imageCopyReady':
        if (d.reqId && AI.pendingCopyReqs.has(d.reqId)) {
          AI.pendingCopyReqs.delete(d.reqId);
          if (d.path) {
            copySameOriginUrlAsPng(aiMediaUrl(d.path))
              .then(() => { toast('Imagem copiada'); Sound.play('tick'); })
              .catch(() => { toast('Não foi possível copiar esta imagem'); Sound.play('error'); });
          }
        }
        break;

      case 'imageCopyError':
        if (d.reqId) AI.pendingCopyReqs.delete(d.reqId);
        Sound.play('error');
        toast(d.msg || 'Não foi possível copiar a imagem');
        break;

      case 'turnCtx':
        if (AI.activeConv && AI.activeConv.id === d.convId) {
          AI.activeConv.ctxUsed = d.used || 0;
          if (d.window) AI.activeConv.ctxWindow = d.window;
          refreshContextGauge();
        }
        break;

      case 'turnCompacting':
        AI.ctxCompacting.add(d.convId);
        if (AI.activeConv && AI.activeConv.id === d.convId) {
          toast(`Contexto em ${fmtCompactTokens(d.preTokens || 0)}, compactando antes de enviar…`);
          refreshContextGauge();
        }
        break;

      case 'turnCompacted':
        AI.ctxCompacting.delete(d.convId);
        if (AI.activeConv && AI.activeConv.id === d.convId) {
          if (d.ok !== false) AI.activeConv.ctxUsed = 0;
          if (d.rollover) toast('Limite de contexto atingido. Sessão renovada com o resumo da conversa');
          else if (d.auto) toast('Contexto compactado automaticamente');
          else if (d.ok) toast('Contexto compactado');
          else toast(d.error || 'Não foi possível compactar o contexto agora.');
          refreshContextGauge();
        }
        break;

      case 'turnDone':
        AI.runningConvs.delete(d.convId);
        if (!AI.open || AI.activeConvId !== d.convId) AI.doneUnseen.add(d.convId);
        AI.ctxCompacting.delete(d.convId);
        if (AI.activeConv && AI.activeConv.id === d.convId) {
          if (typeof d.ctxUsed === 'number') AI.activeConv.ctxUsed = d.ctxUsed;
          if (typeof d.ctxWindow === 'number') AI.activeConv.ctxWindow = d.ctxWindow;
        }
        if (AI.activeConv && AI.activeConv.id === d.convId && d.msg) {
          const idx = (AI.activeConv.messages || []).findIndex((m) => m.id === d.msg.id);
          if (idx >= 0) AI.activeConv.messages[idx] = d.msg; else AI.activeConv.messages.push(d.msg);
          scheduleMessagePatch(d.msg.id, { immediate: true });
          renderComposerBar();
        }
        if (d.error) Sound.play('error');
        if (AI.shellBuilt) renderConvList();
        renderRailButton();
        startBeamLoop();
        break;

      case 'turnStopped':
        AI.runningConvs.delete(d.convId);
        AI.ctxCompacting.delete(d.convId);
        if (AI.activeConv && AI.activeConv.id === d.convId) {
          for (const m of (AI.activeConv.messages || [])) {
            if (Array.isArray(m.media)) m.media = m.media.filter((x) => x.status !== 'generating');
          }
        }
        if (AI.shellBuilt) {
          renderComposerBar();
          renderConvList();
          if (AI.activeConv?.id === d.convId) renderFeed();
        }
        renderRailButton();
        break;

      case 'server': {
        const srvSame = JSON.stringify(AI.srv) === JSON.stringify(d); // já desenhado pelo próprio clique
        AI.srv = d;
        if (refs.srvNavDot) { refs.srvNavDot.hidden = !d?.cfg?.connected; }
        if (AI.view === 'server' && !srvSame) renderServerPage();
        break;
      }

      case 'hubRuns':
        for (const r of d.runs || []) toast(`🖥 Servidor: “${r.name}” ${r.status === 'ok' ? 'concluída' : 'falhou'}`);
        if ((d.runs || []).length) Sound.play('pop');
        break;

      case 'serverLog':
        AI.srvLog = [...(AI.srvLog || []).slice(-7), { ...d, ts: Date.now() }];
        if (d.step === 'error') { toast(d.msg); Sound.play('error'); }
        if (AI.view === 'server') renderServerLog();
        break;

      case 'instructions': {
        const insSame = JSON.stringify(AI.instr) === JSON.stringify(d);
        AI.instr = d;
        AI.ultraEfficient = !!d.ultraEfficient;
        if (AI.shellBuilt) renderComposerBar();
        if (AI.view === 'settings' && !insSame) renderSettingsPage();
        break;
      }
      case 'connections': {
        const wasEmpty = (AI.connections || []).length === 0;
        AI.connections = Array.isArray(d.connections) ? d.connections : [];
        if (AI.shellBuilt) {
          renderConnectionsNav();
          if (AI.view === 'connections') {
            renderTopBar();
            renderConnectionsPage({ keepForm: true });
          }
          if (AI.connSheetKind) renderConnSheetBody();
          if (AI.mention?.trigger === '@') {
            AI.mention.items = buildMentionCandidates('@', AI.mention.query);
            renderMentionMenu();
          }
          if (wasEmpty && AI.connections.length && AI.view === 'chat' && AI.activeConv?.messages?.length && !AI.runningConvs.has(AI.activeConvId)) {
            renderFeed({ fresh: true });
          }
        }
        break;
      }

      case 'elevenLoginReady': {
        if (elevenKeyOpen && elevenKeyOpen.step === d.step) {
          const fn = elevenKeyOpen.launch;
          elevenKeyOpen = null;
          fn();
          break;
        }
        const b = elevenBatch;
        if (!b || b.step !== d.step) break;
        clearElevenStepTimer();
        b.step = null;
        const c = AI.connections.find(x => x.kind === 'elevenlabs');
        if (!d.ok || !c) finishElevenBatch('Não foi possível preparar a troca de conta. Autorização interrompida.');
        else startConnectorConnect(c, { mode: b.oauthMode || (b.pending ? 'oauth_repair' : 'oauth_batch') });
        break;
      }

      case 'connAuthUrl':
        if (AI.modalEl?._kind === 'mcp') closeModal();
        AI.connAuthLive = { kind: d.kind || '', name: d.name || '', url: d.url || '' };
        renderRailButton();
        if (d.url && typeof newTab === 'function') {
          const isElevenBatch = d.kind === 'elevenlabs' && (d.batch || !!elevenBatch);
          if (isElevenBatch) {
            const b = elevenBatch;
            if (!b) { aiSend('cancelConnectorAuth'); break; }
            const previous = S.tabs[b.tab];
            b.tab = newTab(d.url).id;
            if (previous && /^http:\/\/127\.0\.0\.1:\d+\/callback(?:\?|$)/.test(previous.url)) {
              closeTab(previous.id, { sound: false });
            }
            toast(`ElevenLabs · ${b.done + 1}/${b.total} · Escolha outra conta e autorize`);
          } else newTab(d.url);
          if (AI.open && !isDocked()) {
            AI._reopenAfterConnAuth = true;
            close({ silent: true });
            if (!isElevenBatch) toast(`Autorize o ${d.name || 'app'} na aba aberta`);
            break;
          }
        }
        if (AI.shellBuilt && AI.view === 'connections') renderConnectionsTop();
        break;

      case 'ifoodOtpSent':
        AI.connBusy = '';
        AI.otpSent = { channel: d.channel, identifier: d.identifier };
        renderConnectionsCatalog();
        break;
      case 'ifoodInstalling':
      case 'connInstalling':
        AI.otpInstalling = true;
        renderConnectionsCatalog();
        break;
      case 'connDone':
        if (d.kind === 'elevenlabs' && elevenBatch) {
          advanceElevenBatch(d);
          break;
        }
        AI.otpSent = null;
        AI.otpInstalling = false;
        if (AI.connBusy === '__custom' && AI.modalEl?._kind === 'mcp') closeModal();
        AI.connBusy = '';
        AI.connAuthLive = null;
        AI.connExpanded = '';
        AI.connError = '';
        AI.connErrorKind = '';
        Sound.play('star');
        toast(`${d.name || 'Conexão'} conectada`);
        if (AI._reopenAfterConnAuth) {
          AI._reopenAfterConnAuth = false;
          if (!AI.open) { open(); setView('connections'); }
        }
        if (AI.shellBuilt && AI.view === 'connections') {
          renderConnectionsPage();
          renderTopBar();
        }
        if (AI.connSheetKind) renderConnSheetBody();
        renderRailButton();
        break;

      case 'connTested':
        AI.connBusy = '';
        AI.connError = '';
        AI.connErrorKind = '';
        Sound.play('tick');
        toast('Conexão verificada');
        if (AI.connSheetKind) renderConnSheetBody();
        if (AI.shellBuilt && AI.view === 'connections') renderConnectionsTop();
        break;

      case 'connAuthCancelled':
        elevenBatch = null;
        if (AI.modalEl?._kind === 'mcp') AI.modalEl._fail('');
        AI.connBusy = '';
        AI.connAuthLive = null;
        if (AI.connSheetKind) renderConnSheetBody();
        if (AI.shellBuilt && AI.view === 'connections') renderConnectionsPage();
        break;

      case 'connError': {
        if (d.kind === 'elevenlabs' && elevenBatch) {
          finishElevenBatch(d.msg || 'A autorização não foi concluída. As contas anteriores foram mantidas.');
        }
        const inMcp = AI.connBusy === '__custom' && AI.modalEl?._kind === 'mcp';
        AI.connBusy = '';
        AI.connAuthLive = null;
        AI.connError = d.msg || 'Não foi possível conectar';
        AI.connErrorKind = d.kind || '';
        if (inMcp) { AI.modalEl._fail(AI.connError); AI.connError = ''; AI.connErrorKind = ''; }
        const target = AI.connections.find((x) => x.kind === d.kind);
        AI.otpInstalling = false;
        if (target && !target.connected && (target.supportsTokenFallback || target.auth === 'token' || target.auth === 'otp' || target.auth === 'browser')) {
          AI.connExpanded = target.kind;
        }
        Sound.play('error');
        if (AI.shellBuilt && AI.view === 'connections') renderConnectionsPage();
        if (AI.connSheetKind) renderConnSheetBody();
        break;
      }

      case 'localMcpsDetected':
        AI.localMcps = Array.isArray(d.servers) ? d.servers : [];
        if (AI.shellBuilt && AI.view === 'connections') renderConnectionsDetected();
        break;

      case 'projectSkills': {
        const key = projectSkillsKeyOf(d);
        // Resposta de um contexto que já não é o atual: ignora
        if (key !== projectSkillsKeyOf(projectSkillsScope())) break;
        AI.projectSkillsKey = key;
        AI.projectSkills = (Array.isArray(d.skills) ? d.skills : []).map(normalizeProjectSkill);
        if (AI.mention?.trigger === '/') {
          AI.mention.items = buildMentionCandidates('/', AI.mention.query);
          renderMentionMenu();
        }
        break;
      }

      case 'skills': {
        const wasEmpty = (AI.skills || []).length === 0;
        AI.skills = Array.isArray(d.skills) ? d.skills : [];
        if (AI.shellBuilt) {
          renderSkillsNav();
          if (AI.view === 'skills') {
            renderTopBar();
            renderSkillsPage();
          }
          if (AI.mention?.trigger === '/') {
            AI.mention.items = buildMentionCandidates('/', AI.mention.query);
            renderMentionMenu();
          }
          if (wasEmpty && AI.skills.length && AI.view === 'chat' && AI.activeConv?.messages?.length && !AI.runningConvs.has(AI.activeConvId)) {
            renderFeed({ fresh: true });
          }
        }
        break;
      }

      case 'skillSaved':
        if (AI.modalEl && AI.modalEl._kind === 'skill') closeModal();
        Sound.play('star');
        toast(d.created ? `Skill "${d.skill?.name || ''}" criada` : `Skill "${d.skill?.name || ''}" atualizada`);
        break;

      case 'externalSkillsDetected':
        AI.externalSkills = Array.isArray(d.skills) ? d.skills : [];
        AI.skillsScanning = false;
        if (AI.shellBuilt && AI.view === 'skills') renderSkillsPage();
        break;

      case 'skillMigrated':
        AI.skillsMigratingPath = '';
        Sound.play('star');
        toast(`Skill "${d.skill?.name || ''}" migrada para o Solas Universal!`);
        if (AI.shellBuilt && AI.view === 'skills') renderSkillsPage();
        break;

      case 'externalSkillsMigrated':
        AI.skillsMigratingAll = false;
        Sound.play('star');
        toast(`${d.count || 0} skill${d.count === 1 ? '' : 's'} no Solas`);
        if (AI.shellBuilt && AI.view === 'skills') renderSkillsPage();
        break;

      case 'schedules':
        AI.schedules = Array.isArray(d.schedules) ? d.schedules : [];
        AI.runningScheduleIds = new Set(Array.isArray(d.runningIds) ? d.runningIds : []);
        if (AI.shellBuilt) {
          renderSchedulesNav();
          if (AI.view === 'schedules') {
            renderTopBar();
            renderSchedulesPage();
          }
        }
        renderRailButton();
        break;

      case 'scheduleSaved':
        if (AI.modalEl && AI.modalEl._kind === 'schedule') closeModal();
        Sound.play('star');
        toast(d.created ? 'Agendamento criado' : 'Agendamento atualizado');
        break;

      case 'scheduleRunStart':
        if (d.taskId) AI.runningScheduleIds.add(d.taskId);
        Sound.play('tick');
        toast(`Executando "${d.taskName || 'agendamento'}"…`);
        if (AI.shellBuilt) {
          renderSchedulesNav();
          if (AI.view === 'schedules') {
            renderTopBar();
            renderSchedulesPage();
          }
        }
        renderRailButton();
        break;

      case 'scheduleRunDone':
        if (d.taskId) AI.runningScheduleIds.delete(d.taskId);
        // Rotina de agente avisa pela própria mensagem na DM.
        if (d.notify !== false && !d.agentId) {
          if (d.status === 'error') {
            Sound.play('error');
            toast(`Falha em "${d.taskName || 'agendamento'}"`);
          } else if (d.status === 'ok') {
            Sound.play('star');
            toast(`Concluído: "${d.taskName || 'agendamento'}"`);
          }
        }
        if (AI.shellBuilt) {
          renderSchedulesNav();
          if (AI.view === 'schedules') {
            renderTopBar();
            renderSchedulesPage();
          }
        }
        renderRailButton();
        break;

      case 'scheduleError':
        Sound.play('error');
        toast(d.msg || 'Erro no agendamento');
        break;

      case 'scheduleFolderPicked':
        if (d.path && AI.schedModal) {
          AI.schedModal.cwd = d.path;
          AI.schedModal.projectId = '';
          renderScheduleModalBody();
        }
        break;

      case 'agents':
        AI.agents = sideOrdered('team', Array.isArray(d.agents) ? d.agents : [], true);
        if (typeof d.teamMemoryCount === 'number') AI.teamMemoryCount = d.teamMemoryCount;
        if (AI.activeAgentId) {
          const curAg = findAgent(AI.activeAgentId);
          if (!curAg) {
            AI.activeAgentId = '';
          } else {
            // Se o agente se auto-configurou (ex.: trocou o próprio modelo/esforço!), sincroniza o composer ao vivo!
            if (curAg.accountId && findAccount(curAg.accountId)) {
              AI.selectedAccountId = curAg.accountId;
              if (curAg.model) AI.selectedModel = curAg.model;
            }
            if (curAg.effort) AI.draftEffort = curAg.effort;
            if (curAg.permMode) AI.draftPermMode = normPerm(curAg.permMode);
          }
        }
        if (AI.shellBuilt) {
          renderConvList();
          renderTopBar();
          renderComposerBar();
          if (AI.activeAgentId && !AI.activeConv?.messages?.length) renderFeed();
        }
        break;

      case 'agentCreated':
        if (AI.modalEl && AI.modalEl._kind === 'agent') closeModal();
        Sound.play('star');
        toast(`Agente "${d.agent?.name || ''}" entrou para a equipe`);
        if (d.agentId) openAgentDm(d.agentId);
        break;

      case 'agentUpdated':
        if (AI.modalEl && AI.modalEl._kind === 'agent') closeModal();
        Sound.play('tick');
        toast(`"${d.agent?.name || 'Agente'}" atualizado`);
        break;

      case 'agentBrain':
        if (AI.agentBrain && AI.agentBrain.agentId === d.agentId) {
          AI.agentBrain.data = d;
          // Quem está digitando não perde o campo quando chega uma atualização: só a lista muda.
          const at = document.activeElement, slot = AI.modalEl?._body?.querySelector('.ai-brain-mem-slot');
          if (slot && at?.matches('input') && at.closest(AI.agentBrain.addingMem ? '.ai-brain-body' : '.ai-brain-filter-row, .br-head')) renderBrainMemoriesInto(slot);
          else renderAgentBrainBody();
        }
        break;

      case 'agentActivity':
        if (d.summary) {
          Sound.play(d.action === 'team_create' ? 'star' : 'tick');
          toast(d.summary);
        }
        if (AI.agentBrain && AI.modalEl?._kind === 'brain') {
          aiSend('getAgentBrain', { agentId: AI.agentBrain.agentId });
        }
        break;

      case 'agentFolderPicked':
        if (d.path && AI.agentModal) {
          if (!AI.agentModal.extraFolders.some((f) => f.toLowerCase() === d.path.toLowerCase())) {
            AI.agentModal.extraFolders.push(d.path);
          }
          renderAgentModalBody();
        }
        break;

      case 'error':
        DM.fail();
        AI.modalEl?._setBusy?.(false);
        refreshThreadCards(true);
        Sound.play('error');
        toast(d.msg || 'Erro na Área de IA');
        break;
    }
  }

  /* ───────────────────────────── Ciclo de Vida ───────────────────────────── */

  function handleEscape() {
    if (SD?.on) { sideEnd(false); return true; }
    if (AI.mention) { closeMentionMenu(); return true; }
    if (AI.lightbox) { closeLightbox(); return true; }
    if (AI.ctxEl) { closeCtx(); return true; }
    if (AI.modalEl) {
      if (AI.popoverEl) closePopover();
      else if (AI.modalEl._tryClose) AI.modalEl._tryClose();
      else closeModal();
      return true;
    }
    if (AI.popoverEl) { closePopover(); return true; }
    if (typeof AiReader !== 'undefined' && AiReader.handleEscape()) return true;
    if (AI.view === 'docs' && Docs.escape()) return true;
    if (AI.view !== 'chat') {
      const s = document.activeElement?.closest?.('.ai-conn-search') ? document.activeElement : null;
      if (s?.value) { s.value = ''; s.dispatchEvent(new Event('input', { bubbles: true })); return true; }
      setView('chat');
      return true;
    }
    if (AI.searchOpen) { toggleSearch(false); return true; }
    if (AI._tinySideOpen && drawerEl.classList.contains('tiny')) {
      AI._tinySideOpen = false;
      syncLayoutVars();
      refs.input?.focus();
      return true;
    }
    if (AI.open && !isDocked()) { close(); return true; }
    return false;
  }

  function openSearch() {
    if (!AI.open) return false;
    if (AI.view === 'skills') {
      const inp = refs.skillsPage?.querySelector('.ai-conn-search input');
      inp?.focus();
      inp?.select();
      return true;
    }
    if (AI.view === 'connections') {
      refs.connSearchInput?.focus();
      refs.connSearchInput?.select();
      return true;
    }
    if (drawerEl.classList.contains('tiny')) AI._tinySideOpen = true;
    else AI.sideCollapsed = false;
    syncLayoutVars();
    toggleSearch(true);
    return true;
  }

  function init() {
    ensureDom();
    AiDate.configure({
      aiSend, openLightbox,
      mediaUrl: aiMediaUrl,
      resolvePath: resolveRefFilePath,
      openFile: (p) => (AiReader.canOpen(p) ? AiReader.open(p, { reload: true }) : send({ t: 'openPath', path: p })),
      renderMd: (md) => {
        const el = h('div.ai-md');
        el.innerHTML = renderMarkdown(md);
        wireMarkdownInteractions(el);
        return el;
      },
    });
    if (typeof AiReader !== 'undefined') {
      AiReader.configure({
        openLightbox: (items, idx) => openLightbox(items, idx),
        resolvePath: (p) => resolveRefFilePath(p),
      });
    }
    AI.selectedAccountId = settings.aiLastAccount || '';
    AI.selectedModel = settings.aiLastModel || '';
    AI.draftCwd = settings.aiLastCwd || '';
    AI.draftPermMode = normPerm(settings.aiLastPermMode);
    AI.draftEffort = settings.aiLastEffort || 'medium';

    const btn = $('#b-ai');
    if (btn) btn.addEventListener('click', toggle);

    document.addEventListener('mousedown', (e) => {
      if (AI.ctxEl && !AI.ctxEl.contains(e.target)) closeCtx();
      if (AI.mention?.el && !AI.mention.el.contains(e.target) && !refs.input?.contains(e.target)) {
        closeMentionMenu();
      }
      if (AI.popoverEl && !AI.popoverEl.contains(e.target) && !e.target.closest('.ai-model-btn, .ai-gauge-item, .ai-pill-btn, .ai-ef-trigger, .dm-plus, .ai-fm-pop')) {
        closePopover();
      }
    });

    document.addEventListener('keydown', (e) => {
      if (!AI.lightbox) return;
      if (e.key === 'ArrowLeft') { e.preventDefault(); stepLightbox(-1); }
      else if (e.key === 'ArrowRight') { e.preventDefault(); stepLightbox(1); }
    });

    addEventListener('resize', () => {
      if (!drawerEl) return;
      syncLayoutVars();
      closePopover();
      closeMentionMenu();
      if (AI.open && isDocked()) layout();
    });

    // Classes 'unfocused', 'eco', 'intray' e 'reduce' pausam e retomam o brilho da barra.
    new MutationObserver(startBeamLoop).observe(body, { attributes: true, attributeFilter: ['class'] });
    addEventListener('focus', () => startBeamLoop());
    document.addEventListener('visibilitychange', () => {
      if (document.hidden) stopBeamLoop();
      else startBeamLoop();
    });

    clearInterval(quotaTimer);
    quotaTimer = setInterval(() => {
      if (AI.open && connectedAccounts().length) aiSend('refreshAllQuotas', { force: false });
    }, 180000);

    renderRailButton();
  }

  return {
    init, toggle, open, close, recv, syncLayoutVars, handleEscape, openSearch,
    isOpen: () => AI.open,
    go: (view, tab) => { open(); setView(view); if (tab) Chat.enter(tab); },
    /** Conversa nova com texto e arquivo prontos; `now` envia assim que o anexo termina de subir. */
    ask({ file = null, text = '', now = false } = {}) {
      open(); startNewChat();
      if (file) stageDroppedFile(file);
      if (text) { setComposerText(text); syncInputEmptyClass(); updateSendButtonState(); saveDraftSoon(); }
      placeCaretAtEnd(refs.input);
      if (!now) return;
      const t0 = Date.now();
      const go = () => {
        if (AI.activeConvId || AI.view !== 'chat') return;
        if (AI.pendingAttachments.some((a) => a.uploading) || !composerReady()) { if (Date.now() - t0 < 12000) setTimeout(go, 120); return; }
        handleSubmit();
      };
      setTimeout(go, 60);
    },
    isFloatingOpen: () => AI.open && !isDocked(),
    isDockedOpen: () => AI.open && isDocked(),
    isLightboxOpen: () => !!AI.lightbox,
    dockedWidth: () => (AI.open && isDocked() ? currentWidth() + 8 : 0),
  };
})();

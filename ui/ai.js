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
    view: 'chat', // 'chat' | 'schedules' | 'connections' | 'settings'

    accounts: [],
    projects: [],
    agents: [],
    teamMemoryCount: 0,
    conversations: [],
    schedules: [],
    runningScheduleIds: new Set(),
    schedQuery: '',
    schedFilter: 'all',
    schedExpandedRuns: new Set(),
    schedModal: null,
    schedConfirmDel: '',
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
    expandedShowAll: new Set(),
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
    connCustomTab: 'http',
    connConfirmDis: '',
    connSheetKind: '',

    popoverEl: null,
    popoverKind: null, // 'model' | 'quota' | 'perm' | 'effort'
    modalEl: null,
    ctxEl: null,

    pendingAttachments: [],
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
  let dirtyMsgIds = new Set();
  let beamRaf = 0, beamDist = 0, beamVel = 0, beamLastTs = 0, beamFocused = false;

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
  function providerIcon(p) { return p === 'codex' ? ICONS.codex : p === 'antigravity' ? ICONS.antigravity : ICONS.claude; }
  function providerTitle(p) { return p === 'codex' ? 'OpenAI Codex' : p === 'antigravity' ? 'Antigravity' : 'Claude Code'; }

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

  function resolveImageTarget(rawTarget) {
    const t = String(rawTarget || '').trim().replace(/^<|>$/g, '').trim();
    if (!t) return null;
    if (isRemoteUrl(t)) return { source: 'url', src: t, url: t };
    if (isDataImageUri(t)) return { source: 'data', src: t, url: t };
    const norm = normalizeLocalPath(t);
    if (isAbsoluteWinPath(norm)) {
      return { source: 'local', src: norm, url: aiMediaUrl(norm) };
    }
    // Caminho relativo resolvido pela pasta da conversa
    if (!t.startsWith('#') && !t.includes('://') && /\.(png|jpe?g|jfif|webp|gif|bmp|svg|avif|ico|tiff?)$/i.test(t.split(/[?#]/)[0])) {
      const base = (effectiveCwd() || '').replace(/[\\/]+$/, '');
      if (base) {
        const joined = `${base}\\${t.replace(/^\.[\\/]/, '').replace(/\//g, '\\')}`;
        return { source: 'local', src: joined, url: aiMediaUrl(joined) };
      }
    }
    return null;
  }

  function aiMediaUrl(localPath) {
    return `/__ai-media/${encodeBase64UrlUtf8(normalizeLocalPath(localPath))}`;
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

  function ensureSelection() {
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
    if (saveDefault) {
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
    drawerEl.classList.toggle('side-collapsed', AI.sideCollapsed || (w < 600 && !AI._tinySideOpen));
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
    btn.classList.toggle('open', AI.open);
    btn.classList.toggle('connected', connectedAccounts().length > 0 && !isBusy);
    btn.classList.toggle('busy', isBusy);
  }

  /* ───────────────────────────── animação orbital do outline do composer ───────────────────────────── */

  function stopBeamLoop() {
    if (beamRaf) { cancelAnimationFrame(beamRaf); beamRaf = 0; }
    beamLastTs = 0;
  }

  function startBeamLoop() {
    if (beamRaf || !AI.open || !refs.composer) return;
    beamLastTs = performance.now();
    const step = (ts) => {
      beamRaf = 0;
      if (!AI.open || !refs.composer) return;
      const dt = Math.min(0.05, Math.max(0.001, (ts - beamLastTs) / 1000));
      beamLastTs = ts;

      if (body.classList.contains('reduce')) {
        refs.composer.style.setProperty('--beam-x', '24%');
        refs.composer.style.setProperty('--beam-y', '0%');
        return;
      }

      const w = refs.composer.offsetWidth || 680;
      const h = refs.composer.offsetHeight || 90;
      const perim = 2 * (w + h);

      // Velocidade suave ao longo do perímetro: calma em repouso (~10.5s/volta), viva e rápida no foco (~3.4s/volta)
      const targetVel = perim / (beamFocused ? 3.4 : 10.5);
      if (!beamVel) beamVel = targetVel;
      beamVel += (targetVel - beamVel) * Math.min(1, dt * 5.5);
      beamDist = (beamDist + beamVel * dt) % perim;

      // Caminha a posição exata (x%, y%) nos 4 lados do retângulo — tamanho e velocidade 100% uniformes!
      let xp = 0, yp = 0;
      if (beamDist < w) {
        xp = (beamDist / w) * 100; yp = 0;
      } else if (beamDist < w + h) {
        xp = 100; yp = ((beamDist - w) / h) * 100;
      } else if (beamDist < 2 * w + h) {
        xp = (1 - (beamDist - w - h) / w) * 100; yp = 100;
      } else {
        xp = 0; yp = (1 - (beamDist - 2 * w - h) / h) * 100;
      }
      refs.composer.style.setProperty('--beam-x', `${xp.toFixed(2)}%`);
      refs.composer.style.setProperty('--beam-y', `${yp.toFixed(2)}%`);
      beamRaf = requestAnimationFrame(step);
    };
    beamRaf = requestAnimationFrame(step);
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
    buildShell();
    syncLayoutVars();
    drawerEl.classList.add('open');
    scrimEl.classList.toggle('on', !isDocked());
    Sound.play('open');
    if (isDocked()) layout(); else Overlay.sync();
    BlurSync.kick(320);
    renderRailButton();
    startBeamLoop();
    requestAnimationFrame(() => { syncAiDropRect(); warmDropRippleCanvas(); });
    setTimeout(() => { syncAiDropRect(); resizeDropRipple(); }, 280);

    if (!AI.booted) { AI.booted = true; aiSend('init'); }
    else aiSend('refreshAllQuotas', { force: false });
    setTimeout(() => refs.input?.focus(), 140);
  }

  function close({ silent = false } = {}) {
    if (!AI.open) return;
    stopBeamLoop();
    if (dropRipple.raf) { cancelAnimationFrame(dropRipple.raf); dropRipple.raf = 0; }
    dropRipple.waves = [];
    if (schedTickTimer) { clearInterval(schedTickTimer); schedTickTimer = 0; }
    closePopover();
    closeCtx();
    closeModal();
    closeLightbox();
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
  }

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

    const searchBtn = h('button.ai-mini-ib', {
      title: 'Buscar conversas (Ctrl+F)',
      onclick: () => toggleSearch(),
    }, svg(ICONS.search));

    const sideTop = h('div.ai-side-top', null, composeBtn, searchBtn);

    const schedNavBadge = h('span.ai-nav-badge', { hidden: true }, '0');
    const schedNavBtn = h('button.ai-nav-btn', {
      title: 'Tarefas agendadas e automações recorrentes',
      onclick: () => setView(AI.view === 'schedules' ? 'chat' : 'schedules'),
    }, svg(ICONS.calendarClock), h('span', null, 'Agendados'), schedNavBadge);
    const connNavBadge = h('span.ai-nav-badge', { hidden: true }, '0');
    const connNavBtn = h('button.ai-nav-btn', {
      title: 'Gerenciar conexões, MCPs e plugins',
      onclick: () => setView(AI.view === 'connections' ? 'chat' : 'connections'),
    }, svg(ICONS.plug), h('span', null, 'Conexões'), connNavBadge);
    const setNavBtn = h('button.ai-nav-btn', {
      title: 'Instruções e configurações dos agentes',
      onclick: () => setView(AI.view === 'settings' ? 'chat' : 'settings'),
    }, svg(ICONS.sliders), h('span', null, 'Configurações'));
    const sideNav = h('div.ai-side-nav', null, schedNavBtn, connNavBtn, setNavBtn);

    const refreshBtn = h('button.ai-mini-ib', {
      title: 'Atualizar quotas',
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
    const quotaDock = h('div.ai-quota-dock', null,
      h('div.ai-dock-head', null,
        h('span.ai-dock-label', null, 'Assinaturas'),
        h('div.ai-dock-acts', null, refreshBtn, addAccBtn),
      ),
      gaugeStrip,
    );

    const searchInput = h('input', {
      type: 'text',
      placeholder: 'Buscar…',
      spellcheck: 'false',
      oninput: (e) => { AI.searchQuery = e.target.value; renderConvList(); },
      onkeydown: (e) => { if (e.key === 'Escape') { toggleSearch(false); e.stopPropagation(); } },
    });
    const searchWrap = h('div.ai-search-wrap', { hidden: true },
      h('div.ai-search', null, svg(ICONS.search), searchInput),
    );

    const convList = h('div.ai-conv-list');
    const manageCount = null;
    const side = h('aside.ai-side', null, sideTop, sideNav, quotaDock, searchWrap, convList);

    // ── Área Principal ──
    const topBar = h('header.ai-topbar');

    const feedInner = h('div.ai-feed-inner');
    const feed = h('div.ai-feed', {
      onscroll: () => {
        const dist = feed.scrollHeight - feed.scrollTop - feed.clientHeight;
        AI.atBottom = dist < 64;
        jumpBtn.classList.toggle('show', !AI.atBottom && !!AI.activeConv?.messages?.length);
      },
    }, feedInner);

    const jumpBtn = h('button.ai-jump-btn', {
      title: 'Ir para o final',
      onclick: () => { AI.atBottom = true; feed.scrollTo({ top: feed.scrollHeight, behavior: 'smooth' }); },
    }, svg(ICONS.arrowDown));

    const feedWrap = h('div.ai-feed-wrap', null, feed, jumpBtn);

    const textarea = h('textarea.ai-input', {
      rows: '1',
      placeholder: 'Escreva uma mensagem…',
      oninput: () => { autoSizeInput(); updateSendButtonState(); },
      onfocus: () => { beamFocused = true; composer.classList.add('focused'); },
      onblur: () => { beamFocused = false; composer.classList.remove('focused'); },
      onkeydown: (e) => {
        if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); handleSubmit(); }
      },
      onpaste: (e) => {
        const items = e.clipboardData?.items;
        if (!items) return;
        const files = [];
        for (const it of items) {
          if (it.kind === 'file') {
            const f = it.getAsFile();
            if (f) files.push(f);
          }
        }
        if (files.length) {
          e.preventDefault();
          for (const f of files) stageDroppedFile(f);
        }
      },
    });
    const compBar = h('div.ai-comp-bar');
    const composerInner = h('div.ai-composer-inner', null, textarea, compBar);
    const composer = h('div.ai-composer', null, composerInner);
    const attachTray = h('div.ai-attach-tray', { hidden: true });
    const onboardSlot = h('div');
    const composerWrap = h('div.ai-composer-wrap', null, attachTray, composer, onboardSlot);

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
    const connTopSlot = h('div', { style: 'display:flex;flex-direction:column;gap:22px' });
    const connSearchInput = h('input', {
      type: 'text',
      placeholder: 'Buscar conexão ou MCP…',
      spellcheck: 'false',
      oninput: (e) => {
        AI.connQuery = e.target.value;
        renderConnectionsCatalog();
      },
      onkeydown: (e) => {
        if (e.key === 'Escape' && AI.connQuery) {
          AI.connQuery = '';
          connSearchInput.value = '';
          renderConnectionsCatalog();
          e.stopPropagation();
        }
      },
    });
    const connCatsEl = h('div.ai-conn-cats');
    const connToolbar = h('div.ai-conn-toolbar', null,
      h('div.ai-conn-search-row', null,
        h('div.ai-conn-search', null, svg(ICONS.search), connSearchInput),
      ),
      connCatsEl,
    );
    const connCatalogEl = h('div', { style: 'display:flex;flex-direction:column;gap:22px' });
    const connDetectEl = h('div');
    const connCustomEl = h('div');
    const connPage = h('div.ai-conn-page', { hidden: true },
      h('div.ai-conn-inner', null, connTopSlot, connToolbar, connCatalogEl, connDetectEl, connCustomEl),
    );

    const schedPage = h('div.ai-conn-page.ai-sched-page', { hidden: true }, h('div.ai-conn-inner'));
    const setPage = h('div.ai-conn-page', { hidden: true }, h('div.ai-conn-inner'));
    const main = h('section.ai-main', null, topBar, bodyArea, schedPage, connPage, setPage);
    const shell = h('div.ai-shell', null, side, main);

    drawerEl.append(shell, attachResizeHandle());

    refs = {
      side, schedNavBtn, schedNavBadge, connNavBtn, connNavBadge, searchBtn, searchWrap, searchInput, gaugeStrip, refreshBtn, convList, manageCount,
      main, topBar, bodyArea, feed, feedInner, jumpBtn, attachTray, dropOverlay, dropRippleCanvas, composer, input: textarea, compBar, onboardSlot,
      schedPage, connPage, connTopSlot, connSearchInput, connCatsEl, connCatalogEl, connDetectEl, connCustomEl,
      setPage, setNavBtn,
    };

    initDropRippleFX(dropRippleCanvas);
    if (typeof ResizeObserver !== 'undefined') {
      new ResizeObserver(() => {
        if (AI.open) {
          syncAiDropRect();
          warmDropRippleCanvas();
        }
      }).observe(drawerEl);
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
      canvas.addEventListener('webglcontextrestored', () => initDropRippleFX(canvas));
    }
    dropRipple.warmed = false;
    warmDropRippleCanvas();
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

  // Pré-aquece o buffer e o pipeline do shader na GPU ao abrir o painel (zero hitch no 1º drop!)
  function warmDropRippleCanvas() {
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
    const rect = dropRipple.rect || refs.bodyArea.getBoundingClientRect();
    const x = clamp(clientX - rect.left, 0, rect.width || 1);
    const y = clamp(clientY - rect.top, 0, rect.height || 1);

    if (document.body.classList.contains('reduce') || !dropRipple.gl) {
      const fb = h('div.ai-drop-ripple-fb', { style: `left:${Math.round(x)}px;top:${Math.round(y)}px` });
      refs.bodyArea.append(fb);
      setTimeout(() => fb.remove(), 820);
      return;
    }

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

    if (!dropRipple.waves.length) return;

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
    refs.searchBtn?.classList.toggle('on', AI.searchOpen);
    if (AI.searchOpen) {
      refs.searchInput?.focus();
      refs.searchInput?.select();
    } else {
      AI.searchQuery = '';
      if (refs.searchInput) refs.searchInput.value = '';
      renderConvList();
    }
  }

  function autoSizeInput() {
    if (!refs.input) return;
    refs.input.style.height = 'auto';
    refs.input.style.height = clamp(refs.input.scrollHeight, 44, 200) + 'px';
  }

  function setView(view) {
    const next = view === 'connections' || view === 'settings' || view === 'schedules' ? view : 'chat';
    if (AI.view === next && refs.connPage) {
      if (next === 'connections') renderConnectionsPage();
      else if (next === 'schedules') renderSchedulesPage();
      return;
    }
    closePopover(); closeCtx();
    AI.view = next;
    if (refs.bodyArea) refs.bodyArea.hidden = next !== 'chat';
    if (refs.schedPage) refs.schedPage.hidden = next !== 'schedules';
    if (refs.connPage) refs.connPage.hidden = next !== 'connections';
    if (refs.setPage) refs.setPage.hidden = next !== 'settings';
    refs.setNavBtn?.classList.toggle('active', next === 'settings');
    renderSchedulesNav();
    renderConnectionsNav();
    renderTopBar();
    if (schedTickTimer) { clearInterval(schedTickTimer); schedTickTimer = 0; }
    if (next === 'schedules') {
      aiSend('listSchedules');
      renderSchedulesPage();
      schedTickTimer = setInterval(() => {
        if (AI.open && AI.view === 'schedules' && !AI.modalEl) renderSchedulesPage();
      }, 30000);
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
    const activeCount = AI.connections.filter((c) => c.connected && c.enabled).length;
    const totalConn = AI.connections.filter((c) => c.connected).length;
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
    renderConnectionsNav();
    renderQuotaDock();
    renderConvList();
    renderTopBar();
    renderFeed();
    renderAttachTray();
    renderComposerBar();
    if (AI.view === 'connections') renderConnectionsPage();
    else if (AI.view === 'schedules') renderSchedulesPage();
    renderRailButton();
  }

  /* ───────────────────────────── render: Dock de Quotas ───────────────────────────── */

  function renderQuotaDock() {
    if (!refs.gaugeStrip) return;
    refs.gaugeStrip.replaceChildren();
    if (refs.manageCount) refs.manageCount.textContent = String(connectedAccounts().length);

    if (!AI.accounts.length) {
      refs.gaugeStrip.append(
        h('button.ai-dock-empty', { onclick: () => openAccountsModal() },
          svg(ICONS.plus),
          h('span', null, 'Conectar Claude, Codex ou Antigravity'),
        ),
      );
      return;
    }

    for (const acc of AI.accounts) {
      const rem = acc.quota ? Math.round(acc.quota.remainingPct) : null;
      const isSelected = acc.id === AI.selectedAccountId;
      const isUnknown = rem == null && acc.status === 'connected';
      const cls = [
        'ai-gauge-item',
        isSelected ? 'selected' : '',
        isUnknown ? 'unknown' : '',
        acc.status === 'needs_auth' || acc.status === 'error' ? 'needs-auth' : '',
        acc.status === 'authenticating' ? 'auth-busy' : '',
      ].filter(Boolean).join('.');

      const pctLabel = acc.status === 'authenticating'
        ? '…'
        : acc.status !== 'connected'
          ? '!'
          : (rem != null ? `${rem}%` : '—');

      const tip = acc.status === 'connected'
        ? `${acc.label}${acc.plan ? ` (${acc.plan})` : ''}${rem != null ? ` · ${rem}% disponível` : ''}`
        : `${acc.label} · ${acc.statusDetail || 'Precisa reconectar'}`;

      const item = h(`button.${cls}`, {
        dataset: { provider: acc.provider, id: acc.id },
        title: tip,
        onclick: (e) => { e.stopPropagation(); openQuotaPopover(acc, item); },
      },
        h('div.ai-gauge-ring-wrap', null,
          buildQuotaSvg(acc.status === 'connected' ? rem : 15, 38, 2.4),
          h('div.ai-gauge-core', null, svg(providerIcon(acc.provider))),
        ),
        h('span.ai-gauge-val', null, pctLabel),
      );
      refs.gaugeStrip.append(item);
    }

  }

  /* ───────────────────────────── render: Projetos & Conversas ───────────────────────────── */

  function buildConvRow(c) {
    const active = c.id === AI.activeConvId;
    const running = AI.runningConvs.has(c.id);

    const moreBtn = h('button.ai-mini-ib.ai-conv-more', {
      title: 'Opções',
      onclick: (e) => {
        e.stopPropagation();
        const r = moreBtn.getBoundingClientRect();
        openConvContextMenu(c, r.right, r.bottom + 4);
      },
    }, svg(ICONS.ellipsis));

    return h(`div.ai-conv-row${active ? '.active' : ''}`, {
      title: c.title || 'Nova conversa',
      onclick: () => openConversation(c.id),
      oncontextmenu: (e) => { e.preventDefault(); openConvContextMenu(c, e.clientX, e.clientY); },
    },
      running
        ? h('span.ai-conv-ico', null, h('span.ai-spinner', { style: 'width:12px;height:12px;border-width:1.6px' }))
        : h(`span.ai-conv-ico.${c.provider || ''}`, null, svg(c.provider ? providerIcon(c.provider) : ICONS.messageSquare)),
      h('span.ai-conv-title', null, c.title || 'Nova conversa'),
      c.pinned ? (() => { const s = svg(ICONS.pin); s.classList.add('ai-conv-pin'); return s; })() : null,
      moreBtn,
    );
  }

  function renderConvList() {
    if (!refs.convList) return;
    refs.convList.replaceChildren();

    const q = AI.searchQuery.trim().toLowerCase();
    const matchesConv = (c) => !q
      || (c.title || '').toLowerCase().includes(q)
      || (c.preview || '').toLowerCase().includes(q);

    const projIds = new Set(AI.projects.map((p) => p.id));
    const convsByProj = new Map();
    const looseConvs = [];
    for (const c of AI.conversations) {
      if (c.agentId) continue; // DMs privadas vivem exclusivamente na seção Equipe
      if (c.projectId && projIds.has(c.projectId)) {
        if (!convsByProj.has(c.projectId)) convsByProj.set(c.projectId, []);
        convsByProj.get(c.projectId).push(c);
      } else {
        looseConvs.push(c);
      }
    }

    // ── Seção 0: Equipe (Agentes Especializados — ANTES de Projetos) ──
    const filteredAgents = (AI.agents || []).filter((a) => !q
      || (a.name || '').toLowerCase().includes(q)
      || (a.role || '').toLowerCase().includes(q)
      || (a.tagline || '').toLowerCase().includes(q));

    if (!q || filteredAgents.length > 0) {
      refs.convList.append(
        h('div.ai-sec-hd', null,
          h('span.ai-sec-lbl', null, 'Equipe'),
          h('button.ai-mini-ib', {
            title: AI.agents.length ? 'Novo agente especialista' : 'Criar seu Braço Direito',
            onclick: () => openAgentModal(null),
          }, svg(ICONS.plus)),
        ),
      );

      if (!AI.agents.length && !q) {
        refs.convList.append(
          h('button.ai-ag-invite', {
            onclick: () => openAgentModal({ preset: 'right-hand' }),
          },
            h('span.ai-ag-av.rh', { style: '--ag-c:#eab308' }, svg(ICONS.crown)),
            h('div.ai-ag-invite-txt', null,
              h('b', null, 'Crie seu Braço Direito'),
              h('span', null, 'DM privada, memória avançada e poderes de equipe'),
            ),
          ),
        );
      } else {
        for (const ag of filteredAgents) {
          const isAct = AI.view === 'chat' && (AI.activeAgentId === ag.id || AI.activeConv?.agentId === ag.id);
          const isRun = ag.running || (ag.dmConvId && AI.runningConvs.has(ag.dmConvId));
          const moreBtn = h('button.ai-mini-ib', {
            title: 'Opções do agente',
            onclick: (e) => {
              e.stopPropagation();
              const r = moreBtn.getBoundingClientRect();
              openAgentContextMenu(ag, r.right, r.bottom + 4);
            },
          }, svg(ICONS.ellipsis));

          refs.convList.append(
            h(`div.ai-ag-row${isAct ? '.active' : ''}${ag.isRightHand ? '.rh' : ''}`, {
              title: `${ag.name}${ag.role ? ' — ' + ag.role : ''}\nModelo: ${ag.model || 'Padrão'}\nMemórias: ${ag.memoryCount || 0}`,
              onclick: () => openAgentDm(ag.id),
              oncontextmenu: (e) => { e.preventDefault(); openAgentContextMenu(ag, e.clientX, e.clientY); },
            },
              isRun
                ? h('span.ai-ag-av.busy', { style: ag.color ? `--ag-c:${ag.color}` : null }, h('span.ai-spinner', { style: 'width:12px;height:12px;border-width:1.6px' }))
                : makeAgentAvatarEl(ag),
              h('div.ai-ag-meta', null,
                h('div.ai-ag-name-row', null,
                  h('span.ai-ag-name', null, ag.name),
                  ag.isRightHand ? h('span.ai-ag-rh-tag', { title: 'Braço Direito' }, svg(ICONS.crown)) : null,
                ),
                h('span.ai-ag-role', null, ag.role || (ag.isRightHand ? 'Braço Direito' : 'Especialista')),
              ),
              ag.unreadNotes > 0
                ? h('span.ai-ag-unread', { title: `${ag.unreadNotes} briefing(s) da equipe` }, String(ag.unreadNotes))
                : null,
              h('div.ai-ag-acts', null, moreBtn),
            ),
          );
        }
      }
      refs.convList.append(h('div.ai-sec-div'));
    }

    // ── Seção 1: Projetos ──
    refs.convList.append(
      h('div.ai-sec-hd', null,
        h('span.ai-sec-lbl', null, 'Projetos'),
        h('button.ai-mini-ib', {
          title: 'Novo projeto',
          onclick: () => openProjectModal(null),
        }, svg(ICONS.plus)),
      ),
    );

    let renderedProjects = 0;
    for (const p of AI.projects) {
      const allConvs = convsByProj.get(p.id) || [];
      const nameHit = !q || (p.name || '').toLowerCase().includes(q);
      const matchedConvs = q ? allConvs.filter(matchesConv) : allConvs;
      if (q && !nameHit && !matchedConvs.length) continue;

      renderedProjects++;
      const visibleConvs = q && !matchedConvs.length && nameHit ? allConvs : matchedConvs;
      const isExpanded = q ? true : !p.collapsed;
      const isActiveProj = (AI.activeConv?.projectId === p.id)
        || (!AI.activeConvId && AI.activeProjectId === p.id);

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

      const folderTip = p.folders?.length ? `\n${p.folders[0]}` : '';
      const projRow = h(`div.ai-proj-row${isActiveProj ? '.active' : ''}`, {
        title: `${p.name}${folderTip}`,
        onclick: () => {
          if (allConvs.length === 0) {
            if (p.collapsed) {
              p.collapsed = false;
              aiSend('updateProject', { projectId: p.id, collapsed: false });
            }
            startNewChatInProject(p.id);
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
        h('div.ai-proj-acts', null, newChatBtn, moreBtn),
      );

      const block = h('div.ai-proj-block', null, projRow);
      if (isExpanded) {
        const convsEl = h('div.ai-proj-convs');
        if (!visibleConvs.length) {
          convsEl.append(h('div.ai-proj-empty-hint', null, 'Nenhum chat ainda'));
        } else {
          const LIMIT = 5;
          const showAll = !!q || AI.expandedShowAll.has(p.id);
          const slice = showAll ? visibleConvs : visibleConvs.slice(0, LIMIT);
          for (const c of slice) convsEl.append(buildConvRow(c));
          if (!q && visibleConvs.length > LIMIT) {
            convsEl.append(
              h('button.ai-proj-more', {
                onclick: () => {
                  if (AI.expandedShowAll.has(p.id)) AI.expandedShowAll.delete(p.id);
                  else AI.expandedShowAll.add(p.id);
                  renderConvList();
                },
              }, showAll ? 'Mostrar menos' : 'Mostrar mais'),
            );
          }
        }
        block.append(convsEl);
      }
      refs.convList.append(block);
    }

    if (renderedProjects > 0) {
      refs.convList.append(h('div.ai-sec-div'));
    }

    // ── Seção 2: Recentes (chats soltos fora de projetos) ──
    const filteredLoose = looseConvs.filter(matchesConv);
    refs.convList.append(
      h('div.ai-sec-hd', null, h('span.ai-sec-lbl', null, 'Recentes')),
    );

    if (!filteredLoose.length) {
      if (!renderedProjects || q) {
        refs.convList.append(
          h('div.ai-conv-empty', null, q ? 'Nenhuma conversa encontrada.' : 'Sem conversas ainda.'),
        );
      }
      return;
    }

    for (const c of filteredLoose) {
      refs.convList.append(buildConvRow(c));
    }
  }

  /* ───────────────────────────── render: Barra Superior ───────────────────────────── */

  function renderTopBar() {
    if (!refs.topBar) return;
    refs.topBar.replaceChildren();

    const proj = activeProject();
    const cwd = effectiveCwd();
    const hasMsgs = !!(AI.activeConv?.messages?.length);

    const toggleSideBtn = h('button.ai-ib', {
      title: AI.sideCollapsed ? 'Mostrar barra lateral' : 'Ocultar barra lateral',
      onclick: () => {
        if (drawerEl.classList.contains('tiny')) AI._tinySideOpen = !AI._tinySideOpen;
        else AI.sideCollapsed = !AI.sideCollapsed;
        syncLayoutVars();
      },
    }, svg(ICONS.panelLeft));

    const projChip = proj
      ? h('button.ai-top-proj', {
          title: `Projeto: ${proj.name}\nClique para editar`,
          onclick: () => openProjectModal(proj),
        }, makeProjIconEl(proj), h('span.nm', null, proj.name))
      : null;

    const projHasFolders = !!(proj && Array.isArray(proj.folders) && proj.folders.length);
    const extraCount = projHasFolders && proj.folders.length > 1 ? ` +${proj.folders.length - 1}` : '';
    const cwdTip = projHasFolders
      ? `Pastas do projeto:\n${proj.folders.join('\n')}\nClique para editar projeto`
      : `Pasta de trabalho:\n${cwd || 'Pasta do usuário'}\nClique para alterar`;

    const cwdChip = h('button.ai-cwd-chip', {
      title: cwdTip,
      onclick: () => {
        if (projHasFolders) openProjectModal(proj);
        else aiSend('pickFolder', { convId: AI.activeConvId || '', current: cwd || '' });
      },
    }, svg(ICONS.folder), h('span', null, `${folderBasename(cwd)}${extraCount}`));

    const dockBtn = h(`button.ai-ib${isDocked() ? '.on' : ''}`, {
      title: isDocked() ? 'Modo flutuante' : 'Fixar lado a lado',
      onclick: () => toggleDock(),
    }, svg(ICONS.appWindow));

    const closeBtn = h('button.ai-ib', {
      title: 'Fechar (Esc)',
      onclick: () => close(),
    }, svg(ICONS.x));

    if (AI.view === 'schedules') {
      const activeN = AI.schedules.filter((t) => t.enabled).length;
      const runN = AI.runningScheduleIds.size;
      const sub = runN > 0
        ? `Agendados · ${runN} executando agora`
        : activeN
          ? `Agendados · ${activeN} ativo${activeN > 1 ? 's' : ''}`
          : 'Agendados';
      refs.topBar.append(
        toggleSideBtn,
        h('div.ai-top-title', null,
          h('button.ai-top-proj', { title: 'Voltar para a conversa', onclick: () => setView('chat') },
            svg(ICONS.arrowLeft), h('span.nm', null, 'Voltar ao chat')),
          h('span.ai-top-name', { style: 'color:var(--ai-text3);font-weight:400' }, sub)),
        h('div.ai-top-acts', null, dockBtn, closeBtn),
      );
      return;
    }

    if (AI.view === 'settings') {
      refs.topBar.append(
        toggleSideBtn,
        h('div.ai-top-title', null,
          h('button.ai-top-proj', { title: 'Voltar para a conversa', onclick: () => setView('chat') },
            svg(ICONS.arrowLeft), h('span.nm', null, 'Voltar ao chat')),
          h('span.ai-top-name', { style: 'color:var(--ai-text3);font-weight:400' }, 'Configurações da IA')),
        h('div.ai-top-acts', null, dockBtn, closeBtn),
      );
      return;
    }

    if (AI.view === 'connections') {
      const activeN = AI.connections.filter((c) => c.connected && c.enabled).length;
      const backBtn = h('button.ai-top-proj', {
        title: 'Voltar para a conversa',
        onclick: () => setView('chat'),
      }, svg(ICONS.arrowLeft), h('span.nm', null, 'Voltar ao chat'));

      refs.topBar.append(
        toggleSideBtn,
        h('div.ai-top-title', null,
          backBtn,
          h('span.ai-top-name', { style: 'color:var(--ai-text3);font-weight:400' },
            activeN ? `Conexões · ${activeN} ativa${activeN > 1 ? 's' : ''}` : 'Conexões & MCP',
          ),
        ),
        h('div.ai-top-acts', null, dockBtn, closeBtn),
      );
      return;
    }

    const ag = activeAgent();
    if (ag) {
      const memCount = ag.memoryCount || 0;
      const linkedProjs = (ag.projectIds || []).map(findProject).filter(Boolean);
      const projHint = linkedProjs.length
        ? h('span.ai-ag-top-proj', { title: linkedProjs.map((p) => p.name).join(', ') },
            svg(ICONS.folder),
            h('span', null, linkedProjs.length === 1 ? linkedProjs[0].name : `${linkedProjs[0].name} +${linkedProjs.length - 1}`),
          )
        : null;
      refs.topBar.append(
        toggleSideBtn,
        h('div.ai-top-title.ai-ag-top', null,
          makeAgentAvatarEl(ag, 'sm'),
          h('div.ai-ag-top-txt', null,
            h('div.ai-ag-top-line', null,
              h('span.ai-top-name', null, ag.name),
              ag.isRightHand ? h('span.ai-ag-pill.rh', null, svg(ICONS.crown), h('span', null, 'Braço Direito')) : null,
            ),
            ag.role ? h('span.ai-ag-top-role', null, ag.role) : null,
          ),
          projHint,
        ),
        h('div.ai-top-acts', null,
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
      return;
    }

    refs.topBar.append(
      toggleSideBtn,
      h('div.ai-top-title', null,
        projChip,
        hasMsgs ? h('span.ai-top-name', null, AI.activeConv.title || 'Conversa') : null,
        cwdChip,
      ),
      h('div.ai-top-acts', null, dockBtn, closeBtn),
    );
  }

  /* ───────────────────────────── render: Feed & Estado Vazio ───────────────────────────── */

  function renderFeed() {
    if (!refs.feedInner || !refs.bodyArea) return;
    refs.feedInner.replaceChildren();
    refs.onboardSlot?.replaceChildren();

    const msgs = AI.activeConv?.messages || [];
    const isEmpty = msgs.length === 0;
    refs.bodyArea.classList.toggle('empty', isEmpty);

    if (isEmpty) {
      const conn = connectedAccounts();
      const ag = activeAgent();
      if (ag) {
        const acc = findAccount(ag.accountId) || conn[0] || null;
        const mdl = findModelInfo(acc, ag.model);
        const linkedProjs = (ag.projectIds || []).map(findProject).filter(Boolean);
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
                          refs.input.value = qp;
                          autoSizeInput();
                          updateSendButtonState();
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
          proj
            ? h('div.ai-empty-proj-tag', null, makeProjIconEl(proj), h('span', null, proj.name))
            : null,
          h('h2', null, conn.length ? 'Como posso ajudar?' : 'Conecte sua assinatura'),
          !conn.length ? h('p', null, 'Vincule Claude Code, OpenAI Codex ou Antigravity para começar.') : null,
        ),
      );
      if (!conn.length && refs.onboardSlot) renderOnboardStrip(refs.onboardSlot);
      refs.jumpBtn?.classList.remove('show');
      return;
    }

    for (const msg of msgs) refs.feedInner.append(buildMessageEl(msg));
    scrollBottomIfPinned();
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

  function buildActivityEl(msg, streaming) {
    const tools = msg.tools || [];
    const hasThink = !!(msg.thinking && msg.thinking.trim());
    if (!tools.length && !hasThink) return null;

    const runningTool = tools.find((t) => t.status === 'running');
    const errTool = tools.find((t) => t.status === 'error');
    const isActive = streaming && (!!runningTool || (!msg.content && hasThink));

    let label = '';
    let preview = '';
    if (runningTool) {
      label = runningTool.name === 'Terminal' ? 'Executando comando…' : `${runningTool.name}…`;
      preview = cleanCmdDisplay(runningTool.summary);
    } else if (isActive && hasThink) {
      label = 'Raciocinando…';
    } else if (tools.length) {
      label = tools.length === 1
        ? (tools[0].name === 'Terminal' ? 'Executou 1 comando' : `Usou ${tools[0].name}`)
        : `${tools.length} ações executadas`;
      preview = cleanCmdDisplay(tools[tools.length - 1].summary);
    } else {
      label = 'Raciocínio';
    }

    const dotState = isActive ? 'running' : (errTool ? 'error' : 'done');
    const dot = h(`span.ai-act-dot.${dotState}`);
    if (dotState === 'done') dot.append(svg(ICONS.check));
    else if (dotState === 'error') dot.append(svg(ICONS.x));

    const chev = svg(ICONS.chevronRight);
    chev.classList.add('chev');

    const list = h('div.ai-act-list');
    if (hasThink) {
      list.append(h('div.ai-think-text', null, msg.thinking.trim()));
    }
    for (const t of tools) {
      const td = h(`span.ai-act-dot.${t.status || 'done'}`);
      if (t.status === 'done') td.append(svg(ICONS.check));
      else if (t.status === 'error') td.append(svg(ICONS.x));

      const cmd = cleanCmdDisplay(t.summary);
      if (t.output) {
        list.append(
          h('details.ai-act-step', null,
            h('summary.ai-act-step-hd', null,
              td,
              h('span.ai-act-step-name', null, t.name || 'Ação'),
              cmd ? h('span.ai-act-step-cmd', { title: cmd }, cmd) : null,
            ),
            h('pre.ai-act-out', null, t.output),
          ),
        );
      } else {
        list.append(
          h('div.ai-act-step', null,
            h('div.ai-act-step-hd', null,
              td,
              h('span.ai-act-step-name', null, t.name || 'Ação'),
              cmd ? h('span.ai-act-step-cmd', { title: cmd }, cmd) : null,
            ),
          ),
        );
      }
    }

    return h('details.ai-activity', null,
      h('summary', null,
        dot,
        h('span', null, label),
        preview ? h('span.ai-act-preview', null, preview) : null,
        chev,
      ),
      list,
    );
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

    const inlineKeys = extractMarkdownImageKeys(msg.content);
    const visible = allMedia.filter((m) => {
      if (m.status === 'generating') return true;
      if (m.status === 'ready' && m.src) {
        return !inlineKeys.has(mediaDedupeKey(m.source || 'local', m.src));
      }
      return false;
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

  function buildUserDocChip(att) {
    const meta = fileTypeMeta(att);
    return h(`div.ai-doc-pill.${meta.cls}`, {
      title: `${att.name}\n${att.path}\nClique para abrir`,
      onclick: () => { if (att.path) send({ t: 'openPath', path: att.path }); },
      oncontextmenu: (e) => {
        if (!att.path) return;
        e.preventDefault();
        closeCtx();
        placeCtx(h('div.ai-ctx', null,
          h('button.ai-ctx-item', { onclick: () => { closeCtx(); send({ t: 'openPath', path: att.path }); } },
            svg(ICONS.externalLink), h('span', null, 'Abrir arquivo')),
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

  function buildMessageEl(msg) {
    if (msg.role === 'user') {
      const atts = Array.isArray(msg.attachments) ? msg.attachments : [];
      const imgAtts = atts.filter((a) => a.kind === 'image' && a.path);
      const docAtts = atts.filter((a) => a.kind !== 'image');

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

      const bubble = msg.content && msg.content.trim()
        ? h('div.ai-user-bubble', null, msg.content)
        : null;

      return h('article.ai-msg.user', { dataset: { mid: msg.id } },
        imgGrid, docsRow, bubble,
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
    } else {
      const acc = findAccount(msg.accountId);
      const mdlInfo = findModelInfo(acc, msg.model);
      const mdlName = mdlInfo ? mdlInfo.name : (msg.model || providerTitle(msg.provider));
      const effLbl = msg.effort
        ? ((mdlInfo?.effortLevels || []).find((e) => e.id === msg.effort)?.label || effortLabelFor(msg.effort))
        : '';
      head = h('div.ai-asst-head', null,
        h(`span.ai-asst-ico.${msg.provider || 'claude'}`, null, svg(providerIcon(msg.provider))),
        h('span.ai-asst-model', null, mdlName),
        effLbl ? h('span.ai-asst-effort', { dataset: { level: msg.effort } }, h('i'), h('span', null, effLbl)) : null,
        msg.accountLabel ? h('span.ai-asst-sep', null, '·') : null,
        msg.accountLabel ? h('span.ai-asst-acc', null, msg.accountLabel) : null,
      );
    }

    const activityEl = buildActivityEl(msg, streaming);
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

    const metaParts = [];
    if (msg.durationMs > 0) metaParts.push(`${(msg.durationMs / 1000).toFixed(1)}s`);
    if (msg.tokensOut > 0) metaParts.push(`${msg.tokensOut.toLocaleString('pt-BR')} tok`);

    const foot = !streaming && (msg.content || (msg.media && msg.media.length))
      ? h('div.ai-msg-foot', null,
          msg.content
            ? h('button.ai-msg-act', {
                onclick: () => { navigator.clipboard?.writeText(msg.content); toast('Copiado'); },
              }, svg(ICONS.copy), h('span', null, 'Copiar'))
            : null,
          metaParts.length ? h('span.ai-msg-meta', null, metaParts.join(' · ')) : null,
        )
      : null;

    return h('article.ai-msg.assistant', { dataset: { mid: msg.id } },
      head, activityEl, mdEl, mediaEl, errEl, foot,
    );
  }

  function scheduleMessagePatch(msgId) {
    dirtyMsgIds.add(msgId);
    if (streamRaf) return;
    streamRaf = requestAnimationFrame(() => {
      streamRaf = 0;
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
        const streaming = isMsgStreaming(msg);
        const oldAct = oldEl.querySelector(':scope > .ai-activity');
        const wasOpen = !!oldAct?.open;
        const newAct = buildActivityEl(msg, streaming);
        if (newAct && wasOpen) newAct.open = true;

        const oldMd = oldEl.querySelector(':scope > .ai-md');
        const oldGal = oldEl.querySelector(':scope > .ai-media-gallery');
        const oldErr = oldEl.querySelector(':scope > .ai-err-box');
        const oldFoot = oldEl.querySelector(':scope > .ai-msg-foot');

        if (oldAct && newAct) oldAct.replaceWith(newAct);
        else if (!oldAct && newAct) {
          const head = oldEl.querySelector(':scope > .ai-asst-head');
          if (head) head.after(newAct);
          else oldEl.prepend(newAct);
        } else if (oldAct && !newAct) oldAct.remove();

        const newGal = buildMediaGalleryEl(msg);
        const newSig = newGal ? (newGal.dataset.sig || '') : '';
        const oldSig = oldGal ? (oldGal.dataset.sig || '') : '';

        if (oldMd) {
          if (msg.content) {
            const newHtml = renderMarkdown(msg.content);
            if (oldMd.dataset.rawMd !== msg.content || !!oldMd.querySelector('.ai-cursor') !== streaming) {
              oldMd.dataset.rawMd = msg.content;
              oldMd.innerHTML = newHtml;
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

        const metaParts = [];
        if (msg.durationMs > 0) metaParts.push(`${(msg.durationMs / 1000).toFixed(1)}s`);
        if (msg.tokensOut > 0) metaParts.push(`${msg.tokensOut.toLocaleString('pt-BR')} tok`);
        const newFoot = !streaming && (msg.content || (msg.media && msg.media.length))
          ? h('div.ai-msg-foot', null,
              msg.content
                ? h('button.ai-msg-act', {
                    onclick: () => { navigator.clipboard?.writeText(msg.content); toast('Copiado'); },
                  }, svg(ICONS.copy), h('span', null, 'Copiar'))
                : null,
              metaParts.length ? h('span.ai-msg-meta', null, metaParts.join(' · ')) : null,
            )
          : null;
        if (oldFoot && newFoot) oldFoot.replaceWith(newFoot);
        else if (!oldFoot && newFoot) oldEl.append(newFoot);
        else if (oldFoot && !newFoot) oldFoot.remove();
      }
      dirtyMsgIds.clear();
      scrollBottomIfPinned();
    });
  }

  function scrollBottomIfPinned() {
    if (!refs.feed || !AI.atBottom) return;
    refs.feed.scrollTop = refs.feed.scrollHeight;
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

  function stageDroppedFile(file) {
    if (!file) return;
    const maxBytes = 45 * 1024 * 1024;
    if (file.size > maxBytes) {
      toast('Arquivo acima de 45 MB — clique no clipe para anexar direto do PC');
      Sound.play('error');
      return;
    }
    const tempId = `tmp_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;
    const name = file.name || (file.type?.startsWith('image/') ? `imagem-${Date.now()}.png` : 'anexo');
    const isImg = (file.type || '').startsWith('image/') || /\.(png|jpe?g|jfif|webp|gif|bmp|svg|avif)$/i.test(name);
    const previewUrl = isImg ? URL.createObjectURL(file) : '';
    const ext = (name.includes('.') ? name.split('.').pop() : '').toLowerCase();

    AI.pendingAttachments.push({
      id: tempId,
      tempId,
      name,
      path: '',
      kind: isImg ? 'image' : 'file',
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
  }

  function removePendingByTempId(tempId, silent = false) {
    const idx = AI.pendingAttachments.findIndex((a) => a.tempId === tempId || a.id === tempId);
    if (idx >= 0) removePendingAttachment(idx, { deleteDisk: false, silent });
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
            onclick: () => { if (att.path) send({ t: 'openPath', path: att.path }); },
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
    if (id.includes('1m') || p === 'antigravity' || id.includes('gemini')) return 1_000_000;
    if (p === 'codex' || id.includes('gpt-5') || id.includes('gpt-6') || id.includes('codex')) return 400_000;
    return 200_000;
  }

  function buildContextGaugeEl(acc, mdl) {
    const msgs = AI.activeConv?.messages || [];
    let lastIn = 0, lastOut = 0, lastModel = AI.selectedModel, lastProv = acc?.provider || AI.activeConv?.provider || '';
    for (let i = msgs.length - 1; i >= 0; i--) {
      const m = msgs[i];
      if (m.role === 'assistant' && ((m.tokensIn || 0) > 0 || (m.tokensOut || 0) > 0)) {
        lastIn = m.tokensIn || 0;
        lastOut = m.tokensOut || 0;
        if (m.model) lastModel = m.model;
        if (m.provider) lastProv = m.provider;
        break;
      }
    }
    const used = lastIn + lastOut;
    const limit = contextWindowFor(lastProv, lastModel || mdl?.id);
    const pct = clamp((used / limit) * 100, 0, 100);
    const pctInt = used > 0 && pct < 1 ? '<1%' : `${Math.round(pct)}%`;
    const color = pct >= 85 ? 'var(--ai-low)' : pct >= 60 ? 'var(--ai-warn)' : (used > 0 ? 'var(--ai-ok)' : 'var(--ai-text3)');

    const size = 16, stroke = 2.1, r = (size - stroke * 2) / 2, c = 2 * Math.PI * r;
    const offset = c * (1 - pct / 100);
    const ringWrap = document.createElement('span');
    ringWrap.innerHTML = `<svg class="ai-ctx-ring" viewBox="0 0 ${size} ${size}" style="--ctx-c:${color}" aria-hidden="true">
      <circle class="t" cx="${size / 2}" cy="${size / 2}" r="${r.toFixed(2)}" stroke-width="${stroke}"/>
      <circle class="f" cx="${size / 2}" cy="${size / 2}" r="${r.toFixed(2)}" stroke-width="${stroke}" stroke-dasharray="${c.toFixed(2)}" stroke-dashoffset="${offset.toFixed(2)}"/>
    </svg>`;

    const tip = used > 0
      ? `Contexto: ${fmtCompactTokens(used)} / ${fmtCompactTokens(limit)} tokens (${pctInt})\nEntrada: ${lastIn.toLocaleString('pt-BR')} · Saída: ${lastOut.toLocaleString('pt-BR')}\nGerenciado automaticamente pela harness`
      : `Contexto: 0 / ${fmtCompactTokens(limit)} tokens\nGerenciado automaticamente pela harness`;

    return h(`div.ai-ctx-gauge${used === 0 ? '.idle' : ''}`, { title: tip },
      ringWrap.firstElementChild,
      h('span.ai-ctx-lbl', null,
        used > 0 ? h('span.ai-ctx-tok', null, `${fmtCompactTokens(used)} · `) : null,
        h('span.ai-ctx-pct', null, used > 0 ? pctInt : '0%'),
      ),
    );
  }

  function renderComposerBar() {
    if (!refs.compBar) return;
    refs.compBar.replaceChildren();
    ensureSelection();

    const acc = findAccount(AI.selectedAccountId);
    const mdl = findModelInfo(acc, AI.selectedModel);
    const running = AI.activeConvId && AI.runningConvs.has(AI.activeConvId);
    const attCount = AI.pendingAttachments.length;

    const attachBtn = h(`button.ai-attach-btn${attCount ? '.has-files' : ''}`, {
      title: 'Anexar fotos ou arquivos (arraste ou cole Ctrl+V)',
      onclick: (e) => {
        e.stopPropagation();
        aiSend('pickFiles', { current: effectiveCwd() });
        Sound.play('click');
      },
    },
      svg(ICONS.paperclip),
      attCount ? h('span.ai-attach-cnt', null, String(attCount)) : null,
    );

    let modelBtn;
    if (acc) {
      const chev = svg(ICONS.chevronDown); chev.classList.add('ai-model-chev');
      modelBtn = h('button.ai-model-btn', {
        title: `${mdl ? mdl.name : AI.selectedModel} · ${acc.label}`,
        onclick: (e) => { e.stopPropagation(); toggleModelPicker(modelBtn); },
      },
        h(`span.ai-model-ico.${acc.provider}`, null, svg(providerIcon(acc.provider))),
        h('div.ai-model-labels', null,
          h('span.ai-model-name', null, mdl ? mdl.name : AI.selectedModel),
          h('span.ai-model-acc', null, acc.label),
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

    const curPermId = normPerm(AI.activeConv?.permMode || AI.draftPermMode);
    const curPerm = PERM_MODES.find((p) => p.id === curPermId) || PERM_MODES[0];
    const permBtn = h('button.ai-pill-btn', {
      title: `Modo: ${curPerm.label} — ${curPerm.desc}`,
      onclick: (e) => { e.stopPropagation(); openPermPopover(permBtn); },
    }, svg(curPerm.icon), h('span.ai-pill-lbl', null, curPerm.label));

    const sendBtn = h(`button.ai-send-btn${running ? '.stop' : ''}`, {
      title: running ? 'Parar' : 'Enviar (Enter)',
      onclick: () => {
        if (running) aiSend('stopTurn', { convId: AI.activeConvId });
        else handleSubmit();
      },
    }, svg(running ? ICONS.stopSquare : ICONS.arrowUp));

    const ag = activeAgent();
    if (refs.input) {
      refs.input.placeholder = ag ? `Mensagem para ${ag.name}…` : 'Escreva uma mensagem…';
    }

    const ultraBtn = h(`button.ai-ultra-btn${AI.ultraEfficient ? '.on' : ''}`, {
      type: 'button',
      role: 'switch',
      'aria-checked': String(!!AI.ultraEfficient),
      title: AI.ultraEfficient
        ? 'Modo Ultra Eficiente ATIVO — instruções de máxima eficiência injetadas em cada turno (edite em Configurações)'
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

    const ctxGauge = buildContextGaugeEl(acc, mdl);

    refs.attachBtn = attachBtn;
    refs.modelBtn = ag ? null : modelBtn;
    refs.effortBtn = ag ? null : effortBtn;
    refs.sendBtn = sendBtn;
    if (ag) {
      refs.compBar.append(
        attachBtn,
        h('span.ai-comp-sep'),
        ultraBtn,
        ctxGauge,
        sendBtn,
      );
    } else {
      refs.compBar.append(
        attachBtn,
        h('span.ai-comp-sep'),
        modelBtn,
        effortBtn ? h('span.ai-comp-sep') : null,
        effortBtn,
        h('span.ai-comp-sep'),
        permBtn,
        h('span.ai-comp-sep'),
        ultraBtn,
        ctxGauge,
        sendBtn,
      );
    }
    updateSendButtonState();
  }

  function updateSendButtonState() {
    if (!refs.sendBtn) return;
    const running = AI.activeConvId && AI.runningConvs.has(AI.activeConvId);
    if (running) { refs.sendBtn.disabled = false; return; }
    const hasText = !!(refs.input && refs.input.value.trim());
    const uploading = AI.pendingAttachments.some((a) => a.uploading);
    const hasAtts = AI.pendingAttachments.some((a) => !a.uploading && a.path);
    refs.sendBtn.disabled = uploading || (!hasText && !hasAtts) || !findAccount(AI.selectedAccountId);
  }

  /* ───────────────────────────── Popovers ───────────────────────────── */

  function closePopover() {
    if (AI.popoverEl) { AI.popoverEl.remove(); AI.popoverEl = null; AI.popoverKind = null; }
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

  function toggleModelPicker(anchor) {
    if (AI.popoverKind === 'model') { closePopover(); return; }
    closePopover();
    const conn = connectedAccounts();
    if (!conn.length) { openAccountsModal(); return; }

    anchor.classList.add('open');
    const scroll = h('div.ai-mpick-scroll');

    for (const acc of conn) {
      const rem = acc.quota ? Math.round(acc.quota.remainingPct) : null;
      const col = quotaColor(rem);

      const sec = h('div.ai-mpick-acc', null,
        h('div.ai-mpick-acc-hd', null,
          h(`span.ai-mpick-acc-ico.${acc.provider}`, null, svg(providerIcon(acc.provider))),
          h('div.ai-mpick-acc-info', null,
            h('div.ai-mpick-acc-name', null, acc.label),
            h('div.ai-mpick-acc-sub', null, [acc.plan || providerTitle(acc.provider), acc.email].filter(Boolean).join(' · ')),
          ),
          rem != null
            ? h('div.ai-mpick-q', { style: `--gauge-color:${col}`, title: `${rem}% disponível` },
                h('div.ai-mpick-qbar', null, h('i', { style: `width:${clamp(rem, 0, 100)}%` })),
                h('span.ai-mpick-qtxt', null, `${rem}%`),
              )
            : null,
        ),
      );

      const buildModelBtn = (mdl) => {
        const isCur = acc.id === AI.selectedAccountId && mdl.id === AI.selectedModel;
        const chk = svg(ICONS.check); chk.classList.add('ai-mpick-chk');
        const lvls = mdl.effortLevels || [];
        const lvlRange = lvls.length > 1
          ? `${lvls[0].label}–${lvls[lvls.length - 1].label}`
          : (lvls.length === 1 ? lvls[0].label : '');

        return h(`button.ai-mpick-opt${isCur ? '.cur' : ''}`, {
          onclick: () => {
            selectAccountAndModel(acc.id, mdl.id);
            Sound.play('click');
            closePopover();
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
        const hasCurOver = acc.id === AI.selectedAccountId && overMdls.some((m) => m.id === AI.selectedModel);
        sec.append(
          h('details.ai-mpick-more', { open: hasCurOver },
            h('summary', null, svg(ICONS.chevronRight), h('span', null, `Mais modelos (${overMdls.length})`)),
            ...overMdls.map(buildModelBtn),
          ),
        );
      }
      scroll.append(sec);
    }

    const pop = h('div.ai-popover.ai-mpick', null,
      scroll,
      h('div.ai-mpick-foot', null,
        h('button.ai-mpick-add', { onclick: () => { closePopover(); openAccountsModal(); } },
          svg(ICONS.plus), h('span', null, 'Gerenciar assinaturas'),
        ),
      ),
    );
    AI.popoverEl = pop; AI.popoverKind = 'model';
    placePopover(pop, anchor, true);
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

  function openQuotaPopover(acc, anchor) {
    if (AI.popoverKind === 'quota' && AI.popoverEl?.dataset.accId === acc.id) { closePopover(); return; }
    closePopover();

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
      const addBar = (label, remVal, resetsAt) => {
        const pct = Math.round(clamp(remVal, 0, 100));
        const rst = fmtResetTime(resetsAt);
        pop.append(
          h('div.ai-qrow', { style: `--gauge-color:${quotaColor(pct)}` },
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
      if (q.extraNote) pop.append(h('div.ai-qrow-rst', null, q.extraNote));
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
    if (typeof UI !== 'undefined' && UI.closeDropdown) UI.closeDropdown(true);
    AI.renamingAccId = null;
    AI.projModal = null;
    AI.schedModal = null;
    AI.agentModal = null;
    AI.agentBrain = null;
    AI.connSheetKind = '';
    AI.connConfirmDis = '';
    if (AI.modalEl) { AI.modalEl.remove(); AI.modalEl = null; }
  }

  function startOAuthConnect(provider, label, deviceAuth) {
    AI.authLive = { accountId: '', provider, stage: 'starting', msg: 'Abrindo login no navegador…', url: '', deviceCode: '' };
    aiSend('connectAccount', { provider, label, deviceAuth });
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
          h('p', null, 'Conecte contas Claude Code, OpenAI Codex e Antigravity e acompanhe os limites'),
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
          );
        }

        sec.append(
          h('div.ai-acc-row', null,
            ring,
            h('div.ai-acc-info', null,
              nameArea,
              h('div.ai-acc-email', null, acc.email || acc.statusDetail || providerTitle(acc.provider)),
              acc.quota ? bars : null,
            ),
            h('div.ai-acc-acts', null,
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
      const btns = h('div', { style: 'display:flex;gap:6px' },
        h('button.btn.primary.sm', {
          style: 'flex:1', disabled: !!AI.authLive,
          onclick: () => startOAuthConnect(prov, inp.value.trim(), false),
        }, prov === 'antigravity' ? 'Entrar (abre o Antigravity)' : 'Entrar no navegador'),
      );
      if (prov === 'codex') {
        btns.append(
          h('button.btn.sm', {
            title: 'Login via código de dispositivo', disabled: !!AI.authLive,
            onclick: () => startOAuthConnect(prov, inp.value.trim(), true),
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
        btns,
      );
    };

    bodyEl.append(
      h('div', null,
        h('div.ai-m-sec-title', null, h('span', null, 'Adicionar nova assinatura')),
        h('div.ai-connect-grid', null,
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
    ];

    if (AI.projects.length || c.projectId) {
      items.push(h('div.ai-ctx-sep'), h('div.ai-ctx-sublbl', null, 'Mover para projeto'));
      if (c.projectId) {
        items.push(
          h('button.ai-ctx-item', {
            onclick: () => {
              closeCtx();
              aiSend('updateConv', { convId: c.id, projectId: '' });
              if (AI.activeConv?.id === c.id) {
                AI.activeConv.projectId = '';
                AI.activeProjectId = '';
                renderTopBar();
              }
              toast('Movido para Recentes');
            },
          }, svg(ICONS.x), h('span', null, 'Remover do projeto')),
        );
      }
      for (const p of AI.projects) {
        if (p.id === c.projectId) continue;
        items.push(
          h('button.ai-ctx-item', {
            onclick: () => {
              closeCtx();
              aiSend('updateConv', { convId: c.id, projectId: p.id });
              if (AI.activeConv?.id === c.id) {
                AI.activeConv.projectId = p.id;
                AI.activeProjectId = p.id;
                if (p.folders?.length) AI.activeConv.cwd = p.folders[0];
                renderTopBar();
              }
              toast(`Movido para ${p.name}`);
            },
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

  function startConnectorConnect(c, { mode = '', token = '', argValue = '', env = {} } = {}) {
    AI.connBusy = c.kind;
    AI.connError = '';
    AI.connErrorKind = '';
    renderConnectionsPage();
    if (AI.connSheetKind === c.kind) renderConnSheetBody();
    aiSend('connectConnector', { kind: c.kind, mode, token, argValue, env });
  }

  function cancelConnectorAuth() {
    AI.connBusy = '';
    AI.connAuthLive = null;
    aiSend('cancelConnectorAuth');
    renderConnectionsPage();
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

  function openAgentModal(opts = null) {
    closePopover(); closeCtx();
    closeModal();

    const existing = opts?.agent || null;
    const isFirst = !existing && AI.agents.length === 0;
    const presetId = opts?.preset || (isFirst ? 'right-hand' : '');
    const preset = AGENT_ARCHETYPES.find((a) => a.id === presetId) || null;
    const conn = connectedAccounts();
    const defAcc = findAccount(existing?.accountId || AI.selectedAccountId) || conn[0] || null;
    const defModel = existing?.model || AI.selectedModel || defAcc?.models?.[0]?.id || '';
    const defEff = existing?.effort || AI.draftEffort || 'medium';
    const isRh = existing ? !!existing.isRightHand : (isFirst || !!preset?.isRightHand);

    AI.agentModal = {
      id: existing?.id || '',
      isEdit: !!existing,
      isFirst,
      activePreset: preset?.id || '',
      name: existing?.name || preset?.name || '',
      role: existing?.role || preset?.role || '',
      tagline: existing?.tagline || preset?.tagline || '',
      icon: existing?.icon || preset?.icon || (isRh ? 'crown' : 'bot'),
      color: existing?.color || preset?.color || (isRh ? '#eab308' : '#3b82f6'),
      avatarData: existing?.avatarData || '',
      isRightHand: isRh,
      accountId: defAcc?.id || '',
      model: defModel,
      effort: defEff,
      soul: existing?.soul || preset?.soul || '',
      projectIds: Array.isArray(existing?.projectIds) ? [...existing.projectIds] : [],
      extraFolders: Array.isArray(existing?.extraFolders) ? [...existing.extraFolders] : [],
      permMode: existing?.permMode || preset?.permMode || 'agent',
      memoryEnabled: existing ? existing.memoryEnabled !== false : true,
      capabilities: {
        canSelfConfig: existing?.capabilities ? !!existing.capabilities.canSelfConfig : true,
        canEditSoul: existing?.capabilities ? !!existing.capabilities.canEditSoul : true,
        canManageTeam: existing?.capabilities ? !!existing.capabilities.canManageTeam : isRh,
        canConsultTeam: existing?.capabilities ? !!existing.capabilities.canConsultTeam : true,
        canWriteTeamMemory: existing?.capabilities ? !!existing.capabilities.canWriteTeamMemory : isRh,
      },
    };

    const bodyEl = h('div.ai-modal-body.ai-ag-modal-body');
    const modal = h('div.ai-modal.ai-ag-modal', { onclick: (e) => e.stopPropagation() },
      h('div.ai-modal-hd', null,
        h('div', null,
          h('h3', null, existing ? `Configurar ${existing.name}` : (isFirst ? 'Criar seu Braço Direito' : 'Novo agente da equipe')),
          h('p', null, isFirst
            ? 'O primeiro agente da sua equipe nasce como Braço Direito — com DM privada, memória avançada e poder para criar e coordenar outros especialistas.'
            : 'Defina identidade, cérebro, SOUL, projetos de acesso e poderes avançados.'),
        ),
        UI.iconButton(ICONS.x, { label: 'Fechar', size: 'sm', onClick: () => closeModal() }),
      ),
      bodyEl,
    );
    const bg = h('div.ai-modal-bg', { onclick: () => closeModal() }, modal);
    bg._kind = 'agent';
    bg._body = bodyEl;
    AI.modalEl = bg;
    document.body.append(bg);
    renderAgentModalBody();
    setTimeout(() => bodyEl.querySelector('.ai-ag-name-field input')?.focus(), 40);
  }

  function submitAgentModal() {
    const m = AI.agentModal;
    if (!m) return;
    if (!m.name.trim()) { toast('Dê um nome ao agente'); return; }
    const payload = {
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
      extraFolders: m.extraFolders,
      permMode: m.permMode,
      memoryEnabled: m.memoryEnabled,
      capabilities: m.capabilities,
    };
    aiSend(m.isEdit ? 'updateAgent' : 'createAgent', payload);
  }

  function renderAgentModalBody() {
    if (!AI.modalEl || AI.modalEl._kind !== 'agent' || !AI.agentModal) return;
    if (typeof UI !== 'undefined' && UI.closeDropdown) UI.closeDropdown(true);
    const bodyEl = AI.modalEl._body;
    const m = AI.agentModal;

    const nodes = [];

    // 0. Arquétipos rápidos ao criar
    if (!m.isEdit) {
      nodes.push(
        h('div.ai-ag-arch-wrap', null,
          h('div.ai-m-sec-title', null, h('span', null, 'Arquétipos rápidos')),
          h('div.ai-ag-arch-strip', null,
            ...AGENT_ARCHETYPES.map((arch) =>
              h(`button.ai-ag-arch-pill${m.activePreset === arch.id ? '.on' : ''}`, {
                type: 'button',
                onclick: () => {
                  Sound.play('click');
                  m.activePreset = arch.id;
                  m.name = arch.name;
                  m.role = arch.role;
                  m.tagline = arch.tagline;
                  m.icon = arch.icon;
                  m.color = arch.color;
                  m.soul = arch.soul;
                  m.permMode = arch.permMode;
                  if (m.isFirst || arch.isRightHand) {
                    m.isRightHand = true;
                    m.capabilities.canManageTeam = true;
                    m.capabilities.canWriteTeamMemory = true;
                  }
                  renderAgentModalBody();
                },
              },
                h('span.ai-ag-av.xs', { style: `--ag-c:${arch.color}` }, h('span.ai-ag-ini', null, arch.name.slice(0, 1).toUpperCase())),
                h('span', null, arch.id === 'right-hand' ? 'Braço Direito' : arch.role.split('&')[0].trim()),
              ),
            ),
          ),
        ),
      );
    }

    // 1. Identidade (Avatar com Foto ou Cor + Monograma, Nome e Cargo)
    const nameField = UI.field({
      value: m.name,
      placeholder: 'Ex.: Nova, Atlas, Vega…',
      onInput: (v) => {
        m.name = v;
        const iniEl = bodyEl.querySelector('.ai-ag-id-head .ai-ag-ini');
        if (iniEl) iniEl.textContent = v.trim().slice(0, 1).toUpperCase() || 'A';
      },
    });
    nameField.classList.add('ai-ag-name-field');

    const roleField = UI.field({
      value: m.role,
      placeholder: 'Ex.: Braço Direito, Engenheiro Rust, Estrategista…',
      onInput: (v) => { m.role = v; },
    });

    const tagField = UI.field({
      value: m.tagline,
      placeholder: 'Resumo curto em 1 linha do que esse agente domina…',
      onInput: (v) => { m.tagline = v; },
    });

    const swatches = h('div.ai-ag-swatches', null,
      ...PROJECT_COLORS.filter((c) => c.id).map((c) =>
        UI.swatch(c.id, {
          on: m.color === c.id,
          label: c.label,
          onClick: () => { m.color = c.id; renderAgentModalBody(); },
        }),
      ),
    );

    const avatarPick = makeAgentAvatarEl(m, 'md');
    avatarPick.classList.add('pickable');
    avatarPick.title = 'Clique para escolher uma foto';
    avatarPick.addEventListener('click', () => {
      pickAgentAvatarFile((dataUrl) => {
        m.avatarData = dataUrl;
        Sound.play('tick');
        renderAgentModalBody();
      });
    });

    const photoBtns = h('div.ai-ag-photo-acts', null,
      UI.button(m.avatarData ? 'Trocar foto' : 'Subir foto', {
        size: 'sm',
        icon: ICONS.image,
        onClick: () => pickAgentAvatarFile((dataUrl) => {
          m.avatarData = dataUrl;
          Sound.play('tick');
          renderAgentModalBody();
        }),
      }),
      m.avatarData
        ? UI.button('Remover foto', {
            size: 'sm',
            variant: 'ghost',
            onClick: () => { m.avatarData = ''; renderAgentModalBody(); },
          })
        : null,
    );

    nodes.push(
      h('div.ai-sched-box', null,
        h('div.ai-ag-id-head', null,
          avatarPick,
          h('div.ai-sched-grid2', { style: 'flex:1' },
            h('div.ai-sched-field', null, h('label', null, 'Nome'), nameField),
            h('div.ai-sched-field', null, h('label', null, 'Cargo / Especialidade'), roleField),
          ),
        ),
        h('div.ai-sched-field', null, h('label', null, 'Resumo curto (opcional)'), tagField),
        h('div.ai-ag-appear-row', null,
          h('div.ai-sched-field', null, h('label', null, 'Cor do agente'), swatches),
          h('div.ai-sched-field', null, h('label', null, 'Foto de perfil'), photoBtns),
        ),
      ),
    );

    // 2. Cérebro / Modelo designado (100% UI.select)
    const conn = connectedAccounts();
    const selAcc = findAccount(m.accountId) || conn[0] || null;
    if (selAcc && m.accountId !== selAcc.id) m.accountId = selAcc.id;
    const accModels = selAcc?.models || [];
    if (selAcc && accModels.length && !accModels.some((x) => x.id === m.model)) {
      m.model = accModels[0].id;
    }
    const selMdl = findModelInfo(selAcc, m.model);
    const effInfo = resolveEffortForModel(selMdl, m.effort);
    if (effInfo.current && m.effort !== effInfo.current.id) m.effort = effInfo.current.id;

    const accSel = UI.select(
      conn.length
        ? conn.map((a) => [a.id, a.label, { icon: providerIcon(a.provider), hint: providerTitle(a.provider) }])
        : [['', 'Nenhuma assinatura conectada']],
      m.accountId || '',
      (v) => {
        if (!v) return;
        m.accountId = v;
        const nextAcc = findAccount(v);
        m.model = nextAcc?.models?.[0]?.id || '';
        renderAgentModalBody();
      },
      { label: 'Assinatura' },
    );
    accSel.classList.add('ai-sched-kit-sel');
    if (!conn.length) accSel.disabled = true;

    const mdlSel = UI.select(
      accModels.length
        ? accModels.map((md) => [md.id, md.name, md.badge ? { hint: md.badge } : {}])
        : [['', 'Modelo padrão']],
      m.model || '',
      (v) => { m.model = v; renderAgentModalBody(); },
      { label: 'Modelo' },
    );
    mdlSel.classList.add('ai-sched-kit-sel');
    if (!accModels.length) mdlSel.disabled = true;

    const effSel = effInfo.levels.length
      ? (() => {
          const s = UI.select(
            effInfo.levels.map((lv) => [lv.id, lv.label || effortLabelFor(lv.id), lv.description ? { hint: lv.description } : {}]),
            m.effort,
            (v) => { m.effort = v; },
            { label: 'Esforço' },
          );
          s.classList.add('ai-sched-kit-sel');
          return s;
        })()
      : null;

    const permSeg = UI.seg([
      ['agent', 'Agente'],
      ['readonly', 'Leitura'],
    ], m.permMode, (v) => { m.permMode = v; }, { size: 'sm' });
    permSeg.classList.add('ai-sched-kit-seg-2');

    nodes.push(
      h('div.ai-sched-box', null,
        h('div.ai-m-sec-title', null, h('span', null, 'Cérebro & Execução')),
        h('div.ai-sched-grid2', null,
          h('div.ai-sched-field', null, h('label', null, 'Assinatura'), accSel),
          h('div.ai-sched-field', null, h('label', null, 'Modelo designado'), mdlSel),
          effSel ? h('div.ai-sched-field', null, h('label', null, 'Esforço de raciocínio'), effSel) : null,
          h('div.ai-sched-field', null, h('label', null, 'Modo de permissão'), permSeg),
        ),
      ),
    );

    // 3. SOUL / Instruções Específicas
    const soulTa = h('textarea.ai-sched-ta.ai-ag-soul-ta', {
      rows: 5,
      placeholder: 'Defina personalidade, especialidade, regras de ouro, formato de resposta e como este agente deve operar…',
      oninput: (e) => { m.soul = e.target.value; },
    });
    soulTa.value = m.soul;
    nodes.push(
      h('div.ai-sched-field', null,
        h('label', null, 'SOUL & Instruções especiais'),
        soulTa,
      ),
    );

    // 4. Contexto: Projetos & Pastas de Acesso
    const projPills = (AI.projects || []).length
      ? h('div.ai-ag-proj-pills', null,
          ...AI.projects.map((p) => {
            const on = m.projectIds.includes(p.id);
            return h(`button.ai-ag-proj-pill${on ? '.on' : ''}`, {
              type: 'button',
              onclick: () => {
                Sound.play('tick');
                if (on) m.projectIds = m.projectIds.filter((x) => x !== p.id);
                else m.projectIds.push(p.id);
                renderAgentModalBody();
              },
            }, makeProjIconEl(p), h('span', null, p.name), on ? svg(ICONS.check) : null);
          }),
        )
      : h('div.empty', null, 'Nenhum projeto criado ainda — você pode vincular pastas avulsas abaixo.');

    const folderChips = m.extraFolders.length
      ? UI.chips(m.extraFolders.map((f) => UI.chip(folderBasename(f), () => {
          m.extraFolders = m.extraFolders.filter((x) => x !== f);
          renderAgentModalBody();
        })))
      : null;

    nodes.push(
      h('div.ai-sched-box', null,
        h('div.ai-m-sec-title', null,
          h('span', null, 'Contexto & Acesso (Projetos e Pastas)'),
          UI.button('Adicionar pasta', {
            size: 'sm',
            icon: ICONS.folderPlus,
            onClick: () => aiSend('pickAgentFolder', { current: m.extraFolders[0] || AI.defaultCwd || '' }),
          }),
        ),
        projPills,
        folderChips,
      ),
    );

    // 5. Poderes Avançados (UI.toggle)
    const powerRow = (title, sub, val, onChange, disabled = false) => {
      const tg = UI.toggle(!!val, onChange);
      if (disabled) tg.disabled = true;
      return h('div.ai-ag-pow-row', null,
        h('div', null, h('b', null, title), h('small', null, sub)),
        tg,
      );
    };

    nodes.push(
      h('div.ai-sched-box', null,
        h('div.ai-m-sec-title', null, h('span', null, 'Poderes & Memória Avançada')),
        powerRow(
          'Braço Direito (Líder da Equipe)',
          m.isFirst
            ? 'Seu primeiro agente sempre nasce como Braço Direito — autoridade máxima sobre a equipe.'
            : 'Designa este agente como seu parceiro principal com autoridade total sobre a equipe.',
          m.isRightHand,
          (v) => {
            m.isRightHand = v;
            if (v) {
              m.capabilities.canManageTeam = true;
              m.capabilities.canWriteTeamMemory = true;
            }
            renderAgentModalBody();
          },
          m.isFirst,
        ),
        powerRow(
          'Memória Avançada Persistente',
          'Salva fatos, preferências, decisões e lições em memória de longo prazo fora do histórico da conversa.',
          m.memoryEnabled,
          (v) => { m.memoryEnabled = v; },
        ),
        powerRow(
          'Auto-configuração em tempo real',
          'Pode trocar o próprio modelo, esforço, nome, cargo, cor e projetos quando você pedir na DM.',
          m.capabilities.canSelfConfig,
          (v) => { m.capabilities.canSelfConfig = v; },
        ),
        powerRow(
          'Auto-evolução de SOUL & Skills',
          'Pode refinar suas próprias instruções (SOUL.md) e criar Skills procedurais reutilizáveis.',
          m.capabilities.canEditSoul,
          (v) => { m.capabilities.canEditSoul = v; },
        ),
        powerRow(
          'Gerenciar Equipe (Criar / Editar agentes)',
          'Permite criar novos agentes especializados, dar nome, cérebro, SOUL e gerenciar membros.',
          m.capabilities.canManageTeam,
          (v) => { m.capabilities.canManageTeam = v; },
        ),
        powerRow(
          'Gravar na Memória Compartilhada da Equipe',
          'Permite registrar decisões globais visíveis para todos os agentes da equipe.',
          m.capabilities.canWriteTeamMemory,
          (v) => { m.capabilities.canWriteTeamMemory = v; },
        ),
      ),
    );

    // Rodapé (UI.button)
    nodes.push(
      h('div.ai-sched-modal-foot', null,
        UI.button('Cancelar', { variant: 'ghost', onClick: () => closeModal() }),
        UI.button(m.isEdit ? 'Salvar alterações' : (m.isFirst ? 'Criar Braço Direito' : 'Criar agente'), {
          variant: 'primary',
          icon: ICONS.check,
          onClick: () => submitAgentModal(),
        }),
      ),
    );

    bodyEl.replaceChildren(...nodes);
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
          h('h3', null, `${ag.name} · Cérebro & Memória`),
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
      ['memory', `Memória (${(data?.memories?.length || ag.memoryCount || 0)})`],
      ['soul', `SOUL & Skills (${ag.skills?.length || 0})`],
      ['inbox', `Briefings (${data?.inbox?.length || 0})`],
      ['powers', 'Poderes'],
    ], b.tab, (v) => { b.tab = v; renderAgentBrainBody(); });
    tabs.classList.add('ai-brain-tabs');

    if (!data) {
      bodyEl.replaceChildren(tabs, h('div.ai-set-loading', null, h('span.ai-spinner')));
      return;
    }

    const content = [];

    if (b.tab === 'memory') {
      const scopeSeg = UI.seg([
        ['personal', `Pessoal (${data.memories.length})`],
        ['team', `Equipe (${data.teamMemories.length})`],
      ], b.scope, (v) => { b.scope = v; renderAgentBrainBody(); }, { size: 'sm' });

      const searchF = UI.field({
        value: b.memQuery,
        placeholder: 'Filtrar memórias…',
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
            onClick: () => { b.addingMem = !b.addingMem; renderAgentBrainBody(); },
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
            pinned: b.newMemImp >= 5,
          });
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
                UI.button('Salvar memória', { size: 'sm', variant: 'primary', icon: ICONS.check, onClick: saveNewBrainMemory }),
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
      const soulTa = h('textarea.ai-sched-ta.ai-ag-soul-ta', { rows: 7, placeholder: 'Instruções de personalidade, postura e especialidade (SOUL.md)…' });
      soulTa.value = ag.soul || '';
      content.push(
        h('div.ai-sched-box', null,
          h('div.ai-m-sec-title', null,
            h('span', null, 'SOUL.md (Identidade & Diretrizes)'),
            UI.button('Salvar SOUL', {
              size: 'sm', variant: 'primary', icon: ICONS.check,
              onClick: () => {
                aiSend('updateAgentSoul', { agentId: ag.id, soul: soulTa.value });
                Sound.play('star');
                toast('SOUL salvo em disco');
              },
            }),
          ),
          soulTa,
        ),
      );

      const skillsBox = h('div.ai-sched-box', null,
        h('div.ai-m-sec-title', null,
          h('span', null, `Skills Procedurais (${(ag.skills || []).length})`),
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
                  toast('Skill salva em SKILLS.md');
                },
              }),
            ),
          ),
        );
      }

      if (!(ag.skills || []).length) {
        skillsBox.append(UI.empty('Nenhuma skill salva ainda. Você pode criar aqui ou pedir ao agente na DM para salvar um procedimento como skill.'));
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
          h('span.ai-m-sec-title', { style: 'margin:0' }, `Briefings recebidos de outros agentes (${notes.length})`),
          notes.length
            ? UI.button('Limpar briefings', {
                size: 'sm', variant: 'ghost',
                onClick: () => { aiSend('clearAgentInbox', { agentId: ag.id }); toast('Briefings limpos'); },
              })
            : null,
        ),
      );
      if (!notes.length) {
        content.push(UI.empty('Nenhum briefing inter-agente ainda. Outros agentes da equipe podem deixar notas de contexto aqui usando `agent_consult`.'));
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
      const capItem = (lbl, on) => h('div.ai-brain-cap-pill' + (on ? '.on' : ''), null,
        svg(on ? ICONS.check : ICONS.x), h('span', null, lbl));
      const linkedProjs = (ag.projectIds || []).map(findProject).filter(Boolean);
      content.push(
        h('div.ai-sched-box', null,
          h('div.ai-m-sec-title', null, h('span', null, 'Cérebro & Capacidades Ativas')),
          h('div.ai-brain-caps-grid', null,
            capItem('Braço Direito', !!ag.isRightHand),
            capItem('Memória Avançada', ag.memoryEnabled !== false),
            capItem('Auto-configuração', !!caps.canSelfConfig),
            capItem('Auto-evolução SOUL/Skills', !!caps.canEditSoul),
            capItem('Criar & Gerenciar Equipe', !!(ag.isRightHand || caps.canManageTeam)),
            capItem('Briefings Inter-agentes', !!caps.canConsultTeam),
            capItem('Memória da Equipe', !!(ag.isRightHand || caps.canWriteTeamMemory)),
          ),
          h('div.ai-brain-meta-list', null,
            h('div', null, h('span', null, 'Modelo atual'), h('code', null, `${ag.model || 'padrão'} (${ag.effort || 'medium'})`)),
            h('div', null, h('span', null, 'Permissão'), h('code', null, ag.permMode === 'readonly' ? 'Leitura' : 'Agente completo')),
            (ag.workspaceDir || findAgent(b.agentId)?.workspaceDir)
              ? (() => {
                  const ws = ag.workspaceDir || findAgent(b.agentId)?.workspaceDir;
                  return h('div', null,
                    h('span', null, 'Pasta de trabalho'),
                    h('button.ai-sched-link', {
                      title: ws,
                      onclick: () => send({ t: 'openExternal', url: ws }),
                    }, svg(ICONS.folder), h('span', null, 'Abrir workspace')),
                  );
                })()
              : null,
            h('div', null, h('span', null, 'Projetos (contexto)'), h('code', null, linkedProjs.length ? linkedProjs.map((p) => p.name).join(', ') : 'Nenhum vinculado')),
          ),
        ),
        h('div.ai-sched-modal-foot', null,
          UI.button('Limpar histórico da DM (mantém memória)', {
            variant: 'ghost', icon: ICONS.rotateCw,
            onClick: () => {
              aiSend('clearAgentDm', { agentId: ag.id });
              toast('Histórico da DM limpo — memória preservada!');
            },
          }),
          UI.button('Editar perfil completo', {
            variant: 'primary', icon: ICONS.sliders,
            onClick: () => openAgentModal({ agent: ag }),
          }),
        ),
      );
    }

    bodyEl.replaceChildren(tabs, ...content);
  }

  function renderBrainMemoriesInto(container) {
    container.replaceChildren();
    const b = AI.agentBrain;
    if (!b || !b.data) return;
    const raw = b.scope === 'team' ? (b.data.teamMemories || []) : (b.data.memories || []);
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
            ),
            h('p', null, m.content),
          ),
          h('div.ai-brain-mem-acts', null,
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
    const runningCount = AI.runningScheduleIds.size;
    const totalRuns = tasks.reduce((sum, t) => sum + (t.runCount || 0), 0);
    const nextUp = activeTasks
      .filter((t) => t.nextRunAt)
      .sort((a, b) => a.nextRunAt - b.nextRunAt)[0] || null;

    const head = h('div.ai-conn-head', null,
      h('div.ai-conn-head-txt', null,
        h('div.ai-conn-eyebrow', null, 'Automações'),
        h('h1', null, 'Agendados'),
        h('p', null, 'Coloque Claude Code, OpenAI Codex e Antigravity para trabalhar no piloto automático — briefings, monitoramentos, revisões e rotinas rodando em segundo plano enquanto o Solas estiver aberto.'),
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
      // Faixa de resumo ao vivo
      const stats = h('div.ai-sched-stats', null,
        h('div.ai-sched-stat', null,
          h('span.k', null, 'Ativos'),
          h('div.v', null,
            h('span.ai-sched-dot.ok'),
            h('b', null, String(activeTasks.length)),
            h('small', null, `de ${tasks.length}`),
          ),
        ),
        h('div.ai-sched-stat', null,
          h('span.k', null, runningCount > 0 ? 'Em execução' : 'Próxima execução'),
          runningCount > 0
            ? h('div.v.running', null, h('span.ai-spinner'), h('b', null, `${runningCount} rodando agora`))
            : nextUp
              ? h('div.v', null, h('b', null, fmtFutureTime(nextUp.nextRunAt)), h('small', { title: nextUp.name }, nextUp.name))
              : h('div.v', null, h('b', null, '—'), h('small', null, 'Nenhuma pendente')),
        ),
        h('div.ai-sched-stat', null,
          h('span.k', null, 'Execuções totais'),
          h('div.v', null, h('b', null, String(totalRuns)), h('small', null, totalRuns === 1 ? 'execução' : 'execuções')),
        ),
      );
      nodes.push(stats);

      // Barra de busca e filtros
      const qInput = h('input', {
        type: 'text',
        value: AI.schedQuery,
        placeholder: `Buscar agendamentos (${tasks.length})…`,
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
      ];
      const filterPills = h('div.ai-conn-cats', null,
        ...filters.map((f) =>
          h(`button.ai-conn-cat${AI.schedFilter === f.id ? '.active' : ''}`, {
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
            h('span.ai-conn-sec-lbl', null, 'Modelos rápidos'),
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

    const list = h('div.ai-sched-list');
    filtered.forEach((t) => list.append(buildScheduleCard(t)));
    container.append(list);
  }

  function buildScheduleCard(t) {
    const isRunning = AI.runningScheduleIds.has(t.id) || t.lastStatus === 'running';
    const acc = findAccount(t.accountId) || connectedAccounts()[0] || null;
    const mdl = findModelInfo(acc, t.model);
    const proj = findProject(t.projectId);
    const runsExpanded = AI.schedExpandedRuns.has(t.id);
    const runs = Array.isArray(t.runs) ? t.runs : [];
    const confirmDel = AI.schedConfirmDel === t.id;

    let statusEl;
    if (isRunning) {
      statusEl = h('span.ai-spinner', { title: 'Executando agora' });
    } else if (!t.enabled) {
      statusEl = h('span.ai-sched-dot.paused', { title: 'Pausado' });
    } else if (t.lastStatus === 'error') {
      statusEl = h('span.ai-sched-dot.err', { title: t.lastError || 'Última execução falhou' });
    } else {
      statusEl = h('span.ai-sched-dot.ok', { title: 'Ativo' });
    }

    const schedPill = h('span.ai-sched-freq', null,
      svg(t.schedule?.kind === 'once' ? ICONS.clock : ICONS.repeat),
      h('span', null, fmtScheduleSummary(t.schedule)),
    );

    const metaChips = [];
    if (acc) {
      metaChips.push(
        h('span.ai-sched-chip', { title: `${acc.label} (${providerTitle(acc.provider)})` },
          h(`span.ai-pdot.${acc.provider}`, null, svg(providerIcon(acc.provider))),
          h('span', null, mdl?.name || t.model || providerTitle(acc.provider)),
        ),
      );
    }
    if (proj) {
      metaChips.push(
        h('span.ai-sched-chip', { title: `Projeto: ${proj.name}` },
          makeProjIconEl(proj),
          h('span', null, proj.name),
        ),
      );
    } else if (t.cwd) {
      metaChips.push(
        h('span.ai-sched-chip', { title: t.cwd },
          svg(ICONS.folder),
          h('span', null, folderBasename(t.cwd)),
        ),
      );
    }
    metaChips.push(
      h('span.ai-sched-chip', { title: t.permMode === 'readonly' ? 'Modo leitura: seguro, não altera arquivos' : 'Modo agente: pode executar ferramentas e comandos' },
        svg(t.permMode === 'readonly' ? ICONS.eye : ICONS.terminal),
        h('span', null, t.permMode === 'readonly' ? 'Leitura' : 'Agente'),
      ),
    );
    if (t.sessionMode === 'reuse') {
      metaChips.push(
        h('span.ai-sched-chip.accent', { title: 'Reutiliza a mesma conversa mantendo memória entre execuções' },
          svg(ICONS.brain),
          h('span', null, 'Memória contínua'),
        ),
      );
    }

    // Linha de timing (próxima & última)
    const timingItems = [];
    if (isRunning) {
      timingItems.push(
        h('span.ai-sched-time.live', null,
          h('span', null, 'Executando agora…'),
          t.lastConvId
            ? h('button.ai-sched-link', { onclick: () => openScheduledConversation(t.lastConvId) }, h('span', null, 'Ver ao vivo'), svg(ICONS.arrowUpRight))
            : null,
        ),
      );
    } else if (t.enabled && t.nextRunAt) {
      timingItems.push(
        h('span.ai-sched-time', { title: fmtDateTimeShort(t.nextRunAt) },
          svg(ICONS.clock),
          h('span', null, `Próxima ${fmtFutureTime(t.nextRunAt)}`),
        ),
      );
    } else if (!t.enabled) {
      timingItems.push(h('span.ai-sched-time.muted', null, h('span', null, 'Pausado')));
    }

    if (t.lastRunAt) {
      const stCls = t.lastStatus === 'error' ? 'err' : t.lastStatus === 'ok' ? 'ok' : 'muted';
      const stLbl = t.lastStatus === 'error' ? 'falhou' : t.lastStatus === 'stopped' ? 'parado' : 'concluída';
      timingItems.push(
        h(`span.ai-sched-time.${stCls}`, { title: t.lastError || fmtDateTimeShort(t.lastRunAt) },
          h('span', null, `Última ${fmtRelTime(t.lastRunAt)} · ${stLbl}`),
          t.lastConvId
            ? h('button.ai-sched-link', { onclick: () => openScheduledConversation(t.lastConvId) }, h('span', null, 'Abrir resultado'), svg(ICONS.arrowUpRight))
            : null,
        ),
      );
    }

    // Ações da direita
    const runBtn = isRunning
      ? h('button.ai-sched-act.stop', {
          title: 'Parar execução atual',
          onclick: () => { aiSend('stopScheduleRun', { id: t.id }); Sound.play('click'); },
        }, svg(ICONS.stopSquare), h('span', null, 'Parar'))
      : h('button.ai-sched-act', {
          title: 'Executar agora para testar (não altera o horário recorrente)',
          onclick: () => { aiSend('runScheduleNow', { id: t.id }); },
        }, svg(ICONS.play), h('span', null, 'Executar'));

    const histBtn = h(`button.ai-sched-act${runsExpanded ? '.on' : ''}`, {
      title: 'Ver histórico de execuções',
      onclick: () => {
        if (AI.schedExpandedRuns.has(t.id)) AI.schedExpandedRuns.delete(t.id);
        else AI.schedExpandedRuns.add(t.id);
        renderSchedulesPage();
      },
    }, svg(ICONS.history), h('span', null, runs.length ? `${runs.length}` : '0'));

    const editBtn = h('button.ai-sched-ib', {
      title: 'Editar agendamento',
      onclick: () => openScheduleModal({ task: t }),
    }, svg(ICONS.pencil));

    const delEl = confirmDel
      ? h('div.ai-sched-del-confirm', null,
          h('button.ai-sched-act.danger', {
            onclick: () => {
              AI.schedConfirmDel = '';
              aiSend('deleteSchedule', { id: t.id });
              Sound.play('close');
              toast('Agendamento excluído');
            },
          }, h('span', null, 'Excluir')),
          h('button.ai-sched-ib', {
            title: 'Cancelar',
            onclick: () => { AI.schedConfirmDel = ''; renderSchedulesPage(); },
          }, svg(ICONS.x)),
        )
      : h('button.ai-sched-ib.danger', {
          title: 'Excluir agendamento',
          onclick: () => { AI.schedConfirmDel = t.id; renderSchedulesPage(); },
        }, svg(ICONS.trash));

    const toggleEl = UI.toggle(!!t.enabled, (val) => {
      aiSend('toggleSchedule', { id: t.id, enabled: val });
      Sound.play('toggle');
    });

    const card = h(`div.ai-sched-card${!t.enabled ? '.paused' : ''}${isRunning ? '.running' : ''}${t.lastStatus === 'error' ? '.has-err' : ''}`, null,
      h('div.ai-sched-card-top', null,
        h('div.ai-sched-title-wrap', null,
          statusEl,
          h('div.ai-sched-name', null, t.name),
          schedPill,
        ),
        h('div.ai-sched-acts', null, runBtn, histBtn, editBtn, delEl, toggleEl),
      ),
      h('div.ai-sched-prompt', null, t.prompt),
      t.lastStatus === 'error' && t.lastError
        ? h('div.ai-sched-err-note', null, svg(ICONS.triangleAlert), h('span', null, t.lastError))
        : null,
      h('div.ai-sched-foot', null,
        h('div.ai-sched-chips', null, ...metaChips),
        h('div.ai-sched-times', null, ...timingItems),
      ),
    );

    // Histórico expansível inline
    if (runsExpanded) {
      const histWrap = h('div.ai-sched-hist', null,
        h('div.ai-sched-hist-hd', null,
          h('span', null, `Histórico recente (${runs.length})`),
          runs.length
            ? h('button.ai-sched-link', {
                onclick: () => { aiSend('clearScheduleRuns', { id: t.id }); toast('Histórico limpo'); },
              }, h('span', null, 'Limpar histórico'))
            : null,
        ),
      );
      if (!runs.length) {
        histWrap.append(h('div.ai-sched-hist-empty', null, 'Nenhuma execução registrada ainda. Clique em "Executar" para testar agora.'));
      } else {
        const listEl = h('div.ai-sched-hist-list');
        runs.forEach((r) => {
          const ico = r.status === 'ok' ? ICONS.check : r.status === 'error' ? ICONS.triangleAlert : ICONS.square;
          const cls = r.status === 'ok' ? 'ok' : r.status === 'error' ? 'err' : 'muted';
          listEl.append(
            h('div.ai-sched-run-row', null,
              h(`span.ai-sched-run-ico.${cls}`, null, svg(ico)),
              h('div.ai-sched-run-body', null,
                h('div.ai-sched-run-top', null,
                  h('span.ai-sched-run-when', null, fmtDateTimeShort(r.startedAt)),
                  h('span.ai-sched-run-tag', null, r.trigger === 'manual' ? 'Manual' : 'Agendado'),
                  h('span.ai-sched-run-dur', null, fmtDurationMs(r.durationMs)),
                  r.model ? h('span.ai-sched-run-mdl', null, r.model) : null,
                ),
                h('div.ai-sched-run-sum', null, r.error || r.summary || (r.status === 'stopped' ? 'Interrompida pelo usuário' : 'Concluída sem texto')),
              ),
              r.convId
                ? h('button.ai-sched-link', {
                    title: 'Abrir conversa desta execução',
                    onclick: () => openScheduledConversation(r.convId),
                  }, h('span', null, 'Abrir'), svg(ICONS.arrowUpRight))
                : null,
            ),
          );
        });
        histWrap.append(listEl);
      }
      card.append(histWrap);
    }

    return card;
  }

  /* ───────────────────────────── Modal Criar / Editar Agendamento ───────────────────────────── */

  function openScheduleModal(opts = null) {
    closePopover(); closeCtx();
    closeModal();

    const existing = opts?.task || null;
    const tpl = opts?.template || null;
    const conn = connectedAccounts();
    const defAcc = findAccount(existing?.accountId || AI.selectedAccountId) || conn[0] || null;
    const defModel = existing?.model || AI.selectedModel || defAcc?.models?.[0]?.id || '';
    const defEff = existing?.effort || AI.draftEffort || 'medium';

    const baseSched = existing?.schedule || tpl?.schedule || {
      kind: 'daily',
      intervalValue: 30,
      intervalUnit: 'minutes',
      timeHhmm: '09:00',
      daysOfWeek: [1, 2, 3, 4, 5],
      dayOfMonth: 1,
      onceAt: Math.floor(Date.now() / 1000) + 3600,
      cronExpr: '0 9 * * 1-5',
    };

    AI.schedModal = {
      id: existing?.id || '',
      isEdit: !!existing,
      name: existing?.name || tpl?.name || '',
      prompt: existing?.prompt || tpl?.prompt || '',
      enabled: existing ? !!existing.enabled : true,
      schedule: {
        kind: baseSched.kind || 'daily',
        intervalValue: baseSched.intervalValue || 30,
        intervalUnit: baseSched.intervalUnit || 'minutes',
        timeHhmm: baseSched.timeHhmm || '09:00',
        daysOfWeek: Array.isArray(baseSched.daysOfWeek) ? [...baseSched.daysOfWeek] : [1, 2, 3, 4, 5],
        dayOfMonth: baseSched.dayOfMonth || 1,
        onceAt: baseSched.onceAt || (Math.floor(Date.now() / 1000) + 3600),
        cronExpr: baseSched.cronExpr || '0 9 * * 1-5',
      },
      accountId: defAcc?.id || '',
      model: defModel,
      effort: defEff,
      projectId: existing?.projectId || AI.activeProjectId || '',
      cwd: existing?.cwd || AI.draftCwd || AI.defaultCwd || '',
      permMode: existing?.permMode || tpl?.permMode || 'agent',
      sessionMode: existing?.sessionMode || tpl?.sessionMode || 'new',
      notifyOnDone: existing ? existing.notifyOnDone !== false : true,
    };

    const bodyEl = h('div.ai-modal-body.ai-sched-modal-body');
    const modal = h('div.ai-modal.ai-sched-modal', { onclick: (e) => e.stopPropagation() },
      h('div.ai-modal-hd', null,
        h('div', null,
          h('h3', null, existing ? 'Editar agendamento' : 'Novo agendamento'),
          h('p', null, 'Defina o prompt, a frequência e o agente que vai executar em segundo plano'),
        ),
        UI.iconButton(ICONS.x, { label: 'Fechar', size: 'sm', onClick: () => closeModal() }),
      ),
      bodyEl,
    );
    const bg = h('div.ai-modal-bg', { onclick: () => closeModal() }, modal);
    bg._kind = 'schedule';
    bg._body = bodyEl;
    AI.modalEl = bg;
    document.body.append(bg);
    renderScheduleModalBody();
    setTimeout(() => bodyEl.querySelector('.ai-sched-name-field input')?.focus(), 40);
  }

  function submitScheduleModal(runNow = false) {
    const m = AI.schedModal;
    if (!m) return;
    if (!m.name.trim()) { toast('Dê um nome para o agendamento'); return; }
    if (!m.prompt.trim()) { toast('Escreva o prompt que o agente deve executar'); return; }
    if (m.schedule.kind === 'weekly' && (!m.schedule.daysOfWeek || !m.schedule.daysOfWeek.length)) {
      toast('Selecione pelo menos um dia da semana');
      return;
    }
    if (m.schedule.kind === 'cron' && m.schedule.cronExpr.trim().split(/\s+/).length !== 5) {
      toast('A expressão cron precisa ter 5 campos (ex.: 0 9 * * 1-5)');
      return;
    }
    const payload = {
      id: m.id,
      name: m.name.trim(),
      prompt: m.prompt.trim(),
      enabled: m.enabled,
      schedule: m.schedule,
      accountId: m.accountId,
      model: m.model,
      effort: m.effort,
      projectId: m.projectId,
      cwd: m.projectId ? '' : m.cwd,
      permMode: m.permMode,
      sessionMode: m.sessionMode,
      notifyOnDone: m.notifyOnDone,
      runNow,
    };
    aiSend(m.isEdit ? 'updateSchedule' : 'createSchedule', payload);
  }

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

  function renderScheduleModalBody() {
    if (!AI.modalEl || AI.modalEl._kind !== 'schedule' || !AI.schedModal) return;
    if (typeof UI !== 'undefined' && UI.closeDropdown) UI.closeDropdown(true);
    const bodyEl = AI.modalEl._body;
    const m = AI.schedModal;
    const sp = m.schedule;

    // 1. Nome (UI.field) + Prompt
    const nameField = UI.field({
      value: m.name,
      placeholder: 'Ex.: Resumo matinal de e-mails, Revisão diária de código…',
      onInput: (v) => { m.name = v; },
    });
    nameField.classList.add('ai-sched-name-field');

    const promptTa = h('textarea.ai-sched-ta', {
      rows: 4,
      placeholder: 'Descreva exatamente o que o agente deve fazer, onde olhar e qual formato de resposta entregar…',
      oninput: (e) => { m.prompt = e.target.value; },
    });
    promptTa.value = m.prompt;

    // 2. Builder visual de frequência (100% Design Kit)
    const kindSeg = UI.seg([
      ['interval', 'Intervalo'],
      ['daily', 'Diário'],
      ['weekly', 'Semanal'],
      ['monthly', 'Mensal'],
      ['once', 'Única'],
      ['cron', 'Cron'],
    ], sp.kind, (v) => { sp.kind = v; renderScheduleModalBody(); });
    kindSeg.classList.add('ai-sched-kit-seg');

    const previewEl = h('div.ai-sched-preview');
    const updatePreview = () => {
      const nextTs = clientPreviewNextRun(sp);
      const summary = fmtScheduleSummary(sp);
      let nextTxt = '';
      if (sp.kind === 'cron') {
        const ok = sp.cronExpr.trim().split(/\s+/).length === 5;
        nextTxt = ok ? 'Calculado automaticamente no fuso local' : 'Informe 5 campos: min hora dia mês sem';
      } else if (nextTs) {
        nextTxt = `Próxima execução: ${fmtFutureTime(nextTs)} (${fmtDateTimeShort(nextTs)})`;
      } else {
        nextTxt = 'Selecione um horário futuro válido';
      }
      previewEl.replaceChildren(
        svg(ICONS.clock),
        h('b', null, summary),
        h('span.sep', null, '·'),
        h('span', null, nextTxt),
      );
    };

    const freqBody = h('div.ai-sched-freq-body');
    if (sp.kind === 'interval') {
      const presets = [
        { v: 5, u: 'minutes', l: '5 min' },
        { v: 15, u: 'minutes', l: '15 min' },
        { v: 30, u: 'minutes', l: '30 min' },
        { v: 1, u: 'hours', l: '1 hora' },
        { v: 6, u: 'hours', l: '6 horas' },
        { v: 12, u: 'hours', l: '12 horas' },
      ];
      const stepper = makeKitStepper(sp.intervalValue || 30, {
        min: 1, max: 999,
        onChange: (val) => { sp.intervalValue = val; updatePreview(); },
      });
      const unitSel = UI.select([
        ['minutes', 'Minutos'],
        ['hours', 'Horas'],
        ['days', 'Dias'],
      ], sp.intervalUnit || 'minutes', (v) => { sp.intervalUnit = v; updatePreview(); }, { width: 126, label: 'Unidade' });
      freqBody.append(
        h('div.ai-sched-row-inline', null,
          h('span.ai-sched-lbl', null, 'Repetir a cada'),
          stepper, unitSel,
        ),
        h('div.ai-sched-presets', null,
          ...presets.map((p) =>
            h(`button.ai-sched-preset${sp.intervalValue === p.v && sp.intervalUnit === p.u ? '.on' : ''}`, {
              type: 'button',
              onclick: () => { Sound.play('click'); sp.intervalValue = p.v; sp.intervalUnit = p.u; renderScheduleModalBody(); },
            }, p.l),
          ),
        ),
      );
    } else if (sp.kind === 'daily') {
      const timePicker = makeKitTimePicker(sp.timeHhmm || '09:00', (v) => { sp.timeHhmm = v; updatePreview(); });
      const times = ['08:00', '09:00', '12:00', '18:00', '21:00'];
      freqBody.append(
        h('div.ai-sched-row-inline', null,
          h('span.ai-sched-lbl', null, 'Horário local'),
          timePicker,
        ),
        h('div.ai-sched-presets', null,
          ...times.map((tm) =>
            h(`button.ai-sched-preset${sp.timeHhmm === tm ? '.on' : ''}`, {
              type: 'button',
              onclick: () => { Sound.play('click'); sp.timeHhmm = tm; renderScheduleModalBody(); },
            }, tm),
          ),
        ),
      );
    } else if (sp.kind === 'weekly') {
      const timePicker = makeKitTimePicker(sp.timeHhmm || '09:00', (v) => { sp.timeHhmm = v; updatePreview(); });
      const dayBtns = h('div.ai-sched-days', null,
        ...SCHED_DAYS.map((d) => {
          const on = sp.daysOfWeek.includes(d.id);
          return h(`button.ai-sched-day${on ? '.on' : ''}`, {
            type: 'button', title: d.full,
            onclick: () => {
              Sound.play('tick');
              if (sp.daysOfWeek.includes(d.id)) sp.daysOfWeek = sp.daysOfWeek.filter((x) => x !== d.id);
              else sp.daysOfWeek = [...sp.daysOfWeek, d.id].sort((a, b) => a - b);
              renderScheduleModalBody();
            },
          }, d.short);
        }),
      );
      freqBody.append(
        dayBtns,
        h('div.ai-sched-row-inline', null,
          h('span.ai-sched-lbl', null, 'Horário'),
          timePicker,
          h('div.ai-sched-presets', { style: 'margin-left:auto' },
            h('button.ai-sched-preset', { type: 'button', onclick: () => { Sound.play('click'); sp.daysOfWeek = [1, 2, 3, 4, 5]; renderScheduleModalBody(); } }, 'Dias úteis'),
            h('button.ai-sched-preset', { type: 'button', onclick: () => { Sound.play('click'); sp.daysOfWeek = [0, 6]; renderScheduleModalBody(); } }, 'Fim de semana'),
            h('button.ai-sched-preset', { type: 'button', onclick: () => { Sound.play('click'); sp.daysOfWeek = [0, 1, 2, 3, 4, 5, 6]; renderScheduleModalBody(); } }, 'Todos'),
          ),
        ),
      );
    } else if (sp.kind === 'monthly') {
      const dayStep = makeKitStepper(sp.dayOfMonth || 1, {
        min: 1, max: 31,
        onChange: (val) => { sp.dayOfMonth = val; updatePreview(); },
      });
      const timePicker = makeKitTimePicker(sp.timeHhmm || '09:00', (v) => { sp.timeHhmm = v; updatePreview(); });
      freqBody.append(
        h('div.ai-sched-row-inline', null,
          h('span.ai-sched-lbl', null, 'Todo dia'),
          dayStep,
          h('span.ai-sched-lbl', null, 'do mês às'),
          timePicker,
        ),
      );
    } else if (sp.kind === 'once') {
      const curDate = new Date((sp.onceAt || (Math.floor(Date.now() / 1000) + 3600)) * 1000);
      const pad = (n) => String(n).padStart(2, '0');
      const dayKey = (d) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
      const curDayKey = dayKey(curDate);
      const curTimeStr = `${pad(curDate.getHours())}:${pad(curDate.getMinutes())}`;

      const dayOpts = [];
      const today = new Date();
      for (let i = 0; i < 30; i++) {
        const d = new Date(today.getFullYear(), today.getMonth(), today.getDate() + i);
        const k = dayKey(d);
        const dd = d.toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit' });
        const wd = d.toLocaleDateString('pt-BR', { weekday: 'short' }).replace('.', '');
        const lbl = i === 0 ? `Hoje (${dd})` : i === 1 ? `Amanhã (${dd})` : `${wd}, ${dd}`;
        dayOpts.push([k, lbl]);
      }
      if (!dayOpts.some((x) => x[0] === curDayKey)) {
        const dd = curDate.toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit', year: 'numeric' });
        dayOpts.unshift([curDayKey, dd]);
      }

      let selDay = curDayKey;
      let selTime = curTimeStr;
      const commitOnce = () => {
        const [y, mo, da] = selDay.split('-').map(Number);
        const [hh, mm] = selTime.split(':').map(Number);
        sp.onceAt = Math.floor(new Date(y, mo - 1, da, hh, mm, 0, 0).getTime() / 1000);
        updatePreview();
      };

      const daySel = UI.select(dayOpts, selDay, (v) => { selDay = v; commitOnce(); }, { width: 170, label: 'Data' });
      const timePicker = makeKitTimePicker(selTime, (v) => { selTime = v; commitOnce(); });

      const setOffset = (secs) => {
        Sound.play('click');
        sp.onceAt = Math.floor(Date.now() / 1000) + secs;
        renderScheduleModalBody();
      };
      const setTomorrow9 = () => {
        Sound.play('click');
        const d = new Date(); d.setDate(d.getDate() + 1); d.setHours(9, 0, 0, 0);
        sp.onceAt = Math.floor(d.getTime() / 1000);
        renderScheduleModalBody();
      };
      freqBody.append(
        h('div.ai-sched-row-inline', null,
          h('span.ai-sched-lbl', null, 'Quando'),
          daySel,
          h('span.ai-sched-lbl', null, 'às'),
          timePicker,
        ),
        h('div.ai-sched-presets', null,
          h('button.ai-sched-preset', { type: 'button', onclick: () => setOffset(900) }, 'Em 15 min'),
          h('button.ai-sched-preset', { type: 'button', onclick: () => setOffset(3600) }, 'Em 1 hora'),
          h('button.ai-sched-preset', { type: 'button', onclick: () => setOffset(10800) }, 'Em 3 horas'),
          h('button.ai-sched-preset', { type: 'button', onclick: setTomorrow9 }, 'Amanhã 09:00'),
        ),
      );
    } else if (sp.kind === 'cron') {
      const cronField = UI.field({
        value: sp.cronExpr || '0 9 * * 1-5',
        placeholder: 'min hora dia mês sem (ex.: 0 9 * * 1-5)',
        icon: ICONS.terminal,
        onInput: (v) => { sp.cronExpr = v; updatePreview(); },
      });
      cronField.classList.add('ai-sched-cron-field');
      const cronPresets = [
        { e: '*/15 * * * *', l: '15 min' },
        { e: '0 * * * *', l: 'A cada hora' },
        { e: '0 9 * * 1-5', l: 'Seg–Sex 09h' },
        { e: '0 8,18 * * *', l: '08h e 18h' },
        { e: '0 10 * * 1', l: 'Segunda 10h' },
      ];
      freqBody.append(
        cronField,
        h('div.ai-sched-presets', null,
          ...cronPresets.map((cp) =>
            h(`button.ai-sched-preset${sp.cronExpr.trim() === cp.e ? '.on' : ''}`, {
              type: 'button', title: cp.e,
              onclick: () => { Sound.play('click'); sp.cronExpr = cp.e; renderScheduleModalBody(); },
            }, cp.l),
          ),
        ),
      );
    }
    updatePreview();

    // 3. Agente, Modelo, Esforço, Pasta/Projeto, Permissão, Memória (100% UI.select + UI.seg!)
    const conn = connectedAccounts();
    const selAcc = findAccount(m.accountId) || conn[0] || null;
    if (selAcc && m.accountId !== selAcc.id) m.accountId = selAcc.id;
    const accModels = selAcc?.models || [];
    if (selAcc && accModels.length && !accModels.some((x) => x.id === m.model)) {
      m.model = accModels[0].id;
    }
    const selMdl = findModelInfo(selAcc, m.model);
    const effInfo = resolveEffortForModel(selMdl, m.effort);
    if (effInfo.current && m.effort !== effInfo.current.id) m.effort = effInfo.current.id;

    const accOpts = conn.length
      ? conn.map((a) => [a.id, a.label, { icon: providerIcon(a.provider), hint: providerTitle(a.provider) }])
      : [['', 'Nenhuma conta conectada']];
    const accSelect = UI.select(accOpts, m.accountId || '', (v) => {
      if (!v) return;
      m.accountId = v;
      const nextAcc = findAccount(v);
      m.model = nextAcc?.models?.[0]?.id || '';
      renderScheduleModalBody();
    }, { label: 'Assinatura', placeholder: 'Selecionar assinatura…' });
    accSelect.classList.add('ai-sched-kit-sel');
    if (!conn.length) accSelect.disabled = true;

    const mdlOpts = accModels.length
      ? accModels.map((md) => [md.id, md.name, md.badge ? { hint: md.badge } : {}])
      : [['', 'Modelo padrão']];
    const mdlSelect = UI.select(mdlOpts, m.model || '', (v) => {
      m.model = v;
      renderScheduleModalBody();
    }, { label: 'Modelo', placeholder: 'Selecionar modelo…' });
    mdlSelect.classList.add('ai-sched-kit-sel');
    if (!accModels.length) mdlSelect.disabled = true;

    const effSelect = effInfo.levels.length
      ? (() => {
          const s = UI.select(
            effInfo.levels.map((lv) => [lv.id, lv.label || effortLabelFor(lv.id), lv.description ? { hint: lv.description } : {}]),
            m.effort,
            (v) => { m.effort = v; },
            { label: 'Esforço' },
          );
          s.classList.add('ai-sched-kit-sel');
          return s;
        })()
      : null;

    const projOpts = [
      ['', 'Pasta personalizada', { icon: ICONS.folder }],
      ...(AI.projects || []).map((p) => [p.id, p.name, { icon: ICONS[p.icon] || ICONS.folder, hint: 'Projeto' }]),
    ];
    const projSelect = UI.select(projOpts, m.projectId || '', (v) => {
      m.projectId = v;
      renderScheduleModalBody();
    }, { label: 'Contexto / Pasta' });
    projSelect.classList.add('ai-sched-kit-sel');

    const folderRow = !m.projectId
      ? h('div.ai-sched-folder-pick', null,
          h('span.path', { title: m.cwd || AI.defaultCwd }, m.cwd ? folderBasename(m.cwd) : 'Pasta pessoal'),
          UI.button('Escolher', {
            size: 'sm',
            icon: ICONS.folder,
            onClick: () => aiSend('pickScheduleFolder', { current: m.cwd || AI.defaultCwd || '' }),
          }),
        )
      : null;

    const permSeg = UI.seg([
      ['agent', 'Agente'],
      ['readonly', 'Leitura'],
    ], m.permMode, (v) => { m.permMode = v; }, { size: 'sm' });
    permSeg.classList.add('ai-sched-kit-seg-2');

    const memSeg = UI.seg([
      ['new', 'Nova conversa'],
      ['reuse', 'Memória contínua'],
    ], m.sessionMode, (v) => { m.sessionMode = v; }, { size: 'sm' });
    memSeg.classList.add('ai-sched-kit-seg-2');

    const notifyRow = h('div.ai-sched-toggle-row', null,
      h('div', null,
        h('b', null, 'Notificar ao concluir'),
        h('small', null, 'Mostra aviso discreto e toca som suave quando a tarefa terminar.'),
      ),
      UI.toggle(!!m.notifyOnDone, (v) => { m.notifyOnDone = v; }),
    );

    const footer = h('div.ai-sched-modal-foot', null,
      UI.button('Cancelar', { variant: 'ghost', onClick: () => closeModal() }),
      h('div.ai-sched-modal-foot-r', null,
        UI.button('Salvar e testar', {
          icon: ICONS.play,
          title: 'Salva o agendamento e dispara uma execução de teste imediatamente',
          onClick: () => submitScheduleModal(true),
        }),
        UI.button(m.isEdit ? 'Salvar alterações' : 'Criar agendamento', {
          variant: 'primary',
          icon: ICONS.check,
          onClick: () => submitScheduleModal(false),
        }),
      ),
    );

    bodyEl.replaceChildren(
      h('div.ai-sched-field', null, h('label', null, 'Nome da tarefa'), nameField),
      h('div.ai-sched-field', null, h('label', null, 'Instruções (Prompt)'), promptTa),
      h('div.ai-sched-box', null,
        h('div.ai-m-sec-title', null, h('span', null, 'Frequência e horário')),
        kindSeg,
        freqBody,
        previewEl,
      ),
      h('div.ai-sched-grid2', null,
        h('div.ai-sched-field', null, h('label', null, 'Assinatura'), accSelect),
        h('div.ai-sched-field', null, h('label', null, 'Modelo'), mdlSelect),
        effSelect ? h('div.ai-sched-field', null, h('label', null, 'Esforço'), effSelect) : null,
        h('div.ai-sched-field', null, h('label', null, 'Contexto / Pasta'), projSelect, folderRow),
        h('div.ai-sched-field', null, h('label', null, 'Permissão'), permSeg),
        h('div.ai-sched-field', null, h('label', null, 'Sessão'), memSeg),
      ),
      notifyRow,
      footer,
    );
  }

  function renderSettingsPage() {
    const inner = refs.setPage?.firstChild;
    if (!inner) return;
    const ins = AI.instr;
    if (!ins) { inner.replaceChildren(h('div.ai-set-loading', null, h('span.ai-spinner'))); return; }
    let enabled = ins.enabled;
    const ta = h('textarea.ai-set-ta', { spellcheck: 'false', rows: 22 });
    ta.value = ins.text || '';
    const state = h('span.ai-set-state', null, ins.isDefault ? 'Padrão do Solas' : 'Personalizado');
    const dirty = () => { state.textContent = ta.value.trim() === (ins.text || '').trim() ? (ins.isDefault ? 'Padrão do Solas' : 'Personalizado') : 'Alterações não salvas'; };
    ta.addEventListener('input', dirty);
    const saveNow = () => { aiSend('setInstructions', { enabled, text: ta.value }); toast('Instruções salvas · valem a partir da próxima mensagem'); };
    ta.addEventListener('keydown', (e) => { if (e.key === 's' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); saveNow(); } });

    let ueEnabled = !!ins.ultraEfficient;
    const ueTa = h('textarea.ai-set-ta.ai-set-ta-sm', { spellcheck: 'false', rows: 9 });
    ueTa.value = ins.ultraEfficientText || '';
    const ueState = h('span.ai-set-state', null, ins.ultraEfficientIsDefault ? 'Padrão do Solas' : 'Personalizado');
    const ueDirty = () => {
      ueState.textContent = ueTa.value.trim() === (ins.ultraEfficientText || '').trim()
        ? (ins.ultraEfficientIsDefault ? 'Padrão do Solas' : 'Personalizado')
        : 'Alterações não salvas';
    };
    ueTa.addEventListener('input', ueDirty);
    const saveUeNow = () => {
      aiSend('setInstructions', { ultraEfficient: ueEnabled, ultraEfficientText: ueTa.value });
      toast('Instruções do Modo Ultra Eficiente salvas');
    };
    ueTa.addEventListener('keydown', (e) => { if (e.key === 's' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); saveUeNow(); } });

    inner.replaceChildren(
      h('div.ai-conn-head', null,
        h('div.ai-conn-head-txt', null,
          h('div.ai-conn-eyebrow', null, 'Configurações'),
          h('h1', null, 'Instruções dos agentes'),
          h('p', null, 'O texto que o Solas entrega ao Claude Code, ao Codex e ao Antigravity em toda mensagem: onde eles estão, quais apps estão conectados e como usar. Vale para todas as conversas, inclusive as já abertas.'))),
      h('div.ai-set-card', null,
        h('div.ai-set-row', null,
          h('div', null, h('b', null, 'Injetar as instruções do Solas'),
            h('small', null, 'Desligado, os agentes não recebem nada e não sabem que os conectores existem (só pela descrição das ferramentas).')),
          UI.toggle(enabled, (v) => { enabled = v; aiSend('setInstructions', { enabled: v, text: ta.value }); })),
      ),
      h('div.ai-set-card', null,
        h('div.ai-set-row', null,
          h('div', null, h('b', null, 'Modo Ultra Eficiente'),
            h('small', null, 'Quando ligado (também alternável direto na barra de digitação), reforça em toda mensagem e em todos os agentes um protocolo obrigatório de eficiência máxima.')),
          UI.toggle(ueEnabled, (v) => {
            ueEnabled = v;
            AI.ultraEfficient = v;
            aiSend('setInstructions', { ultraEfficient: v, ultraEfficientText: ueTa.value });
            renderComposerBar();
          })),
        h('div.ai-set-row', null,
          h('div', null, h('small', null, 'Instruções injetadas enquanto o Modo Ultra Eficiente estiver ativo:')),
          ueState),
        ueTa,
        h('div.ai-conn-acts', null,
          UI.button('Salvar', { variant: 'primary', icon: ICONS.check, onClick: saveUeNow }),
          UI.button('Restaurar padrão', {
            variant: 'ghost',
            icon: ICONS.rotateCw,
            disabled: ins.ultraEfficientIsDefault && ueTa.value.trim() === (ins.ultraEfficientDefault || '').trim(),
            onClick: () => { aiSend('setInstructions', { ultraEfficient: ueEnabled, resetUltraEfficient: true }); toast('Padrão do Modo Ultra Eficiente restaurado'); },
          })),
      ),
      h('div.ai-set-card', null,
        h('div.ai-set-row', null,
          h('div', null, h('b', null, 'Sua localização'),
            h('small', null, 'Cidade ou endereço. Os agentes usam em entregas, corridas, clima e lugares (iFood, mapas…).')),
          (() => {
            const f = UI.field({ value: ins.location || '', placeholder: 'Ex.: São Sebastião do Paraíso - MG', width: 300 });
            const commit = () => { const v = f.input.value.trim(); if (v === (ins.location || '')) return; ins.location = v; aiSend('setInstructions', { location: v }); toast('Localização salva'); };
            f.input.addEventListener('blur', commit);
            f.input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); commit(); } });
            return f;
          })())),
      h('div.ai-set-card', null,
        h('div.ai-set-row', null,
          h('div', null, h('b', null, 'Texto das instruções'),
            h('small', null, 'Variáveis trocadas a cada mensagem: {apps} apps conectados · {date} data · {cwd} pasta do projeto · {location} sua localização · {agent} Claude Code, Codex ou Antigravity')),
          state),
        ta,
        h('div.ai-conn-acts', null,
          h('button.ai-conn-btn.primary', { onclick: saveNow }, svg(ICONS.check), h('span', null, 'Salvar')),
          h('button.ai-conn-btn.ghost', {
            disabled: ins.isDefault && ta.value.trim() === (ins.default || '').trim(),
            onclick: () => { aiSend('setInstructions', { enabled, reset: true }); toast('Instruções do Solas restauradas'); },
          }, svg(ICONS.rotateCw), h('span', null, 'Restaurar padrão'))),
      ),
      h('div.ai-set-card', null,
        h('div.ai-set-row', null, h('div', null, h('b', null, 'O que entra em {apps} agora'),
          h('small', null, 'Só os conectores ligados e ativos em Conexões.'))),
        h('pre.ai-set-pre', null, ins.apps || '(nenhum app conectado)')),
    );
  }

  function renderConnectionsPage() {
    if (!refs.connTopSlot) return;
    renderConnectionsNav();
    if (refs.connSearchInput) {
      refs.connSearchInput.placeholder = `Buscar conexão (${AI.connections.length} disponíveis)…`;
    }
    renderConnectionsTop();
    renderConnectionsCatalog();
    renderConnectionsDetected();
    renderConnectionsCustom();
  }

  function renderConnectionsTop() {
    if (!refs.connTopSlot) return;
    refs.connTopSlot.replaceChildren();

    const connectedOfficial = AI.connections.filter((c) => c.connected && !c.custom);
    const customList = AI.connections.filter((c) => c.custom);
    const activeOfficialN = connectedOfficial.filter((c) => c.enabled && c.status === 'ok').length;
    const activeCustomN = customList.filter((c) => c.enabled && c.status === 'ok').length;

    const buildConnectedCard = (c) => {
      const st = connStatusInfo(c);
      const busy = AI.connBusy === c.kind;
      const subTxt = c.account || c.serverName || c.description;

      const gearBtn = h('button.ai-conn-gear', {
        title: 'Detalhes e ferramentas',
        onclick: (e) => { e.stopPropagation(); openConnSheet(c.kind); },
      }, svg(ICONS.settings));

      const sw = UI.toggle(c.enabled, (v) => {
        c.enabled = v;
        aiSend('toggleConnector', { kind: c.kind, enabled: v });
        renderConnectionsTop();
        renderConnectionsNav();
        renderTopBar();
      }, { label: `Ativar ${c.name} nas conversas` });
      sw.title = c.enabled ? 'Ativo nas conversas (clique para pausar)' : 'Pausado (clique para ativar)';
      sw.addEventListener('click', (e) => e.stopPropagation());

      const footRight = c.status === 'reconnect'
        ? h('button.ai-conn-btn', {
            disabled: busy,
            onclick: (e) => {
              e.stopPropagation();
              if (c.auth === 'oauth') startConnectorConnect(c, { mode: 'oauth' });
              else openConnSheet(c.kind);
            },
          }, svg(ICONS.rotateCw), h('span', null, busy ? 'Aguardando…' : 'Reconectar'))
        : sw;

      const pills = [];
      if (c.custom) {
        pills.push(h('span.ai-conn-pill', null, (c.transport || 'mcp').toUpperCase()));
        if (c.createdBy) {
          pills.push(h('span.ai-conn-pill.open', { title: `Criado pelo agente ${c.createdBy}` }, `por ${c.createdBy}`));
        }
      }

      return h(`div.ai-conn-card${!c.enabled ? '.paused' : ''}`, {
        style: 'cursor:pointer',
        onclick: () => openConnSheet(c.kind),
      },
        h('div.ai-conn-top', null,
          connLogoEl(c),
          h('div.ai-conn-meta', null,
            h('div.ai-conn-name-row', null, h('span.ai-conn-name', null, c.name), ...pills),
            h('div.ai-conn-sub', { title: subTxt }, subTxt),
          ),
          gearBtn,
        ),
        h('div.ai-conn-foot', null,
          h(`div.ai-conn-status${st.cls ? '.' + st.cls : ''}`, null,
            h(`span.ai-conn-dot${st.dot ? '.' + st.dot : ''}`),
            h('span', null, st.text),
          ),
          footRight,
        ),
        (c.status === 'error' && c.lastError)
          ? h('div.ai-conn-err', null, c.lastError)
          : (AI.connErrorKind === c.kind && AI.connError && !AI.connSheetKind
              ? h('div.ai-conn-err', null, AI.connError)
              : null),
      );
    };

    const head = h('div.ai-conn-head', null,
      h('div.ai-conn-head-txt', null,
        h('div.ai-conn-eyebrow', null, 'Conexões'),
        h('h1', null, 'Conexões & MCP'),
        h('p', null, 'Conecte seus apps e servidores MCP — Claude Code, Codex, Antigravity e sua Equipe de agentes passam a usar automaticamente em qualquer conversa.'),
      ),
      h('div.ai-conn-head-acts', null,
        UI.button('Servidor MCP', {
          icon: ICONS.plus,
          onClick: () => refs.connCustomEl?.scrollIntoView({ behavior: 'smooth', block: 'center' }),
        }),
      ),
    );
    refs.connTopSlot.append(head);

    // Banner live quando aguardando login OAuth na aba
    if (AI.connAuthLive) {
      const lv = AI.connAuthLive;
      refs.connTopSlot.append(
        h('div.ai-conn-live', null,
          h('span.ai-spinner'),
          h('div.ai-conn-live-txt', null,
            `Aguardando autorização do ${lv.name || lv.kind}…`,
            h('span.ai-conn-live-sub', null, 'Conclua o login na aba aberta no Solas e volte aqui.'),
          ),
          lv.url
            ? h('button.ai-conn-btn.primary', {
                onclick: () => { if (typeof newTab === 'function') newTab(lv.url); },
              }, svg(ICONS.externalLink), h('span', null, 'Abrir aba'))
            : null,
          lv.url
            ? h('button.ai-conn-btn', {
                onclick: () => { navigator.clipboard?.writeText(lv.url); toast('Link copiado'); },
              }, svg(ICONS.copy), h('span', null, 'Copiar'))
            : null,
          h('button.ai-conn-btn.ghost', { onclick: () => cancelConnectorAuth() }, 'Cancelar'),
        ),
      );
    }

    // Seção 1: CONECTADOS · N (apps do catálogo)
    if (connectedOfficial.length) {
      const grid = h('div.ai-conn-grid');
      for (const c of connectedOfficial) grid.append(buildConnectedCard(c));
      refs.connTopSlot.append(
        h('section.ai-conn-sec', null,
          h('div.ai-conn-sec-hd', null,
            h('span.ai-conn-sec-lbl', null,
              `CONECTADOS · ${connectedOfficial.length}${activeOfficialN < connectedOfficial.length ? ` (${activeOfficialN} ativo${activeOfficialN === 1 ? '' : 's'})` : ''}`,
            ),
          ),
          grid,
        ),
      );
    }

    // Seção 2: CONECTORES CUSTOMIZADOS · N (criados por você ou pelo Braço Direito / agentes)
    if (customList.length) {
      const cgrid = h('div.ai-conn-grid');
      for (const c of customList) cgrid.append(buildConnectedCard(c));
      refs.connTopSlot.append(
        h('section.ai-conn-sec', null,
          h('div.ai-conn-sec-hd', null,
            h('span.ai-conn-sec-lbl', null,
              `CONECTORES CUSTOMIZADOS · ${customList.length}${activeCustomN < customList.length ? ` (${activeCustomN} ativo${activeCustomN === 1 ? '' : 's'})` : ''}`,
            ),
            h('span.ai-conn-sec-hint', null, 'Disponíveis para Claude Code, Codex, Antigravity e Equipe'),
          ),
          cgrid,
        ),
      );
    }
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
    const isOpen = c.auth === 'none' && c.transport === 'http';
    const isStdio = c.transport === 'stdio';
    const needsForm = c.auth === 'token' || c.auth === 'otp' || c.auth === 'browser' || (c.envFields && c.envFields.length > 0) || !!c.argPrompt;

    let badge = null;
    if (isOpen) badge = h('span.ai-conn-pill.open', null, '1 clique');
    else if (isStdio) badge = h('span.ai-conn-pill', null, 'Local');
    else if (c.auth === 'token') badge = h('span.ai-conn-pill', null, 'API Key');

    const acts = h('div.ai-conn-acts');
    if (!expanded) {
      const primaryBtn = h('button.ai-conn-btn', {
        disabled: busy || (!!AI.connBusy && AI.connBusy !== c.kind),
        onclick: () => {
          AI.connError = '';
          AI.connErrorKind = '';
          if (needsForm) {
            AI.connExpanded = c.kind;
            renderConnectionsCatalog();
          } else {
            startConnectorConnect(c, { mode: c.auth === 'oauth' ? 'oauth' : '' });
          }
        },
      },
        busy ? h('span.ai-spinner', { style: 'width:12px;height:12px;border-width:1.6px' }) : svg(ICONS.plus),
        h('span', null, busy ? (c.auth === 'oauth' ? 'Aguardando aba…' : 'Conectando…') : 'Conectar'),
      );
      acts.append(primaryBtn);

      if (busy && c.auth === 'oauth') {
        acts.append(h('button.ai-conn-btn.ghost', { onclick: () => cancelConnectorAuth() }, 'Cancelar'));
      } else if (!busy && c.supportsTokenFallback) {
        acts.append(
          h('button.ai-conn-btn.ghost', {
            title: 'Conectar usando uma chave de API / token',
            onclick: () => { AI.connExpanded = c.kind; renderConnectionsCatalog(); },
          }, 'Chave API'),
        );
      }

      if (c.custom && !busy) {
        acts.append(
          h('button.ai-conn-btn.ghost.danger', {
            style: 'margin-left:auto',
            onclick: () => {
              aiSend('disconnectConnector', { kind: c.kind, removeCustom: true });
              toast(`${c.name} removido`);
            },
          }, 'Remover'),
        );
      }
    }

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
          }, 'Abrir página da chave / painel ↗'),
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

    return h('div.ai-conn-card', null,
      h('div.ai-conn-top', null,
        connLogoEl(c),
        h('div.ai-conn-meta', null,
          h('div.ai-conn-name-row', null,
            h('span.ai-conn-name', null, c.name),
            badge,
          ),
          h('div.ai-conn-desc', { title: c.description }, c.description),
        ),
      ),
      acts,
      AI.connErrorKind === c.kind && AI.connError ? h('div.ai-conn-err', null, AI.connError) : null,
      expandEl,
    );
  }

  function renderConnectionsCatalog() {
    if (!refs.connCatalogEl || !refs.connCatsEl) return;
    refs.connCatalogEl.replaceChildren();
    refs.connCatsEl.replaceChildren();

    const available = AI.connections.filter((c) => !c.connected && !c.custom);
    const cats = [];
    for (const c of available) {
      const cat = c.category || 'Outros';
      if (!cats.includes(cat)) cats.push(cat);
    }
    if (AI.connCat && !cats.includes(AI.connCat)) AI.connCat = '';

    // Pills de filtro de categoria
    const addCatPill = (id, label) => {
      refs.connCatsEl.append(
        h(`button.ai-cat-pill${AI.connCat === id ? '.cur' : ''}`, {
          onclick: () => { AI.connCat = id; renderConnectionsCatalog(); },
        }, label),
      );
    };
    addCatPill('', `Todos (${available.length})`);
    for (const cat of cats) addCatPill(cat, cat);

    const q = AI.connQuery.trim().toLowerCase();
    const filtered = available.filter((c) => {
      if (AI.connCat && (c.category || 'Outros') !== AI.connCat) return false;
      if (!q) return true;
      return `${c.name} ${c.kind} ${c.description} ${c.category} ${c.url}`.toLowerCase().includes(q);
    });

    if (!filtered.length) {
      refs.connCatalogEl.append(
        h('div', { style: 'font:13px/1.5 var(--font);color:var(--ai-text3);padding:8px 2px' },
          q
            ? `Nenhuma conexão encontrada para "${AI.connQuery}". Se o app tem um servidor MCP, adicione pelo endereço ou comando abaixo.`
            : 'Todas as conexões desta categoria já estão conectadas!',
        ),
      );
      return;
    }

    const byCat = new Map();
    for (const c of filtered) {
      const cat = c.category || 'Outros';
      if (!byCat.has(cat)) byCat.set(cat, []);
      byCat.get(cat).push(c);
    }

    for (const [cat, list] of byCat) {
      const grid = h('div.ai-conn-grid');
      for (const c of list) grid.append(buildCatalogTile(c));
      refs.connCatalogEl.append(
        h('section.ai-conn-sec', null,
          h('div.ai-conn-sec-hd', null, h('span.ai-conn-sec-lbl', null, cat)),
          grid,
        ),
      );
    }
  }

  function renderConnectionsDetected() {
    if (!refs.connDetectEl) return;
    refs.connDetectEl.replaceChildren();
    const avail = (AI.localMcps || []).filter((s) => !s.alreadyAdded);
    if (!avail.length) return;

    const list = h('div.ai-conn-detect-list');
    for (const srv of avail) {
      list.append(
        h('div.ai-conn-detect-chip', null,
          h('span', null, srv.name),
          h('span.ai-conn-detect-src', null, srv.source),
          h('button.ai-conn-btn', {
            style: 'height:23px;padding:0 8px;font-size:11px',
            disabled: !!AI.connBusy,
            onclick: () => {
              AI.connBusy = '__custom';
              aiSend('importLocalMcp', {
                name: srv.name,
                transport: srv.transport,
                url: srv.url,
                command: srv.command,
                args: srv.args,
              });
              toast(`Importando ${srv.name}…`);
              renderConnectionsPage();
            },
          }, 'Importar'),
        ),
      );
    }

    refs.connDetectEl.append(
      h('div.ai-conn-detect', null,
        h('div.ai-conn-sec-lbl', null, 'DETECTADOS NESTE PC (CLAUDE / CODEX)'),
        list,
      ),
    );
  }

  function renderConnectionsCustom() {
    if (!refs.connCustomEl) return;
    refs.connCustomEl.replaceChildren();

    const isHttp = AI.connCustomTab === 'http';
    const busy = AI.connBusy === '__custom';

    const tabs = h('div.ai-conn-tabs', null,
      h(`button.ai-conn-tab${isHttp ? '.cur' : ''}`, {
        onclick: () => { AI.connCustomTab = 'http'; renderConnectionsCustom(); },
      }, 'Remoto (HTTP)'),
      h(`button.ai-conn-tab${!isHttp ? '.cur' : ''}`, {
        onclick: () => { AI.connCustomTab = 'stdio'; renderConnectionsCustom(); },
      }, 'Local (Stdio)'),
    );

    const card = h('div.ai-conn-custom', null,
      h('div.ai-conn-custom-hd', null,
        h('div', null,
          h('div.ai-conn-sec-lbl', null, 'ADICIONAR SERVIDOR MCP PERSONALIZADO'),
          h('div', { style: 'margin-top:5px;font:12.5px/1.45 var(--font);color:var(--ai-text3)' },
            isHttp
              ? 'Cole o endereço de qualquer servidor MCP remoto (https://…). O Solas detecta automaticamente se é aberto, OAuth de 1 clique ou Bearer Token.'
              : 'Execute qualquer servidor MCP local via npx, uvx, node, python ou executável e use diretamente no Claude Code e no Codex.',
          ),
        ),
        tabs,
      ),
    );

    if (isHttp) {
      const urlInp = h('input.ai-conn-inp', {
        style: 'flex:2;min-width:220px',
        type: 'text',
        placeholder: 'https://mcp.exemplo.com/mcp',
        spellcheck: 'false',
      });
      const nameInp = h('input.ai-conn-inp', {
        style: 'flex:1;min-width:140px',
        type: 'text',
        placeholder: 'Nome (opcional)',
        spellcheck: 'false',
      });
      const tokInp = h('input.ai-conn-inp', {
        style: 'flex:1;min-width:170px',
        type: 'password',
        placeholder: 'Bearer Token / API Key (opcional)',
        spellcheck: 'false',
      });
      const addHttp = () => {
        const u = urlInp.value.trim();
        if (!u) { toast('Cole o endereço https:// do servidor MCP'); return; }
        AI.connBusy = '__custom';
        AI.connError = '';
        AI.connErrorKind = '';
        aiSend('addCustomHttpMcp', { url: u, name: nameInp.value.trim(), token: tokInp.value.trim() });
        renderConnectionsCustom();
      };
      urlInp.onkeydown = (e) => { if (e.key === 'Enter') addHttp(); };
      tokInp.onkeydown = (e) => { if (e.key === 'Enter') addHttp(); };

      card.append(
        h('div.ai-conn-custom-row', null,
          urlInp,
          nameInp,
          tokInp,
          h('button.ai-conn-btn.primary', { disabled: busy, onclick: addHttp },
            busy ? h('span.ai-spinner', { style: 'width:11px;height:11px;border-width:1.6px;border-top-color:#0c0d10' }) : svg(ICONS.plus),
            h('span', null, busy ? 'Conectando…' : 'Adicionar'),
          ),
        ),
      );
    } else {
      const nameInp = h('input.ai-conn-inp', { type: 'text', placeholder: 'Nome (ex.: Meu Servidor)', spellcheck: 'false' });
      const cmdInp = h('input.ai-conn-inp', { type: 'text', placeholder: 'Comando (ex.: npx, uvx, node, python)', spellcheck: 'false' });
      const argsInp = h('input.ai-conn-inp', { type: 'text', placeholder: 'Argumentos separados por espaço (ex.: -y @org/mcp-server)', spellcheck: 'false' });
      const envTa = h('textarea.ai-conn-ta', { placeholder: 'Variáveis de ambiente opcionais (uma por linha):\nAPI_KEY=valor', spellcheck: 'false' });

      const addStdio = () => {
        const cmd = cmdInp.value.trim();
        if (!cmd) { toast('Informe o comando (ex.: npx)'); return; }
        const rawArgs = argsInp.value.trim();
        const args = rawArgs ? (rawArgs.match(/(?:[^\s"']+|"[^"]*"|'[^']*')+/g) || []).map((a) => a.replace(/^["']|["']$/g, '')) : [];
        const env = {};
        for (const line of envTa.value.split('\n')) {
          const idx = line.indexOf('=');
          if (idx > 0) {
            const k = line.slice(0, idx).trim();
            const v = line.slice(idx + 1).trim();
            if (k) env[k] = v;
          }
        }
        AI.connBusy = '__custom';
        AI.connError = '';
        AI.connErrorKind = '';
        aiSend('addCustomStdioMcp', { name: nameInp.value.trim(), command: cmd, args, env });
        renderConnectionsCustom();
      };

      card.append(
        h('div.ai-conn-custom-grid', null, nameInp, cmdInp),
        argsInp,
        envTa,
        h('div.ai-conn-acts', { style: 'justify-content:flex-end' },
          h('button.ai-conn-btn.primary', { disabled: busy, onclick: addStdio },
            busy ? h('span.ai-spinner', { style: 'width:11px;height:11px;border-width:1.6px;border-top-color:#0c0d10' }) : svg(ICONS.plus),
            h('span', null, busy ? 'Testando servidor…' : 'Adicionar e testar'),
          ),
        ),
      );
    }

    if (AI.connErrorKind === '__custom' && AI.connError) {
      card.append(h('div.ai-conn-err', null, AI.connError));
    }

    refs.connCustomEl.append(card);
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

    // WhatsApp do Solas: "Só leitura" desliga o envio pelos agentes (guardado no Rust, src/whatsapp/bridge.rs)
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
      const list = h('div.ai-conn-accs');
      for (const a of accs) {
        const bad = a.status !== 'ok';
        list.append(h('div.ai-conn-acc', { title: a.lastError || '' },
          h('div.ai-conn-acc-row', null,
            h(`span.ai-conn-dot${bad ? '.bad' : ''}`),
            h('span.ai-conn-acc-name', null, a.account || 'Conta'),
            bad ? h('span.ai-conn-acc-err', null, a.status === 'reconnect' ? 'reconectar' : 'erro') : null,
            h('button.ai-ib', {
              title: 'Remover esta conta',
              onclick: () => { aiSend('disconnectConnector', { kind: c.kind, accountId: a.id }); toast(`${a.account || 'Conta'} removida`); },
            }, svg(ICONS.x)),
          ),
          connUsageRow(a.usage),
        ));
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
    if (AI.activeConvId === convId && AI.activeConv) return;
    AI.activeConvId = convId;
    AI.activeAgentId = '';
    AI.atBottom = true;
    aiSend('openConv', { convId });
    renderConvList();
    if (drawerEl.classList.contains('tiny')) { AI._tinySideOpen = false; syncLayoutVars(); }
  }

  function handleSubmit() {
    if (!refs.input) return;
    const text = refs.input.value.trim();
    const uploading = AI.pendingAttachments.some((a) => a.uploading);
    if (uploading) { toast('Aguarde o anexo terminar de carregar…'); return; }
    const readyAtts = AI.pendingAttachments
      .filter((a) => !a.uploading && a.path)
      .map(({ id, name, path, kind, mime, size, ext }) => ({ id, name, path, kind, mime, size, ext }));
    if (!text && !readyAtts.length) return;
    ensureSelection();
    if (!AI.selectedAccountId) { openAccountsModal(); return; }
    if (AI.activeConvId && AI.runningConvs.has(AI.activeConvId)) return;

    refs.input.value = '';
    autoSizeInput();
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

    aiSend('sendMessage', {
      convId: AI.activeConvId || ag?.dmConvId || '',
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
    Sound.play('pop');
  }

  /* ───────────────────────────── Markdown Seguro (imagens inline + links web + arquivos locais) ───────────────────────────── */

  function escHtml(s) {
    return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  }

  function unescHtml(s) {
    return String(s).replace(/&quot;/g, '"').replace(/&gt;/g, '>').replace(/&lt;/g, '<').replace(/&amp;/g, '&');
  }

  function makeMdImgSlotHtml(altRaw, targetRaw) {
    const res = resolveImageTarget(targetRaw);
    if (!res) return null;
    return `<span class="ai-md-img-slot" data-source="${escHtml(res.source)}" data-src="${escHtml(res.src)}" data-alt="${escHtml(altRaw || '')}"></span>`;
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

    // 1. Código inline primeiro (protege conteúdo bruto)
    s = s.replace(/`([^`\n]+)`/g, (_, code) => stash(`<code>${escHtml(code)}</code>`));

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
      const localPath = normalizeLocalPath(target);
      if (isAbsoluteWinPath(localPath)) {
        return stash(`<a class="ai-file-link" data-path="${escHtml(localPath)}" title="${escHtml(localPath)}">${ICONS.fileText}<span>${escHtml(label)}</span></a>`);
      }
      return escHtml(label);
    });

    // 4. Escapa o restante do texto e aplica formatação tipográfica
    s = escHtml(s);
    s = s.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
    s = s.replace(/__([^_]+)__/g, '<strong>$1</strong>');
    s = s.replace(/(^|[^*])\*([^*\n]+)\*/g, '$1<em>$2</em>');
    s = s.replace(/~~([^~]+)~~/g, '<del>$1</del>');
    s = s.replace(/\x00T(\d+)\x00/g, (_, i) => tokens[Number(i)]);
    return s;
  }

  function renderMarkdown(md) {
    const src = String(md || '').replace(/\r\n/g, '\n');
    const blocks = [];
    const fenceRe = /```([^\n`]*)\n([\s\S]*?)(?:```|$)/g;
    let lastIdx = 0, m;
    while ((m = fenceRe.exec(src)) !== null) {
      if (m.index > lastIdx) blocks.push({ type: 'text', text: src.slice(lastIdx, m.index) });
      blocks.push({ type: 'code', lang: (m[1] || '').trim(), code: m[2].replace(/\n$/, '') });
      lastIdx = fenceRe.lastIndex;
    }
    if (lastIdx < src.length) blocks.push({ type: 'text', text: src.slice(lastIdx) });

    let html = '';
    for (const blk of blocks) {
      if (blk.type === 'code') {
        html += `<div class="ai-codeblock"><div class="ai-code-head"><span>${escHtml(blk.lang || 'código')}</span><button type="button" class="ai-code-copy">${ICONS.copy}<span>Copiar</span></button></div><pre><code class="ai-code-body">${escHtml(blk.code)}</code></pre></div>`;
        continue;
      }

      const lines = blk.text.split('\n');
      let i = 0;
      while (i < lines.length) {
        const line = lines[i];
        if (!line.trim()) { i++; continue; }

        // Linhas dedicadas de imagens Markdown consecutivas viram uma galeria limpa
        const imgRun = parseStandaloneImagesLine(line);
        if (imgRun) {
          const slots = [...imgRun];
          i++;
          while (i < lines.length) {
            if (!lines[i].trim()) {
              // Se houver outra linha de imagem logo após linha em branco, agrupa na mesma galeria
              const nextImg = i + 1 < lines.length ? parseStandaloneImagesLine(lines[i + 1]) : null;
              if (nextImg) { i++; continue; }
              break;
            }
            const more = parseStandaloneImagesLine(lines[i]);
            if (!more) break;
            slots.push(...more);
            i++;
          }
          const cls = slots.length === 1 ? 'single' : (slots.length === 2 ? 'pair' : 'multi');
          html += `<div class="ai-md-gallery ${cls}">${slots.join('')}</div>`;
          continue;
        }

        const hm = line.match(/^(#{1,4})\s+(.+)$/);
        if (hm) { html += `<h${hm[1].length}>${renderInline(hm[2])}</h${hm[1].length}>`; i++; continue; }

        if (/^(\s*[-*_]\s*){3,}$/.test(line)) { html += '<hr>'; i++; continue; }

        if (line.startsWith('>')) {
          const qLines = [];
          while (i < lines.length && lines[i].startsWith('>')) { qLines.push(lines[i].replace(/^>\s?/, '')); i++; }
          html += `<blockquote>${qLines.map(renderInline).join('<br>')}</blockquote>`;
          continue;
        }

        if (line.includes('|') && i + 1 < lines.length && /^\s*\|?[\s:-]+\|[\s|:-]*$/.test(lines[i + 1])) {
          const splitRow = (r) => r.trim().replace(/^\||\|$/g, '').split('|').map((c) => c.trim());
          const headers = splitRow(line);
          i += 2;
          const rows = [];
          while (i < lines.length && lines[i].includes('|') && lines[i].trim()) { rows.push(splitRow(lines[i])); i++; }
          html += `<div class="ai-md-table-wrap"><table><thead><tr>${headers.map((c) => `<th>${renderInline(c)}</th>`).join('')}</tr></thead><tbody>${rows.map((r) => `<tr>${r.map((c) => `<td>${renderInline(c)}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;
          continue;
        }

        if (/^\s*[-*+]\s+/.test(line)) {
          const items = [];
          while (i < lines.length && /^\s*[-*+]\s+/.test(lines[i])) { items.push(lines[i].replace(/^\s*[-*+]\s+/, '')); i++; }
          html += `<ul>${items.map((it) => `<li>${renderInline(it)}</li>`).join('')}</ul>`;
          continue;
        }

        if (/^\s*\d+\.\s+/.test(line)) {
          const items = [];
          while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) { items.push(lines[i].replace(/^\s*\d+\.\s+/, '')); i++; }
          html += `<ol>${items.map((it) => `<li>${renderInline(it)}</li>`).join('')}</ol>`;
          continue;
        }

        const pLines = [];
        while (i < lines.length && lines[i].trim() && !/^(#{1,4}\s|>|\s*[-*+]\s|\s*\d+\.\s)/.test(lines[i]) && !parseStandaloneImagesLine(lines[i])) {
          pLines.push(lines[i]); i++;
        }
        html += `<p>${pLines.map(renderInline).join('<br>')}</p>`;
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

    for (const a of root.querySelectorAll('a[data-href]')) {
      a.addEventListener('click', (e) => {
        e.preventDefault();
        if (a.dataset.href && typeof newTab === 'function') newTab(a.dataset.href);
      });
    }
    for (const a of root.querySelectorAll('a[data-path]')) {
      a.addEventListener('click', (e) => {
        e.preventDefault();
        if (a.dataset.path) send({ t: 'openPath', path: a.dataset.path });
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
    switch (ev) {
      case 'defaultCwd':
        AI.defaultCwd = d.cwd || '';
        if (AI.shellBuilt) renderTopBar();
        break;

      case 'accounts':
        AI.accounts = Array.isArray(d.accounts) ? d.accounts : [];
        ensureSelection();
        if (AI.shellBuilt) {
          renderQuotaDock();
          renderComposerBar();
          if (!AI.activeConv?.messages?.length) renderFeed();
          if (AI.modalEl) renderAccountsModalBody();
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

      case 'authProgress':
        AI.authLive = {
          ...(AI.authLive || {}),
          accountId: d.accountId || AI.authLive?.accountId || '',
          provider: d.provider || AI.authLive?.provider || 'claude',
          stage: d.stage || AI.authLive?.stage || 'waiting',
          msg: d.msg || AI.authLive?.msg || 'Aguardando login…',
          url: d.url || AI.authLive?.url || '',
          deviceCode: d.deviceCode || AI.authLive?.deviceCode || '',
        };
        if (AI.modalEl) renderAccountsModalBody();
        renderRailButton();
        break;

      case 'authDone':
        AI.authLive = null;
        Sound.play('star');
        toast(`${providerTitle(d.provider)} conectado`);
        if (d.accountId) {
          const acc = findAccount(d.accountId);
          if (acc) selectAccountAndModel(acc.id, acc.models?.[0]?.id || '');
        }
        aiSend('detectSystem');
        if (AI.modalEl) renderAccountsModalBody();
        renderRailButton();
        break;

      case 'authCancelled':
        AI.authLive = null;
        if (AI.modalEl) renderAccountsModalBody();
        renderRailButton();
        break;

      case 'authError':
        AI.authLive = null;
        Sound.play('error');
        toast(d.msg || 'Erro ao autenticar');
        if (AI.modalEl) renderAccountsModalBody();
        renderRailButton();
        break;

      case 'projects':
        AI.projects = Array.isArray(d.projects) ? d.projects : [];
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
        if (AI.shellBuilt) renderConvList();
        break;

      case 'convDetail':
        if (d.conv) {
          AI.activeConvId = d.conv.id;
          AI.activeConv = d.conv;
          AI.activeProjectId = d.conv.projectId || '';
          AI.activeAgentId = d.conv.agentId || '';
          if (d.running) AI.runningConvs.add(d.conv.id);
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
          if ((!d.scheduledTaskId && !AI.activeConvId) || AI.activeConvId === d.convId) {
            AI.activeConvId = d.convId;
            AI.activeConv = d.conv;
            AI.activeProjectId = d.conv?.projectId || AI.activeProjectId || '';
            if (AI.shellBuilt) { renderTopBar(); renderFeed(); renderComposerBar(); }
          }
          if (AI.shellBuilt) renderConvList();
          renderRailButton();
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

      case 'nativeDrop':
        if (AI.open && AI._triggerDropFeedback) {
          AI._triggerDropFeedback(d.x, d.y);
        }
        break;

      case 'attachmentsPicked':
        if (Array.isArray(d.attachments) && d.attachments.length) {
          for (const att of d.attachments) {
            AI.pendingAttachments.push({ ...att, uploading: false, previewUrl: '' });
          }
          renderAttachTray();
          renderComposerBar();
          if (!d.fromDrop) Sound.play('tick');
          setTimeout(() => refs.input?.focus(), 20);
        }
        if (Array.isArray(d.errors) && d.errors.length) {
          toast(d.errors[0]);
          Sound.play('error');
        }
        break;

      case 'attachmentStaged':
        if (d.tempId && d.attachment) {
          const idx = AI.pendingAttachments.findIndex((a) => a.tempId === d.tempId || a.id === d.tempId);
          if (idx >= 0) {
            const prevUrl = AI.pendingAttachments[idx].previewUrl || '';
            AI.pendingAttachments[idx] = {
              ...d.attachment,
              uploading: false,
              previewUrl: prevUrl,
            };
          } else {
            AI.pendingAttachments.push({ ...d.attachment, uploading: false, previewUrl: '' });
          }
          renderAttachTray();
          renderComposerBar();
          Sound.play('tick');
        }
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

      case 'turnDone':
        AI.runningConvs.delete(d.convId);
        if (AI.activeConv && AI.activeConv.id === d.convId && d.msg) {
          const idx = (AI.activeConv.messages || []).findIndex((m) => m.id === d.msg.id);
          if (idx >= 0) AI.activeConv.messages[idx] = d.msg; else AI.activeConv.messages.push(d.msg);
          scheduleMessagePatch(d.msg.id);
          renderComposerBar();
        }
        if (d.error) Sound.play('error');
        if (AI.shellBuilt) renderConvList();
        renderRailButton();
        break;

      case 'turnStopped':
        AI.runningConvs.delete(d.convId);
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

      case 'instructions':
        AI.instr = d;
        AI.ultraEfficient = !!d.ultraEfficient;
        if (AI.shellBuilt) renderComposerBar();
        if (AI.view === 'settings') renderSettingsPage();
        break;
      case 'connections':
        AI.connections = Array.isArray(d.connections) ? d.connections : [];
        if (AI.shellBuilt) {
          renderConnectionsNav();
          if (AI.view === 'connections') {
            renderTopBar();
            renderConnectionsPage();
          }
          if (AI.connSheetKind) renderConnSheetBody();
        }
        break;

      case 'connAuthUrl':
        AI.connAuthLive = { kind: d.kind || '', name: d.name || '', url: d.url || '' };
        renderRailButton();
        if (d.url && typeof newTab === 'function') {
          newTab(d.url);
          if (AI.open && !isDocked()) {
            AI._reopenAfterConnAuth = true;
            close({ silent: true });
            toast(`Autorize o ${d.name || 'app'} na aba aberta`);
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
        AI.otpSent = null;
        AI.otpInstalling = false;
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
        AI.connBusy = '';
        AI.connAuthLive = null;
        if (AI.shellBuilt && AI.view === 'connections') renderConnectionsPage();
        break;

      case 'connError': {
        AI.connBusy = '';
        AI.connAuthLive = null;
        AI.connError = d.msg || 'Erro ao conectar servidor MCP';
        AI.connErrorKind = d.kind || '';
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
        if (d.notify !== false) {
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
        AI.agents = Array.isArray(d.agents) ? d.agents : [];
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
          renderAgentBrainBody();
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
        Sound.play('error');
        toast(d.msg || 'Erro na Área de IA');
        break;
    }
  }

  /* ───────────────────────────── Ciclo de Vida ───────────────────────────── */

  function handleEscape() {
    if (AI.lightbox) { closeLightbox(); return true; }
    if (AI.ctxEl) { closeCtx(); return true; }
    if (AI.modalEl) { closeModal(); return true; }
    if (AI.popoverEl) { closePopover(); return true; }
    if (AI.view === 'connections') { setView('chat'); return true; }
    if (AI.searchOpen) { toggleSearch(false); return true; }
    if (AI.open && !isDocked()) { close(); return true; }
    return false;
  }

  function openSearch() {
    if (!AI.open) return false;
    if (AI.view === 'connections') {
      refs.connSearchInput?.focus();
      refs.connSearchInput?.select();
      return true;
    }
    if (AI.sideCollapsed) { AI.sideCollapsed = false; syncLayoutVars(); }
    toggleSearch(true);
    return true;
  }

  function init() {
    ensureDom();
    AI.selectedAccountId = settings.aiLastAccount || '';
    AI.selectedModel = settings.aiLastModel || '';
    AI.draftCwd = settings.aiLastCwd || '';
    AI.draftPermMode = normPerm(settings.aiLastPermMode);
    AI.draftEffort = settings.aiLastEffort || 'medium';

    const btn = $('#b-ai');
    if (btn) btn.addEventListener('click', toggle);

    document.addEventListener('mousedown', (e) => {
      if (AI.ctxEl && !AI.ctxEl.contains(e.target)) closeCtx();
      if (AI.popoverEl && !AI.popoverEl.contains(e.target) && !e.target.closest('.ai-model-btn, .ai-gauge-item, .ai-pill-btn, .ai-ef-trigger')) {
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
      if (AI.open && isDocked()) layout();
    });

    clearInterval(quotaTimer);
    quotaTimer = setInterval(() => {
      if (AI.open && connectedAccounts().length) aiSend('refreshAllQuotas', { force: false });
    }, 180000);

    if (BOOT.aiHasAccounts) {
      AI.booted = true;
      setTimeout(() => aiSend('init'), 500);
    }
    renderRailButton();
  }

  return {
    init, toggle, open, close, recv, syncLayoutVars, handleEscape, openSearch,
    isOpen: () => AI.open,
    isFloatingOpen: () => AI.open && !isDocked(),
    isDockedOpen: () => AI.open && isDocked(),
    isLightboxOpen: () => !!AI.lightbox,
    dockedWidth: () => (AI.open && isDocked() ? currentWidth() + 8 : 0),
  };
})();

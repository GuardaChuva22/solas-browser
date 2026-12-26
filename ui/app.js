'use strict';
/* ═══════════════════════════ Solas — interface ═══════════════════════════
 * A moldura é dona do estado de organização (espaços, abas, ordem, seleção).
 * O Rust é o adaptador do motor: cria/mostra/fecha WebViews e devolve eventos.
 */

const I = {
  incognito: ICONS.incognito,
  download: ICONS.download,
  picker: ICONS.pipette,
  capture: ICONS.scan,
  tray: ICONS.inbox,
  plus: ICONS.plus,
  x: ICONS.x,
  search: ICONS.search,
  globe: ICONS.globe,
  tab: ICONS.appWindow,
  clock: ICONS.clock,
  star: ICONS.star,
  bolt: ICONS.sunMoon,
  reload: ICONS.rotateCw,
  copy: ICONS.copy,
  pin: ICONS.pin,
  vol: ICONS.volume2,
  mute: ICONS.volumeX,
  move: ICONS.arrowRightLeft,
  dup: ICONS.copyPlus,
  cog: ICONS.settings,
  hist: ICONS.history,
  side: ICONS.panelLeft,
  topb: ICONS.panelTop,
  focus: ICONS.maximize,
  chip: ICONS.cpu,
  code: ICONS.code,
  print: ICONS.printer,
  find: ICONS.search,
  undo: ICONS.undo,
  space: ICONS.layoutGrid,
  trash: ICONS.trash,
  edit: ICONS.pencil,
  exit: ICONS.logOut,
  shield: ICONS.shield,
  sound: ICONS.volume2,
  full: ICONS.maximize,
  discord: ICONS.discord,
  whatsapp: ICONS.whatsapp,
  ai: ICONS.sparkles,
};

/* ───────────────────────────── estado ───────────────────────────── */

const DEFAULT_SETTINGS = {
  orientation: 'top', vcollapsed: false, railHidden: false, theme: 'auto', glass: true, material: BOOT.material || 'acrylic',
  sounds: true, volume: 0.55, search: 'google', shield: true, exceptions: [], ultraLight: false,
  reduceMotion: false, focus: false, asciiBg: true, tabCards: true, reader: {}, keys: {}, home: {}, suspendBg: true, autoEco: true,
  bgRun: true, trayHinted: false, capPrtSc: true, capSave: true, colorKey: true, dlWatch: true, dlFx: true, dlQ: 1080, autoUpdate: true, siteZoom: {}, suggest: true, bmBar: false, smartScreen: true,
  engines: [
    { k: 'yt', n: 'YouTube', u: 'https://www.youtube.com/results?search_query=%s' },
    { k: 'wiki', n: 'Wikipédia', u: 'https://pt.wikipedia.org/w/index.php?search=%s' },
    { k: 'gh', n: 'GitHub', u: 'https://github.com/search?q=%s' },
    { k: 'maps', n: 'Google Maps', u: 'https://www.google.com/maps/search/%s' },
  ], pwOffer: true, pwFill: true, pwAuto: true,
  dcDocked: false, dcWidth: 820, dcTheme: 'glass', dcCompact: false, dcAutoConnect: true, dcSounds: true, dcToasts: true,
  dcFontSize: 14, dcMsgGap: 12, dcShowDecos: true, dcShowClan: true, dcAutoGif: true, dcShowEmbeds: true, dcShowReactions: true, dcDevMode: true,
  dcInputDev: '', dcOutputDev: '', dcInputVol: 1, dcOutputVol: 1, dcVadThresh: 0.015, dcPttMode: false, dcPttKey: 'v',
  dcSoundVol: 0.85,
  aiDone: true, aiDocked: false, aiWidth: 1020, aiLastAccount: '', aiLastModel: '', aiLastCwd: '', aiLastPermMode: 'agent', aiLastEffort: 'medium',
  dcKeybinds: [
    { id: 'kb-mute', action: 'toggle_mute', combo: 'Ctrl+Shift+M', enabled: true },
    { id: 'kb-deaf', action: 'toggle_deaf', combo: 'Ctrl+Shift+K', enabled: true },
  ],
};
const settings = Object.assign({}, DEFAULT_SETTINGS, BOOT.settings || {});

const SEARCH = {
  google: { name: 'Google', url: 'https://www.google.com/search?q=' },
  duck: { name: 'DuckDuckGo', url: 'https://duckduckgo.com/?q=' },
  brave: { name: 'Brave Search', url: 'https://search.brave.com/search?q=' },
  bing: { name: 'Bing', url: 'https://www.bing.com/search?q=' },
  startpage: { name: 'Startpage', url: 'https://www.startpage.com/do/search?q=' },
};

function freshSession() {
  return { v: 1, seq: 1, activeWs: 'w1', wseq: 2, ws: [{ id: 'w1', name: 'Principal', icon: '✦', active: null, mru: [], tabs: [] }], tabs: {}, closed: [] };
}

// Volume da aba (0 a 1). 100% não é gravado: fica `undefined`.
function normVol(v) { return Number.isFinite(v) && v >= 0 && v < 1 ? v : undefined; }

function loadSession() {
  const raw = BOOT.session;
  if (!raw || !Array.isArray(raw.ws) || !raw.ws.length) return freshSession();
  const s = Object.assign(freshSession(), raw);
  s.tabs = {};
  // Normaliza IDs (pop-ups do motor usam 'p…' que reiniciam a cada execução).
  const remap = {};
  for (const [id, t] of Object.entries(raw.tabs || {})) {
    const nid = id.startsWith('t') ? id : 't' + (s.seq++);
    remap[id] = nid;
    s.tabs[nid] = { id: nid, url: t.url || '', title: t.title || '', fav: t.fav || '', pinned: !!t.pinned, ws: t.ws, vol: normVol(t.vol), group: t.group || undefined };
  }
  for (const w of s.ws) {
    w.tabs = (w.tabs || []).map((i) => remap[i]).filter((i) => s.tabs[i]);
    w.mru = (w.mru || []).map((i) => remap[i]).filter((i) => s.tabs[i]);
    w.active = remap[w.active] && s.tabs[remap[w.active]] ? remap[w.active] : (w.tabs[0] || null);
    for (const i of w.tabs) s.tabs[i].ws = w.id;
    w.groups = (Array.isArray(w.groups) ? w.groups : []).filter((g) => g && g.id);
    w.splits = (Array.isArray(w.splits) ? w.splits : []).map((x) => ({ l: remap[x?.l], r: remap[x?.r], k: clamp(+x?.k || 0.5, 0.15, 0.85) })).filter((x) => s.tabs[x.l] && s.tabs[x.r]);
  }
  for (const [id, t] of Object.entries(s.tabs)) if (!s.ws.some((w) => w.id === t.ws)) delete s.tabs[id];
  for (const n of Object.keys(s.tabs).map((i) => +i.slice(1))) if (n >= s.seq) s.seq = n + 1;
  if (!s.ws.some((w) => w.id === s.activeWs)) s.activeWs = s.ws[0].id;
  s.closed = Array.isArray(raw.closed) ? raw.closed.slice(0, 25) : [];
  return s;
}

const S = loadSession();
let history = Array.isArray(BOOT.history) ? BOOT.history : [];
const HIST_MAX = 10000; // igual ao MAX_HISTORY do importer.rs
const histIdx = new Map(history.map((e) => [e.u, e]));
let bookmarks = Array.isArray(BOOT.bookmarks) ? BOOT.bookmarks : [];
let shieldReady = false, uboId = '';
let glassOk = !!BOOT.glass;

const curWs = () => S.ws.find((w) => w.id === S.activeWs) || S.ws[0];
const wsOf = (t) => S.ws.find((w) => w.id === t.ws);
const activeTab = () => S.tabs[curWs().active] || null;
const isBookmarked = (u) => !!u && bookmarks.some((b) => b.u === u);

function browserSpace() {
  let ws = S.ws.find(w => w.aiSpace) || S.ws.find(w => w.name === 'IA');
  if (!ws) {
    ws = { id: 'w-ia', name: 'IA', icon: 'IA', active: null, mru: [], tabs: [] };
    S.ws.push(ws);
  }
  ws.aiSpace = true;
  return ws;
}

function browserOpened({ id, url, managed = true, loading = true, title }) {
  if (S.tabs[id]) return;
  const w = browserSpace();
  const tab = S.tabs[id] = { id, url, title: title || hostOf(url), ws: w.id, fav: '', pinned: false, aiPrivate: true };
  Object.assign(rt(tab), { live: true, loading, muted: true, managed });
  w.tabs.push(id);
  // A IA trabalha no espaço dela: abrir uma aba nunca tira o usuário da que está na tela.
  if (!w.active && w.id !== S.activeWs) w.active = id;
  renderRail();
  if (w.id === S.activeWs) renderTabs();
  save('session');
}

function browserFocus(id) {
  const tab = S.tabs[id];
  if (!tab) return;
  if (typeof AI !== 'undefined' && AI.ensureDocked) AI.ensureDocked();
  switchWs(tab.ws, id);
}

function browserClosed(id) {
  const tab = S.tabs[id];
  if (!tab?.aiPrivate) return;
  const w = wsOf(tab);
  const wasActive = w.id === S.activeWs && w.active === id;
  w.tabs = w.tabs.filter(t => t !== id);
  w.mru = w.mru.filter(t => t !== id);
  delete S.tabs[id];
  if (w.active === id) w.active = w.mru[0] || w.tabs[0] || null;
  if (wasActive) {
    switchWs(w.id, w.active);
  } else {
    renderRail();
    if (w.id === S.activeWs) renderTabs();
  }
  save('session');
}

function revokeBrowser(tab) {
  if (!tab || (!rt(tab).managed && !rt(tab).shared)) return;
  send({ t: 'browserRevoke', id: tab.id });
  rt(tab).managed = rt(tab).shared = false;
}

// Only the trusted shell sees the list. No page titles or URLs go to the agent before approval.
function browserChoices() {
  return S.ws.flatMap(w => w.tabs.map(id => S.tabs[id]).filter(t =>
    t && !t.aiPrivate && rt(t).live && !rt(t).crashed && /^https?:\/\//i.test(t.url)
  ).map(t => ({ id: t.id, url: t.url, label: w.name + ' · ' + hostOf(t.url) + ' · ' + t.title.slice(0, 70) })));
}

/* ───────────────────────────── persistência ───────────────────────────── */

const saveTimers = {};
function serialize(key) {
  if (key === 'session') {
    const tabs = {};
    for (const [id, t] of Object.entries(S.tabs)) if (!t.aiPrivate) tabs[id] = { id, url: t.url, title: t.title, fav: t.fav, pinned: t.pinned, ws: t.ws, vol: t.vol, group: t.group };
    const keep = id => !!tabs[id];
    return { v: 1, seq: S.seq, wseq: S.wseq, activeWs: S.activeWs, ws: S.ws.map((w) => ({ id: w.id, name: w.name, icon: w.icon, aiSpace: w.aiSpace, groups: w.groups, splits: w.splits, active: keep(w.active) ? w.active : null, mru: w.mru.filter(keep), tabs: w.tabs.filter(keep) })), tabs, closed: S.closed };
  }
  if (key === 'history') return history.slice(0, HIST_MAX);
  if (key === 'bookmarks') return bookmarks;
  if (key === 'readlater') return readlater;
  if (key === 'settings') return settings;
  if (key === 'downloads') return typeof DownloadsUI !== 'undefined' ? DownloadsUI.serialize() : [];
}
function save(key, delay = 600) {
  if (key === 'settings') { syncSys(); SettingsUI.sync(); }
  clearTimeout(saveTimers[key]);
  saveTimers[key] = setTimeout(() => { delete saveTimers[key]; writeKey(key); }, delay);
}
// A janela anônima é outro processo com uma cópia da lista: envia só as mudanças, nunca a lista toda.
const bmSeen = new Map(bookmarks.map((b) => [b.u, JSON.stringify(b)]));
function writeKey(key) {
  if (!BOOT.incognito || key !== 'bookmarks') { send({ t: 'save', key, data: serialize(key) }); return; }
  const now = new Map(bookmarks.map((b) => [b.u, JSON.stringify(b)]));
  const ops = [...bmSeen.keys()].filter((u) => !now.has(u)).map((u) => ({ del: u }));
  for (const b of bookmarks) if (bmSeen.get(b.u) !== now.get(b.u)) ops.push({ put: b });
  bmSeen.clear(); for (const [u, j] of now) bmSeen.set(u, j);
  if (ops.length) send({ t: 'bookmarkOps', ops });
}
function flushAll() {
  for (const k of ['session', 'history', 'bookmarks', 'settings', 'downloads']) { clearTimeout(saveTimers[k]); writeKey(k); }
}

/* ───────────────────────────── utilidades de URL ───────────────────────────── */

function parseUrl(u) { try { return new URL(u); } catch { return null; } }
// Sites antigos usam %E7 (latin-1) e % solto: decodeURI lança erro nesses casos.
function safeDecode(s) { try { return decodeURI(s); } catch { return s; } }
function hostOf(u) { const p = parseUrl(u); return p ? p.hostname.replace(/^www\./, '') : u; }
function searchUrl(q) { return (SEARCH[settings.search] || SEARCH.google).url + encodeURIComponent(q); }
function resolveInput(q) {
  q = q.trim();
  if (!q) return null;
  if (/^[a-z][a-z0-9+.-]*:\/\//i.test(q) || /^(about|data|view-source|mailto|edge|magnet):/i.test(q)) return q;
  if (/^localhost(:\d+)?(\/|$)/i.test(q) || /^\d{1,3}(\.\d{1,3}){3}(:\d+)?(\/|$)/.test(q)) return 'http://' + q;
  if (!/\s/.test(q) && /^[^\s/]+\.[a-z][a-z0-9-]{1,62}(:\d+)?([/?#].*)?$/i.test(q)) return 'https://' + q;
  return searchUrl(q);
}
function isDownloadsUrl(u) { return u === 'solas://downloads'; }
/* páginas do próprio Solas: desenhadas na moldura, sem WebView */
function isInternalUrl(u) { return isDownloadsUrl(u) || isSettingsUrl(u); }
const internalTitle = (u) => (isSettingsUrl(u) ? 'Configurações' : 'Downloads');
function isSearchUrl(u) { return Object.values(SEARCH).some((s) => u.startsWith(s.url)); }
function letterColor(s) {
  let x = 0; for (const c of s) x = (x * 31 + c.charCodeAt(0)) | 0;
  return `hsl(${Math.abs(x) % 360} 45% 46%)`;
}
function favEl(fav, url, title, loading) {
  const wrap = h('span.fav');
  const name = hostOf(url || '') || title || '?';
  const letter = () => h('span.letter', { style: `--c:${letterColor(name)}` }, (name[0] || '•').toUpperCase());
  if (!url) wrap.append(h('span.letter', { style: '--c:var(--accent);color:var(--accent-ink)' }, '✦'));
  else if (isDownloadsUrl(url)) wrap.append(h('span.letter', { style: '--c:var(--accent);color:var(--accent-ink)' }, svg(I.download)));
  else if (isSettingsUrl(url)) wrap.append(h('span.letter', { style: '--c:var(--accent);color:var(--accent-ink)' }, svg(I.cog)));
  else if (fav) {
    const img = h('img', { src: fav, alt: '', draggable: 'false' });
    img.onerror = () => img.replaceWith(letter());
    wrap.append(img);
  } else wrap.append(letter());
  if (loading) wrap.append(h('span.spin'));
  return wrap;
}
function escapeHtml(s) { return String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c])); }
function markMatch(text, q) {
  const s = escapeHtml(text); if (!q) return s;
  const i = text.toLowerCase().indexOf(q);
  if (i < 0) return s;
  return escapeHtml(text.slice(0, i)) + '<mark>' + escapeHtml(text.slice(i, i + q.length)) + '</mark>' + escapeHtml(text.slice(i + q.length));
}
function toast(msg, ms = 1800) {
  const t = $('#toast'); t.textContent = msg; t.classList.add('on');
  BlurSync.kick(280);
  clearTimeout(toast._t);
  toast._t = setTimeout(() => { t.classList.remove('on'); BlurSync.kick(280); }, ms);
}
function fmtBytes(b) { return b > 1e9 ? (b / 1e9).toFixed(2) + ' GB' : (b / 1048576).toFixed(0) + ' MB'; }

/* ───────────────────────────── layout ───────────────────────────── */

/* ───────────────────────────── janela anônima ───────────────────────────── */

function newIncognito() {
  Pop.hide({ instant: true, silent: true });
  send({ t: 'newIncognito' });
  Sound.play('open');
}
if (BOOT.incognito) {
  body.classList.add('incognito');
  document.title = 'Solas — Anônima';
  const brand = document.getElementById('brand');
  if (brand) {
    brand.title = 'Janela anônima · nada é salvo ao fechar';
    brand.insertAdjacentHTML('beforeend', `<span class="inc-badge">${I.incognito}<b>Anônima</b></span>`);
  }
}

function applyAppearance() {
  const sysDark = matchMedia('(prefers-color-scheme: dark)').matches;
  const dark = BOOT.incognito || (settings.theme === 'auto' ? sysDark : settings.theme === 'dark');
  document.documentElement.className = dark ? 'dark' : 'light';
  body.classList.toggle('light', !dark);
  body.classList.toggle('dark', dark);
  const flipped = applyAppearance.dark !== undefined && applyAppearance.dark !== dark;
  if (flipped && settings.material !== 'solid') send({ t: 'material', v: settings.material, dark });
  applyAppearance.dark = dark;
  if (flipped) syncSys();
  body.classList.toggle('noglass', !glassOk || settings.material === 'solid');
  body.classList.toggle('mat-mica', settings.material === 'mica');
  body.classList.toggle('vertical', settings.orientation === 'side');
  body.classList.toggle('vcollapsed', settings.orientation === 'side' && settings.vcollapsed);
  body.classList.toggle('norail', settings.railHidden);
  body.classList.toggle('reduce', settings.reduceMotion);
  body.classList.toggle('focusmode', settings.focus);
  body.classList.toggle('noascii', !settings.asciiBg);
  if (typeof Ascii !== 'undefined') { Ascii.color = null; Ascii.kick(); }
  document.documentElement.style.setProperty('--rail-w', settings.railHidden ? '0px' : '52px');
  if (typeof DiscordUI !== 'undefined') DiscordUI.syncLayoutVars();
  if (typeof WhatsappUI !== 'undefined') WhatsappUI.syncLayoutVars();
  if (typeof AiUI !== 'undefined') AiUI.syncLayoutVars();
  if (typeof GeoUI !== 'undefined') GeoUI.onThemeChange();
  layout();
}

function insets() {
  if (settings.focus) return { l: 8, t: 32, r: 8, b: 8 };
  const rail = settings.railHidden ? 0 : 52;
  const dcW = typeof DiscordUI !== 'undefined' ? DiscordUI.dockedWidth() : 0;
  const waW = typeof WhatsappUI !== 'undefined' ? WhatsappUI.dockedWidth() : 0;
  const aiW = typeof AiUI !== 'undefined' ? AiUI.dockedWidth() : 0;
  const sideW = Math.max(dcW, waW, aiW);
  const bm = BmBar.on() ? 32 : 0;
  if (settings.orientation === 'side') return { l: rail + (settings.vcollapsed ? 52 : 236) + sideW, t: 48 + bm, r: 8, b: 8 };
  return { l: (rail || 8) + sideW, t: 88 + bm, r: 8, b: 8 };
}
function layout() {
  const i = insets();
  const st = $('#stage').style;
  st.left = i.l + 'px'; st.top = i.t + 'px'; st.right = i.r + 'px'; st.bottom = i.b + 'px';
  const bb = $('#bmbar').style;
  bb.left = i.l + 'px'; bb.right = i.r + 'px'; bb.top = i.t - 32 + 'px';
  $('#status').style.left = i.l + 'px'; $('#status').style.bottom = i.b + 'px';
  BmBar.render();
  if (settings.railHidden && settings.orientation !== 'side') $('#bar').style.left = '8px'; else $('#bar').style.left = '';
  // Nota: usa `top` em vez de `t` para não sobrescrever `t: 'insets'` no JSON!
  send({ t: 'insets', l: i.l, top: i.t, r: i.r, b: i.b });
}

/* ───────────────────────────── composição de vidro ao vivo ─────────────────────────────
 * Em composição visual (Windows.UI.Composition), a moldura já fica acima das abas ao vivo.
 * Nada precisa congelar ou esconder a página: apenas avisamos o Rust onde estão os painéis
 * .glass para o compositor aplicar Gaussian blur na GPU atrás deles em 60/120 fps.
 */
/* Nenhum painel precisa se registrar aqui: tudo que é `.glass` ou tem `backdrop-filter: blur()` em qualquer
 * CSS é achado sozinho. O Chromium desfoca o HTML atrás do painel; as páginas ao vivo (aba e WhatsApp) ficam
 * em outra camada, e o mesmo desfoque é repetido lá pela GPU. Regra: vidro novo = `.glass` ou backdrop-filter. */
const alphaOf = (c) => {
  if (c === 'transparent') return 0;
  const m = c.match(/\/\s*([\d.]+%?)\s*\)$/) || c.match(/^rgba\((?:[^,]+,){3}\s*([\d.]+)\)$/);
  return m ? parseFloat(m[1]) / (m[1].endsWith('%') ? 100 : 1) : 1;
};
const BlurSync = {
  rafId: 0, until: 0, lastSig: '', sel: '', sheets: -1, wait: 0,
  /* Seletores com desfoque, lidos das próprias folhas de estilo. */
  selector() {
    if (this.sheets === document.styleSheets.length) return this.sel;
    this.sheets = document.styleSheets.length;
    const out = new Set(['.glass']);
    const walk = (rules) => {
      for (const r of rules) {
        if (r.selectorText && /blur\(/.test(r.style.backdropFilter) && !r.selectorText.includes('::')) out.add(r.selectorText);
        if (r.cssRules?.length) walk(r.cssRules);
      }
    };
    for (const s of document.styleSheets) try { walk(s.cssRules); } catch { this.sheets = -1; /* ainda carregando */ }
    return (this.sel = [...out].join(','));
  },
  /* Áreas com página ao vivo por baixo da moldura. */
  live() {
    const out = [];
    if (!body.classList.contains('home') && !body.classList.contains('internal-view')) out.push($('#stage').getBoundingClientRect());
    const wa = typeof WhatsappUI !== 'undefined' && WhatsappUI.pageBelow();
    if (wa) out.push(wa);
    return out;
  },
  /* Painéis visíveis: { el, r, a: opacidade, blur, alpha }. */
  panels() {
    const css = new Map();
    const style = (el) => { let s = css.get(el); if (!s) css.set(el, s = getComputedStyle(el)); return s; };
    const out = [], seen = new Map();
    for (const el of document.querySelectorAll(this.selector())) {
      if (!el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
      const r = el.getBoundingClientRect();
      if (r.width <= 1 || r.height <= 1) continue;
      const cs = style(el);
      const alpha = alphaOf(cs.backgroundColor);
      const bare = alpha < .02 && cs.backgroundImage === 'none'; // vidro esvaziado de propósito (gaveta sob a moldura)
      const blur = parseFloat(cs.backdropFilter.match(/blur\(([\d.]+)px/)?.[1] || (el.classList.contains('glass') && !bare ? 26 : 0));
      let a = parseFloat(cs.opacity), covered = alpha >= .985;
      for (let p = el.parentElement; p && p !== body; p = p.parentElement) {
        const ps = style(p);
        a *= parseFloat(ps.opacity);
        // Dentro de fundo opaco, ou de um vidro que já desfoca pelo menos igual.
        if (alphaOf(ps.backgroundColor) >= .985 || seen.get(p) >= blur) covered = true;
      }
      seen.set(el, covered ? 0 : blur);
      out.push({ el, r, a, blur: covered ? 0 : blur, radius: parseFloat(cs.borderTopLeftRadius) || 0 });
    }
    return out;
  },
  flush() {
    const wa = typeof WhatsappUI !== 'undefined' && WhatsappUI.isOpen();
    let rects = [];
    if (wa || this.live().length) {
      const all = this.panels();
      if (wa) WhatsappUI.occlude(all);
      const live = this.live();
      const over = (r) => live.some((l) => r.left < l.right && r.right > l.left && r.top < l.bottom && r.bottom > l.top);
      rects = all.filter((p) => p.blur > 0 && p.a > .01 && over(p.r))
        .map(({ r, a, blur, radius }) => ({ x: r.left, y: r.top, w: r.width, h: r.height, r: radius, a, b: blur }));
    }
    const sig = rects.map((r) => `${Math.round(r.x * 2)},${Math.round(r.y * 2)},${Math.round(r.w * 2)},${Math.round(r.h * 2)},${Math.round(r.r)},${Math.round(r.a * 50)},${r.b}`).join('|');
    if (sig === this.lastSig) return;
    this.lastSig = sig;
    send({ t: 'blurRects', rects });
  },
  /* Algo mudou na interface: confere uma vez, no máximo a cada 80 ms. */
  soon() { this.wait ||= setTimeout(() => { this.wait = 0; this.flush(); }, 80); },
  kick(ms = 260) {
    this.until = Math.max(this.until, performance.now() + ms);
    if (this.rafId) return;
    const step = () => {
      this.rafId = 0;
      this.flush();
      if (performance.now() < this.until) this.rafId = requestAnimationFrame(step);
    };
    this.rafId = requestAnimationFrame(step);
  },
};
window.syncBlur = (ms = 240) => BlurSync.kick(ms);
new MutationObserver(() => BlurSync.soon()).observe(body, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'hidden', 'style'] });
// Painel entrando, saindo ou andando: acompanha quadro a quadro até a animação acabar.
for (const ev of ['transitionrun', 'animationstart']) {
  document.addEventListener(ev, (e) => { if (e.target.matches?.(BlurSync.selector())) BlurSync.kick(320); }, { passive: true });
}

const Overlay = {
  on: false, closeTimer: 0,
  need() {
    return !!Pop.cur
      || (typeof DiscordUI !== 'undefined' && (DiscordUI.isFloatingOpen() || DiscordUI.isLightboxOpen() || DiscordUI.isMiniProfileOpen()))
      || (typeof WhatsappUI !== 'undefined' && (WhatsappUI.isFloatingOpen() || WhatsappUI.isLightboxOpen()))
      || (typeof AiUI !== 'undefined' && (AiUI.isFloatingOpen() || AiUI.isLightboxOpen()))
      || (typeof VaultUI !== 'undefined' && VaultUI.isOpen())
      || Onboarding.isOpen();
  },
  sync({ focusPage = true } = {}) {
    if (this.need()) this.open('dim');
    else this.close({ focusPage });
  },
  open(mode = 'dim') {
    if (this.closeTimer) { clearTimeout(this.closeTimer); this.closeTimer = 0; }
    if (!this.on) {
      this.on = true;
      send({ t: 'overlay', on: true });
    }
    body.classList.toggle('stage-dim', mode === 'blur');
    BlurSync.kick(280);
  },
  close({ instant = false, focusPage = true } = {}) {
    body.classList.remove('stage-dim');
    if (this.need()) { BlurSync.kick(200); return; }
    if (!this.on) return;
    this.on = false;
    clearTimeout(this.closeTimer);
    const done = () => {
      this.closeTimer = 0;
      if (this.on || this.need()) return;
      send({ t: 'overlay', on: false, focusPage });
      BlurSync.lastSig = '';
      BlurSync.flush();
    };
    if (instant) done();
    else {
      BlurSync.kick(160);
      this.closeTimer = setTimeout(done, 130);
    }
  },
};

/* gerenciador de pop-ups: um por vez */
const Pop = {
  cur: null,
  show(el, { mode = 'dim', anchor = null, onClose = null, onKey = null, scrim = true, focus = null, align = 'left' } = {}) {
    this.hide({ keepOverlay: true, silent: true });
    const ro = new ResizeObserver(() => BlurSync.kick(80));
    const cur = { el, onClose, onKey, ro };
    this.cur = cur;
    $('#scrim').classList.toggle('on', scrim);
    el.classList.add('pop');
    $('#layers').append(el);
    placeAt(el, anchor, align);
    ro.observe(el);
    Overlay.open(mode);
    requestAnimationFrame(() => {
      if (this.cur !== cur) return;
      el.classList.add('in');
      BlurSync.kick(260);
    });
    if (!el.hasAttribute('tabindex')) el.tabIndex = -1;
    if (focus) focus(); else el.focus({ preventScroll: true });
  },
  /** O Tab dá a volta dentro do painel aberto, sem escapar para o navegador atrás dele. */
  tab(e) {
    const el = this.cur?.el, at = document.activeElement;
    if (!el || e.defaultPrevented || e.ctrlKey || e.altKey || UI._dd) return;
    const l = $$('button, a[href], input, textarea, [contenteditable="true"], [tabindex]', el).filter((x) => x.tabIndex >= 0 && !x.disabled && x.getClientRects().length);
    if (!l.length) { e.preventDefault(); return; }
    const out = at === el || !el.contains(at);
    if (out || at === (e.shiftKey ? l[0] : l.at(-1))) { e.preventDefault(); (e.shiftKey ? l.at(-1) : l[0]).focus(); }
  },
  hide({ keepOverlay = false, instant = false, silent = false, focusPage = true } = {}) {
    UI.closeDropdown(true);
    if (!this.cur) { if (!keepOverlay) Overlay.close({ instant, focusPage }); return; }
    const { el, onClose, ro } = this.cur;
    this.cur = null;
    ro?.disconnect();
    el.classList.remove('in'); el.classList.add('out');
    setTimeout(() => { el.remove(); BlurSync.flush(); }, instant ? 0 : 140);
    $('#scrim').classList.remove('on');
    onClose && onClose();
    if (!keepOverlay) Overlay.close({ instant, focusPage });
    else BlurSync.kick(160);
    if (!silent && !instant) Sound.play('shut');
  },
};
function placeAt(el, anchor, align) {
  const W = innerWidth, H = innerHeight;
  el.style.visibility = 'hidden'; el.style.left = '0px'; el.style.top = '0px';
  const r = el.getBoundingClientRect();
  let x, y;
  if (!anchor) { x = (W - r.width) / 2; y = Math.max(60, (H - r.height) / 2.6); }
  else if (anchor.nodeType) {
    const a = anchor.getBoundingClientRect();
    x = align === 'right' ? a.right - r.width : align === 'center' ? a.left + a.width / 2 - r.width / 2 : a.left;
    y = a.bottom + 6;
    if (align === 'side') { x = a.right + 8; y = a.top; }
  } else { x = anchor.x; y = anchor.y; }
  el.style.left = clamp(x, 8, W - r.width - 8) + 'px';
  el.style.top = clamp(y, 8, H - r.height - 8) + 'px';
  el.style.visibility = '';
}
$('#scrim').addEventListener('mousedown', () => Pop.hide());
addEventListener('keydown', (e) => { if (e.key === 'Tab') Pop.tab(e); });

/* ───────────────────────────── modelo de abas ───────────────────────────── */

function rt(t) { // campos de execução (não persistidos)
  if (!t._rt) t._rt = { live: false, loading: false, audio: false, muted: false, back: false, fwd: false, blocked: 0, zoom: 1, crashed: false, shieldOff: false };
  return t._rt;
}
function touchMru(ws, id) { ws.mru = [id, ...ws.mru.filter((x) => x !== id)].slice(0, 200); }
function pinnedCount(ws) { return ws.tabs.filter((i) => S.tabs[i]?.pinned).length; }

function newTab(url = '', { activate = true, after = null, ws = null, silent = false, vol } = {}) {
  const w = ws ? S.ws.find((x) => x.id === ws) : curWs();
  const id = 't' + S.seq++;
  const internal = isInternalUrl(url);
  const t = { id, url: url || '', title: internal ? internalTitle(url) : (url ? hostOf(url) : 'Nova aba'), fav: '', pinned: false, ws: w.id, vol: normVol(vol) };
  S.tabs[id] = t;
  if (after && S.tabs[after]?.group && S.tabs[after].ws === w.id) t.group = S.tabs[after].group;
  let idx = after ? w.tabs.indexOf(after) + 1 : w.tabs.length;
  idx = Math.max(idx, pinnedCount(w));
  if (idx <= 0 || idx > w.tabs.length) idx = after ? w.tabs.length : w.tabs.length;
  w.tabs.splice(idx, 0, id);
  if (url && !internal) { rt(t).live = true; rt(t).born = true; rt(t).loading = true; send({ t: 'nav', id, url, show: false, vol: t.vol }); }
  if (!silent) Sound.play('pop');
  if (activate) activate_(id); else { touchMru(w, id); w.mru.push(w.mru.shift()); render(); }
  save('session');
  return t;
}

function activate_(id, { sound = false } = {}) {
  const t = S.tabs[id]; if (!t) return;
  if (t.ws !== S.activeWs) return switchWs(t.ws, id);
  const ws = curWs();
  if (ws.active !== id && sound) Sound.play('tick');
  if (ws.active !== id) $('#status').classList.remove('on');
  ws.active = id;
  rt(t).zz = false; // o motor acorda a aba ao mostrá-la
  touchMru(ws, id);
  syncStage();
  render();
  scrollTabIntoView(id);
  save('session');
}

function rememberClosed(t, max = 25) {
  if (!t.url || t.aiPrivate) return;
  S.closed.unshift({ url: t.url, title: t.title, fav: t.fav, ws: t.ws, vol: t.vol });
  S.closed.length = Math.min(S.closed.length, max);
}
/** Aba aberta só para um link que virou download: não tem página para mostrar. O download continua sem ela. */
function dropEmptyTab(id) {
  const t = S.tabs[id];
  if (t && rt(t).born && !t.pinned && !t.aiPrivate) closeTab(id, { sound: false, keep: false });
}

function closeTab(id, { sound = true, keep = true } = {}) {
  const t = S.tabs[id]; if (!t) return;
  const ws = wsOf(t);
  if (keep) rememberClosed(t);
  Split.drop(id); Thumbs.forget(id); if (TabCard.id === id) TabCard.hide();
  if (rt(t).live) send({ t: 'close', id });
  const pos = ws.tabs.indexOf(id);
  ws.tabs = ws.tabs.filter((x) => x !== id);
  ws.mru = ws.mru.filter((x) => x !== id);
  delete S.tabs[id];
  if (ws.active === id) ws.active = ws.mru.find((x) => ws.tabs.includes(x)) || ws.tabs[Math.min(pos, ws.tabs.length - 1)] || null;
  if (sound) Sound.play('close');
  if (!ws.tabs.length && ws.id === S.activeWs) { newTab('', { silent: true }); return; }
  if (ws.id === S.activeWs) syncStage();
  render();
  save('session');
}

function reopenClosed() {
  const c = S.closed.shift(); if (!c) { Sound.play('error'); return; }
  const target = S.ws.some((w) => w.id === c.ws) ? c.ws : S.activeWs;
  if (target !== S.activeWs) switchWs(target);
  newTab(c.url, { activate: true, vol: c.vol });
}

function go(url, t = activeTab()) {
  if (!url) return;
  // Magnet não é página: abre a janela do torrent e a aba fica onde estava.
  if (/^magnet:/i.test(url)) { DownloadsUI.add(url); return; }
  if (!t) t = newTab('', { silent: true });
  revokeBrowser(t);
  t.url = url;
  const r = rt(t);
  r.crashed = false;
  if (isInternalUrl(url)) {
    t.title = internalTitle(url);
    t.fav = '';
    r.loading = false;
    if (t.id === curWs().active) syncStage();
    render();
    save('session');
    return;
  }
  if (!t.title || t.title === 'Nova aba' || t.title === 'Downloads' || t.title === 'Configurações') t.title = hostOf(url);
  r.loading = true;
  send({ t: 'nav', id: t.id, url, show: t.id === curWs().active, vol: t.vol });
  r.live = true;
  if (t.id === curWs().active) syncStage();
  render();
  save('session');
}

function togglePin(id) {
  unfreezeTabs();
  const t = S.tabs[id]; const ws = wsOf(t);
  ws.tabs = ws.tabs.filter((x) => x !== id);
  t.pinned = !t.pinned;
  delete t.group;
  ws.tabs.splice(t.pinned ? pinnedCount(ws) : pinnedCount(ws), 0, id);
  Sound.play('toggle'); render(); save('session');
}

function moveTabToWs(id, wsId, { quiet = false } = {}) {
  const t = S.tabs[id]; if (!t || t.ws === wsId) return;
  Split.drop(id); delete t.group;
  revokeBrowser(t);
  const from = wsOf(t), to = S.ws.find((w) => w.id === wsId);
  from.tabs = from.tabs.filter((x) => x !== id);
  from.mru = from.mru.filter((x) => x !== id);
  if (from.active === id) from.active = from.mru.find((x) => from.tabs.includes(x)) || from.tabs[0] || null;
  t.ws = wsId; t.pinned = false;
  to.tabs.push(id); touchMru(to, id); to.mru.push(to.mru.shift());
  if (!to.active) to.active = id;
  if (from.id === S.activeWs) {
    if (!from.tabs.length) newTab('', { silent: true });
    else syncStage();
  }
  if (quiet) return;
  Sound.play('whoosh');
  toast(`Aba movida para ${to.icon} ${to.name}`);
  render(); save('session');
}

function toggleMute(id) {
  const t = S.tabs[id]; if (!t) return;
  if (rt(t).managed) return toast('Interrompa o acesso da IA antes de ativar o som');
  const r = rt(t); r.muted = !r.muted;
  send({ t: 'mute', id, v: r.muted });
  Sound.play('toggle'); render();
}

const tabVol = (t) => t.vol ?? 1;
const volLabel = (t) => (rt(t).muted ? 0 : Math.round(tabVol(t) * 100)) + '%';
function setTabVol(id, v, keep) {
  const t = S.tabs[id]; if (!t) return;
  const r = rt(t);
  if (r.managed) return;
  v = clamp(Math.round(v * 100) / 100, 0, 1);
  t.vol = normVol(v);
  if (r.muted) { r.muted = false; send({ t: 'mute', id, v: false }); }
  send({ t: 'volume', id, v, keep });
  const el = tabEls.get(id); if (el) updateTabEl(el, t);
  renderAddress();
  if (keep) save('session');
}

/* controle vertical de volume de uma aba; `anchor` = botão da barra ou da própria aba */
function volumePanel(id, anchor) {
  const t = S.tabs[id]; if (!t || !t.url || isInternalUrl(t.url)) return;
  if (rt(t).managed) return toast('Interrompa o acesso da IA antes de ativar o som');
  const val = h('span.vol-val');
  const range = UI.slider({ value: tabVol(t), vertical: true, width: 130, label: 'Volume da aba', onInput: (v) => { setTabVol(id, v, false); sync(); }, onChange: (v) => { setTabVol(id, v, true); sync(); } });
  const mute = UI.iconButton(I.vol, { label: 'Silenciar aba', size: 'sm', onClick: () => { toggleMute(id); sync(); } });
  function sync() {
    const m = rt(t).muted;
    val.textContent = volLabel(t);
    mute.replaceChildren(svg(m || !tabVol(t) ? I.mute : I.vol));
    mute.setAttribute('aria-label', m ? 'Ativar som' : 'Silenciar aba');
    range.set(m ? 0 : tabVol(t));
  }
  let wheelT = 0;
  const el = h('div.glass.vol-panel', { onwheel: (e) => {
    e.preventDefault();
    setTabVol(id, (rt(t).muted ? 0 : tabVol(t)) + (e.deltaY < 0 ? 0.05 : -0.05), false); sync();
    clearTimeout(wheelT); wheelT = setTimeout(() => setTabVol(id, tabVol(t), true), 200);
  } }, val, range, mute);
  sync();
  Pop.show(el, { mode: 'dim', anchor, align: 'center', focus: () => range.focus() });
  Sound.play('open');
}

/* ───────────────────────────── espaços ───────────────────────────── */

function switchWs(id, tabId = null) {
  const ws = S.ws.find((w) => w.id === id); if (!ws) return;
  const changed = id !== S.activeWs;
  S.activeWs = id;
  if (tabId) { ws.active = tabId; touchMru(ws, tabId); }
  if (!ws.active || !S.tabs[ws.active]) ws.active = ws.mru.find((x) => ws.tabs.includes(x)) || ws.tabs[0] || null;
  if (!ws.tabs.length) { newTab('', { silent: true, ws: id }); }
  if (changed) {
    Sound.play('switch');
    const strip = settings.orientation === 'side' ? $('#vtab-list') : $('#tabstrip');
    strip.animate([{ opacity: 0, transform: settings.orientation === 'side' ? 'translateX(-6px)' : 'translateY(3px)' }, { opacity: 1, transform: 'none' }], { duration: 150, easing: 'cubic-bezier(.2,.8,.2,1)' });
  }
  syncStage(); render(); save('session');
}

function createWs(name, icon) {
  const id = 'w' + (S.wseq = (S.wseq || S.ws.length + 1) + 1);
  S.ws.push({ id, name: name || 'Novo espaço', icon: icon || '✦', active: null, mru: [], tabs: [] });
  switchWs(id);
  return id;
}

function deleteWs(id, mode, target) {
  if (S.ws.length <= 1) return;
  const ws = S.ws.find((w) => w.id === id);
  for (const tid of [...ws.tabs]) {
    if (mode === 'move') moveTabToWs(tid, target);
    else { const t = S.tabs[tid]; rememberClosed(t, 25 + ws.tabs.length); if (rt(t).live) send({ t: 'close', id: tid }); delete S.tabs[tid]; }
  }
  S.ws = S.ws.filter((w) => w.id !== id);
  if (S.activeWs === id) switchWs(mode === 'move' ? target : S.ws[0].id);
  render(); save('session');
}

/* ───────────────────────────── palco ───────────────────────────── */

let lastShow = null;
function syncStage() {
  const t = activeTab();
  const r = t && rt(t);
  const home = !t || !t.url;
  const internal = !!(t && isInternalUrl(t.url));
  const isDl = internal && isDownloadsUrl(t.url), isSet = internal && !isDl;
  body.classList.toggle('home', home);
  body.classList.toggle('internal-view', internal);
  body.classList.toggle('downloads-view', isDl);
  const entered = isSet && !body.classList.contains('settings-view');
  body.classList.toggle('settings-view', isSet);
  $('#crash').hidden = !(r && r.crashed && !internal);
  const pair = !t || home || internal || r.crashed ? null : Split.live(t);
  Split.frame(pair, t);
  let msg;
  if (!t || home || internal || r.crashed) msg = { t: 'show', id: '' };
  else { msg = { t: 'show', id: t.id, url: t.url, vol: t.vol }; r.live = true; }
  if (pair) {
    const o = rt(pair.o);
    msg.split = { l: pair.l, r: pair.r, k: pair.k, url: pair.o.url };
    if (!o.live) { o.live = true; if (pair.o.vol !== undefined) setTimeout(() => send({ t: 'volume', id: pair.o.id, v: pair.o.vol, keep: true })); }
    o.zz = false;
  }
  const key = msg.id + '|' + (msg.url || '');
  if (key !== lastShow || msg.id) { lastShow = key; send(msg); }
  body.classList.toggle('loading', !!(r && r.loading && !home && !internal));
  if (home) { renderHome(); Ascii.kick(); }
  else { Ascii.pause?.(); }
  if (isDl && typeof DownloadsUI !== 'undefined') DownloadsUI.renderPage();
  if (isSet) entered ? SettingsUI.enter() : SettingsUI.renderPage();
  Reader.check(t);
  renderAddress();
}

/* ───────────────────────────── renderização das abas ───────────────────────────── */

const tabEls = new Map(); // id → elemento (na orientação atual)
let tabOrient = null;

function buildTabEl(t, vertical) {
  const el = h(vertical ? 'div.vtab' : 'div.tab', { role: 'tab', dataset: { id: t.id } },
    h('span.favslot'),
    h('span.t-title'),
    h('button.t-audio', { 'aria-label': 'Volume da aba', onmousedown: (e) => e.stopPropagation(), onclick: (e) => { e.stopPropagation(); volumePanel(t.id, e.currentTarget); } }),
    h('button.t-close', { 'aria-label': 'Fechar aba', onmousedown: (e) => e.stopPropagation(), onclick: (e) => { e.stopPropagation(); closeTabAnimated(t.id, true); } }, svg(I.x)),
  );
  el.addEventListener('pointerdown', (e) => onTabPointerDown(e, el, vertical));
  el.addEventListener('auxclick', (e) => { if (e.button === 1) { e.preventDefault(); closeTabAnimated(el.dataset.id, true); } });
  el.addEventListener('contextmenu', (e) => { e.preventDefault(); tabMenu(el.dataset.id, { x: e.clientX, y: e.clientY }); });
  el.addEventListener('mouseenter', () => TabCard.over(el, vertical));
  el.addEventListener('mouseleave', () => TabCard.hide());
  return el;
}

function updateTabEl(el, t) {
  const r = rt(t);
  const ws = wsOf(t);
  el.classList.toggle('active', ws && ws.active === t.id);
  el.classList.toggle('pinned', !!t.pinned && !el.classList.contains('vtab'));
  const g = Groups.of(t), sp = Split.of(t.id);
  if (g) el.dataset.gc = g.color; else delete el.dataset.gc;
  el.classList.toggle('shut', !!g?.shut && ws.active !== t.id);
  const near = sp && Math.abs(ws.tabs.indexOf(sp.l) - ws.tabs.indexOf(sp.r)) === 1;
  el.classList.toggle('sp-l', !!near && sp.l === t.id); el.classList.toggle('sp-r', !!near && sp.r === t.id);
  el.classList.toggle('audible', r.audio && !r.muted);
  const quiet = !!t.url && t.vol !== undefined && !r.managed;
  el.classList.toggle('muted', r.muted || quiet);
  el.classList.toggle('zz', !!r.zz && !(ws && ws.active === t.id));
  el.setAttribute('aria-selected', ws && ws.active === t.id ? 'true' : 'false');
  const title = (r.shared ? 'IA · Compartilhada · ' : r.managed ? 'IA · ' : '') + (t.url ? (t.title || hostOf(t.url)) : 'Nova aba');
  const te = el.querySelector('.t-title'); if (te.textContent !== title) te.textContent = title;
  const sig = `${t.fav}|${t.url ? 1 : 0}|${r.loading}|${hostOf(t.url)}`;
  if (el._sig !== sig) { el._sig = sig; el.querySelector('.favslot').replaceChildren(favEl(t.fav, t.url, t.title, r.loading && !!t.url)); }
  const au = el.querySelector('.t-audio');
  const off = r.muted || t.vol === 0;
  const asig = r.muted || r.audio || quiet ? (off ? 'm' : 'a') + volLabel(t) : '';
  if (au._s !== asig) { au._s = asig; au.replaceChildren(...(asig ? [svg(off ? I.mute : I.vol), h('span', null, volLabel(t))] : [])); }
}

/* Fechando com o mouse, as larguras ficam travadas até o cursor sair da faixa: a próxima aba
 * desliza para baixo do ponteiro e dá para fechar várias seguidas (igual Chrome/Brave). */
let frozenW = 0;
const TAB_W = 220, TAB_GAP = 2; // --w e gap do #tabstrip
function freezeTabs(closing) {
  if (settings.orientation === 'side' || S.tabs[closing.dataset.id]?.pinned) return;
  const els = $$('#tabstrip .tab').filter((e) => !e.classList.contains('leaving') && !S.tabs[e.dataset.id]?.pinned);
  if (!frozenW) {
    frozenW = closing.getBoundingClientRect().width;
    for (const e of els) { e.style.transition = 'none'; e.style.flex = `0 0 ${frozenW}px`; }
    void closing.offsetWidth; // aplica sem animar
    for (const e of els) e.style.transition = '';
  }
  // Fechou a última: as que sobram crescem para a borda direita continuar sob o cursor.
  const n = els.length - 1;
  if (n > 0 && els[n] === closing) {
    frozenW = Math.max(frozenW, Math.min(TAB_W, ((n + 1) * frozenW + TAB_GAP) / n));
    for (const e of els.slice(0, n)) e.style.flex = `0 0 ${frozenW}px`;
  }
}
function unfreezeTabs() {
  if (!frozenW) return;
  frozenW = 0;
  for (const e of $$('#tabstrip .tab')) e.style.flex = '';
}
$('#tabstrip').addEventListener('pointerleave', unfreezeTabs);
// Botão do meio em lista rolável ligaria a rolagem automática do Chromium.
for (const s of ['#tabstrip', '#vtab-list']) $(s).addEventListener('mousedown', (e) => { if (e.button === 1) e.preventDefault(); }, true);

function closeTabAnimated(id, mouse = false) {
  const el = tabEls.get(id);
  Tip.hide();
  if (el && mouse) freezeTabs(el);
  if (el && !settings.reduceMotion) {
    el.style.setProperty('--w', el.getBoundingClientRect().width + 'px');
    el.classList.add('leaving');
    tabEls.delete(id);
    setTimeout(() => el.remove(), 220);
  }
  closeTab(id);
}

function renderTabs() {
  const vertical = settings.orientation === 'side';
  if (tabOrient !== vertical) {
    for (const el of tabEls.values()) el.remove();
    tabEls.clear(); tabOrient = vertical;
    $('#tabstrip').replaceChildren(); $('#vtab-list').replaceChildren();
  }
  const list = vertical ? $('#vtab-list') : $('#tabstrip');
  const ws = curWs();
  Groups.tidy(ws);
  const ids = ws.tabs.filter((i) => S.tabs[i]);
  const keep = new Set(ids);
  for (const [id, el] of tabEls) if (!keep.has(id)) { el.remove(); tabEls.delete(id); }
  let prev = null, vsep = null;
  // Abas saindo ficam no lugar enquanto encolhem; não contam na ordem.
  const skip = (n) => { while (n?.classList?.contains('leaving')) n = n.nextSibling; return n; };
  if (ids.some((id) => !tabEls.has(id))) unfreezeTabs();
  const pins = pinnedCount(ws), heads = new Set();
  ids.forEach((id, i) => {
    const t = S.tabs[id];
    const g = Groups.of(t);
    if (g && !heads.has(g.id)) {
      heads.add(g.id);
      const head = groupEl(ws, g, vertical), at = skip(prev ? prev.nextSibling : list.firstChild);
      if (at !== head) list.insertBefore(head, at);
      prev = head;
    }
    let el = tabEls.get(id);
    const fresh = !el;
    if (fresh) { el = buildTabEl(t, vertical); tabEls.set(id, el); }
    updateTabEl(el, t);
    const want = skip(prev ? prev.nextSibling : list.firstChild);
    if (want !== el) list.insertBefore(el, want);
    prev = el;
    if (vertical && i === pins - 1 && pins > 0 && ids.length > pins) {
      let sep = skip(el.nextSibling);
      if (!sep || !sep.classList?.contains('vsep')) { sep = h('div.vsep'); list.insertBefore(sep, skip(el.nextSibling)); }
      prev = vsep = sep;
    }
    if (fresh && !settings.reduceMotion && renderTabs.ready) {
      el.classList.add('entering');
      requestAnimationFrame(() => requestAnimationFrame(() => el.classList.remove('entering')));
    }
  });
  for (const [gid, el] of groupEls) if (!heads.has(gid)) { el.remove(); groupEls.delete(gid); }
  // remove separadores órfãos
  for (const s of $$('.vsep', list)) if (s !== vsep) s.remove();
  if (!vertical) {
    let nb = $('#tabstrip .newtab-btn');
    if (!nb) nb = h('button.ib.newtab-btn', { 'aria-label': 'Nova aba', onclick: () => { newTab(''); openOmni(''); } }, svg(I.plus));
    if (list.lastChild !== nb) list.append(nb);
  }
  renderTabs.ready = true;
}

function scrollTabIntoView(id) {
  const el = tabEls.get(id); if (!el) return;
  el.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: settings.reduceMotion ? 'auto' : 'smooth' });
}

$('#tabstrip').addEventListener('wheel', (e) => {
  if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) { $('#tabstrip').scrollLeft += e.deltaY; e.preventDefault(); }
}, { passive: false });

/* arrastar abas: reordenar e soltar sobre um espaço */
function onTabPointerDown(e, el, vertical) {
  if (e.button !== 0 || e.target.closest('button')) return;
  const id = el.dataset.id;
  const start = vertical ? e.clientY : e.clientX;
  let dragging = false, overWs = null;
  const list = el.parentElement;
  const rect0 = el.getBoundingClientRect();
  const grab = start - (vertical ? rect0.top : rect0.left);
  TabCard.hide();
  Thumbs.grab(activeTab());
  activate_(id, { sound: true });
  let half = null;
  const move = (ev) => {
    const p = vertical ? ev.clientY : ev.clientX;
    if (!dragging) {
      if (Math.abs(p - start) < 5) return;
      dragging = true; el.classList.add('dragging'); el.setPointerCapture(e.pointerId); Tip.hide();
    }
    // posição natural (sem transform) do elemento
    const natural = vertical ? el.offsetTop - list.scrollTop + list.getBoundingClientRect().top : el.offsetLeft - list.scrollLeft + list.getBoundingClientRect().left;
    const sibs = [...list.children].filter((x) => (x.classList.contains('tab') || x.classList.contains('vtab')) && x !== el && !x.classList.contains('leaving'));
    const pos = p - grab;
    const size = vertical ? el.offsetHeight : el.offsetWidth;
    const center = pos + size / 2;
    let target = null;
    for (const s of sibs) {
      const r = s.getBoundingClientRect();
      const mid = vertical ? r.top + r.height / 2 : r.left + r.width / 2;
      if (center < mid) { target = s; break; }
    }
    const t = S.tabs[id];
    // Fixadas ficam sempre antes das comuns: quem passa do limite para na fronteira.
    const free = sibs.find((s) => !S.tabs[s.dataset.id]?.pinned) || null;
    if (t.pinned ? !target || target !== free && !S.tabs[target.dataset.id]?.pinned : target && S.tabs[target.dataset.id]?.pinned) target = free;
    const currentNext = (() => { let n = el.nextSibling; while (n && !(n.classList?.contains('tab') || n.classList?.contains('vtab'))) n = n.nextSibling; return n; })();
    if (target !== currentNext) {
      // FLIP: anima os vizinhos deslocados
      const before = new Map(sibs.map((s) => [s, s.getBoundingClientRect()]));
      list.insertBefore(el, target || (vertical ? null : $('#tabstrip .newtab-btn')));
      for (const s of sibs) {
        const a = before.get(s), b = s.getBoundingClientRect();
        const d = vertical ? a.top - b.top : a.left - b.left;
        if (d) s.animate([{ transform: `translate${vertical ? 'Y' : 'X'}(${d}px)` }, { transform: 'none' }], { duration: 160, easing: 'cubic-bezier(.2,.8,.2,1)' });
      }
    }
    const nat2 = vertical ? el.offsetTop - list.scrollTop + list.getBoundingClientRect().top : el.offsetLeft - list.scrollLeft + list.getBoundingClientRect().left;
    el.style.transform = `translate${vertical ? 'Y' : 'X'}(${pos - nat2}px)`;
    void natural;
    half = Split.drag(id, ev.clientX, ev.clientY);
    // sobre um espaço?
    const hit = document.elementFromPoint(ev.clientX, ev.clientY)?.closest('.ws');
    if (hit !== overWs) { overWs?.classList.remove('drop'); overWs = hit && hit.dataset.id !== S.tabs[id].ws ? hit : null; overWs?.classList.add('drop'); }
  };
  const up = () => {
    removeEventListener('pointermove', move); removeEventListener('pointerup', up); removeEventListener('pointercancel', up);
    if (!dragging) return;
    el.classList.remove('dragging');
    el.style.transform = '';
    if (half) { Split.dropAt(id, half); return; }
    if (overWs) { overWs.classList.remove('drop'); moveTabToWs(id, overWs.dataset.id); return; }
    const ws = curWs();
    Groups.settle(id, el);
    const order = [...list.children].filter((x) => x.dataset?.id && S.tabs[x.dataset.id]).map((x) => x.dataset.id);
    ws.tabs = order.concat(ws.tabs.filter((x) => !order.includes(x)));
    Sound.play('tick');
    render(); save('session');
  };
  addEventListener('pointermove', move); addEventListener('pointerup', up); addEventListener('pointercancel', up);
}

/* ───────────────────────────── lateral de espaços ───────────────────────────── */

function renderRail() {
  const list = $('#ws-list');
  const els = new Map($$('.ws', list).map((e) => [e.dataset.id, e]));
  let prev = null;
  for (const w of S.ws) {
    let el = els.get(w.id);
    if (!el) {
      el = h('button.ws', { role: 'tab', dataset: { id: w.id } });
      el.addEventListener('click', () => switchWs(w.id));
      el.addEventListener('contextmenu', (e) => { e.preventDefault(); wsMenu(w.id, { x: e.clientX, y: e.clientY }); });
      el.addEventListener('mouseenter', () => { const ww = S.ws.find((x) => x.id === el.dataset.id); ww && Tip.show(el, `${ww.name} · ${ww.tabs.length} aba${ww.tabs.length === 1 ? '' : 's'}`, 'side'); });
      el.addEventListener('mouseleave', () => Tip.hide());
    }
    els.delete(w.id);
    const isEmoji = /\p{Extended_Pictographic}|✦/u.test(w.icon || '');
    const sig = w.icon + '|' + w.name;
    if (el._sig !== sig) { el._sig = sig; el.replaceChildren(isEmoji ? h('span.emo', null, w.icon) : (w.icon || w.name[0] || '•').toUpperCase(), h('span.dot')); }
    el.classList.toggle('active', w.id === S.activeWs);
    el.setAttribute('aria-selected', w.id === S.activeWs);
    el.setAttribute('aria-label', w.name);
    el.classList.toggle('audible', w.tabs.some((i) => S.tabs[i] && rt(S.tabs[i]).audio && !rt(S.tabs[i]).muted));
    const want = prev ? prev.nextSibling : list.firstChild;
    if (want !== el) list.insertBefore(el, want);
    prev = el;
  }
  for (const el of els.values()) el.remove();
}

/* ───────────────────────────── barra de endereço ───────────────────────────── */

function renderAddress() {
  const t = activeTab(), r = t && rt(t);
  const internal = !!(t && isInternalUrl(t.url));
  const omni = $('#omni');
  $('#b-back').disabled = !(r && r.back) || internal;
  $('#b-fwd').disabled = !(r && r.fwd) || internal;
  $('#b-reload').disabled = !(t && t.url) || internal;
  const star = $('#b-star');
  star.classList.toggle('on', !!t && !internal && isBookmarked(t.url));
  star.style.display = t && t.url && !internal ? '' : 'none';
  const z = $('#o-zoom');
  z.classList.toggle('on', !!r && !internal && Math.abs(r.zoom - 1) > 0.01);
  z.textContent = r ? Math.round(r.zoom * 100) + '%' : '';
  const sh = $('#b-shield');
  const host = t && t.url && !internal ? hostOf(t.url) : '';
  const off = !settings.shield;
  sh.classList.toggle('on', !off && !!host);
  sh.classList.toggle('off', off);
  const n = !internal && r ? r.blocked : 0;
  const vb = $('#b-vol');
  const silent = !!host && (r.muted || t.vol === 0);
  vb.disabled = !host;
  vb.classList.toggle('on', !!host && (r.muted || t.vol !== undefined));
  vb.setAttribute('aria-label', host ? `Volume da aba: ${volLabel(t)}` : 'Volume da aba');
  if (vb._s !== silent) { vb._s = silent; vb.replaceChildren(svg(silent ? I.mute : I.vol)); }
  const badge = $('#shield-count');
  badge.textContent = n > 99 ? '99+' : n;
  badge.classList.toggle('show', false);
  if (typeof GeoUI !== 'undefined') GeoUI.syncButton();
  Reader.paint(t);
  if (omni.classList.contains('editing')) return;
  const d = $('#o-display');
  if (!t || !t.url) { omni.classList.add('blank'); d.innerHTML = '<span class="ph">Pesquise ou digite um endereço</span>'; return; }
  omni.classList.remove('blank');
  if (internal) { omni.classList.remove('insecure'); d.innerHTML = `<span class="host">${escapeHtml(t.url)}</span>`; return; }
  const u = parseUrl(t.url);
  omni.classList.toggle('insecure', !!u && u.protocol === 'http:' && !/^(localhost|127\.)/.test(u.hostname));
  if (!u || !/^https?:$/.test(u.protocol)) { d.textContent = t.url; return; }
  if (isSearchUrl(t.url)) {
    const q = u.searchParams.get('q');
    if (q) { d.innerHTML = `<span class="host">${escapeHtml(q)}</span> <span>— ${escapeHtml(hostOf(t.url))}</span>`; return; }
  }
  const rest = (u.pathname === '/' ? '' : u.pathname) + u.search + u.hash;
  d.innerHTML = `<span class="host">${escapeHtml(u.hostname.replace(/^www\./, ''))}</span><span>${escapeHtml(safeDecode(rest).slice(0, 300))}</span>`;
}

function render() {
  renderTabs();
  renderRail();
  renderAddress();
}

/* ───────────────────────────── paleta (endereço + comandos) ───────────────────────────── */

const Pal = { el: null, items: [], sel: 0, allSpaces: false, open: false, q: '' };

function openOmni(prefill, { quiet = false } = {}) {
  TabCard.hide();
  const t = activeTab();
  const omni = $('#omni'), input = $('#o-input');
  const was = omni.classList.contains('editing');
  Tip.hide();
  omni.classList.add('editing');
  input.value = prefill != null ? prefill : (t && t.url) || '';
  input.focus();
  input.select();
  if (quiet) { omni.setAttribute('aria-expanded', 'false'); return; }
  if (!was) Sound.play('open');
  showOmniSuggestions();
}
function showOmniSuggestions(event) {
  const omni = $('#omni'), input = $('#o-input');
  omni.setAttribute('aria-expanded', 'true');
  Pal.allSpaces = false;
  updatePalette(event);
  if (!Pal.open) {
    Pal.open = true;
    Pal.el = h('div.glass#palette', { role: 'listbox', onmousedown: (e) => e.preventDefault() });
    const a = $('#omni').getBoundingClientRect();
    Pop.show(Pal.el, {
      mode: 'blur', scrim: false, anchor: { x: a.left - 6, y: a.bottom + 6 },
      onClose: () => { Pal.open = false; closeOmniUi(); },
      focus: () => input.focus(),
    });
    Pal.el.style.width = Math.min(Math.max(a.width + 12, 560), innerWidth - 24) + 'px';
    placeAt(Pal.el, { x: a.left - 6, y: a.bottom + 6 });
    drawPalette();
  }
}
function closeOmniUi() {
  const omni = $('#omni');
  omni.classList.remove('editing');
  omni.setAttribute('aria-expanded', 'false');
  renderAddress();
}
function closeOmni({ instant = false, focusPage = true } = {}) {
  if (Pal.open) Pop.hide({ instant });
  else closeOmniUi();
  if (focusPage) setTimeout(() => send({ t: 'focusPage' }), instant ? 0 : 180);
}

const COMMANDS = [
  { n: 'Nova aba', k: 'Ctrl+T', i: I.plus, run: () => { newTab(''); setTimeout(() => openOmni(''), 30); } },
  { n: 'Nova janela anônima', k: 'Ctrl+Shift+N', i: I.incognito, run: () => newIncognito() },
  { n: 'Novo espaço', i: I.space, run: () => wsDialog() },
  { n: 'Reabrir aba fechada', k: 'Ctrl+Shift+T', i: I.undo, run: reopenClosed },
  { n: 'Fechar aba', k: 'Ctrl+W', i: I.x, run: () => activeTab() && closeTabAnimated(activeTab().id) },
  { n: 'Dividir a tela / separar', k: 'Ctrl+Shift+E', i: ICONS.columns, run: () => Split.toggle() },
  { n: 'Agrupar a aba / tirar do grupo', k: 'Ctrl+Shift+G', i: ICONS.folderPlus, run: () => handleCombo(Keys.now('group') || 'ctrl+shift+g') },
  { n: 'Agrupar as abas por site', i: ICONS.folder, run: () => Groups.bySite() },
  { n: 'Modo leitura', k: 'F9', i: ICONS.bookOpen, run: () => Reader.toggle() },
  { n: 'Perguntar à IA sobre esta página', k: 'Ctrl+Shift+Q', i: I.ai, run: () => Page.ask() },
  { n: 'Resumir esta página com IA', i: I.ai, run: () => Page.ask(activeTab(), 'summary') },
  { n: 'Guardar em Ler depois', k: 'Ctrl+Shift+L', i: ICONS.bookmark, run: () => activeTab() && Later.add(activeTab().url, activeTab().title, activeTab().fav) },
  { n: 'Ler depois (abrir a lista)', i: ICONS.bookmark, run: () => Later.panel() },
  { n: 'Personalizar a página inicial', i: ICONS.image, run: () => Home.panel() },
  { n: 'Atalhos de teclado', i: ICONS.keyboard, run: () => SettingsUI.open('atalhos') },
  { n: 'Novidades desta versão', i: I.star, run: () => News.panel() },
  { n: 'Salvar um backup', i: ICONS.archive, run: () => Backup.panel() },
  { n: 'Restaurar um backup', i: ICONS.archive, run: () => Backup.pick() },
  { n: 'Histórico', k: 'Ctrl+H', i: I.hist, run: () => historyPanel() },
  { n: 'Favoritos', k: 'Ctrl+Shift+O', i: I.star, run: () => bookmarksPanel() },
  { n: 'Extensões', i: ICONS.puzzle, run: () => ExtUI.panel() },
  { n: 'Barra de favoritos (mostrar / esconder)', k: 'Ctrl+Shift+B', i: I.star, run: () => BmBar.toggle() },
  { n: 'Limpar dados de navegação', i: I.trash, run: () => clearDataPanel() },
  { n: 'Buscas com atalho', i: I.search, run: () => enginesPanel() },
  { n: 'Vídeo em janela flutuante (Picture-in-Picture)', i: I.full, run: () => activeTab()?.url && send({ t: 'pip', id: activeTab().id }) },
  { n: 'Traduzir página para português', i: I.globe, run: () => /^https?:/.test(activeTab()?.url || '') && translatePage(activeTab()) },
  { n: 'Importar de outro navegador', i: I.download, run: () => ImportUI.panel() },
  { n: 'Downloads', k: 'Ctrl+J', i: I.download, run: () => typeof DownloadsUI !== 'undefined' && DownloadsUI.openManager() },
  { n: 'Discord (abrir / fechar)', k: 'Ctrl+Shift+D', i: I.discord, run: () => typeof DiscordUI !== 'undefined' && DiscordUI.toggle() },
  { n: 'Cofre de senhas e autenticador', i: ICONS.lock, run: () => VaultUI.toggle() },
  { n: 'Área de IA (abrir / fechar)', k: 'Ctrl+Shift+A', i: I.ai, run: () => typeof AiUI !== 'undefined' && AiUI.toggle() },
  { n: 'Comparar modelos de IA', i: I.ai, run: () => AiUI.go('compare') },
  { n: 'Biblioteca de prompts', i: I.ai, run: () => AiUI.go('library', 'prompts') },
  { n: 'Uso das IAs', i: I.ai, run: () => AiUI.go('library', 'usage') },
  { n: 'WhatsApp (abrir / fechar)', k: 'Ctrl+Shift+W', i: I.whatsapp, run: () => typeof WhatsappUI !== 'undefined' && WhatsappUI.toggle() },
  { n: 'Configurações', k: 'Ctrl+,', i: I.cog, run: () => SettingsUI.open() },
  { n: 'Guardar esta página nos Documentos', i: ICONS.book, run: () => { const t = activeTab(); if (/^https?:/.test(t?.url || '')) send({ t: 'docPage', id: t.id }); else toast('Abra uma página da web primeiro'); } },
  { n: 'Print rápido (copia na hora)', k: 'PrtSc', i: I.capture, run: () => send({ t: 'capture', quick: true }) },
  { n: 'Capturar e editar', k: 'Shift+PrtSc', i: I.edit, run: () => send({ t: 'capture' }) },
  { n: 'Seletor de cor (conta-gotas)', k: 'Win+C', i: I.picker, run: () => send({ t: 'capture', mode: 'color' }) },
  { n: 'Painel de cores', i: I.picker, run: () => send({ t: 'picker' }) },
  { n: 'Baixar vídeo do link copiado', i: I.download, run: () => send({ t: 'dlClip' }) },
  { n: 'Desempenho e memória', i: I.chip, run: () => perfPanel() },
  { n: 'Abas na lateral / no topo', k: 'Ctrl+B', i: I.side, run: () => toggleOrientation() },
  { n: 'Modo foco', k: 'Ctrl+Shift+S', i: I.focus, run: () => toggleFocus() },
  { n: 'Tela cheia', k: 'F11', i: I.full, run: () => send({ t: 'fullscreen' }) },
  { n: 'Fixar / desafixar aba', i: I.pin, run: () => activeTab() && togglePin(activeTab().id) },
  { n: 'Silenciar / ativar som da aba', k: 'Ctrl+Shift+M', i: I.mute, run: () => activeTab() && toggleMute(activeTab().id) },
  { n: 'Localizar na página', k: 'Ctrl+F', i: I.find, run: () => openFind() },
  { n: 'Imprimir', k: 'Ctrl+P', i: I.print, run: () => activeTab() && send({ t: 'print', id: activeTab().id }) },
  { n: 'Ferramentas do desenvolvedor', k: 'F12', i: I.code, run: () => activeTab() && send({ t: 'devtools', id: activeTab().id }) },
  { n: 'Ligar / desligar sons', i: I.sound, run: () => { settings.sounds = !settings.sounds; save('settings'); toast(settings.sounds ? 'Sons ligados' : 'Sons desligados'); Sound.play('toggle'); } },
  { n: 'Tema claro / escuro', i: I.bolt, run: () => { const dark = body.classList.contains('dark'); settings.theme = dark ? 'light' : 'dark'; applyAppearance(); save('settings'); } },
];

function frecency(e, now) {
  const age = (now - e.ts) / 3.6e6; // horas
  const rec = age < 4 ? 100 : age < 24 ? 70 : age < 24 * 7 ? 50 : age < 24 * 30 ? 30 : 10;
  return rec * Math.log2(2 + (e.n || 1));
}

function completeAddress(input, prefix, ranked, tabs) {
  // Só o domínio. Um vídeo ou documento visitado não deve virar o destino padrão.
  const candidates = ranked.map(([, e]) => e.u).concat(tabs.map(x => x.url), bookmarks.map(b => b.u));
  let best;
  for (const url of candidates) {
    const offset = url.startsWith('https://') ? 8 : url.startsWith('http://') ? 7 : 0;
    if (!offset || !(url.startsWith(prefix, offset) || url.startsWith('www.' + prefix, offset))) continue;
    const u = parseUrl(url);
    if (!u || u.username || u.password) continue;
    const host = prefix.startsWith('www.') ? u.host : u.host.replace(/^www\./, '');
    if (!host.startsWith(prefix)) continue;
    if (host === prefix) return;
    if (!best) best = { host, url: u.origin };
  }
  if (!best) return;
  input.setRangeText(best.host.slice(prefix.length), prefix.length, prefix.length, 'select');
  return { kind: 'go', url: best.url };
}

function updatePalette(event) {
  const input = $('#o-input');
  const q = input.value;
  Pal.q = q;
  const ql = q.trim().toLowerCase();
  const out = [];
  const seen = new Set();
  const now = Date.now();
  const t = activeTab();
  const matchT = (s) => s && s.toLowerCase().includes(ql);
  const tabsPool = (Pal.allSpaces || ql.startsWith('@') ? Object.values(S.tabs) : curWs().tabs.map((i) => S.tabs[i])).filter((x) => x && x.url);
  const qq = ql.startsWith('@') ? ql.slice(1).trim() : ql;
  const m = (s) => s && s.toLowerCase().includes(qq);
  if (!ql) {
    const mru = curWs().mru.map((i) => S.tabs[i]).filter((x) => x && x.url && x !== t).slice(0, 4);
    if (mru.length) { out.push({ head: 'Abas recentes' }); for (const x of mru) { out.push({ kind: 'tab', tab: x }); seen.add(x.url); } }
    const recent = history.filter((e) => !seen.has(e.u)).slice(0, 6);
    if (recent.length) { out.push({ head: 'Visitados recentemente' }); for (const e of recent) out.push({ kind: 'hist', e }); }
    out.push({ head: 'Ações' });
    for (const c of COMMANDS.slice(0, 4)) out.push({ kind: 'cmd', c });
  } else {
    // Usa o texto original (URLs diferenciam maiúsculas: IDs do Drive, YouTube…), nunca o `qq` em minúsculas.
    const raw = q.trim().replace(/^@\s*/, '');
    const url = resolveInput(raw || q);
    const direct = url && !isSearchUrl(url);
    const eng = engineMatch(q);
    if (eng) out.push(eng);
    if (!ql.startsWith('@')) out.push(direct ? { kind: 'go', url } : { kind: 'search', q: q.trim() });
    Suggest.ask(q, direct);
    if (!direct && !ql.startsWith('@') && !BOOT.incognito && /\S\s+\S/.test(q)) out.push({ kind: 'ask', q: q.trim() });
    if (Suggest.q === q.trim()) for (const s of Suggest.list.filter((s) => s.toLowerCase() !== ql).slice(0, 5)) out.push({ kind: 'search', q: s, sug: true });
    const tabs = tabsPool.filter((x) => m(x.title) || m(x.url)).slice(0, 5);
    for (const x of tabs) { out.push({ kind: 'tab', tab: x }); seen.add(x.url); }
    const bms = bookmarks.filter((b) => !seen.has(b.u) && (m(b.t) || m(b.u))).slice(0, 4);
    for (const b of bms) { out.push({ kind: 'bm', b }); seen.add(b.u); }
    const hs = [];
    for (const e of history) {
      if (seen.has(e.u)) continue;
      const host = hostOf(e.u);
      let s = 0;
      if (host.startsWith(qq)) s += 300; else if (m(host)) s += 120;
      if (m(e.t)) s += 80;
      if (!s && e.u.toLowerCase().includes(qq)) s += 40;
      if (!s) continue;
      hs.push([s + frecency(e, now), e]);
      if (hs.length > 400) break;
    }
    hs.sort((a, b) => b[0] - a[0]);
    if (event?.inputType === 'insertText' && !event.isComposing && /^[a-z0-9.-]+$/i.test(q)
        && input.selectionStart === q.length && input.selectionEnd === q.length) {
      const completion = completeAddress(input, ql, hs, tabsPool);
      if (completion) out.unshift(completion);
    }
    for (const [, e] of hs.slice(0, 6)) out.push({ kind: 'hist', e });
    const cmds = COMMANDS.filter((c) => matchT(c.n)).slice(0, 4);
    for (const c of cmds) out.push({ kind: 'cmd', c });
    if (direct && !ql.startsWith('@')) out.push({ kind: 'search', q: q.trim() });
  }
  Pal.items = out;
  Pal.sel = out.findIndex((x) => !x.head);
  drawPalette();
}

function drawPalette() {
  if (!Pal.el) return;
  const qq = Pal.q.trim().toLowerCase().replace(/^@\s*/, '');
  const rows = Pal.items.map((it, idx) => {
    if (it.head) return h('div.sg-head', null, it.head);
    let icon, title, sub = '', tag = '';
    if (it.kind === 'go') { icon = svg(I.globe); title = it.url.replace(/^https:\/\//, ''); tag = 'Abrir'; }
    else if (it.kind === 'eng') { icon = svg(I.search); title = it.q; sub = '— ' + it.e.n; tag = it.e.k; }
    else if (it.kind === 'search') { icon = svg(I.search); title = it.q; sub = it.sug ? '' : '— ' + (SEARCH[settings.search] || SEARCH.google).name; tag = it.sug ? '' : 'Pesquisar'; }
    else if (it.kind === 'ask') { icon = svg(I.ai); title = it.q; sub = '— perguntar à IA'; tag = 'Área de IA'; }
    else if (it.kind === 'tab') {
      icon = favEl(it.tab.fav, it.tab.url, it.tab.title); title = it.tab.title || hostOf(it.tab.url); sub = hostOf(it.tab.url);
      const w = wsOf(it.tab); tag = w && w.id !== S.activeWs ? `${w.icon} ${w.name}` : 'Ir para a aba';
    }
    else if (it.kind === 'bm') { icon = favEl(it.b.f, it.b.u, it.b.t); title = it.b.t || hostOf(it.b.u); sub = it.b.u.replace(/^https?:\/\/(www\.)?/, ''); tag = '★'; }
    else if (it.kind === 'hist') { icon = favEl(it.e.f, it.e.u, it.e.t); title = it.e.t || hostOf(it.e.u); sub = it.e.u.replace(/^https?:\/\/(www\.)?/, ''); }
    else if (it.kind === 'cmd') { icon = svg(it.c.i); title = it.c.n; sub = ''; tag = it.c.k || 'Comando'; }
    const row = h('div.sg' + (idx === Pal.sel ? '.sel' : ''), { role: 'option', 'aria-selected': idx === Pal.sel },
      icon.classList?.contains('fav') ? icon : h('span.si', null, icon),
      h('span.st', { html: markMatch(title, qq) }),
      h('span.su', { html: markMatch(sub, qq) }),
      tag ? h('span.tag', null, tag) : null);
    row.addEventListener('mousemove', () => { if (Pal.sel !== idx) { Pal.sel = idx; for (const [j, r] of [...Pal.el.querySelectorAll('[role=option]')].entries()) r.classList.toggle('sel', r === row); } });
    row.addEventListener('click', (e) => choosePalette(it, e));
    return row;
  });
  const foot = h('div.pal-foot', null,
    h('span', null, h('kbd', null, '↑↓'), ' navegar'),
    h('span', null, h('kbd', null, 'Enter'), ' abrir'),
    h('span', null, h('kbd', null, 'Alt+Enter'), ' nova aba'),
    h('span', null, h('kbd', null, '@'), ' todas as abas'),
    h('span', { style: 'margin-left:auto' }, h('kbd', null, 'Esc'), ' fechar'));
  Pal.el.replaceChildren(...rows, foot);
}

function choosePalette(it, e = {}) {
  if (!it) {
    const url = resolveInput($('#o-input').value);
    if (!url) return;
    it = isSearchUrl(url) ? { kind: 'search', q: $('#o-input').value.trim() } : { kind: 'go', url };
  }
  const inNew = e.altKey || e.ctrlKey && e.key === 'Enter';
  const open = (url) => { if (inNew) newTab(url); else go(url); };
  closeOmni({ instant: true, focusPage: it.kind !== 'cmd' && it.kind !== 'ask' });
  switch (it.kind) {
    case 'go': open(it.url); break;
    case 'search': open(searchUrl(it.q)); break;
    case 'eng': open(engineUrl(it.e, it.q)); break;
    case 'ask': AiUI.ask({ text: it.q, now: true }); break;
    case 'tab': activate_(it.tab.id, { sound: true }); break;
    case 'bm': open(it.b.u); break;
    case 'hist': open(it.e.u); break;
    case 'cmd': setTimeout(() => it.c.run(), 20); break;
  }
}

$('#omni').addEventListener('mousedown', (e) => {
  if (e.target.closest('button') || e.target.id === 'o-zoom') return;
  if (e.target.closest('#o-lock')) { e.preventDefault(); SitePanel.open(); return; }
  if (!$('#omni').classList.contains('editing')) { e.preventDefault(); openOmni(); }
});
$('#o-zoom').addEventListener('click', () => { const t = activeTab(); if (t) send({ t: 'zoom', id: t.id, v: 1 }); });
$('#o-input').addEventListener('input', (e) => {
  if (Pal.open) updatePalette(e);
  else showOmniSuggestions(e);
});
$('#o-input').addEventListener('keydown', (e) => {
  if (e.isComposing || e.keyCode === 229) return;
  const sel = (d) => {
    const n = Pal.items.length; if (!n) return;
    let i = Pal.sel;
    do { i = (i + d + n) % n; } while (Pal.items[i].head);
    Pal.sel = i; drawPalette();
    Pal.el?.querySelector('.sg.sel')?.scrollIntoView({ block: 'nearest' });
  };
  if (e.key === 'ArrowDown') { e.preventDefault(); sel(1); }
  else if (e.key === 'ArrowUp') { e.preventDefault(); sel(-1); }
  else if (e.key === 'Enter') { e.preventDefault(); const it = Pal.items[Pal.sel]; choosePalette(e.shiftKey ? null : it, e); }
  else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeOmni(); }
});
$('#o-input').addEventListener('blur', () => setTimeout(() => {
  if (document.activeElement !== $('#o-input') && $('#omni').classList.contains('editing')) closeOmni({ focusPage: false });
}, 60));

/* ───────────────────────────── página inicial ───────────────────────────── */

let clockTimer = 0;
function renderHome() {
  const home = $('#home');
  const now = new Date();
  const hr = now.getHours();
  const greet = hr < 5 ? 'Boa madrugada' : hr < 12 ? 'Bom dia' : hr < 18 ? 'Boa tarde' : 'Boa noite';
  const tiles = Home.tiles();
  const clock = h('div.h-clock', null, now.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' }));
  home.replaceChildren(...[
    Ascii.mount(home),
    Home.bg(home),
    Home.get('clock') ? clock : '',
    BOOT.incognito ? h('div.h-inc', null,
      h('div.h-inc-ico', { html: I.incognito }),
      h('div.h-inc-t', null, 'Você está em uma janela anônima'),
      h('div.h-inc-s', null, 'Histórico, cookies, logins e dados de sites somem quando esta janela fechar. Favoritos e downloads salvos continuam. Sites, sua rede e seu provedor ainda podem ver o que você acessa.'))
      : Home.get('greet') ? h('div.h-greet', null, Home.get('name') ? `${greet}, ${Home.get('name')}.` : `${greet}.`) : h('div', { style: 'height:28px' }),
    h('div.h-search', { onmousedown: (e) => { e.preventDefault(); openOmni(''); } }, svg(I.search), 'Pesquise ou digite um endereço', h('kbd', null, Keys.label('Ctrl+L').replace(/\+/g, ' '))),
    tiles.length ? h('div.h-grid', null, tiles.map((x) => h('button.h-tile', { onclick: () => go(x.u), title: x.u },
      h('span.ti', null, favEl(x.f, x.u, x.t)), h('span.tl', null, x.t || hostOf(x.u))))) : '',
    Home.lists(),
    Home.get('hints') ? h('div.h-hint', null,
      h('span', null, h('kbd', null, Keys.label('Ctrl+K').replace(/\+/g, ' ')), ' comandos'),
      h('span', null, h('kbd', null, 'Ctrl Tab'), ' trocar aba'),
      h('span', null, h('kbd', null, 'Alt 1-9'), ' espaços'),
      h('span', null, h('kbd', null, Keys.label('Ctrl+B').replace(/\+/g, ' ')), ' abas na lateral')) : '',
    News.card(),
    BOOT.incognito ? '' : h('button.ib.h-edit', { type: 'button', 'aria-label': 'Personalizar a página inicial', title: 'Personalizar a página inicial', onclick: () => Home.panel() }, svg(ICONS.pencil)),
  ].filter((x) => x !== ''));
  clearInterval(clockTimer);
  clockTimer = setInterval(() => {
    if (!body.classList.contains('home')) { clearInterval(clockTimer); return; }
    clock.textContent = new Date().toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
  }, 15000);
}

/* ───────────────────────────── menus ───────────────────────────── */

function menu(items, anchor, { align = 'left', mode = 'dim' } = {}) {
  const el = h('div.glass.menu', { role: 'menu', tabindex: '-1' });
  const actionable = [];
  for (const it of items) {
    if (!it) continue;
    if (it === '-') { el.append(h('div.msep')); continue; }
    if (it.el) { el.append(it.el); continue; }
    const mi = h('div.mi' + (it.danger ? '.danger' : ''), { role: 'menuitem', tabindex: '-1' },
      it.icon ? svg(it.icon) : h('span', { style: 'width:16px' }), h('span', null, it.label), it.key && Keys.label(it.key) ? h('span.mk', null, Keys.label(it.key)) : null);
    mi.addEventListener('click', () => { Sound.play('click'); if (it.keep) { it.run(); return; } Pop.hide({ instant: !!it.instant }); setTimeout(() => it.run(), it.instant ? 0 : 10); });
    mi.addEventListener('mousemove', () => { actionable.forEach((x) => x.classList.toggle('sel', x === mi)); });
    actionable.push(mi);
    el.append(mi);
  }
  let sel = -1;
  Pop.show(el, {
    mode, anchor, align, onKey: (e) => {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        sel = (sel + (e.key === 'ArrowDown' ? 1 : -1) + actionable.length) % actionable.length;
        actionable.forEach((x, i) => x.classList.toggle('sel', i === sel)); return true;
      }
      if (e.key === 'Enter' && sel >= 0) { actionable[sel].click(); return true; }
    },
  });
  Sound.play('open');
}

function tabMenu(id, at) {
  const t = S.tabs[id]; if (!t) return;
  const r = rt(t);
  const others = S.ws.filter((w) => w.id !== t.ws);
  menu([
    { label: 'Nova aba à direita', icon: I.plus, run: () => { const w = wsOf(t); newTab('', { after: id, ws: w.id }); openOmni(''); } },
    (r.shared || r.managed) && { label: 'DevTools IA', icon: I.ai, run: () => DevPanel.open(t) },
    (r.shared || r.managed) && { label: 'Interromper acesso da IA', icon: I.ai, run: () => { revokeBrowser(t); renderTabs(); } },
    t.url && { label: 'Recarregar', icon: I.reload, key: 'Ctrl+R', run: () => send({ t: 'reload', id }) },
    t.url && { label: 'Duplicar', icon: I.dup, run: () => newTab(t.url, { after: id }) },
    { label: t.pinned ? 'Desafixar' : 'Fixar aba', icon: I.pin, run: () => togglePin(id) },
    !r.managed && { label: r.muted ? 'Ativar som' : 'Silenciar aba', icon: r.muted ? I.vol : I.mute, run: () => toggleMute(id) },
    Split.of(id) ? { label: 'Separar a tela dividida', icon: ICONS.columns, run: () => Split.undo(id) }
      : Split.can(t) && (wsOf(t).active !== id && Split.can(S.tabs[wsOf(t).active]) ? { label: 'Dividir a tela com esta aba', icon: ICONS.columns, run: () => Split.make(wsOf(t).active, id) } : { label: 'Dividir a tela…', icon: ICONS.columns, run: () => Split.pick(t) }),
    t.group ? { label: 'Tirar do grupo', icon: ICONS.undo, run: () => Groups.remove(id) } : { label: 'Novo grupo com esta aba', icon: ICONS.folderPlus, run: () => Groups.create([id]) },
    (wsOf(t).groups || []).some((g) => g.id !== t.group) && { label: 'Mover para um grupo…', icon: ICONS.folder, run: () => menu(wsOf(t).groups.filter((g) => g.id !== t.group).map((g) => ({ label: g.name || `Grupo ${GROUP_COLORS[g.color].toLowerCase()}`, icon: ICONS.folder, run: () => Groups.add(id, g.id) })), at) },
    { label: 'Mover para outro espaço…', icon: I.move, run: () => moveMenu(id, at) },
    /^https?:/.test(t.url || '') && { label: 'Ler depois', icon: ICONS.bookmark, run: () => Later.add(t.url, t.title, t.fav) },
    t.url && { label: 'Copiar endereço', icon: I.copy, run: () => { navigator.clipboard.writeText(t.url); toast('Endereço copiado'); } },
    /^https?:/.test(t.url || '') && { label: 'Guardar nos Documentos', icon: ICONS.book, run: () => send({ t: 'docPage', id }) },
    '-',
    { label: 'Fechar aba', icon: I.x, key: 'Ctrl+W', run: () => closeTabAnimated(id) },
    wsOf(t).tabs.length > 1 && { label: 'Fechar outras abas', icon: I.trash, danger: true, run: () => { for (const x of [...wsOf(t).tabs]) if (x !== id && !S.tabs[x].pinned) closeTab(x, { sound: false }); Sound.play('close'); activate_(id); } },
  ], at);
  void others;
}
function moveMenu(id, at) {
  const t = S.tabs[id];
  menu([
    ...S.ws.filter((w) => w.id !== t.ws).map((w) => ({ label: `${w.icon}  ${w.name}`, run: () => moveTabToWs(id, w.id) })),
    '-',
    { label: 'Novo espaço…', icon: I.space, run: () => wsDialog(null, (wid) => moveTabToWs(id, wid)) },
  ], at);
}
function wsMenu(id, at) {
  const w = S.ws.find((x) => x.id === id);
  const i = S.ws.indexOf(w);
  menu([
    { label: 'Renomear e ícone…', icon: I.edit, run: () => wsDialog(id) },
    i > 0 && { label: 'Mover para cima', icon: '<path d="M10 15V5M5.5 9.5L10 5l4.5 4.5"/>', run: () => { S.ws.splice(i, 1); S.ws.splice(i - 1, 0, w); render(); save('session'); } },
    i < S.ws.length - 1 && { label: 'Mover para baixo', icon: '<path d="M10 5v10M5.5 10.5L10 15l4.5-4.5"/>', run: () => { S.ws.splice(i, 1); S.ws.splice(i + 1, 0, w); render(); save('session'); } },
    S.ws.length > 1 && '-',
    S.ws.length > 1 && { label: 'Excluir espaço…', icon: I.trash, danger: true, run: () => wsDeleteDialog(id) },
  ], at, { align: 'side' });
}

function mainMenu() {
  const t = activeTab(), r = t && rt(t);
  const zoomVal = h('span.val', null, Math.round((r ? r.zoom : 1) * 100) + '%');
  const setZoom = (d) => {
    if (!t || !r) return;
    const steps = [0.25, 0.33, 0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3, 4, 5];
    let i = steps.findIndex((s) => s >= r.zoom - 0.001);
    i = d === 0 ? steps.indexOf(1) : clamp(i + d, 0, steps.length - 1);
    r.zoom = steps[i]; zoomVal.textContent = Math.round(r.zoom * 100) + '%';
    send({ t: 'zoom', id: t.id, v: r.zoom }); renderAddress(); Sound.play('click');
  };
  const zoomRow = h('div.mrow', null, svg(I.search), h('span.lbl', { style: 'margin-left:10px' }, 'Zoom'),
    h('button.ib.sm', { onclick: () => setZoom(-1), 'aria-label': 'Diminuir zoom' }, svg('<path d="M5 10h10"/>')),
    zoomVal,
    h('button.ib.sm', { onclick: () => setZoom(1), 'aria-label': 'Aumentar zoom' }, svg(I.plus)),
    h('button.ib.sm', { onclick: () => setZoom(0), 'aria-label': 'Restaurar zoom' }, svg(I.full)));
  menu([
    { label: 'Nova aba', icon: I.plus, key: 'Ctrl+T', run: () => { newTab(''); openOmni(''); } },
    { label: 'Nova janela anônima', icon: I.incognito, key: 'Ctrl+Shift+N', run: newIncognito },
    { label: 'Novo espaço', icon: I.space, run: () => wsDialog() },
    S.closed.length && { label: 'Reabrir aba fechada', icon: I.undo, key: 'Ctrl+Shift+T', run: reopenClosed },
    '-',
    t && t.url && { el: zoomRow },
    t && t.url && { label: 'Localizar na página', icon: I.find, key: 'Ctrl+F', run: openFind },
    t && t.url && { label: 'Imprimir…', icon: I.print, key: 'Ctrl+P', run: () => send({ t: 'print', id: t.id }) },
    t && /^https?:/.test(t.url) && { label: 'Traduzir para português', icon: I.globe, run: () => translatePage(t) },
    t && /^https?:/.test(t.url) && { label: 'Modo leitura', icon: ICONS.bookOpen, key: 'F9', run: () => Reader.toggle(t) },
    t && /^https?:/.test(t.url) && !BOOT.incognito && { label: 'Perguntar à IA sobre a página', icon: I.ai, key: 'Ctrl+Shift+Q', run: () => Page.ask(t) },
    t && t.url && { label: Split.of(t.id) ? 'Separar a tela dividida' : 'Dividir a tela…', icon: ICONS.columns, key: 'Ctrl+Shift+E', run: () => Split.toggle() },
    t && t.url && { label: 'Vídeo em janela flutuante', icon: I.full, run: () => send({ t: 'pip', id: t.id }) },
    t && t.url && '-',
    { label: 'Histórico', icon: I.hist, key: 'Ctrl+H', run: historyPanel },
    { label: 'Favoritos', icon: I.star, key: 'Ctrl+Shift+O', run: () => bookmarksPanel() },
    !BOOT.incognito && { label: 'Ler depois', icon: ICONS.bookmark, run: () => Later.panel() },
    !BOOT.incognito && { label: settings.bmBar ? 'Esconder barra de favoritos' : 'Mostrar barra de favoritos', icon: I.star, key: 'Ctrl+Shift+B', run: () => BmBar.toggle() },
    { label: 'Limpar dados…', icon: I.trash, run: clearDataPanel },
    { label: 'Extensões', icon: ICONS.puzzle, run: () => ExtUI.panel() },
    { label: 'Downloads', icon: I.download, key: 'Ctrl+J', run: () => typeof DownloadsUI !== 'undefined' && DownloadsUI.openManager() },
    { label: settings.orientation === 'side' ? 'Abas no topo' : 'Abas na lateral', icon: settings.orientation === 'side' ? I.topb : I.side, key: 'Ctrl+B', run: toggleOrientation },
    { label: settings.focus ? 'Sair do modo foco' : 'Modo foco', icon: I.focus, key: 'Ctrl+Shift+S', run: toggleFocus },
    { label: settings.sounds ? 'Desligar sons' : 'Ligar sons', icon: settings.sounds ? I.sound : I.mute, run: () => { settings.sounds = !settings.sounds; save('settings'); Sound.play('toggle'); } },
    '-',
    { label: 'Capturar e editar', icon: I.capture, key: sysStatus.prt && settings.capPrtSc ? 'Shift+PrtSc' : 'Alt+Shift+S', run: () => send({ t: 'capture' }) },
    { label: 'Baixar vídeo copiado', icon: I.download, run: () => send({ t: 'dlClip' }) },
    { label: 'Seletor de cor', icon: I.picker, key: sysStatus.prt !== false && settings.colorKey ? 'Win+C' : null, run: () => send({ t: 'capture', mode: 'color' }) },
    { label: 'Desempenho e memória', icon: I.chip, run: perfPanel },
    t && t.url && { label: 'Ferramentas do desenvolvedor', icon: I.code, key: 'F12', run: () => send({ t: 'devtools', id: t.id }) },
    { label: 'Configurações', icon: I.cog, key: 'Ctrl+,', run: () => SettingsUI.open() },
    { label: 'Sair do Solas', icon: I.exit, run: () => quit(true) },
  ], $('#b-menu'), { align: 'right' });
}

/* ───────────────────────────── painéis ───────────────────────────── */

function sheet(title, content, { width = 560, onClose } = {}) {
  const el = h('div.glass.sheet', { role: 'dialog', 'aria-label': title, style: `width:${width}px` },
    h('div.sheet-h', null, h('h2', null, title), h('button.ib.sm', { 'aria-label': 'Fechar', onclick: () => Pop.hide() }, svg(I.x))),
    h('div.sheet-b', null, content));
  Pop.show(el, { mode: 'blur', onClose });
  Sound.play('open');
  return el;
}

function addressPanel() {
  const box = h('div');
  addressPanel.recv = (items) => box.replaceChildren(...(items.length
    ? items.map((a) => UI.row(a.name || a.label, a.name ? a.label : null, UI.iconButton(ICONS.trash, { label: 'Apagar', onClick: () => send({ t: 'addrDelete', addr: a.id }) })))
    : [UI.empty('Nenhum endereço salvo. Eles vêm junto quando você importa de outro navegador.')]));
  sheet('Endereços', [box, UI.note('Ficam criptografados neste PC. O site só recebe os dados quando você clica no endereço.')], { width: 480, onClose: () => { addressPanel.recv = null; } });
  send({ t: 'addrList' });
}

/* núcleo residente: bandeja, atalhos globais, captura */
const sysStatus = { prt: null, alt: true, autostart: !!BOOT.autostart, dir: '' };
function syncSys() {
  send({ t: 'sys', bgRun: settings.bgRun, capPrtSc: settings.capPrtSc, capSave: settings.capSave, colorKey: settings.colorKey,
    dlWatch: settings.dlWatch, dlFx: settings.dlFx, dlQ: settings.dlQ, autoUpdate: settings.autoUpdate !== false,
    dl: settings.dl || {}, sounds: settings.sounds, volume: settings.volume, dark: !body.classList.contains('light') });
}
function syncPower() { send({ t: 'power', suspend: settings.suspendBg, eco: settings.autoEco }); }

function syncShield() {
  send({ t: 'shieldGlobal', on: settings.shield });
  save('settings');
}

function openUbo(page) { if (uboId) { Pop.hide({ instant: true }); newTab(`chrome-extension://${uboId}/${page || 'dashboard.html'}`); } }

function shieldPanel() {
  const t = activeTab(); if (!t || !t.url) return;
  const host = parseUrl(t.url)?.hostname || '';
  const active = settings.shield;
  const el = h('div.glass.shield-panel', null,
    h('div.sp-top', null, h('div.sp-ico' + (active ? '' : '.off'), null, svg(I.shield)),
      h('div', null, h('h3', null, active ? 'uBlock Origin ativo' : 'Bloqueio desligado'), h('p', null, host.replace(/^www\./, '')))),
    UI.row('Bloquear anúncios', 'uBlock Origin em todas as abas', UI.toggle(settings.shield, (v) => { settings.shield = v; syncShield(); renderAddress(); send({ t: 'reload', id: t.id }); })),
    UI.row('Liberar este site', 'Abre o painel do uBlock (aba “Sites confiáveis”)', UI.button('Painel', { disabled: !uboId, onClick: () => openUbo('dashboard.html#whitelist.html') })),
    UI.row('Travou carregando?', 'Limpa o cache do site e recarrega (o login continua)', UI.button('Consertar', { icon: I.reload, onClick: () => { Pop.hide({ instant: true }); send({ t: 'fixSite', id: t.id }); toast('Limpando o cache do site…'); } })),
    h('div.dlg-actions', null, h('button.btn.primary', { onclick: () => { Pop.hide({ instant: true }); send({ t: 'reload', id: t.id }); } }, 'Recarregar página')));
  Pop.show(el, { mode: 'dim', anchor: $('#b-shield'), align: 'right' });
  Sound.play('open');
}

function wsDialog(id = null, after = null) {
  const w = id ? S.ws.find((x) => x.id === id) : null;
  const EMO = ['✦', '💼', '📚', '🏠', '🎮', '🎨', '🎵', '💡', '🚀', '🌿', '☕', '🛒', '✈️', '💬', '📈', '🧪', '🎬', '📝', '🔥', '🌙', '⚡', '🧭', '🍀', '💎'];
  let icon = w ? w.icon : EMO[(S.ws.length) % EMO.length];
  const nameF = UI.field({ value: w ? w.name : '', placeholder: 'Nome do espaço' });
  const name = nameF.input;
  const grid = h('div.emoji-grid', null, EMO.map((e) => {
    const b = h('button' + (e === icon ? '.on' : ''), null, e);
    b.addEventListener('click', () => { icon = e; $$('button', grid).forEach((x) => x.classList.toggle('on', x === b)); Sound.play('tick'); });
    return b;
  }));
  const ok = () => {
    const n = name.value.trim() || (w ? w.name : 'Novo espaço');
    Pop.hide({ instant: true });
    if (w) { w.name = n; w.icon = icon; render(); save('session'); }
    else { const nid = createWs(n, icon); after && after(nid); }
    Sound.play('star');
  };
  name.addEventListener('keydown', (e) => { if (e.key === 'Enter') ok(); });
  sheet(w ? 'Editar espaço' : 'Novo espaço', [nameF, grid, h('div.dlg-actions', null, h('button.btn', { onclick: () => Pop.hide() }, 'Cancelar'), h('button.btn.primary', { onclick: ok }, w ? 'Salvar' : 'Criar espaço'))], { width: 400 });
  setTimeout(() => name.focus(), 60);
}

function wsDeleteDialog(id) {
  const w = S.ws.find((x) => x.id === id);
  if (!w.tabs.length) { deleteWs(id, 'close'); return; }
  const others = S.ws.filter((x) => x.id !== id);
  const target = UI.select(others.map((o) => [o.id, o.name, { icon: o.icon }]), others[0].id, null, { label: 'Espaço de destino' });
  sheet(`Excluir “${w.name}”`, [
    UI.note(`Este espaço tem ${w.tabs.length} aba${w.tabs.length > 1 ? 's' : ''} aberta${w.tabs.length > 1 ? 's' : ''}.`),
    UI.row('Mover abas para', null, target),
    h('div.dlg-actions', null,
      h('button.btn', { onclick: () => Pop.hide() }, 'Cancelar'),
      h('button.btn.danger', { onclick: () => { Pop.hide({ instant: true }); deleteWs(id, 'close'); } }, 'Fechar abas'),
      h('button.btn.primary', { onclick: () => { Pop.hide({ instant: true }); deleteWs(id, 'move', target.value); } }, 'Mover e excluir')),
  ], { width: 440 });
}

function historyPanel() {
  const qF = UI.field({ placeholder: 'Buscar no histórico', icon: I.search, autofocus: true });
  qF.style.marginBottom = '8px';
  const q = qF.input;
  const list = h('div');
  const draw = () => {
    const s = q.value.trim().toLowerCase();
    const items = (s ? history.filter((e) => (e.t || '').toLowerCase().includes(s) || e.u.toLowerCase().includes(s)) : history).slice(0, 300);
    let day = '';
    const out = [];
    for (const e of items) {
      const d = new Date(e.ts);
      const label = d.toLocaleDateString('pt-BR', { weekday: 'long', day: 'numeric', month: 'long' });
      if (label !== day) { day = label; out.push(h('div.hist-day', null, label)); }
      const it = h('div.hist-item', null, favEl(e.f, e.u, e.t), h('span.ht', null, e.t || hostOf(e.u)), h('span.hu', null, hostOf(e.u)),
        h('span.hm', null, d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' })),
        UI.iconButton(I.x, { label: 'Remover do histórico', onClick: (ev) => { ev.stopPropagation(); history = history.filter((x) => x !== e); histIdx.delete(e.u); save('history'); draw(); } }));
      it.addEventListener('click', () => { Pop.hide({ instant: true }); const t = activeTab(); if (t && !t.url) go(e.u); else newTab(e.u); });
      out.push(it);
    }
    if (!out.length) out.push(h('div', { style: 'color:var(--text3);padding:20px;text-align:center' }, 'Nada por aqui.'));
    list.replaceChildren(...out);
  };
  q.addEventListener('input', draw);
  draw();
  sheet('Histórico', [qF, list, h('div.dlg-actions', null, h('button.btn.danger', {
    onclick: () => clearDataPanel(),
  }, 'Limpar dados…'))], { width: 640 });
  setTimeout(() => q.focus(), 60);
}

let perfTimer = 0;
function perfPanel() {
  const big = h('div.mem-big', null, '—');
  const bar = h('div.mem-bar');
  const rows = h('div');
  const procs = h('div.mem-procs');
  const note = h('div', { style: 'color:var(--text3);font-size:12px;margin-top:10px;line-height:1.5' });
  perfPanel.update = (m) => {
    const KIND = { '-1': ['Interface (Solas)', '#9ae3c4'], 0: ['Navegador', '#7cc4ff'], 1: ['Páginas', '#c4a3ff'], 2: ['Serviços', '#ffcf7a'], 3: ['Sandbox', '#ff9fb0'], 4: ['GPU', '#86e0e0'] };
    const agg = {};
    for (const r of m.rows) {
      const k = r.ui ? '-1' : (KIND[r.kind] ? r.kind : 2);
      (agg[k] ||= { b: 0, n: 0 }); agg[k].b += r.bytes; agg[k].n++;
    }
    big.replaceChildren(String(Math.round(m.total / 1048576)), h('small', null, 'MB de RAM privada'));
    const total = m.total || 1;
    bar.replaceChildren(...Object.entries(agg).map(([k, v]) => h('i', { style: `width:${(v.b / total) * 100}%;background:${KIND[k][1]}` })));
    rows.replaceChildren(...Object.entries(agg).sort((a, b) => b[1].b - a[1].b).map(([k, v]) => h('div.mem-row', null, h('span.sw2', { style: `background:${KIND[k][1]}` }), `${KIND[k][0]} · ${v.n} processo${v.n > 1 ? 's' : ''}`, h('b', null, fmtBytes(v.b)))));
    const top = [...m.rows].filter((r) => r.bytes > 0).sort((a, b) => b.bytes - a.bytes).slice(0, 12);
    procs.replaceChildren(...top.map((r) => {
      const k = r.ui ? '-1' : (KIND[r.kind] ? r.kind : 2);
      const label = r.kind === -1 ? 'Solas (nativo)'
        : r.ui ? 'Moldura do Solas'
        : r.hosts?.length ? r.hosts.slice(0, 3).join(', ') + (r.hosts.length > 3 ? ` +${r.hosts.length - 3}` : '')
        : `${KIND[k][0]} #${r.pid}`;
      return h('div.mem-proc', null, h('span.sw2', { style: `background:${KIND[k][1]}` }), h('span.mp-lbl', { title: r.hosts?.join(', ') || '' }, label), h('b', null, fmtBytes(r.bytes)));
    }));
    const all = Object.values(S.tabs);
    const live = all.filter((t) => rt(t).live).length;
    const zz = all.filter((t) => rt(t).zz).length;
    note.textContent = `${all.length} abas em ${S.ws.length} espaço${S.ws.length > 1 ? 's' : ''} · ${live} com página carregada${zz ? ` (${zz} suspensa${zz > 1 ? 's' : ''})` : ''} · ${all.length - live} sem custo (ainda não abertas ou página inicial).`;
  };
  sheet('Desempenho e memória', [big, bar, rows, procs, note], { width: 480, onClose: () => clearInterval(perfTimer) });
  send({ t: 'mem' });
  clearInterval(perfTimer);
  perfTimer = setInterval(() => send({ t: 'mem' }), 1500);
}

/* ───────────────────────────── localizar na página ───────────────────────────── */

let findDeb = 0;
function openFind() {
  const t = activeTab(); if (!t || !t.url) return;
  const f = $('#find'); f.classList.add('open'); f.setAttribute('aria-hidden', 'false');
  const i = $('#f-input'); i.focus(); i.select();
  if (i.value) send({ t: 'find', id: t.id, q: i.value });
}
function closeFind() {
  const f = $('#find'); if (!f.classList.contains('open')) return;
  f.classList.remove('open', 'nomatch'); f.setAttribute('aria-hidden', 'true');
  const t = activeTab(); if (t) send({ t: 'find', id: t.id, dir: 'stop' });
  $('#f-count').textContent = '';
  send({ t: 'focusPage' });
}
$('#f-input').addEventListener('input', () => {
  clearTimeout(findDeb);
  findDeb = setTimeout(() => { const t = activeTab(); if (!t) return; const q = $('#f-input').value; if (q) send({ t: 'find', id: t.id, q }); else { send({ t: 'find', id: t.id, dir: 'stop' }); $('#f-count').textContent = ''; } }, 110);
});
$('#f-input').addEventListener('keydown', (e) => {
  const t = activeTab();
  if (e.key === 'Enter' && t) { e.preventDefault(); send({ t: 'find', id: t.id, dir: e.shiftKey ? 'prev' : 'next' }); }
  if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeFind(); }
});
$('#f-next').onclick = () => { const t = activeTab(); t && send({ t: 'find', id: t.id, dir: 'next' }); };
$('#f-prev').onclick = () => { const t = activeTab(); t && send({ t: 'find', id: t.id, dir: 'prev' }); };
$('#f-close').onclick = closeFind;

/* ───────────────────────────── troca de abas (Ctrl+Tab) ───────────────────────────── */

const Switcher = {
  open: false, list: [], idx: 0, el: null,
  step(dir) {
    if (!this.open) {
      const ws = curWs();
      const list = [...ws.mru.filter((i) => ws.tabs.includes(i)), ...ws.tabs.filter((i) => !ws.mru.includes(i))];
      if (list.length < 2) return;
      this.list = list; this.idx = dir > 0 ? 1 : list.length - 1; this.open = true;
      this.el = h('div.glass#switcher', { role: 'listbox', 'aria-label': 'Abas recentes' });
      this.draw();
      Pop.show(this.el, { mode: 'blur', onClose: () => { this.open = false; } });
      Sound.play('open');
    } else {
      this.idx = (this.idx + dir + this.list.length) % this.list.length;
      this.draw(); Sound.play('tick');
    }
  },
  draw() {
    const MAX = 9, from = clamp(this.idx - 4, 0, Math.max(0, this.list.length - MAX));
    const rest = this.list.length - from - MAX;
    const more = (n) => (n > 0 ? [h('div.sw-more', null, `+${n}`)] : []);
    this.el.replaceChildren(...more(from), ...this.list.slice(from, from + MAX).map((id, k) => {
      const i = from + k;
      const t = S.tabs[id];
      const c = h('div.sw' + (i === this.idx ? '.sel' : ''), { role: 'option' }, favEl(t.fav, t.url, t.title), h('span', null, t.url ? (t.title || hostOf(t.url)) : 'Nova aba'));
      c.addEventListener('click', () => { this.idx = i; this.commit(); });
      return c;
    }), ...more(rest));
    if (this.el.isConnected) placeAt(this.el, null);
  },
  commit() {
    if (!this.open) return;
    const id = this.list[this.idx];
    this.open = false;
    activate_(id);
    Pop.hide({ instant: true });
  },
};

/* ───────────────────────────── ações diversas ───────────────────────────── */

function toggleBookmark() {
  const t = activeTab(); if (!t || !t.url) return;
  if (isBookmarked(t.url)) { bookmarks = bookmarks.filter((b) => b.u !== t.url); Sound.play('unstar'); toast('Removido dos favoritos'); }
  else { bookmarks.unshift({ u: t.url, t: t.title, f: t.fav }); Sound.play('star'); toast('★ Adicionado aos favoritos'); }
  saveBookmarks();
}
function toggleOrientation() {
  settings.orientation = settings.orientation === 'side' ? 'top' : 'side';
  Sound.play('whoosh'); applyAppearance(); render(); save('settings');
}
function toggleFocus() {
  settings.focus = !settings.focus;
  Sound.play('whoosh'); applyAppearance(); save('settings');
  if (settings.focus) toast('Modo foco · use a faixa no topo ou Ctrl+Shift+S para sair');
}
// Fechar a janela: vai para a bandeja (se ligado). quit(true): sai de verdade.
function quit(force = false) {
  const hint = !force && settings.bgRun && !settings.trayHinted;
  if (hint) settings.trayHinted = true;
  flushAll();
  setTimeout(() => send({ t: 'win', a: force ? 'quit' : 'close', hint }), 60);
}

function recordVisit(t) {
  if (!t.url || !/^https?:/.test(t.url)) return;
  rt(t).seen = t.url;
  let e = histIdx.get(t.url);
  if (e) { e.n = (e.n || 1) + 1; e.ts = Date.now(); e.t = t.title || e.t; e.f = t.fav || e.f; history = [e, ...history.filter((x) => x !== e)]; }
  else { e = { u: t.url, t: t.title, f: t.fav, ts: Date.now(), n: 1 }; history.unshift(e); histIdx.set(t.url, e); }
  if (history.length > HIST_MAX) { for (const x of history.splice(HIST_MAX)) histIdx.delete(x.u); }
  save('history', 4000);
}

/* ───────────────────────────── teclado ───────────────────────────── */

function comboOf(e) {
  let k = e.key.length === 1 ? e.key.toLowerCase() : e.key.toLowerCase();
  if (e.code && /^Digit\d$/.test(e.code)) k = e.code.slice(5);
  if (e.code && /^Key[A-Z]$/.test(e.code)) k = e.code.slice(3).toLowerCase();
  return `${e.ctrlKey ? 'ctrl+' : ''}${e.shiftKey && (e.ctrlKey || e.altKey || k.length > 1) ? 'shift+' : ''}${e.altKey ? 'alt+' : ''}${k}`;
}

function handleCombo(k) {
  if (Onboarding.isOpen()) return !['f12', 'ctrl+shift+i'].includes(k);
  k = Keys.resolve(k);
  if (k === null) return false;
  const t = activeTab();
  if (/^ctrl\+[1-9]$/.test(k)) {
    const ws = curWs(); const n = +k.slice(-1);
    const id = n === 9 ? ws.tabs[ws.tabs.length - 1] : ws.tabs[n - 1];
    if (id) activate_(id, { sound: true });
    return true;
  }
  if (/^alt\+[1-9]$/.test(k)) { const w = S.ws[+k.slice(-1) - 1]; if (w) switchWs(w.id); return true; }
  switch (k) {
    case 'ctrl+t': Pop.hide({ instant: true, silent: true }); newTab(''); setTimeout(() => openOmni(''), 30); return true;
    case 'ctrl+w': if (t) closeTabAnimated(t.id); return true;
    case 'ctrl+shift+t': reopenClosed(); return true;
    case 'ctrl+shift+n': newIncognito(); return true;
    case 'ctrl+l': case 'alt+d': case 'f6': openOmni(); return true;
    case 'ctrl+k': case 'ctrl+e': openOmni(''); return true;
    case 'ctrl+tab': Switcher.step(1); return true;
    case 'ctrl+shift+tab': Switcher.step(-1); return true;
    case 'ctrl+d': toggleBookmark(); return true;
    case 'ctrl+f':
      if (typeof DiscordUI !== 'undefined' && DiscordUI.isOpen() && (DiscordUI.isFloatingOpen() || $('#dc-drawer')?.contains(document.activeElement))) {
        if (DiscordUI.openSearch()) return true;
      }
      if (typeof WhatsappUI !== 'undefined' && WhatsappUI.isOpen() && (WhatsappUI.isFloatingOpen() || $('#wa-drawer')?.contains(document.activeElement))) {
        if (WhatsappUI.openSearch()) return true;
      }
      if (typeof AiReader !== 'undefined' && AiReader.isOpen() && $('#ai-doc-reader')?.contains(document.activeElement)) {
        AiReader.openFind();
        return true;
      }
      if (typeof AiUI !== 'undefined' && AiUI.isOpen() && (AiUI.isFloatingOpen() || $('#ai-drawer')?.contains(document.activeElement))) {
        if (AiUI.openSearch()) return true;
      }
      if (SettingsUI.visible()) { SettingsUI.focusSearch(); return true; }
      openFind(); return true;
    case 'ctrl+shift+e': Split.toggle(); return true;
    case 'ctrl+shift+g': if (t) { if (t.group) Groups.remove(t.id); else Groups.create([t.id]); } return true;
    case 'f9': Reader.toggle(); return true;
    case 'ctrl+shift+q': Page.ask(); return true;
    case 'ctrl+shift+l': if (t) Later.add(t.url, t.title, t.fav); return true;
    case 'ctrl+h': historyPanel(); return true;
    case 'ctrl+shift+o': bookmarksPanel(); return true;
    case 'ctrl+shift+b': BmBar.toggle(); return true;
    case 'ctrl+j': if (typeof DownloadsUI !== 'undefined') DownloadsUI.openManager(); return true;
    case 'ctrl+b': toggleOrientation(); return true;
    case 'ctrl+,': SettingsUI.open(); return true;
    case 'f11': send({ t: 'fullscreen' }); return true;
    case 'ctrl+shift+m': if (t) toggleMute(t.id); return true;
    case 'ctrl+shift+s': toggleFocus(); return true;
    case 'ctrl+shift+a': if (typeof AiUI !== 'undefined') AiUI.toggle(); return true;
    case 'ctrl+shift+d': if (typeof DiscordUI !== 'undefined') DiscordUI.toggle(); return true;
    case 'ctrl+shift+w': if (typeof WhatsappUI !== 'undefined') WhatsappUI.toggle(); return true;
    case 'ctrl+r': case 'f5': if (t && t.url) send({ t: 'reload', id: t.id }); return true;
    case 'alt+arrowleft': if (t) send({ t: 'back', id: t.id }); return true;
    case 'alt+arrowright': if (t) send({ t: 'fwd', id: t.id }); return true;
    case 'ctrl+shift+i': send({ t: 'uiDevtools' }); return true;
  }
  return false;
}

addEventListener('keydown', (e) => {
  if (Keys.rec) { Keys.capture(e); return; }
  if (UI._dd && UI._dd.key(e)) { e.preventDefault(); e.stopImmediatePropagation(); return; }
  if (Pop.cur && Pop.cur.onKey && Pop.cur.onKey(e)) { e.preventDefault(); return; }
  if (e.key === 'Escape') {
    if (Switcher.open) { Switcher.open = false; Pop.hide(); send({ t: 'focusPage' }); }
    else if (Pop.cur) { Pop.hide(); if (!Pal.open && !(typeof DiscordUI !== 'undefined' && (DiscordUI.isFloatingOpen() || DiscordUI.isMiniProfileOpen())) && !(typeof WhatsappUI !== 'undefined' && (WhatsappUI.isFloatingOpen() || WhatsappUI.isLightboxOpen())) && !(typeof AiUI !== 'undefined' && (AiUI.isFloatingOpen() || AiUI.isLightboxOpen()))) setTimeout(() => send({ t: 'focusPage' }), 180); }
    else if (typeof DiscordUI !== 'undefined' && DiscordUI.handleEscape()) { /* tratado camada a camada pela gaveta Discord */ }
    else if (typeof WhatsappUI !== 'undefined' && WhatsappUI.handleEscape()) { /* tratado camada a camada pela gaveta WhatsApp */ }
    else if (typeof VaultUI !== 'undefined' && VaultUI.handleEscape()) { /* gaveta do Cofre */ }
    else if (typeof AiUI !== 'undefined' && AiUI.handleEscape()) { /* tratado camada a camada pela gaveta de IA */ }
    else if ($('#find').classList.contains('open')) closeFind();
    e.preventDefault();
    return;
  }
  const k = comboOf(e);
  if (k === 'ctrl+shift+n' && e.repeat) { e.preventDefault(); return; }
  if (handleCombo(k)) e.preventDefault();
}, true);
addEventListener('keyup', (e) => { if (e.key === 'Control' && Switcher.open) Switcher.commit(); }, true);

/* ───────────────────────────── janela ───────────────────────────── */

let lastDown = 0;
document.addEventListener('mousedown', (e) => {
  if (e.button !== 0) return;
  const d = e.target.closest('.drag');
  if (!d || e.target.closest('button, .tab, .vtab, input')) return;
  const now = Date.now();
  if (now - lastDown < 380) { send({ t: 'win', a: 'max' }); lastDown = 0; return; }
  lastDown = now;
  send({ t: 'win', a: 'drag' });
});
$$('.rz').forEach((el) => el.addEventListener('mousedown', (e) => { e.preventDefault(); send({ t: 'win', a: 'resize:' + el.dataset.d }); }));
$('#fb-exit').addEventListener('click', () => { if (settings.focus) toggleFocus(); });
$$('.wc').forEach((b) => b.addEventListener('click', () => { if (b.dataset.a === 'close') quit(); else send({ t: 'win', a: b.dataset.a }); }));

$('#b-back').onclick = () => { const t = activeTab(); t && send({ t: 'back', id: t.id }); };
$('#b-fwd').onclick = () => { const t = activeTab(); t && send({ t: 'fwd', id: t.id }); };
$('#b-reader').onclick = () => Reader.toggle();
$('#b-reload').onclick = () => { const t = activeTab(); if (!t) return; send({ t: rt(t).loading ? 'stop' : 'reload', id: t.id }); };
$('#b-star').onclick = toggleBookmark;
$('#b-geo').onclick = () => typeof GeoUI !== 'undefined' && GeoUI.open();
$('#b-shield').onclick = shieldPanel;
$('#b-vol').onclick = () => { const t = activeTab(); if (t) volumePanel(t.id, $('#b-vol')); };
$('#b-downloads').onclick = () => typeof DownloadsUI !== 'undefined' && DownloadsUI.openPopover();
$('#b-menu').onclick = mainMenu;
$('#b-settings').onclick = () => SettingsUI.open();
$('#b-vault').onclick = () => VaultUI.toggle();
$('#ws-add').onclick = () => wsDialog();
$('#vnew').onclick = () => { newTab(''); openOmni(''); };
$('#crash-reload').onclick = () => { const t = activeTab(); if (!t) return; rt(t).crashed = false; send({ t: 'reload', id: t.id }); syncStage(); };

// sons de clique em controles
document.addEventListener('pointerdown', (e) => { if (e.button === 0 && e.target.closest('.ib, .wc, .ws, .ws-add, .vnew')) Sound.play('click'); }, true);

// dicas
const Tip = {
  t: 0,
  show(el, text, where = 'below') {
    clearTimeout(this.t);
    this.t = setTimeout(() => {
      const tip = $('#tip'); tip.textContent = text;
      const r = el.getBoundingClientRect(), tr = tip.getBoundingClientRect();
      const x = where === 'side' ? r.right + 10 : clamp(r.left + r.width / 2 - tr.width / 2, 6, innerWidth - tr.width - 6);
      const y = where === 'side' ? r.top + r.height / 2 - tr.height / 2 : r.bottom + 8;
      tip.style.left = x + 'px'; tip.style.top = y + 'px'; tip.classList.add('on');
      BlurSync.kick(200);
    }, 450);
  },
  hide() { clearTimeout(this.t); $('#tip').classList.remove('on'); BlurSync.kick(200); },
};
for (const el of $$('[aria-label]', $('#bar')).concat($$('#rail > [aria-label]'))) {
  el.addEventListener('mouseenter', () => Tip.show(el, el.getAttribute('aria-label'), el.closest('#rail') ? 'side' : 'below'));
  el.addEventListener('mouseleave', () => Tip.hide());
}

addEventListener('resize', () => {
  if (Pop.cur && !Pal.open) Pop.hide({ instant: true });
  BlurSync.kick(100);
});
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => settings.theme === 'auto' && applyAppearance());

/* ───────────────────────────── mensagens do motor ───────────────────────────── */

window.solas = {
  recv(m) {
    const t = m.id ? S.tabs[m.id] : null;
    const r = t && rt(t);
    const isActive = t && curWs().active === t.id && t.ws === S.activeWs;
    const refreshTab = () => {
      if (!t?.aiPrivate || isActive) render();
      else if (t.ws === S.activeWs) renderTabs();
    };
    switch (m.t) {
      case 'devReply': DevPanel.reply(m); break;
      case 'devActivity': DevPanel.activity(m); break;
      case 'browserOpened': browserOpened(m); break;
      case 'browserFocus': browserFocus(m.id); break;
      case 'browserClosed': DevPanel.close(m.id); browserClosed(m.id); break;
      case 'browserShared':
        if (!m.v) DevPanel.close(m.id);
        if (r) { r.canEdit = !!m.write; r.shared = !!m.v; if (!m.v) r.managed = false; renderTabs(); }
        break;
      case 'title':
        if (!t) return;
        t.title = m.v || hostOf(t.url);
        if (!t.aiPrivate) { const e = histIdx.get(t.url); if (e && m.v) { e.t = m.v; save('history', 2000); } }
        refreshTab(); if (!t.aiPrivate) save('session');
        break;
      case 'url':
        if (t && t.url !== m.v) DevPanel.close(m.id);
        if (!t || !m.v || m.v === 'about:blank' && t.url) return;
        t.url = m.v;
        if (m.doc === false && !t.aiPrivate) {
          // Espera o site trocar o título e ignora trocas em sequência (mapas, filtros) e só de #âncora.
          clearTimeout(r.spa);
          r.spa = setTimeout(() => {
            const base = (u) => (u || '').split('#')[0];
            if (S.tabs[t.id] === t && t.url === m.v && !r.loading && base(r.seen) !== base(m.v)) recordVisit(t);
          }, 1200);
        }
        if (isActive) { showStatus(''); renderAddress(); }
        if (!t.aiPrivate) save('session');
        break;
      case 'status': if (isActive) showStatus(m.v); break;
      case 'siteInfo': SitePanel.recv(m); break;
      case 'suggest': Suggest.recv(m); break;
      case 'bookmarkOps': applyBookmarkOps(m.ops); break;
      case 'cleared': toast(m.ok ? 'Dados apagados' : 'Não foi possível apagar os dados'); break;
      case 'pipNone': toast('Nenhum vídeo para destacar nesta página'); break;
      case 'loading':
        if (!t) return;
        r.loading = m.v;
        if (m.v) { r.reading = ''; r.readFor = ''; r.article = false; } else if (isActive) Reader.check(t);
        if (isActive) body.classList.toggle('loading', m.v);
        refreshTab();
        break;
      case 'favicon':
        if (!t) return;
        t.fav = m.v; if (!t.aiPrivate) { const e = histIdx.get(t.url); if (e) e.f = m.v; }
        refreshTab(); if (!t.aiPrivate) save('session');
        break;
      case 'hist':
        if (!t) return;
        r.back = m.back; r.fwd = m.fwd;
        if (isActive) renderAddress();
        break;
      case 'audio':
        if (!t) return;
        r.audio = m.v; refreshTab();
        break;
      case 'suspended':
        if (!t) return;
        r.zz = m.v; refreshTab();
        break;
      case 'eco': {
        body.classList.toggle('eco', !!m.on);
        const why = { game: 'jogo em tela cheia', fullscreen: 'app em tela cheia', memory: 'memória do sistema quase cheia' }[m.why] || 'PC ocupado';
        if (m.on) toast(`Ultraeconomia · ${why} · o que está tocando continua`);
        else { toast('Ultraeconomia desligada'); Ascii.kick(); }
        break;
      }
      case 'crashed':
        if (!t) return;
        r.crashed = true;
        $('#crash-msg').textContent = m.kind === 'hung' ? 'A página parou de responder.' : 'O processo da página foi encerrado.';
        if (isActive || Split.other(activeTab()?.id) === t.id) syncStage();
        if (!t.aiPrivate) Sound.play('error');
        break;
      case 'blocked':
        for (const [id, n] of Object.entries(m.v)) { const x = S.tabs[id]; if (x) rt(x).blocked = n; }
        renderAddress();
        break;
      case 'navdone':
        if (!t) return;
        r.loading = false;
        if (isActive) body.classList.remove('loading');
        if (m.ok && !t.aiPrivate) recordVisit(t);
        refreshTab();
        break;
      case 'find':
        if (!t || !isActive) return;
        $('#f-count').textContent = m.n > 0 ? `${m.i}/${m.n}` : ($('#f-input').value ? '0/0' : '');
        $('#find').classList.toggle('nomatch', m.n === 0 && !!$('#f-input').value);
        break;
      case 'zoom':
        if (!t) return;
        r.zoom = m.v; if (isActive) renderAddress();
        break;
      case 'siteZoom': {
        const z = { ...settings.siteZoom };
        if (Math.abs(m.v - 1) < 0.001) delete z[m.host]; else z[m.host] = m.v;
        settings.siteZoom = z; save('settings');
        break;
      }
      case 'pane': if (t && t.ws === S.activeWs) activate_(t.id); break;
      case 'thumb': Thumbs.put(m.id, m.v); break;
      case 'pageMenu': if (t) Page.menu(t, m.act, m.v); break;
      case 'pageText': Page.text(m); break;
      case 'reader': if (t) Reader.recv(t, m); break;
      case 'readerCfg': if (t) Reader.cfg(t, m.v); break;
      case 'backup': Backup.recv(m); break;
      case 'closeReq':
        if (t) closeTabAnimated(t.id);
        break;
      case 'popup': {
        const opener = S.tabs[m.opener];
        const wsId = opener ? opener.ws : S.activeWs;
        const w = S.ws.find((x) => x.id === wsId);
        const nt = { id: m.id, url: m.url || '', title: hostOf(m.url || ''), fav: '', pinned: false, ws: wsId, group: opener && !opener.pinned ? opener.group : undefined };
        S.tabs[m.id] = nt; rt(nt).live = true; rt(nt).loading = true;
        const idx = opener ? w.tabs.indexOf(opener.id) + 1 : w.tabs.length;
        w.tabs.splice(Math.max(idx, pinnedCount(w)), 0, m.id);
        Sound.play('pop');
        if (m.bg) { w.mru.push(m.id); render(); save('session'); } else activate_(m.id);
        break;
      }
      case 'openUrl': {
        if (DownloadsUI.isTorrentRef(m.url) && !/^https?:/i.test(m.url)) { DownloadsUI.add(m.url); break; }
        const opener = S.tabs[m.opener];
        newTab(m.url, { after: opener ? opener.id : null, ws: opener ? opener.ws : null, activate: !m.bg });
        break;
      }
      case 'accel':
        if (m.k === 'ctrl-up') { Switcher.commit(); return; }
        handleCombo(m.k);
        break;
      case 'win':
        body.classList.toggle('max', m.max);
        body.classList.toggle('fs', m.fs);
        break;
      case 'focus':
        if (m.v && SettingsUI.visible()) send({ t: 'defaultBrowser' });
        body.classList.toggle('unfocused', !m.v);
        break;
      case 'requestClose': quit(!!m.quit); break;
      case 'tray':
        body.classList.toggle('intray', !!m.v);
        if (!m.v && typeof Ascii !== 'undefined') Ascii.kick();
        break;
      case 'openSettings': SettingsUI.open(); break;
      case 'openWhatsapp': typeof WhatsappUI !== 'undefined' && WhatsappUI.openChat(m.jid); break;
      case 'openDiscord': typeof DiscordUI !== 'undefined' && DiscordUI.openChannel(m.channelId); break;
      case 'defaultBrowser':
        if (m.error) { toast('Não foi possível registrar o Solas no Windows'); break; }
        sysStatus.defaultBrowser = m.active;
        SettingsUI.sync();
        break;
      case 'sysStatus':
        Object.assign(sysStatus, m);
        SettingsUI.sync();
        break;
      case 'shieldReady':
        shieldReady = true; uboId = m.id || uboId; SettingsUI.sync();
        break;
      case 'geoState': case 'geoSearch': case 'geoReverse':
        typeof GeoUI !== 'undefined' && GeoUI.recv(m);
        break;
      case 'mem': perfPanel.update && perfPanel.update(m); break;
      case 'pwList': case 'pwReveal': case 'csvImported': case 'pwOffer': case 'pwSaved': PwUI.recv(m); if (m.t === 'pwList') VaultUI.recv(m); break;
      case 'vaultOpen': VaultUI.open(); break;
      case 'vaultState': case 'vaultList': case 'vaultCodes': case 'vaultErr': case 'vaultOk': case 'vaultReveal': case 'vaultImported': case 'vaultExport': VaultUI.recv(m); break;
      case 'browsers': case 'imported': case 'importExts': case 'extImported': ImportUI.recv(m); break;
      case 'extList': case 'extFetching': case 'extPrompt': case 'extDone': case 'extPopupClosed': case 'extChecked': ExtUI.recv(m); break;
      case 'addrList': addressPanel.recv && addressPanel.recv(m.items || []); break;
      case 'material': glassOk = m.ok; applyAppearance(); break;
      case 'dc': typeof DiscordUI !== 'undefined' && DiscordUI.recv(m.ev, m.d); break;
      case 'wa': typeof WhatsappUI !== 'undefined' && WhatsappUI.recv(m.ev, m.d); break;
      case 'ai': typeof AiUI !== 'undefined' && AiUI.recv(m.ev, m.d); break;
      case 'uiFrameCrashed': typeof AiRich !== 'undefined' && AiRich.onFrameCrashed?.(); break;
      case 'gpuRestarted': typeof AiRich !== 'undefined' && AiRich.onGpuRestarted?.(); break;
      case 'bdl': case 'tor': case 'dlAdd': case 'dlThumb': case 'dlDragEnd': case 'dlCopied': case 'dlTrashed': case 'dlRenamed': case 'dlHash': case 'dlInfo': case 'dlPicked': DownloadsUI.recv(m); break;
    }
  },
};

/* ───────────────────────────── partida ───────────────────────────── */

if (Array.isArray(window.__SOLAS_Q) && window.__SOLAS_Q.length) {
  for (const qm of window.__SOLAS_Q.splice(0)) window.solas.recv(qm);
}

applyAppearance();
if (!Object.keys(S.tabs).length || !curWs().tabs.length) newTab('', { silent: true });
syncShield();
render();
syncStage();
if (BOOT.incognito && !activeTab()?.url) openOmni('', { quiet: true });
send({ t: 'ready' });
send({ t: 'shieldStatus' });
syncPower();
syncSys();
PwUI.sync();
send({ t: 'sysStatus' });
Sound.init(); // pré-carrega o kit (o contexto retoma no primeiro gesto)
if (typeof DiscordUI !== 'undefined') DiscordUI.init();
if (typeof WhatsappUI !== 'undefined') WhatsappUI.init();
if (typeof AiUI !== 'undefined') AiUI.init();
if (typeof DownloadsUI !== 'undefined') DownloadsUI.init();
ExtUI.init();
Keys.sync();
Onboarding.init();
if (BOOT.restored) setTimeout(() => { toast(BOOT.restored.msg); Sound.play(BOOT.restored.ok ? 'star' : 'error'); }, 900);

'use strict';
/* ═══════════════════════════ Solas — Spoofer de Localização ═══════════════════════════
 * Extensão nativa ao lado do escudo (uBlock):
 * - Salva a localização simulada por site (domínio-raiz, ex.: tinder.com, youtube.com)
 *   em disco no Rust (`geo.json`) e aplica nativamente no WebView2 via CDP.
 * - Nunca desativa sozinha ao trocar de aba, abrir/fechar abas, clicar em links ou reiniciar.
 * - Mapa interativo real (CartoDB DarkMatter / Voyager com fallback OSM), busca de cidades,
 *   geocodificação reversa, favoritos e gerenciador de sites ativos.
 * - Usa exclusivamente o Design Kit (`UI.*`) e tokens CSS do Solas.
 */

const GeoUI = (() => {
  const MULTI_TLD = new Set([
    'com.br', 'org.br', 'net.br', 'gov.br', 'edu.br', 'mil.br', 'art.br', 'ind.br', 'inf.br',
    'co.uk', 'org.uk', 'ac.uk', 'gov.uk', 'me.uk',
    'com.au', 'net.au', 'org.au', 'edu.au',
    'co.jp', 'ne.jp', 'or.jp', 'ac.jp',
    'com.ar', 'com.mx', 'com.co', 'com.pe', 'com.cl', 'com.uy', 'com.py', 'com.ec', 'com.ve',
    'com.pt', 'org.pt', 'edu.pt',
    'co.nz', 'co.za', 'co.in', 'net.in', 'org.in',
    'com.tr', 'com.cn', 'com.tw', 'com.hk', 'com.sg', 'co.kr', 'com.es', 'co.il', 'com.ua', 'com.pl',
  ]);

  const PRESETS = [
    { name: 'São Paulo', lat: -23.55052, lng: -46.63331 },
    { name: 'Rio de Janeiro', lat: -22.90685, lng: -43.1729 },
    { name: 'Belo Horizonte', lat: -19.91668, lng: -43.93449 },
    { name: 'Florianópolis', lat: -27.59487, lng: -48.54822 },
    { name: 'Curitiba', lat: -25.42895, lng: -49.26714 },
    { name: 'Miami', lat: 25.76168, lng: -80.19179 },
    { name: 'Nova York', lat: 40.71278, lng: -74.00597 },
    { name: 'Lisboa', lat: 38.72225, lng: -9.13934 },
    { name: 'Londres', lat: 51.50735, lng: -0.12776 },
    { name: 'Paris', lat: 48.85661, lng: 2.35222 },
    { name: 'Tóquio', lat: 35.6762, lng: 139.6503 },
  ];

  const DEFAULT_COORD = { lat: -23.55052, lng: -46.63331, accuracy: 25, label: 'São Paulo' };
  const TILE = 256;
  const MAX_LAT = 85.05112878;

  let data = normalizeData(typeof BOOT !== 'undefined' ? BOOT.geo : null);
  let searchSeq = 0;
  let reverseSeq = 0;
  let activePanel = null; // estado vivo do popover aberto

  function normalizeData(raw) {
    const sites = raw && typeof raw.sites === 'object' && raw.sites ? { ...raw.sites } : {};
    const saved = raw && Array.isArray(raw.saved) ? raw.saved.slice() : [];
    return { sites, saved };
  }

  /** Mesma normalização de domínio-raiz do backend Rust (`src/geo.rs`). */
  function siteKey(input) {
    const raw = String(input || '').trim();
    if (!raw) return '';
    let u = null;
    try {
      if (raw.includes('://')) u = new URL(raw);
      else if (raw.includes(':') && !raw.includes('/') && !raw.includes('.')) return '';
      else u = new URL('https://' + raw);
    } catch { return ''; }
    if (u.protocol !== 'http:' && u.protocol !== 'https:') return '';
    const host = (u.hostname || '').replace(/\.$/, '').toLowerCase();
    if (!host) return '';
    if (host === 'localhost' || host.startsWith('[') || /^(\d{1,3}\.){3}\d{1,3}$/.test(host)) return host;
    const parts = host.split('.').filter(Boolean);
    if (parts.length <= 2) return parts.join('.');
    const tail2 = parts.slice(-2).join('.');
    if (MULTI_TLD.has(tail2) && parts.length >= 3) return parts.slice(-3).join('.');
    return tail2;
  }

  function ruleFor(site) {
    return site && data.sites[site] ? data.sites[site] : null;
  }

  function activeCount() {
    return Object.values(data.sites).filter((r) => r && r.enabled).length;
  }

  function lastKnownCoord() {
    let best = null;
    for (const r of Object.values(data.sites)) {
      if (r && (!best || (r.updated_at || 0) > (best.updated_at || 0))) best = r;
    }
    return best
      ? { lat: best.lat, lng: best.lng, accuracy: best.accuracy || 25, label: best.label || '' }
      : { ...DEFAULT_COORD };
  }

  function fmtCoord(v) { return Number(v).toFixed(5); }

  function parseCoordsText(str) {
    const m = String(str || '').trim().match(/^(-?\d+(?:\.\d+)?)\s*[,;\s]\s*(-?\d+(?:\.\d+)?)$/);
    if (!m) return null;
    const lat = parseFloat(m[1]), lng = parseFloat(m[2]);
    if (!Number.isFinite(lat) || !Number.isFinite(lng) || lat < -90 || lat > 90 || lng < -180 || lng > 180) return null;
    return { lat, lng };
  }

  function isLight() {
    return document.body.classList.contains('light') || document.documentElement.classList.contains('light');
  }

  /* ── projeção Web Mercator ── */
  function clampLat(lat) { return Math.max(-MAX_LAT, Math.min(MAX_LAT, lat)); }
  function wrapLng(lng) { return ((((lng + 180) % 360) + 360) % 360) - 180; }
  function lngToX(lng, z) { return ((lng + 180) / 360) * TILE * Math.pow(2, z); }
  function latToY(lat, z) {
    const s = Math.sin(clampLat(lat) * Math.PI / 180);
    return (0.5 - Math.log((1 + s) / (1 - s)) / (4 * Math.PI)) * TILE * Math.pow(2, z);
  }
  function xToLng(x, z) { return wrapLng((x / (TILE * Math.pow(2, z))) * 360 - 180); }
  function yToLat(y, z) {
    const n = Math.PI - (2 * Math.PI * y) / (TILE * Math.pow(2, z));
    return clampLat((180 / Math.PI) * Math.atan(0.5 * (Math.exp(n) - Math.exp(-n))));
  }

  /** Cria o mapa interativo Slippy Tiles (pan, zoom no cursor, clique para pino, halo de precisão). */
  function createMap({ lat, lng, zoom = 12, accuracy = 25, active = false, onPick, onToggleStar, isStarred }) {
    const state = {
      lat, lng,
      viewLat: lat, viewLng: lng,
      zoom,
      accuracy,
      active,
      label: '',
      theme: isLight() ? 'light' : 'dark',
    };

    const tilesEl = h('div.geo-tiles');
    const accRing = h('div.geo-acc-ring');
    const pinEl = h('div.geo-pin' + (active ? '.pulse' : ''), null, svg(ICONS.mapPin));
    const pinLayer = h('div.geo-pin-layer', null, accRing, pinEl);

    const lblEl = h('span.geo-hud-lbl', null, '');
    const starBtn = UI.iconButton(ICONS.star, {
      label: 'Salvar local nos favoritos',
      size: 'sm',
      onClick: (e) => { e.stopPropagation(); onToggleStar && onToggleStar(); },
    });
    const hudTL = h('div.geo-hud-tl', null, lblEl, starBtn);

    const hudTR = h('div.geo-hud-tr', null,
      UI.iconButton(ICONS.plus, { label: 'Aproximar', size: 'sm', onClick: (e) => { e.stopPropagation(); setZoom(state.zoom + 1); } }),
      UI.iconButton(ICONS.minus, { label: 'Afastar', size: 'sm', onClick: (e) => { e.stopPropagation(); setZoom(state.zoom - 1); } }),
      UI.iconButton(ICONS.locateFixed, { label: 'Centralizar no pino', size: 'sm', onClick: (e) => { e.stopPropagation(); state.viewLat = state.lat; state.viewLng = state.lng; render(); } }),
    );

    const coordBadge = h('div.geo-hud-bl', null, `${fmtCoord(lat)}, ${fmtCoord(lng)}`);
    const attrBadge = h('div.geo-hud-br', null, '© Mapas');
    const root = h('div.geo-map', null, tilesEl, pinLayer, hudTL, hudTR, coordBadge, attrBadge);

    const tilePool = new Map();

    function tileUrl(z, tx, ty, fallback = false) {
      if (fallback) {
        return `https://server.arcgisonline.com/ArcGIS/rest/services/World_Street_Map/MapServer/tile/${z}/${ty}/${tx}`;
      }
      const sub = (tx + ty) & 3;
      return `https://mt${sub}.google.com/vt/lyrs=m&hl=pt-BR&x=${tx}&y=${ty}&z=${z}&scale=2`;
    }

    function updateStar() {
      const starred = !!(isStarred && isStarred(state.lat, state.lng));
      starBtn.classList.toggle('star-on', starred);
      starBtn.setAttribute('aria-label', starred ? 'Remover dos favoritos' : 'Salvar local nos favoritos');
      starBtn.title = starred ? 'Remover dos favoritos' : 'Salvar local nos favoritos';
    }

    function render() {
      const W = root.clientWidth || 384;
      const H = root.clientHeight || 224;
      const z = Math.round(state.zoom);
      const n = Math.pow(2, z);
      const cx = lngToX(state.viewLng, z);
      const cy = latToY(state.viewLat, z);
      const ox = cx - W / 2;
      const oy = cy - H / 2;

      const curTheme = isLight() ? 'light' : 'dark';
      if (curTheme !== state.theme) state.theme = curTheme;

      const tx0 = Math.floor(ox / TILE) - 1;
      const tx1 = Math.floor((ox + W) / TILE) + 1;
      const ty0 = Math.floor(oy / TILE) - 1;
      const ty1 = Math.floor((oy + H) / TILE) + 1;
      const keep = new Set();

      for (let ty = ty0; ty <= ty1; ty++) {
        if (ty < 0 || ty >= n) continue;
        for (let tx = tx0; tx <= tx1; tx++) {
          const wx = ((tx % n) + n) % n;
          const key = `${z}:${tx}:${ty}`;
          keep.add(key);
          let img = tilePool.get(key);
          if (!img) {
            img = document.createElement('img');
            img.className = 'geo-tile';
            img.alt = '';
            img.draggable = false;
            img.referrerPolicy = 'no-referrer';
            img.decoding = 'async';
            img.onload = () => img.classList.add('ok');
            img.onerror = () => {
              if (!img.dataset.fb) {
                img.dataset.fb = '1';
                img.src = tileUrl(z, wx, ty, true);
              }
            };
            img.src = tileUrl(z, wx, ty, false);
            tilePool.set(key, img);
            tilesEl.append(img);
          }
          const px = Math.round(tx * TILE - ox);
          const py = Math.round(ty * TILE - oy);
          img.style.transform = `translate3d(${px}px, ${py}px, 0)`;
        }
      }
      for (const [k, img] of tilePool) {
        if (!keep.has(k)) { img.remove(); tilePool.delete(k); }
      }

      // Posição do pino (considerando wrap horizontal mais próximo do centro)
      const world = TILE * n;
      const pinXRaw = lngToX(state.lng, z);
      let dx = pinXRaw - cx;
      if (dx > world / 2) dx -= world;
      if (dx < -world / 2) dx += world;
      const px = W / 2 + dx;
      const py = latToY(state.lat, z) - oy;

      pinEl.style.left = px + 'px';
      pinEl.style.top = py + 'px';
      pinEl.classList.toggle('pulse', !!state.active);

      const mPerPx = (156543.03392 * Math.cos(state.lat * Math.PI / 180)) / n;
      const rad = Math.max(10, Math.min(110, (state.accuracy || 25) / Math.max(0.05, mPerPx)));
      accRing.style.left = px + 'px';
      accRing.style.top = py + 'px';
      accRing.style.width = (rad * 2) + 'px';
      accRing.style.height = (rad * 2) + 'px';

      coordBadge.textContent = `${fmtCoord(state.lat)}, ${fmtCoord(state.lng)}`;
      lblEl.textContent = state.label || `${fmtCoord(state.lat)}, ${fmtCoord(state.lng)}`;
      updateStar();
    }

    function setZoom(nz, anchorClient = null) {
      const next = Math.max(2, Math.min(18, Math.round(nz)));
      if (next === state.zoom) return;
      const W = root.clientWidth || 384;
      const H = root.clientHeight || 224;
      if (anchorClient) {
        const r = root.getBoundingClientRect();
        const ax = anchorClient.x - r.left;
        const ay = anchorClient.y - r.top;
        const ox = lngToX(state.viewLng, state.zoom) - W / 2;
        const oy = latToY(state.viewLat, state.zoom) - H / 2;
        const aLng = xToLng(ox + ax, state.zoom);
        const aLat = yToLat(oy + ay, state.zoom);
        state.zoom = next;
        const ncx = lngToX(aLng, next) - (ax - W / 2);
        const ncy = latToY(aLat, next) - (ay - H / 2);
        state.viewLng = xToLng(ncx, next);
        state.viewLat = yToLat(ncy, next);
      } else {
        state.zoom = next;
      }
      render();
    }

    // Interações de mouse: arrastar para mover, clique curto para posicionar pino, roda para zoom
    // Impede qualquer propagação para o listener global de arraste de janela (.drag).
    root.addEventListener('mousedown', (e) => { if (!e.target.closest('button')) e.stopPropagation(); });
    let drag = null;
    root.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || e.target.closest('button')) return;
      e.stopPropagation();
      root.setPointerCapture(e.pointerId);
      const z = state.zoom;
      drag = {
        id: e.pointerId,
        sx: e.clientX, sy: e.clientY,
        cx: lngToX(state.viewLng, z),
        cy: latToY(state.viewLat, z),
        moved: false,
      };
      root.classList.add('panning');
    });
    root.addEventListener('pointermove', (e) => {
      if (!drag || e.pointerId !== drag.id) return;
      const dx = e.clientX - drag.sx;
      const dy = e.clientY - drag.sy;
      if (!drag.moved && Math.hypot(dx, dy) > 5) drag.moved = true;
      if (drag.moved) {
        state.viewLng = xToLng(drag.cx - dx, state.zoom);
        state.viewLat = yToLat(drag.cy - dy, state.zoom);
        render();
      }
    });
    const endDrag = (e, cancelled = false) => {
      if (!drag || e.pointerId !== drag.id) return;
      const wasMoved = drag.moved;
      drag = null;
      root.classList.remove('panning');
      if (!cancelled && !wasMoved) {
        const r = root.getBoundingClientRect();
        const W = root.clientWidth || 384;
        const H = root.clientHeight || 224;
        const ox = lngToX(state.viewLng, state.zoom) - W / 2;
        const oy = latToY(state.viewLat, state.zoom) - H / 2;
        const nLng = xToLng(ox + (e.clientX - r.left), state.zoom);
        const nLat = yToLat(oy + (e.clientY - r.top), state.zoom);
        state.lat = nLat;
        state.lng = nLng;
        render();
        Sound.play('tick');
        onPick && onPick(nLat, nLng);
      }
    };
    root.addEventListener('pointerup', (e) => endDrag(e, false));
    root.addEventListener('pointercancel', (e) => endDrag(e, true));

    let wheelLock = 0;
    root.addEventListener('wheel', (e) => {
      e.preventDefault();
      const now = performance.now();
      if (now - wheelLock < 65) return;
      wheelLock = now;
      setZoom(state.zoom + (e.deltaY < 0 ? 1 : -1), { x: e.clientX, y: e.clientY });
    }, { passive: false });

    root.addEventListener('dblclick', (e) => {
      if (e.target.closest('button')) return;
      setZoom(state.zoom + 1, { x: e.clientX, y: e.clientY });
    });

    const ro = new ResizeObserver(() => render());
    ro.observe(root);
    requestAnimationFrame(() => render());

    return {
      el: root,
      setPoint(nLat, nLng, { center = true, zoom: nz = null, label = null } = {}) {
        state.lat = nLat;
        state.lng = nLng;
        if (center) { state.viewLat = nLat; state.viewLng = nLng; }
        if (nz != null) state.zoom = Math.max(2, Math.min(18, nz));
        if (label != null) state.label = label;
        render();
      },
      setLabel(lbl) { state.label = lbl || ''; lblEl.textContent = state.label || `${fmtCoord(state.lat)}, ${fmtCoord(state.lng)}`; },
      setAccuracy(acc) { state.accuracy = acc; render(); },
      setActive(on) { state.active = !!on; pinEl.classList.toggle('pulse', !!on); },
      refreshStar: updateStar,
      render,
      destroy() { ro.disconnect(); tilePool.clear(); },
    };
  }

  /** Atualiza o botão #b-geo na barra de endereço de acordo com a aba ativa. */
  function syncButton() {
    const btn = $('#b-geo');
    if (!btn) return;
    const t = activeTab();
    const site = t && t.url && !isDownloadsUrl(t.url) ? siteKey(t.url) : '';
    const rule = ruleFor(site);
    const on = !!(rule && rule.enabled);
    btn.classList.toggle('on', on);
    btn.classList.toggle('off', !on);
    if (on) {
      const loc = rule.label || `${fmtCoord(rule.lat)}, ${fmtCoord(rule.lng)}`;
      btn.setAttribute('aria-label', `Localização simulada · ${loc} (${site})`);
    } else {
      const n = activeCount();
      btn.setAttribute('aria-label', n > 0 ? `Spoofer de localização (${n} site${n > 1 ? 's' : ''} ativo${n > 1 ? 's' : ''})` : 'Spoofer de localização');
    }
  }

  /** Abre o popover ancorado ao botão #b-geo. */
  function open(opts = {}) {
    const t = activeTab();
    const curSite = opts.site || (t && t.url && !isDownloadsUrl(t.url) ? siteKey(t.url) : '');
    let editingSite = curSite;
    let mode = opts.mode || (editingSite ? 'site' : 'sites');

    const initForSite = (site) => {
      const existing = ruleFor(site);
      if (existing) {
        return {
          enabled: !!existing.enabled,
          lat: existing.lat,
          lng: existing.lng,
          accuracy: existing.accuracy || 25,
          label: existing.label || '',
        };
      }
      const def = lastKnownCoord();
      return { enabled: false, lat: def.lat, lng: def.lng, accuracy: def.accuracy || 25, label: def.label || '' };
    };

    let draft = initForSite(editingSite);
    let searchTimer = 0;
    let reverseTimer = 0;
    let mapCtrl = null;
    let resBox = null;

    const panel = h('div.glass.geo-panel');

    const commitRule = (nextEnabled = draft.enabled, { silent = false } = {}) => {
      if (!editingSite) return;
      draft.enabled = !!nextEnabled;
      send({
        t: 'geoSet',
        host: editingSite,
        enabled: draft.enabled,
        lat: draft.lat,
        lng: draft.lng,
        accuracy: draft.accuracy,
        label: draft.label,
      });
      // Atualização otimista para sensação instantânea
      data.sites[editingSite] = {
        enabled: draft.enabled,
        lat: draft.lat,
        lng: draft.lng,
        accuracy: draft.accuracy,
        label: draft.label,
        updated_at: Date.now(),
      };
      syncButton();
      if (!silent) {
        toast(draft.enabled
          ? `Localização fixada em ${editingSite}${draft.label ? ` · ${draft.label}` : ''}`
          : `Localização real restaurada em ${editingSite}`);
      }
    };

    const requestReverse = (lat, lng) => {
      clearTimeout(reverseTimer);
      reverseTimer = setTimeout(() => {
        const seq = ++reverseSeq;
        if (activePanel) activePanel.pendingRev = { seq, site: editingSite };
        send({ t: 'geoReverse', lat, lng, seq });
      }, 280);
    };

    const findStarred = (lat, lng) => data.saved.find((p) => Math.abs(p.lat - lat) < 1e-4 && Math.abs(p.lng - lng) < 1e-4);

    function renderPanel() {
      if (mapCtrl) { mapCtrl.destroy(); mapCtrl = null; }
      clearTimeout(searchTimer);

      const nActive = activeCount();
      const isOn = !!editingSite && !!draft.enabled;

      // Cabeçalho
      const ico = h('div.sp-ico' + (isOn ? '' : '.off'), null, svg(ICONS.mapPin));
      const title = editingSite
        ? (isOn ? 'Localização simulada' : 'Localização real')
        : 'Spoofer de localização';
      const sub = editingSite
        ? (isOn ? `${editingSite} · fixado até você desativar` : `${editingSite} · desativado`)
        : (nActive > 0 ? `${nActive} site${nActive > 1 ? 's' : ''} com localização ativa` : 'Escolha um site para simular o GPS');

      const headerToggle = editingSite && mode === 'site'
        ? UI.toggle(isOn, (v) => {
            commitRule(v);
            renderPanel();
          }, { label: `Ativar spoofer em ${editingSite}` })
        : null;

      const head = h('div.geo-head', null, ico, h('div.geo-head-txt', null, h('h3', null, title), h('p', null, sub)), headerToggle);

      // Abas (Este site / Sites salvos)
      const tabsBar = h('div.geo-tabs-bar', null,
        UI.seg([
          ['site', editingSite ? (editingSite.length > 18 ? editingSite.slice(0, 17) + '…' : editingSite) : 'Mapa'],
          ['sites', `Sites (${Object.keys(data.sites).length})`],
        ], mode, (v) => {
          mode = v;
          if (mode === 'site' && !editingSite) {
            const first = Object.keys(data.sites)[0];
            if (first) { editingSite = first; draft = initForSite(first); }
          }
          renderPanel();
        }, { size: 'sm' }),
      );

      if (mode === 'sites') {
        const addF = UI.field({ placeholder: 'Adicionar site (ex.: tinder.com, youtube.com)', icon: ICONS.globe, onEnter: () => addDomain() });
        const addDomain = () => {
          const sk = siteKey(addF.input.value);
          if (!sk) { toast('Digite um domínio válido (ex.: tinder.com)'); Sound.play('error'); return; }
          editingSite = sk;
          draft = initForSite(sk);
          mode = 'site';
          Sound.play('click');
          renderPanel();
        };
        const addRow = h('div.geo-add-site', null, addF, UI.button('Configurar', { size: 'sm', variant: 'primary', onClick: addDomain }));

        const entries = Object.entries(data.sites).sort((a, b) => {
          if (!!b[1].enabled !== !!a[1].enabled) return b[1].enabled ? 1 : -1;
          return (b[1].updated_at || 0) - (a[1].updated_at || 0);
        });

        const list = entries.length
          ? h('div.geo-site-list', null, entries.map(([host, r]) => {
              const favImg = h('img', { src: `https://www.google.com/s2/favicons?domain=${encodeURIComponent(host)}&sz=32`, alt: '' });
              const favBox = h('div.geo-site-fav', null, favImg);
              favImg.onerror = () => favBox.replaceChildren(svg(ICONS.globe));

              const info = h('div.geo-site-info', {
                title: 'Editar localização deste site',
                onclick: () => { editingSite = host; draft = initForSite(host); mode = 'site'; Sound.play('click'); renderPanel(); },
              },
                h('div.geo-site-host', null, host),
                h('div.geo-site-sub', null, `${r.label || 'Ponto personalizado'} · ${fmtCoord(r.lat)}, ${fmtCoord(r.lng)}`),
              );

              const tg = UI.toggle(!!r.enabled, (v) => {
                send({ t: 'geoSet', host, enabled: v, lat: r.lat, lng: r.lng, accuracy: r.accuracy || 25, label: r.label || '' });
                data.sites[host] = { ...r, enabled: v, updated_at: Date.now() };
                if (editingSite === host) draft.enabled = v;
                syncButton();
                toast(v ? `Spoofer reativado em ${host}` : `Spoofer desligado em ${host}`);
                renderPanel();
              }, { label: `Alternar ${host}` });

              const del = UI.iconButton(ICONS.trash, {
                label: `Remover ${host}`,
                size: 'sm',
                onClick: () => {
                  send({ t: 'geoRemove', host });
                  delete data.sites[host];
                  if (editingSite === host) draft.enabled = false;
                  syncButton();
                  toast(`${host} removido`);
                  renderPanel();
                },
              });

              return h('div.geo-site-card' + (r.enabled ? '.on' : ''), null, favBox, info, h('div.geo-site-acts', null, tg, del));
            }))
          : UI.empty('Nenhum site salvo ainda. Abra um site como tinder.com ou adicione o domínio acima.');

        const note = UI.note('Sites ativados permanecem fixados em todas as abas, links, recarregamentos e reinícios até você desligar.');
        panel.replaceChildren(head, tabsBar, addRow, list, note);
        return;
      }

      // ── Aba: Este site / Mapa ──
      if (!editingSite) {
        const addF = UI.field({ placeholder: 'Qual site simular? (ex.: tinder.com)', icon: ICONS.globe, onEnter: () => goSite() });
        const goSite = () => {
          const sk = siteKey(addF.input.value);
          if (!sk) { toast('Digite um domínio válido (ex.: tinder.com)'); Sound.play('error'); return; }
          editingSite = sk;
          draft = initForSite(sk);
          renderPanel();
        };
        panel.replaceChildren(
          head, tabsBar,
          UI.empty('Esta aba não é um site da web. Abra um site (ex.: tinder.com) ou digite o domínio abaixo para configurar agora:'),
          h('div.geo-add-site', null, addF, UI.button('Abrir mapa', { variant: 'primary', onClick: goSite })),
        );
        return;
      }

      // 1. Busca de lugares / coordenadas
      resBox = h('div.geo-results', { hidden: true });
      const searchF = UI.field({
        placeholder: 'Buscar cidade, bairro ou colar lat, lng…',
        icon: ICONS.search,
        onInput: (val) => {
          clearTimeout(searchTimer);
          const q = val.trim();
          if (!q || q.length < 2) { resBox.hidden = true; return; }
          if (parseCoordsText(q)) { resBox.hidden = true; return; }
          searchTimer = setTimeout(() => {
            const seq = ++searchSeq;
            if (activePanel) activePanel.pendingSearch = seq;
            resBox.replaceChildren(h('div.geo-res-empty', null, 'Buscando…'));
            resBox.hidden = false;
            send({ t: 'geoSearch', q, seq });
          }, 340);
        },
        onEnter: (val) => {
          const coords = parseCoordsText(val);
          if (coords) {
            resBox.hidden = true;
            applyPoint(coords.lat, coords.lng, { label: '', center: true, zoom: 13, reverse: true });
            Sound.play('switch');
            return;
          }
          const q = val.trim();
          if (q.length >= 2) {
            clearTimeout(searchTimer);
            const seq = ++searchSeq;
            if (activePanel) activePanel.pendingSearch = seq;
            resBox.replaceChildren(h('div.geo-res-empty', null, 'Buscando…'));
            resBox.hidden = false;
            send({ t: 'geoSearch', q, seq });
          }
        },
      });
      const searchWrap = h('div.geo-search-wrap', null, searchF, resBox);

      // 2. Campos de latitude/longitude (UI.field, sem input type="number")
      const latF = UI.field({
        value: fmtCoord(draft.lat),
        placeholder: '-23.55052',
        onEnter: () => applyCoordFields(),
      });
      const lngF = UI.field({
        value: fmtCoord(draft.lng),
        placeholder: '-46.63331',
        onEnter: () => applyCoordFields(),
      });
      latF.input.addEventListener('blur', () => applyCoordFields());
      lngF.input.addEventListener('blur', () => applyCoordFields());

      function applyCoordFields() {
        const nLat = parseFloat(latF.input.value.replace(',', '.'));
        const nLng = parseFloat(lngF.input.value.replace(',', '.'));
        if (!Number.isFinite(nLat) || !Number.isFinite(nLng) || nLat < -90 || nLat > 90 || nLng < -180 || nLng > 180) {
          latF.input.value = fmtCoord(draft.lat);
          lngF.input.value = fmtCoord(draft.lng);
          return;
        }
        if (Math.abs(nLat - draft.lat) < 1e-6 && Math.abs(nLng - draft.lng) < 1e-6) return;
        applyPoint(nLat, nLng, { label: '', center: true, reverse: true });
      }

      // 3. Mapa interativo
      mapCtrl = createMap({
        lat: draft.lat,
        lng: draft.lng,
        zoom: 12,
        accuracy: draft.accuracy,
        active: draft.enabled,
        isStarred: (la, ln) => !!findStarred(la, ln),
        onPick: (nLat, nLng) => {
          applyPoint(nLat, nLng, { label: '', center: false, reverse: true });
        },
        onToggleStar: () => {
          const ex = findStarred(draft.lat, draft.lng);
          if (ex) {
            send({ t: 'geoDeletePlace', pid: ex.id });
            data.saved = data.saved.filter((p) => p.id !== ex.id);
            toast(`“${ex.name}” removido dos favoritos`);
          } else {
            const name = draft.label || `${fmtCoord(draft.lat)}, ${fmtCoord(draft.lng)}`;
            send({ t: 'geoSavePlace', name, lat: draft.lat, lng: draft.lng });
            data.saved.unshift({ id: 'tmp_' + Date.now(), name, lat: draft.lat, lng: draft.lng });
            toast(`“${name}” salvo nos favoritos`);
          }
          mapCtrl && mapCtrl.refreshStar();
          renderPresets();
        },
      });
      mapCtrl.setLabel(draft.label);

      function applyPoint(nLat, nLng, { label = null, center = true, zoom = null, reverse = false } = {}) {
        draft.lat = nLat;
        draft.lng = nLng;
        if (label !== null) draft.label = label;
        latF.input.value = fmtCoord(nLat);
        lngF.input.value = fmtCoord(nLng);
        latF.classList.add('filled');
        lngF.classList.add('filled');
        mapCtrl && mapCtrl.setPoint(nLat, nLng, { center, zoom, label: draft.label });
        if (draft.enabled) commitRule(true, { silent: true });
        if (reverse) requestReverse(nLat, nLng);
        renderPresets();
      }

      // 4. Strip de locais salvos + cidades rápidas
      const presetsEl = h('div.geo-presets');
      function renderPresets() {
        const items = [];
        for (const p of data.saved) {
          const near = Math.abs(p.lat - draft.lat) < 0.01 && Math.abs(p.lng - draft.lng) < 0.01;
          const rm = h('span.geo-pill-x', {
            role: 'button',
            title: 'Remover favorito',
            onclick: (e) => {
              e.stopPropagation();
              send({ t: 'geoDeletePlace', pid: p.id });
              data.saved = data.saved.filter((x) => x.id !== p.id);
              Sound.play('close');
              mapCtrl && mapCtrl.refreshStar();
              renderPresets();
            },
          }, svg(ICONS.x));
          items.push(h('button.geo-pill' + (near ? '.on' : ''), {
            type: 'button',
            onclick: () => {
              Sound.play('click');
              applyPoint(p.lat, p.lng, { label: p.name, center: true, zoom: 13 });
            },
          }, svg(ICONS.starSolid), h('span', null, p.name), rm));
        }
        for (const p of PRESETS) {
          const near = Math.abs(p.lat - draft.lat) < 0.02 && Math.abs(p.lng - draft.lng) < 0.02;
          items.push(h('button.geo-pill' + (near ? '.on' : ''), {
            type: 'button',
            onclick: () => {
              Sound.play('click');
              applyPoint(p.lat, p.lng, { label: p.name, center: true, zoom: 12 });
            },
          }, h('span', null, p.name)));
        }
        presetsEl.replaceChildren(...items);
      }
      renderPresets();

      // 5. Coordenadas + precisão
      const coordsGrid = h('div.geo-coords', null,
        h('div.geo-coord-col', null, h('span', null, 'Latitude'), latF),
        h('div.geo-coord-col', null, h('span', null, 'Longitude'), lngF),
      );

      const accVal = h('span.geo-acc-val', null, `±${Math.round(draft.accuracy)} m`);
      const accSlider = UI.slider({
        min: 5, max: 500, step: 5, value: Math.round(draft.accuracy), width: 170, label: 'Precisão do GPS',
        onInput: (v) => {
          draft.accuracy = v;
          accVal.textContent = `±${Math.round(v)} m`;
          mapCtrl && mapCtrl.setAccuracy(v);
        },
        onChange: (v) => {
          draft.accuracy = v;
          if (draft.enabled) commitRule(true, { silent: true });
        },
      });
      const accRow = h('div.geo-acc-row', null,
        h('span.geo-acc-lbl', null, 'Precisão do GPS'),
        h('div', { style: 'display:flex;align-items:center;gap:8px' }, accSlider, accVal),
      );

      // 6. Aviso de persistência + botões de ação
      const lockNote = h('div.geo-lock-note' + (isOn ? '.on' : ''), null,
        svg(isOn ? ICONS.lock : ICONS.mapPin),
        h('span', null, isOn
          ? `Fixado permanentemente em ${editingSite} — continua ativo em novas abas, links e reinícios até você desligar.`
          : `Clique no mapa ou busque uma cidade e ative para fixar esta localização em ${editingSite}.`),
      );

      const curTabMatches = t && t.url && siteKey(t.url) === editingSite;
      const reloadBtn = curTabMatches
        ? UI.button('Recarregar aba', {
            variant: isOn ? 'primary' : '',
            icon: ICONS.rotateCw,
            onClick: () => {
              if (!draft.enabled) commitRule(true);
              Pop.hide({ instant: true });
              send({ t: 'reload', id: t.id });
            },
          })
        : null;

      const primaryBtn = !isOn
        ? UI.button('Ativar neste site', {
            variant: 'primary',
            icon: ICONS.mapPin,
            onClick: () => {
              commitRule(true);
              renderPanel();
              if (curTabMatches) toast(`Ativo em ${editingSite} · recarregue a aba para atualizar o site`);
            },
          })
        : UI.button('Desativar', {
            variant: 'ghost',
            onClick: () => {
              commitRule(false);
              renderPanel();
            },
          });

      const actions = h('div.dlg-actions', null,
        isOn ? primaryBtn : h('span'),
        h('div.geo-acts-r', null, isOn ? reloadBtn : [reloadBtn, primaryBtn].filter(Boolean)),
      );

      panel.replaceChildren(head, tabsBar, searchWrap, mapCtrl.el, presetsEl, coordsGrid, accRow, lockNote, actions);

      // Expõe callbacks para resultados assíncronos de busca/reverse
      activePanel.onSearch = (items) => {
        if (!resBox) return;
        if (!items.length) {
          resBox.replaceChildren(h('div.geo-res-empty', null, 'Nenhum lugar encontrado'));
          resBox.hidden = false;
          return;
        }
        resBox.replaceChildren(...items.map((it) =>
          h('button.geo-res-it', {
            type: 'button',
            onclick: () => {
              resBox.hidden = true;
              const shortLabel = it.sub ? `${it.name}, ${it.sub.split(',')[0].trim()}` : it.name;
              searchF.input.value = shortLabel;
              searchF.classList.add('filled');
              Sound.play('switch');
              applyPoint(it.lat, it.lng, { label: shortLabel, center: true, zoom: 13 });
            },
          }, svg(ICONS.mapPin), h('span.geo-res-tx', null, h('span.geo-res-n', null, it.name), it.sub ? h('span.geo-res-s', null, it.sub) : null)),
        ));
        resBox.hidden = false;
      };
      activePanel.onReverse = (site, lat, lng, label) => {
        if (site !== editingSite || !label) return;
        if (Math.abs(draft.lat - lat) > 1e-4 || Math.abs(draft.lng - lng) > 1e-4) return;
        draft.label = label;
        mapCtrl && mapCtrl.setLabel(label);
        if (draft.enabled) commitRule(true, { silent: true });
      };
    }

    activePanel = {
      pendingSearch: 0,
      pendingRev: null,
      onSearch: null,
      onReverse: null,
      onThemeChange() { mapCtrl && mapCtrl.render(); },
      onExternalSync() {
        if (mode === 'sites') renderPanel();
        else if (mapCtrl) mapCtrl.refreshStar();
      },
    };

    renderPanel();
    Pop.show(panel, {
      mode: 'dim',
      anchor: $('#b-geo'),
      align: 'right',
      onClose: () => {
        clearTimeout(searchTimer);
        clearTimeout(reverseTimer);
        if (mapCtrl) { mapCtrl.destroy(); mapCtrl = null; }
        activePanel = null;
      },
    });
    Sound.play('open');
  }

  function recv(m) {
    switch (m.t) {
      case 'geoState':
        data = normalizeData(m.data);
        syncButton();
        if (activePanel && activePanel.onExternalSync) activePanel.onExternalSync();
        break;
      case 'geoSearch':
        if (activePanel && activePanel.pendingSearch === m.seq && activePanel.onSearch) {
          activePanel.onSearch(Array.isArray(m.items) ? m.items : []);
        }
        break;
      case 'geoReverse':
        if (activePanel && activePanel.pendingRev && activePanel.pendingRev.seq === m.seq && activePanel.onReverse) {
          activePanel.onReverse(activePanel.pendingRev.site, m.lat, m.lng, m.label || '');
        }
        break;
    }
  }

  function onThemeChange() {
    if (activePanel && activePanel.onThemeChange) activePanel.onThemeChange();
  }

  return { open, recv, syncButton, siteKey, onThemeChange };
})();

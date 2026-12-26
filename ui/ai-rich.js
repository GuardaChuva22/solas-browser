'use strict';
/* ═══════════════════════════ Solas — Renderizações Ricas da Área de IA ═══════════════════════════
 * - Visualizador 3D Interativo (Three.js em iframe sandboxed + painel de controles Design Kit)
 * - Player de Áudio com Waveform Real (Web Audio API + seek/velocidade/volume)
 * - Player de Vídeo Studio (controles glass customizados, seek HTTP Range, loop, velocidade, tela cheia)
 * - Tabelas & Planilhas Interativas (ordenação, filtro rápido, cópia CSV/TSV, expansão em modal)
 *
 * Usa exclusivamente componentes do Design Kit (ui/kit.js + ui/kit.css).
 */

const AiRich = (() => {
  const AUDIO_EXTS = new Set(['mp3', 'wav', 'ogg', 'opus', 'm4a', 'aac', 'flac', 'weba']);
  const VIDEO_EXTS = new Set(['mp4', 'm4v', 'webm', 'mov', 'ogv']);
  const MODEL3D_EXTS = new Set(['glb', 'gltf', 'obj', 'stl', 'ply']);

  const waveformCache = new Map();
  let activeMediaEl = null;
  let cardSeq = 0;

  // Registro de iframes 3D ativos para despachar eventos postMessage e limitar contextos WebGL
  const MAX_LIVE_3D = 2;
  const MAX_AUTO_3D_BYTES = 25 * 1024 * 1024;
  const live3D = new Map();
  const active3D = new Set();
  window.addEventListener('message', (e) => {
    const d = e.data;
    if (!d || !d.__solas3d) return;
    // Localiza pelo source do iframe
    for (const entry of live3D.values()) {
      if (entry.iframe?.contentWindow === e.source) {
        entry.onMessage(d);
        break;
      }
    }
  });

  function evictOldest3D(exceptId) {
    if (active3D.size < MAX_LIVE_3D) return;
    let victim = null;
    for (const id of active3D) {
      if (id === exceptId) continue;
      const e = live3D.get(id);
      if (!e || e.isModal) continue;
      if (!victim || (!e.isInView && victim.isInView) || (e.isInView === victim.isInView && e.lastActiveAt < victim.lastActiveAt)) {
        victim = e;
      }
    }
    if (victim) victim.deactivate('Cena 3D pausada para economizar memória.', 'Reativar 3D');
  }

  function onFrameCrashed() {
    for (const id of Array.from(active3D)) {
      const e = live3D.get(id);
      if (e) e.probeAlive();
    }
  }

  function onGpuRestarted() {
    for (const id of Array.from(active3D)) {
      const e = live3D.get(id);
      if (e) e.probeAlive();
    }
  }

  // Sincroniza tema claro/escuro com todos os viewports 3D abertos
  const themeObserver = new MutationObserver(() => {
    const theme = document.body.classList.contains('light') ? 'light' : 'dark';
    for (const entry of live3D.values()) {
      entry.post({ type: 'action', action: 'setTheme', value: theme });
    }
  });
  if (document.body) themeObserver.observe(document.body, { attributes: true, attributeFilter: ['class'] });

  function pauseOtherMedia(el) {
    if (activeMediaEl && activeMediaEl !== el && typeof activeMediaEl.pause === 'function') {
      try { activeMediaEl.pause(); } catch {}
    }
    activeMediaEl = el;
  }

  function fmtTime(sec) {
    const s = Number(sec);
    if (!Number.isFinite(s) || s < 0) return '0:00';
    const hrs = Math.floor(s / 3600);
    const mins = Math.floor((s % 3600) / 60);
    const secs = Math.floor(s % 60);
    if (hrs > 0) return `${hrs}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
    return `${mins}:${String(secs).padStart(2, '0')}`;
  }

  function extOf(p) {
    const clean = String(p || '').split(/[?#]/)[0];
    const dot = clean.lastIndexOf('.');
    return dot >= 0 ? clean.slice(dot + 1).toLowerCase() : '';
  }

  function baseOf(p, fallback = 'arquivo') {
    const clean = String(p || '').split(/[?#]/)[0].replace(/[\\/]+$/, '');
    const parts = clean.split(/[\\/]/);
    return parts[parts.length - 1] || fallback;
  }

  function isAudioExt(ext) { return AUDIO_EXTS.has(String(ext || '').toLowerCase()); }
  function isVideoExt(ext) { return VIDEO_EXTS.has(String(ext || '').toLowerCase()); }
  function isModel3DExt(ext) { return MODEL3D_EXTS.has(String(ext || '').toLowerCase()); }

  function hashStr(s) {
    let h = 2166136261;
    const str = String(s || '');
    for (let i = 0; i < str.length; i++) {
      h ^= str.charCodeAt(i);
      h = Math.imul(h, 16777619);
    }
    return (h >>> 0).toString(36);
  }

  function saveLocalOrRemote(src, source, name) {
    send({
      t: 'ai',
      op: 'saveImage',
      src,
      source: source || (/^https?:\/\//i.test(src) ? 'url' : 'local'),
      name: name || baseOf(src),
    });
  }

  /* ═══════════════════════════ 1. VISUALIZADOR 3D INTERATIVO ═══════════════════════════ */

  function normalizeControl(c, idx) {
    if (!c || typeof c !== 'object') return null;
    const type = String(c.type || 'slider').toLowerCase();
    const id = String(c.id || `ctrl_${idx}`);
    const label = String(c.label || id);
    const out = { id, type, label, bind: c.bind || '', unit: c.unit || '' };
    if (type === 'slider' || type === 'number' || type === 'range') {
      out.type = 'slider';
      out.min = Number.isFinite(Number(c.min)) ? Number(c.min) : 0;
      out.max = Number.isFinite(Number(c.max)) ? Number(c.max) : 1;
      out.step = Number.isFinite(Number(c.step)) && Number(c.step) > 0 ? Number(c.step) : ((out.max - out.min) / 100 || 0.01);
      out.value = Number.isFinite(Number(c.value)) ? Number(c.value) : out.min;
    } else if (type === 'toggle' || type === 'switch' || type === 'boolean') {
      out.type = 'toggle';
      out.value = !!c.value;
    } else if (type === 'checkbox' || type === 'check') {
      out.type = 'checkbox';
      out.value = !!c.value;
    } else if (type === 'seg' || type === 'segmented') {
      out.type = 'seg';
      out.options = (Array.isArray(c.options) ? c.options : []).map((o) =>
        Array.isArray(o) ? [o[0], String(o[1] ?? o[0])] : [o, String(o)]
      );
      out.value = c.value !== undefined ? c.value : (out.options[0]?.[0] ?? '');
    } else if (type === 'select' || type === 'dropdown') {
      out.type = 'select';
      out.options = (Array.isArray(c.options) ? c.options : []).map((o) =>
        Array.isArray(o) ? [o[0], String(o[1] ?? o[0])] : [o, String(o)]
      );
      out.value = c.value !== undefined ? c.value : (out.options[0]?.[0] ?? '');
    } else if (type === 'color' || type === 'swatch') {
      out.type = 'color';
      out.options = Array.isArray(c.options) && c.options.length
        ? c.options
        : ['#e2e8f0', '#3b82f6', '#22c55e', '#f59e0b', '#ef4444', '#a855f7', '#1e293b'];
      out.value = String(c.value || out.options[0]);
    } else if (type === 'button' || type === 'action') {
      out.type = 'button';
      out.action = String(c.action || id);
      out.variant = c.variant || 'ghost';
    } else {
      return null;
    }
    return out;
  }

  function buildCheckboxEl(checked, onChange, label) {
    const box = h('button.ai-rich-chk' + (checked ? '.on' : ''), {
      type: 'button',
      role: 'checkbox',
      'aria-checked': String(!!checked),
      'aria-label': label || null,
    }, svg(ICONS.check));
    box.addEventListener('click', () => {
      const v = !box.classList.contains('on');
      box.classList.toggle('on', v);
      box.setAttribute('aria-checked', String(v));
      Sound.play('toggle');
      onChange(v);
    });
    box.setValue = (v) => {
      box.classList.toggle('on', !!v);
      box.setAttribute('aria-checked', String(!!v));
    };
    return box;
  }

  function build3DControlsPanel(controls, state, onParamChange, onAction, onResetAll) {
    const panel = h('div.ai-3d-panel');
    const hd = h('div.ai-3d-panel-hd', null,
      h('span.ai-3d-panel-title', null, svg(ICONS.sliders), h('span', null, 'Parâmetros')),
      UI.iconButton(ICONS.rotateCcw, { label: 'Restaurar padrões', size: 'sm', onClick: onResetAll }),
    );
    const list = h('div.ai-3d-ctrl-list');
    const setters = new Map();

    for (const c of controls) {
      if (c.type === 'slider') {
        const dec = c.step < 0.05 ? 2 : (c.step < 1 ? 1 : 0);
        const fmt = (v) => `${Number(v).toFixed(dec)}${c.unit ? ' ' + c.unit : ''}`;
        const valEl = h('span.ai-3d-ctrl-val', null, fmt(state[c.id]));
        const sl = UI.slider({
          min: c.min,
          max: c.max,
          step: c.step,
          value: state[c.id],
          width: 148,
          label: c.label,
          onInput: (v) => { valEl.textContent = fmt(v); onParamChange(c, v); },
        });
        setters.set(c.id, (v) => { sl.set(v); valEl.textContent = fmt(v); });
        list.append(h('div.ai-3d-ctrl.slider', null,
          h('div.ai-3d-ctrl-top', null, h('span.ai-3d-ctrl-lbl', null, c.label), valEl),
          sl,
        ));
      } else if (c.type === 'toggle') {
        const tg = UI.toggle(!!state[c.id], (v) => onParamChange(c, v), { label: c.label });
        setters.set(c.id, (v) => { tg.classList.toggle('on', !!v); tg.setAttribute('aria-checked', String(!!v)); });
        list.append(h('div.ai-3d-ctrl.inline', null,
          h('span.ai-3d-ctrl-lbl', null, c.label),
          tg,
        ));
      } else if (c.type === 'checkbox') {
        const chk = buildCheckboxEl(!!state[c.id], (v) => onParamChange(c, v), c.label);
        setters.set(c.id, (v) => chk.setValue(v));
        list.append(h('div.ai-3d-ctrl.inline', null,
          h('span.ai-3d-ctrl-lbl', null, c.label),
          chk,
        ));
      } else if (c.type === 'seg') {
        const sg = UI.seg(c.options, state[c.id], (v) => onParamChange(c, v), { size: 'sm' });
        setters.set(c.id, (v) => {
          const idx = c.options.findIndex(([ov]) => ov === v);
          const btns = sg.querySelectorAll('button');
          if (idx >= 0 && btns[idx]) btns[idx].click();
        });
        list.append(h('div.ai-3d-ctrl.stack', null,
          h('span.ai-3d-ctrl-lbl', null, c.label),
          sg,
        ));
      } else if (c.type === 'select') {
        const sel = UI.select(c.options, state[c.id], (v) => onParamChange(c, v), { label: c.label });
        setters.set(c.id, (v) => { sel.value = v; });
        list.append(h('div.ai-3d-ctrl.stack', null,
          h('span.ai-3d-ctrl-lbl', null, c.label),
          sel,
        ));
      } else if (c.type === 'color') {
        const swWrap = h('div.ai-3d-swatches');
        const swBtns = [];
        for (const col of c.options) {
          const sw = UI.swatch(col, {
            on: String(state[c.id]).toLowerCase() === String(col).toLowerCase(),
            label: `${c.label}: ${col}`,
            onClick: () => {
              swBtns.forEach((b) => b.classList.toggle('on', b === sw));
              onParamChange(c, col);
            },
          });
          sw.dataset.col = String(col).toLowerCase();
          swBtns.push(sw);
          swWrap.append(sw);
        }
        setters.set(c.id, (v) => {
          const vl = String(v).toLowerCase();
          swBtns.forEach((b) => b.classList.toggle('on', b.dataset.col === vl));
        });
        list.append(h('div.ai-3d-ctrl.stack', null,
          h('span.ai-3d-ctrl-lbl', null, c.label),
          swWrap,
        ));
      } else if (c.type === 'button') {
        const btn = UI.button(c.label, {
          variant: c.variant,
          size: 'sm',
          onClick: () => onAction(c.action),
        });
        list.append(h('div.ai-3d-ctrl.btn-row', null, btn));
      }
    }

    panel.append(hd, list);
    panel.syncValues = (newState) => {
      for (const [k, fn] of setters.entries()) {
        if (k in newState) fn(newState[k]);
      }
    };
    return panel;
  }

  function create3DCard(spec, { resolveMedia, openRichModal }) {
    const cardId = `s3d_${++cardSeq}`;
    const controls = (Array.isArray(spec.controls) ? spec.controls : [])
      .map(normalizeControl)
      .filter(Boolean);

    const defaults = {};
    for (const c of controls) {
      if (c.type !== 'button') defaults[c.id] = c.value;
    }
    const state = { ...defaults };

    let resolvedModel = null;
    if (spec.src) {
      resolvedModel = resolveMedia ? resolveMedia(spec.src) : { source: 'url', src: spec.src, url: spec.src };
    }

    const title = spec.title || (resolvedModel ? baseOf(resolvedModel.src, 'Modelo 3D') : 'Cena 3D Interativa');
    const modelExt = resolvedModel ? extOf(resolvedModel.src) : '3d';
    const metaBadge = h('span.ai-3d-badge', null, (modelExt || '3D').toUpperCase());
    const statusOverlay = h('div.ai-3d-loading', null,
      h('span.ai-spinner'),
      h('span', null, 'Carregando cena 3D…'),
    );
    const errBanner = h('div.ai-3d-err', { hidden: true });

    let gridOn = spec.grid !== false;
    let rotOn = !!spec.autoRotate;
    let wireOn = false;
    let panelOpen = controls.length > 0;
    let booted = false;
    let disposed = false;
    let forceLoad = !!spec._forceLoad;
    let starting = false;
    let bootTimer = 0;
    let pongTimer = 0;
    let blankTimer = 0;
    let entry = null;

    const iframe = h('iframe.ai-3d-frame', {
      sandbox: 'allow-scripts',
      loading: 'lazy',
      title: `Visualizador 3D: ${title}`,
    });

    const animBar = h('div.ai-3d-animbar', { hidden: true });
    const stage = h('div.ai-3d-stage', null, iframe, statusOverlay, errBanner, animBar);

    const clearWatchdogs = () => {
      if (bootTimer) { clearTimeout(bootTimer); bootTimer = 0; }
      if (pongTimer) { clearTimeout(pongTimer); pongTimer = 0; }
      if (blankTimer) { clearTimeout(blankTimer); blankTimer = 0; }
    };

    const showErrState = (message, btnLabel = 'Recarregar 3D', variant = 'ghost', onActionClick = null) => {
      statusOverlay.hidden = true;
      errBanner.hidden = false;
      errBanner.replaceChildren(
        h('span', null, message || 'Erro ao renderizar 3D'),
        btnLabel
          ? UI.button(btnLabel, {
              variant,
              size: 'sm',
              onClick: () => (onActionClick ? onActionClick() : reloadFrame(true)),
            })
          : null,
      );
    };

    const postToFrame = (msg) => {
      if (booted && iframe.contentWindow) iframe.contentWindow.postMessage(msg, '*');
    };

    const sendInit = () => {
      const theme = document.body.classList.contains('light') ? 'light' : 'dark';
      postToFrame({
        type: 'init',
        spec: {
          _cardId: cardId,
          modelUrl: resolvedModel ? resolvedModel.url : '',
          modelExt,
          script: spec.script || '',
          grid: gridOn,
          autoRotate: rotOn,
          autoRotateSpeed: spec.autoRotateSpeed || 1.6,
          lighting: spec.lighting || 'studio',
          camera: spec.camera || null,
          theme,
          controls: controls.map(({ id, bind }) => ({ id, bind })),
          initialParams: { ...state },
        },
      });
    };

    const onParamChange = (ctrl, val) => {
      state[ctrl.id] = val;
      postToFrame({ type: 'param', id: ctrl.id, value: val, bind: ctrl.bind || '' });
    };

    const onAction = (act, val) => {
      postToFrame({ type: 'action', action: act, value: val });
    };

    const onResetAll = () => {
      Object.assign(state, defaults);
      if (panelEl) panelEl.syncValues(state);
      for (const c of controls) {
        if (c.type !== 'button') postToFrame({ type: 'param', id: c.id, value: state[c.id], bind: c.bind || '' });
      }
      postToFrame({ type: 'action', action: 'resetCamera' });
      Sound.play('tick');
    };

    const panelEl = controls.length
      ? build3DControlsPanel(controls, state, onParamChange, onAction, onResetAll)
      : null;

    const btnRot = UI.iconButton(ICONS.rotateCw, {
      label: 'Auto-rotacionar',
      size: 'sm',
      active: rotOn,
      onClick: () => { rotOn = !rotOn; btnRot.classList.toggle('on', rotOn); onAction('toggleAutoRotate'); },
    });
    const btnGrid = UI.iconButton(ICONS.grid, {
      label: 'Grade de piso',
      size: 'sm',
      active: gridOn,
      onClick: () => { gridOn = !gridOn; btnGrid.classList.toggle('on', gridOn); onAction('toggleGrid'); },
    });
    const btnWire = UI.iconButton(ICONS.box, {
      label: 'Wireframe',
      size: 'sm',
      onClick: () => { wireOn = !wireOn; btnWire.classList.toggle('on', wireOn); onAction('toggleWireframe'); },
    });
    const btnReset = UI.iconButton(ICONS.rotateCcw, {
      label: 'Centralizar câmera',
      size: 'sm',
      onClick: () => onAction('resetCamera'),
    });
    const btnShot = UI.iconButton(ICONS.camera, {
      label: 'Copiar captura PNG',
      size: 'sm',
      onClick: () => postToFrame({ type: 'action', action: 'screenshot', mode: 'copy' }),
    });
    const btnPanel = controls.length
      ? UI.iconButton(ICONS.sliders, {
          label: 'Mostrar/ocultar parâmetros',
          size: 'sm',
          active: panelOpen,
          onClick: () => {
            panelOpen = !panelOpen;
            btnPanel.classList.toggle('on', panelOpen);
            bodyEl.classList.toggle('has-panel', panelOpen);
            if (panelEl) panelEl.hidden = !panelOpen;
          },
        })
      : null;

    const btnFolder = resolvedModel?.source === 'local'
      ? UI.iconButton(ICONS.folder, {
          label: 'Mostrar na pasta',
          size: 'sm',
          onClick: () => send({ t: 'revealPath', path: resolvedModel.src }),
        })
      : null;

    const btnExpand = openRichModal
      ? UI.iconButton(ICONS.maximize, {
          label: 'Expandir visualizador 3D',
          size: 'sm',
          onClick: () => openRichModal({ kind: '3d', title, spec: { ...spec, controls, _state: { ...state } }, resolveMedia }),
        })
      : null;

    const head = h('div.ai-3d-head', null,
      h('div.ai-3d-title-wrap', null,
        h('span.ai-3d-ico', null, svg(ICONS.box)),
        h('span.ai-3d-title', { title }, title),
        metaBadge,
      ),
      h('div.ai-3d-tools', null,
        btnRot, btnGrid, btnWire, btnReset, btnShot, btnPanel, btnFolder, btnExpand,
      ),
    );

    const bodyEl = h(`div.ai-3d-body${panelOpen ? '.has-panel' : ''}`, null, stage, panelEl);
    const card = h('div.ai-rich-card.ai-3d-card', { dataset: { richKey: spec._richKey || cardId } }, head, bodyEl);

    const deactivateFrame = (reason = 'Cena 3D pausada para economizar memória.', btnLabel = 'Reativar 3D') => {
      if (disposed) return;
      clearWatchdogs();
      active3D.delete(cardId);
      postToFrame({ type: 'dispose' });
      booted = false;
      starting = false;
      showErrState(reason, btnLabel, 'ghost', () => reloadFrame(true));
      blankTimer = setTimeout(() => {
        blankTimer = 0;
        if (!booted && !starting) iframe.src = 'about:blank';
      }, 60);
    };

    const startIframe = async (force = false) => {
      if (disposed || starting || booted || (iframe.src && iframe.src !== 'about:blank')) return;
      if (force) forceLoad = true;
      starting = true;
      clearWatchdogs();
      errBanner.hidden = true;
      statusOverlay.hidden = false;

      if (!forceLoad && resolvedModel?.source === 'local' && resolvedModel.url) {
        try {
          const head = await fetch(resolvedModel.url, { method: 'HEAD' });
          if (disposed) return;
          const bytes = Number(head.headers.get('Content-Length') || 0);
          if (bytes > MAX_AUTO_3D_BYTES) {
            starting = false;
            const mb = (bytes / (1024 * 1024)).toFixed(1);
            showErrState(`Modelo 3D grande (${mb} MB). Carregue sob demanda para evitar travamentos.`, `Carregar 3D (${mb} MB)`, 'primary', () => startIframe(true));
            return;
          }
        } catch {}
      }
      if (disposed) return;
      evictOldest3D(cardId);
      entry.lastActiveAt = Date.now();
      active3D.add(cardId);
      iframe.src = `http://solas.localhost/ai-3d-frame.html?v=${Date.now()}`;
      bootTimer = setTimeout(() => {
        bootTimer = 0;
        if (!booted && !disposed) {
          deactivateFrame('Tempo esgotado ao carregar o visualizador 3D.', 'Tentar novamente');
        }
      }, 18000);
    };

    const reloadFrame = (force = true) => {
      if (disposed) return;
      clearWatchdogs();
      active3D.delete(cardId);
      postToFrame({ type: 'dispose' });
      booted = false;
      starting = false;
      iframe.src = 'about:blank';
      setTimeout(() => { if (!disposed) startIframe(force); }, 40);
    };

    entry = {
      cardId,
      iframe,
      isInView: false,
      isModal: !openRichModal,
      lastActiveAt: Date.now(),
      post: postToFrame,
      deactivate: deactivateFrame,
      probeAlive: () => {
        if (disposed || !active3D.has(cardId)) return;
        if (pongTimer) clearTimeout(pongTimer);
        if (!booted || !iframe.contentWindow) {
          deactivateFrame('O visualizador 3D encerrou inesperadamente.', 'Recarregar 3D');
          return;
        }
        try { iframe.contentWindow.postMessage({ type: 'ping' }, '*'); } catch {}
        pongTimer = setTimeout(() => {
          pongTimer = 0;
          deactivateFrame('O visualizador 3D encerrou inesperadamente.', 'Recarregar 3D');
        }, 450);
      },
      onMessage: async (d) => {
        if (d.type === 'pong') {
          if (pongTimer) { clearTimeout(pongTimer); pongTimer = 0; }
          return;
        }
        if (d.type === 'booted') {
          if (booted) {
            // iframe foi recarregado (ex.: nó movido no DOM): estado antigo do motor já não existe
            statusOverlay.hidden = false;
          }
          booted = true;
          starting = false;
          entry.lastActiveAt = Date.now();
          sendInit();
        } else if (d.type === 'ready') {
          clearWatchdogs();
          statusOverlay.hidden = true;
          errBanner.hidden = true;
          const m = d.meta || {};
          if (m.triangles > 0) {
            metaBadge.textContent = `${(modelExt || '3D').toUpperCase()} · ${m.triangles.toLocaleString('pt-BR')} tris`;
          }
          if (Array.isArray(m.animations) && m.animations.length) {
            animBar.hidden = false;
            animBar.replaceChildren();
            let playing = true;
            const playBtn = UI.iconButton(ICONS.pauseSolid, {
              label: 'Pausar/Reproduzir animação',
              size: 'sm',
              onClick: () => {
                playing = !playing;
                playBtn.replaceChildren(svg(playing ? ICONS.pauseSolid : ICONS.playSolid));
                onAction('toggleAnim');
              },
            });
            animBar.append(playBtn);
            if (m.animations.length > 1) {
              animBar.append(UI.select(
                m.animations.map((a) => [a.index, a.name]),
                0,
                (idx) => onAction('playClip', idx),
                { label: 'Animação' }
              ));
            } else {
              animBar.append(h('span.ai-3d-anim-lbl', null, m.animations[0].name));
            }
          }
        } else if (d.type === 'error') {
          clearWatchdogs();
          starting = false;
          showErrState(d.message || 'Erro ao renderizar 3D', 'Recarregar 3D', 'ghost', () => reloadFrame(true));
        } else if (d.type === 'screenshot' && d.dataUrl) {
          try {
            const res = await fetch(d.dataUrl);
            const blob = await res.blob();
            await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
            toast('Captura 3D copiada');
            Sound.play('tick');
          } catch {
            toast('Não foi possível copiar a captura');
          }
        }
      },
    };
    live3D.set(cardId, entry);

    // Lazy-init quando o card entra na viewport e pausa loop quando sai de vista
    let io = null;
    if ('IntersectionObserver' in window) {
      let visTimer = 0;
      io = new IntersectionObserver((entries) => {
        const vis = entries.some((e) => e.isIntersecting);
        entry.isInView = vis;
        if (visTimer) { clearTimeout(visTimer); visTimer = 0; }
        if (vis) {
          entry.lastActiveAt = Date.now();
          // Pequeno atraso: rajadas de re-render do feed / rolagem rápida não criam contextos WebGL à toa
          if (!booted && !starting && errBanner.hidden) {
            visTimer = setTimeout(() => {
              visTimer = 0;
              if (!disposed && entry.isInView && card.isConnected && !booted && !starting && errBanner.hidden) startIframe(false);
            }, 280);
          }
        }
        postToFrame({ type: 'visibility', visible: vis });
      }, { rootMargin: '80px' });
      card._clearVisTimer = () => { if (visTimer) { clearTimeout(visTimer); visTimer = 0; } };
      io.observe(card);
    } else {
      entry.isInView = true;
      startIframe(false);
    }

    // Limpa registro e libera WebGL quando removido do DOM
    card._dispose3D = () => {
      if (disposed) return;
      disposed = true;
      card._clearVisTimer?.();
      io?.disconnect();
      clearWatchdogs();
      postToFrame({ type: 'dispose' });
      active3D.delete(cardId);
      live3D.delete(cardId);
      booted = false;
      starting = false;
    };
    return card;
  }

  /* ═══════════════════════════ 2. PLAYER DE ÁUDIO COM WAVEFORM ═══════════════════════════ */

  async function extractWaveformPeaks(url, barCount = 88) {
    const cacheKey = `${url}|${barCount}`;
    if (waveformCache.has(cacheKey)) return waveformCache.get(cacheKey);
    try {
      const resp = await fetch(url);
      if (!resp.ok) throw new Error('fetch');
      const buf = await resp.arrayBuffer();
      const AC = window.AudioContext || window.webkitAudioContext;
      const ac = new AC();
      const decoded = await ac.decodeAudioData(buf);
      const ch = decoded.getChannelData(0);
      const step = Math.max(1, Math.floor(ch.length / barCount));
      const peaks = new Float32Array(barCount);
      let max = 0.001;
      for (let i = 0; i < barCount; i++) {
        let sum = 0;
        const start = i * step;
        const end = Math.min(ch.length, start + step);
        const stride = Math.max(1, Math.floor((end - start) / 64));
        let cnt = 0;
        for (let j = start; j < end; j += stride) {
          sum += Math.abs(ch[j]);
          cnt++;
        }
        const v = cnt ? sum / cnt : 0;
        peaks[i] = v;
        if (v > max) max = v;
      }
      for (let i = 0; i < barCount; i++) {
        peaks[i] = Math.max(0.1, Math.pow(peaks[i] / max, 0.78));
      }
      ac.close?.();
      waveformCache.set(cacheKey, peaks);
      return peaks;
    } catch {
      // Fallback determinístico suave caso CORS bloqueie decodeAudioData
      const peaks = new Float32Array(barCount);
      let seed = 0;
      for (let i = 0; i < url.length; i++) seed = (seed * 31 + url.charCodeAt(i)) >>> 0;
      for (let i = 0; i < barCount; i++) {
        seed = (seed * 1664525 + 1013904223) >>> 0;
        const n = (seed / 4294967295);
        const env = Math.sin((i / barCount) * Math.PI);
        peaks[i] = 0.16 + (0.25 + 0.59 * n) * (0.45 + 0.55 * env);
      }
      return peaks;
    }
  }

  function createAudioCard(spec, { resolveMedia }) {
    const res = resolveMedia ? resolveMedia(spec.src) : { source: 'url', src: spec.src, url: spec.src };
    const url = res?.url || spec.src;
    const title = spec.title || spec.caption || baseOf(res?.src || spec.src, 'Áudio');
    const ext = (extOf(res?.src || spec.src) || 'AUDIO').toUpperCase();

    const audio = h('audio', { preload: 'metadata', src: url });
    let peaks = null;
    let hoverRatio = -1;
    let rafId = 0;
    const speeds = [1, 1.25, 1.5, 2, 0.75];
    let speedIdx = 0;

    const playBtn = h('button.ai-aud-play', { type: 'button', 'aria-label': 'Reproduzir' }, svg(ICONS.playSolid));
    const curTimeEl = h('span.ai-aud-time', null, '0:00');
    const durTimeEl = h('span.ai-aud-dur', null, '--:--');
    const hoverTip = h('span.ai-aud-tip', { hidden: true });

    const canvas = h('canvas.ai-aud-wave');
    const waveWrap = h('div.ai-aud-wave-wrap', null, canvas, hoverTip);

    const drawWave = () => {
      const rect = waveWrap.getBoundingClientRect();
      const w = Math.max(80, Math.floor(rect.width));
      const ht = Math.max(32, Math.floor(rect.height || 40));
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      if (canvas.width !== w * dpr || canvas.height !== ht * dpr) {
        canvas.width = w * dpr;
        canvas.height = ht * dpr;
      }
      const ctx = canvas.getContext('2d');
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, ht);

      const cs = getComputedStyle(card);
      const accent = cs.getPropertyValue('--accent').trim() || '#60a5fa';
      const isLight = document.body.classList.contains('light');
      const bgBar = isLight ? 'rgba(15,23,42,0.16)' : 'rgba(255,255,255,0.18)';
      const hovBar = isLight ? 'rgba(15,23,42,0.34)' : 'rgba(255,255,255,0.36)';

      const bars = peaks || new Float32Array(72).fill(0.24);
      const n = bars.length;
      const gap = 2;
      const barW = Math.max(2, (w - gap * (n - 1)) / n);
      const prog = audio.duration > 0 ? audio.currentTime / audio.duration : 0;

      for (let i = 0; i < n; i++) {
        const ratio = (i + 0.5) / n;
        const bh = Math.max(3, bars[i] * (ht - 6));
        const x = i * (barW + gap);
        const y = (ht - bh) / 2;
        if (ratio <= prog) ctx.fillStyle = accent;
        else if (hoverRatio >= 0 && ratio <= hoverRatio) ctx.fillStyle = hovBar;
        else ctx.fillStyle = bgBar;
        ctx.beginPath();
        ctx.roundRect(x, y, barW, bh, Math.min(2, barW / 2));
        ctx.fill();
      }
    };

    const tick = () => {
      rafId = 0;
      curTimeEl.textContent = fmtTime(audio.currentTime);
      drawWave();
      if (!audio.paused && !audio.ended) rafId = requestAnimationFrame(tick);
    };

    const syncPlayIcon = () => {
      const playing = !audio.paused && !audio.ended;
      playBtn.classList.toggle('playing', playing);
      playBtn.replaceChildren(svg(playing ? ICONS.pauseSolid : ICONS.playSolid));
      playBtn.setAttribute('aria-label', playing ? 'Pausar' : 'Reproduzir');
    };

    playBtn.addEventListener('click', () => {
      if (audio.paused) {
        pauseOtherMedia(audio);
        audio.play().catch(() => toast('Não foi possível reproduzir este áudio'));
      } else {
        audio.pause();
      }
    });

    audio.addEventListener('play', () => { syncPlayIcon(); if (!rafId) tick(); });
    audio.addEventListener('pause', () => { syncPlayIcon(); drawWave(); });
    audio.addEventListener('ended', () => { syncPlayIcon(); drawWave(); });
    audio.addEventListener('loadedmetadata', () => {
      durTimeEl.textContent = fmtTime(audio.duration);
      drawWave();
    });
    audio.addEventListener('error', () => {
      durTimeEl.textContent = 'erro';
    });

    const seekFromClientX = (clientX) => {
      const rect = waveWrap.getBoundingClientRect();
      const r = clamp((clientX - rect.left) / Math.max(1, rect.width), 0, 1);
      if (audio.duration > 0) {
        audio.currentTime = r * audio.duration;
        curTimeEl.textContent = fmtTime(audio.currentTime);
        drawWave();
      }
    };

    waveWrap.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      waveWrap.setPointerCapture(e.pointerId);
      seekFromClientX(e.clientX);
      const mv = (ev) => seekFromClientX(ev.clientX);
      const up = () => {
        waveWrap.removeEventListener('pointermove', mv);
        waveWrap.removeEventListener('pointerup', up);
        waveWrap.removeEventListener('pointercancel', up);
      };
      waveWrap.addEventListener('pointermove', mv);
      waveWrap.addEventListener('pointerup', up);
      waveWrap.addEventListener('pointercancel', up);
    });

    waveWrap.addEventListener('pointermove', (e) => {
      const rect = waveWrap.getBoundingClientRect();
      hoverRatio = clamp((e.clientX - rect.left) / Math.max(1, rect.width), 0, 1);
      if (audio.duration > 0) {
        hoverTip.hidden = false;
        hoverTip.textContent = fmtTime(hoverRatio * audio.duration);
        hoverTip.style.left = `${(hoverRatio * 100).toFixed(1)}%`;
      }
      drawWave();
    });
    waveWrap.addEventListener('pointerleave', () => {
      hoverRatio = -1;
      hoverTip.hidden = true;
      drawWave();
    });

    const speedBtn = h('button.ai-aud-pill', {
      type: 'button',
      title: 'Velocidade de reprodução',
      onclick: () => {
        speedIdx = (speedIdx + 1) % speeds.length;
        audio.playbackRate = speeds[speedIdx];
        speedBtn.textContent = `${speeds[speedIdx]}×`;
        Sound.play('tick');
      },
    }, '1×');

    const muteBtn = UI.iconButton(ICONS.volume2, {
      label: 'Silenciar',
      size: 'sm',
      onClick: () => {
        audio.muted = !audio.muted;
        muteBtn.replaceChildren(svg(audio.muted ? ICONS.volumeX : ICONS.volume2));
      },
    });

    const saveBtn = UI.iconButton(ICONS.download, {
      label: 'Salvar em Downloads',
      size: 'sm',
      onClick: () => saveLocalOrRemote(res?.src || spec.src, res?.source, title),
    });

    const folderBtn = res?.source === 'local'
      ? UI.iconButton(ICONS.folder, {
          label: 'Mostrar na pasta',
          size: 'sm',
          onClick: () => send({ t: 'revealPath', path: res.src }),
        })
      : null;

    const card = h('div.ai-rich-card.ai-aud-card', { dataset: { richKey: spec._richKey || hashStr(url) } },
      audio,
      playBtn,
      h('div.ai-aud-main', null,
        h('div.ai-aud-top', null,
          h('div.ai-aud-meta', null,
            h('span.ai-aud-title', { title }, title),
            spec.subtitle ? h('span.ai-aud-sub', null, spec.subtitle) : null,
          ),
          h('div.ai-aud-acts', null,
            h('span.ai-aud-ext', null, ext),
            speedBtn,
            muteBtn,
            saveBtn,
            folderBtn,
          ),
        ),
        waveWrap,
        h('div.ai-aud-times', null, curTimeEl, durTimeEl),
      ),
    );

    new ResizeObserver(() => drawWave()).observe(waveWrap);
    extractWaveformPeaks(url, 84).then((p) => { peaks = p; drawWave(); });

    return card;
  }

  /* ═══════════════════════════ 3. PLAYER DE VÍDEO STUDIO ═══════════════════════════ */

  function createVideoCard(spec, { resolveMedia, openRichModal, inModal = false }) {
    const res = resolveMedia ? resolveMedia(spec.src) : { source: 'url', src: spec.src, url: spec.src };
    const url = res?.url || spec.src;
    const title = spec.title || spec.caption || baseOf(res?.src || spec.src, 'Vídeo');
    const posterRes = spec.poster && resolveMedia ? resolveMedia(spec.poster) : null;

    const video = h('video.ai-vid-el', {
      src: url,
      preload: 'metadata',
      playsinline: '',
      poster: posterRes ? posterRes.url : (spec.poster || null),
    });

    let hideTimer = 0;
    const speeds = [1, 1.25, 1.5, 2, 0.5];
    let speedIdx = 0;

    const bigPlay = h('button.ai-vid-bigplay', { type: 'button', 'aria-label': 'Reproduzir vídeo' }, svg(ICONS.playSolid));
    const playBtn = h('button.ai-vid-ib', { type: 'button', 'aria-label': 'Reproduzir' }, svg(ICONS.playSolid));
    const timeEl = h('span.ai-vid-time', null, '0:00 / 0:00');
    const bufBar = h('div.ai-vid-buf');
    const progBar = h('div.ai-vid-prog');
    const knob = h('div.ai-vid-knob');
    const tipEl = h('span.ai-vid-tip', { hidden: true });
    const scrub = h('div.ai-vid-scrub', null, h('div.ai-vid-rail', null, bufBar, progBar, knob), tipEl);

    const muteBtn = h('button.ai-vid-ib', { type: 'button', title: 'Silenciar' }, svg(ICONS.volume2));
    const volSlider = UI.slider({
      min: 0, max: 1, step: 0.05, value: 1, width: 64, label: 'Volume',
      onInput: (v) => {
        video.volume = v;
        video.muted = v <= 0.001;
        muteBtn.replaceChildren(svg(video.muted ? ICONS.volumeX : ICONS.volume2));
      },
    });

    const loopBtn = h('button.ai-vid-ib', {
      type: 'button',
      title: 'Repetir',
      onclick: () => {
        video.loop = !video.loop;
        loopBtn.classList.toggle('on', video.loop);
        Sound.play('tick');
      },
    }, svg(ICONS.repeat));

    const speedBtn = h('button.ai-vid-pill', {
      type: 'button',
      title: 'Velocidade',
      onclick: () => {
        speedIdx = (speedIdx + 1) % speeds.length;
        video.playbackRate = speeds[speedIdx];
        speedBtn.textContent = `${speeds[speedIdx]}×`;
        Sound.play('tick');
      },
    }, '1×');

    const saveBtn = h('button.ai-vid-ib', {
      type: 'button',
      title: 'Salvar em Downloads',
      onclick: () => saveLocalOrRemote(res?.src || spec.src, res?.source, title),
    }, svg(ICONS.download));

    const folderBtn = res?.source === 'local'
      ? h('button.ai-vid-ib', {
          type: 'button',
          title: 'Mostrar na pasta',
          onclick: () => send({ t: 'revealPath', path: res.src }),
        }, svg(ICONS.folder))
      : null;

    const expandBtn = !inModal && openRichModal
      ? h('button.ai-vid-ib', {
          type: 'button',
          title: 'Tela cheia',
          onclick: () => {
            video.pause();
            openRichModal({ kind: 'video', title, spec: { ...spec, _startAt: video.currentTime }, resolveMedia });
          },
        }, svg(ICONS.maximize))
      : null;

    const togglePlay = () => {
      if (video.paused || video.ended) {
        pauseOtherMedia(video);
        video.play().catch(err => {
          if (err.name !== 'AbortError' && card.isConnected) showFailure();
        });
      } else {
        video.pause();
      }
    };

    bigPlay.addEventListener('click', (e) => { e.stopPropagation(); togglePlay(); });
    playBtn.addEventListener('click', togglePlay);
    video.addEventListener('click', togglePlay);
    muteBtn.addEventListener('click', () => {
      video.muted = !video.muted;
      muteBtn.replaceChildren(svg(video.muted ? ICONS.volumeX : ICONS.volume2));
    });

    const syncUi = () => {
      const playing = !video.paused && !video.ended;
      card.classList.toggle('playing', playing);
      playBtn.replaceChildren(svg(playing ? ICONS.pauseSolid : ICONS.playSolid));
      if (video.duration > 0) {
        const pct = (video.currentTime / video.duration) * 100;
        progBar.style.width = `${pct.toFixed(2)}%`;
        knob.style.left = `${pct.toFixed(2)}%`;
        timeEl.textContent = `${fmtTime(video.currentTime)} / ${fmtTime(video.duration)}`;
      }
      if (video.buffered && video.buffered.length && video.duration > 0) {
        const end = video.buffered.end(video.buffered.length - 1);
        bufBar.style.width = `${Math.min(100, (end / video.duration) * 100).toFixed(1)}%`;
      }
    };

    video.addEventListener('play', syncUi);
    video.addEventListener('pause', syncUi);
    video.addEventListener('ended', syncUi);
    video.addEventListener('timeupdate', syncUi);
    video.addEventListener('progress', syncUi);
    video.addEventListener('loadedmetadata', () => {
      if (spec._startAt > 0) video.currentTime = spec._startAt;
      if (video.videoWidth && video.videoHeight && !inModal) {
        const ratio = video.videoWidth / video.videoHeight;
        stage.style.aspectRatio = `${video.videoWidth} / ${video.videoHeight}`;
        card.style.width = `min(100%, ${Math.max(300, Math.round(520 * ratio))}px)`;
        card.classList.toggle('portrait', ratio < 1);
      }
      syncUi();
    });

    const seekAt = (clientX) => {
      const r = scrub.getBoundingClientRect();
      const pct = clamp((clientX - r.left) / Math.max(1, r.width), 0, 1);
      if (video.duration > 0) {
        video.currentTime = pct * video.duration;
        syncUi();
      }
    };
    scrub.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      scrub.setPointerCapture(e.pointerId);
      seekAt(e.clientX);
      const mv = (ev) => seekAt(ev.clientX);
      const up = () => {
        scrub.removeEventListener('pointermove', mv);
        scrub.removeEventListener('pointerup', up);
        scrub.removeEventListener('pointercancel', up);
      };
      scrub.addEventListener('pointermove', mv);
      scrub.addEventListener('pointerup', up);
      scrub.addEventListener('pointercancel', up);
    });
    scrub.addEventListener('pointermove', (e) => {
      if (!video.duration) return;
      const r = scrub.getBoundingClientRect();
      const pct = clamp((e.clientX - r.left) / Math.max(1, r.width), 0, 1);
      tipEl.hidden = false;
      tipEl.textContent = fmtTime(pct * video.duration);
      tipEl.style.left = `${(pct * 100).toFixed(1)}%`;
    });
    scrub.addEventListener('pointerleave', () => { tipEl.hidden = true; });

    const bar = h('div.ai-vid-bar', { onclick: (e) => e.stopPropagation() },
      scrub,
      h('div.ai-vid-row', null,
        playBtn,
        timeEl,
        h('div.ai-vid-sp'),
        h('div.ai-vid-vol', null, muteBtn, volSlider),
        speedBtn,
        loopBtn,
        saveBtn,
        folderBtn,
        expandBtn,
      ),
    );

    const stage = h('div.ai-vid-stage', null, video, bigPlay, bar);
    stage.addEventListener('pointermove', () => {
      card.classList.add('hud');
      clearTimeout(hideTimer);
      hideTimer = setTimeout(() => card.classList.remove('hud'), 2200);
    });
    stage.addEventListener('pointerleave', () => {
      clearTimeout(hideTimer);
      card.classList.remove('hud');
    });

    const showCap = !inModal && title && !/^(video|vídeo|clip)$/i.test(title);
    const card = h(`figure.ai-rich-card.ai-vid-card${inModal ? '.in-modal' : ''}`, {
      dataset: { richKey: spec._richKey || hashStr(url) },
    }, stage, showCap ? h('figcaption.ai-vid-cap', { title }, title) : null);

    // Uma segunda leitura local contorna falhas de streaming por intervalos no WebView.
    const failure = h('div.ai-vid-failure', { role: 'status', hidden: true });
    const local = res?.source === 'local';
    let retrying = false;
    const showFailure = () => {
      if (retrying || !failure.hidden) return;
      failure.hidden = false;
      const reason = video.error?.code === 3 ? 'Falha ao decodificar o vídeo.' : 'Vídeo indisponível ou formato incompatível.';
      failure.replaceChildren(h('span', null, reason), UI.button('Tentar novamente', {
        size: 'sm', onClick: async () => {
          retrying = true;
          failure.replaceChildren(h('span', null, 'Carregando vídeo…'));
          try {
            let next = url;
            if (local) {
              const info = await fetch(url, { method: 'HEAD' });
              const bytes = Number(info.headers.get('Content-Length'));
              if (info.ok && bytes > 0 && bytes <= 96 * 1024 * 1024 && info.headers.get('Content-Type')?.startsWith('video/')) {
                const response = await fetch(url);
                if (response.ok) {
                  const blob = await response.blob();
                  if (!card.isConnected) return;
                  if (blob.size === bytes) next = URL.createObjectURL(blob);
                }
              }
            }
            if (!card.isConnected) return;
            video.src = next;
            if (next !== url) {
              const release = () => {
                URL.revokeObjectURL(next);
                video.removeEventListener('loadeddata', release);
                video.removeEventListener('error', release);
              };
              video.addEventListener('loadeddata', release);
              video.addEventListener('error', release);
            }
            await video.play();
            failure.hidden = true;
          } catch {
            failure.hidden = true;
            retrying = false;
            showFailure();
          } finally { retrying = false; }
        },
      }));
      if (local) failure.append(UI.button('Abrir no sistema', {
        variant: 'ghost', size: 'sm', onClick: () => send({ t: 'openPath', path: res.src }),
      }));
    };
    video.addEventListener('error', showFailure);
    video.addEventListener('playing', () => { failure.hidden = true; });
    card.append(failure);

    return card;
  }

  /* ═══════════════════════════ 4. TABELAS & PLANILHAS INTERATIVAS ═══════════════════════════ */

  function parseCsv(text, sep = null) {
    const src = String(text || '').replace(/\r\n/g, '\n').trim();
    if (!src) return { headers: [], rows: [] };
    if (!sep) {
      const firstLine = src.split('\n')[0] || '';
      const tabs = (firstLine.match(/\t/g) || []).length;
      const semis = (firstLine.match(/;/g) || []).length;
      const commas = (firstLine.match(/,/g) || []).length;
      sep = tabs >= commas && tabs > 0 ? '\t' : (semis > commas ? ';' : ',');
    }
    const rows = [];
    let row = [], cur = '', inQ = false;
    for (let i = 0; i < src.length; i++) {
      const ch = src[i];
      if (inQ) {
        if (ch === '"' && src[i + 1] === '"') { cur += '"'; i++; }
        else if (ch === '"') inQ = false;
        else cur += ch;
      } else {
        if (ch === '"') inQ = true;
        else if (ch === sep) { row.push(cur.trim()); cur = ''; }
        else if (ch === '\n') { row.push(cur.trim()); rows.push(row); row = []; cur = ''; }
        else cur += ch;
      }
    }
    if (cur.length || row.length) { row.push(cur.trim()); rows.push(row); }
    const headers = rows.shift() || [];
    return { headers, rows };
  }

  function parseSortKey(raw) {
    const s = String(raw || '').trim();
    if (!s) return { num: false, v: '' };
    // Detecta moeda BR/US, números, porcentagens
    const cleaned = s.replace(/^(R\$|\$|€|£)\s*/i, '').replace(/%$/, '').trim();
    // Formato pt-BR 1.234,56 ou en-US 1,234.56
    const br = /^-?\d{1,3}(\.\d{3})*(,\d+)?$/.test(cleaned);
    const numStr = br ? cleaned.replace(/\./g, '').replace(',', '.') : cleaned.replace(/,/g, '');
    if (/^-?\d+(\.\d+)?$/.test(numStr)) return { num: true, v: Number(numStr) };
    return { num: false, v: s.toLowerCase() };
  }

  function tableToDelimited(table, sep = '\t') {
    const lines = [];
    for (const tr of table.querySelectorAll('tr')) {
      if (tr.hidden) continue;
      const cells = Array.from(tr.children).map((c) => {
        const txt = c.textContent.trim();
        return txt.includes(sep) || txt.includes('"') || txt.includes('\n')
          ? `"${txt.replace(/"/g, '""')}"`
          : txt;
      });
      lines.push(cells.join(sep));
    }
    return lines.join('\n');
  }

  function enhanceTableWrap(wrap, { openRichModal, title = '' } = {}) {
    if (!wrap || wrap.dataset.enhanced) return;
    const table = wrap.querySelector('table');
    if (!table) return;
    wrap.dataset.enhanced = '1';

    const thead = table.querySelector('thead');
    const tbody = table.querySelector('tbody');
    if (!thead || !tbody) return;

    const ths = Array.from(thead.querySelectorAll('th'));
    const allRows = Array.from(tbody.querySelectorAll('tr'));
    if (!ths.length) return;

    let sortCol = -1, sortDir = 0;

    // Cabeçalhos clicáveis para ordenação
    ths.forEach((th, idx) => {
      th.classList.add('sortable');
      const ind = h('span.ai-tbl-sort', null, svg(ICONS.arrowUpDown));
      th.append(ind);
      th.addEventListener('click', () => {
        if (sortCol === idx) sortDir = sortDir === 1 ? -1 : (sortDir === -1 ? 0 : 1);
        else { sortCol = idx; sortDir = 1; }
        ths.forEach((x, i) => {
          x.dataset.sort = i === sortCol && sortDir ? (sortDir === 1 ? 'asc' : 'desc') : '';
        });
        const list = sortDir === 0 ? [...allRows] : [...allRows].sort((a, b) => {
          const ka = parseSortKey(a.children[idx]?.textContent || '');
          const kb = parseSortKey(b.children[idx]?.textContent || '');
          if (ka.num && kb.num) return (ka.v - kb.v) * sortDir;
          return String(ka.v).localeCompare(String(kb.v), 'pt-BR', { numeric: true }) * sortDir;
        });
        tbody.append(...list);
        Sound.play('tick');
      });
    });

    const countEl = h('span.ai-tbl-meta', null,
      title ? `${title} · ${allRows.length} × ${ths.length}` : `${allRows.length} linhas · ${ths.length} colunas`,
    );

    const filterField = allRows.length > 6
      ? UI.field({
          placeholder: 'Filtrar…',
          icon: ICONS.search,
          width: 155,
          onInput: (q) => {
            const ql = q.trim().toLowerCase();
            let vis = 0;
            for (const tr of allRows) {
              const ok = !ql || tr.textContent.toLowerCase().includes(ql);
              tr.hidden = !ok;
              if (ok) vis++;
            }
            countEl.textContent = ql
              ? `${vis} de ${allRows.length} linhas`
              : (title ? `${title} · ${allRows.length} × ${ths.length}` : `${allRows.length} linhas · ${ths.length} colunas`);
          },
        })
      : null;

    const copyBtn = UI.button('Copiar', {
      variant: 'ghost',
      size: 'sm',
      icon: ICONS.copy,
      title: 'Copiar como TSV (cola direto no Excel / Google Sheets)',
      onClick: () => {
        navigator.clipboard?.writeText(tableToDelimited(table, '\t'));
        toast('Tabela copiada (pronta para colar no Excel/Sheets)');
      },
    });

    const expandBtn = openRichModal
      ? UI.iconButton(ICONS.maximize, {
          label: 'Expandir tabela',
          size: 'sm',
          onClick: () => openRichModal({ kind: 'table', title: title || 'Tabela', tableHtml: table.outerHTML }),
        })
      : null;

    const toolbar = h('div.ai-tbl-bar', null,
      countEl,
      h('div.ai-tbl-acts', null, filterField, copyBtn, expandBtn),
    );

    const scroller = h('div.ai-tbl-scroll');
    table.before(scroller);
    scroller.append(table);
    wrap.prepend(toolbar);
  }

  function createSpreadsheetCard(spec, { openRichModal }) {
    let headers = [], rows = [], title = spec.title || 'Planilha';
    if (Array.isArray(spec.headers) && Array.isArray(spec.rows)) {
      headers = spec.headers;
      rows = spec.rows;
    } else {
      const parsed = parseCsv(spec.raw || '', spec.sep || null);
      headers = parsed.headers;
      rows = parsed.rows;
    }
    const table = h('table', null,
      h('thead', null, h('tr', null, ...headers.map((c) => h('th', null, String(c ?? ''))))),
      h('tbody', null, ...rows.map((r) => h('tr', null, ...headers.map((_, i) => h('td', null, String(r[i] ?? '')))))),
    );
    const wrap = h('div.ai-md-table-wrap.ai-sheet-wrap', { dataset: { richKey: spec._richKey || '' } }, table);
    enhanceTableWrap(wrap, { openRichModal, title });
    return wrap;
  }

  /* ═══════════════════════════ 5. MODAL / LIGHTBOX RICO ═══════════════════════════ */

  function openRichModal(cfg) {
    UI.closeDropdown(true);
    const bg = h('div.ai-rich-modal-bg');
    const close = () => {
      UI.closeDropdown(true);
      for (const el of bg.querySelectorAll('.ai-3d-card')) el._dispose3D?.();
      bg.remove();
      document.removeEventListener('keydown', onKey);
    };
    const onKey = (e) => { if (e.key === 'Escape') { e.stopPropagation(); close(); } };
    document.addEventListener('keydown', onKey, true);
    bg.addEventListener('click', (e) => { if (e.target === bg) close(); });

    const hd = h('div.ai-rich-modal-hd', null,
      h('span.ai-rich-modal-title', null, cfg.title || 'Visualização'),
      UI.iconButton(ICONS.x, { label: 'Fechar (Esc)', size: 'sm', onClick: close }),
    );
    const body = h('div.ai-rich-modal-body');

    if (cfg.kind === '3d') {
      const c = create3DCard(cfg.spec, { resolveMedia: cfg.resolveMedia, openRichModal: null });
      c.classList.add('in-modal');
      body.append(c);
    } else if (cfg.kind === 'video') {
      const c = createVideoCard(cfg.spec, { resolveMedia: cfg.resolveMedia, openRichModal: null, inModal: true });
      body.append(c);
    } else if (cfg.kind === 'table') {
      const w = h('div.ai-md-table-wrap.in-modal');
      w.innerHTML = cfg.tableHtml;
      enhanceTableWrap(w, { title: cfg.title });
      body.append(w);
    }

    const modal = h(`div.ai-rich-modal.${cfg.kind || 'generic'}`, null, hd, body);
    bg.append(modal);
    $('#layers').append(bg);
    Sound.play('open');
  }

  /* ═══════════════════════════ HIDRATAÇÃO DE SLOTS NO MARKDOWN ═══════════════════════════ */

  function hydrateRoot(root, { resolveMedia } = {}) {
    if (!root) return;

    // 1. Slots ricos (3D, Áudio, Vídeo, Planilha)
    for (const slot of Array.from(root.querySelectorAll('.ai-rich-slot'))) {
      const kind = slot.dataset.kind;
      const key = slot.dataset.richKey || '';
      let spec = null;
      try { spec = JSON.parse(slot.dataset.payload || '{}'); } catch { spec = {}; }
      spec._richKey = key;

      let el = null;
      if (kind === '3d') {
        el = create3DCard(spec, { resolveMedia, openRichModal });
      } else if (kind === 'audio') {
        el = createAudioCard(spec, { resolveMedia });
      } else if (kind === 'video') {
        el = createVideoCard(spec, { resolveMedia, openRichModal });
      } else if (kind === 'table') {
        el = createSpreadsheetCard(spec, { openRichModal });
      }
      if (el) slot.replaceWith(el);
    }

    // 2. Tabelas Markdown nativas
    for (const wrap of root.querySelectorAll('.ai-md-table-wrap')) {
      enhanceTableWrap(wrap, { openRichModal });
    }
  }

  return {
    isAudioExt,
    isVideoExt,
    isModel3DExt,
    hashStr,
    hydrateRoot,
    enhanceTableWrap,
    createSpreadsheetCard,
    openRichModal,
    videoCard: createVideoCard,
    audioCard: createAudioCard,
    onFrameCrashed,
    onGpuRestarted,
  };
})();

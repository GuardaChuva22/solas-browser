'use strict';
/* ═══════════════════════════ Solas — WhatsApp Web na gaveta ═══════════════════════════
 * A página oficial roda numa webview própria (src/wa_web.rs), posta por cima do corpo desta gaveta.
 * Aqui ficam só a moldura (título, botões, largura), o botão da lateral e a confirmação de envio
 * pedida pelos agentes. Mantém o nome WhatsappUI, usado por app.js, ai.js e discord.js.
 */
const WhatsappUI = (() => {
  const W = { open: false, unread: 0, logged: !!BOOT.waSaved, live: false, busy: false, readOnly: false, below: false, sig: '' };
  let drawer, scrim, bodyEl, stateEl, subEl, dockBtn, confirmId = '';
  const op = (name, d = {}) => send({ t: 'whatsapp', op: name, ...d });
  const docked = () => settings.waPin !== false;
  const hidden = () => body.classList.contains('fs') || settings.focus;

  const left = () => {
    const rail = settings.railHidden ? 0 : 52;
    return settings.orientation === 'side' ? rail + (settings.vcollapsed ? 52 : 236) : rail || 8;
  };
  const width = () => clamp(settings.waPanel || 760, 460, Math.max(460, Math.min(1260, innerWidth - left() - (docked() ? 260 : 16))));

  function place(focus = false) {
    if (!bodyEl) return;
    const on = W.open && !hidden();
    const r = bodyEl.getBoundingClientRect();
    const d = { on, below: W.below, x: r.left, y: r.top, w: r.width, h: r.height, r: 9 };
    hole(on && W.below && !docked() ? r : null);
    const sig = JSON.stringify(d);
    if (sig === W.sig && !focus) return;
    W.sig = sig;
    op('side', { ...d, focus });
  }

  /* Flutuando com um painel por cima, a página fica sob a moldura: a home (opaca) abre um buraco para ela. */
  function hole(r) {
    const st = $('#stage');
    if (!r) { st.style.removeProperty('--wa-hole'); return; }
    const s = st.getBoundingClientRect(), x = r.left - s.left, y = r.top - s.top;
    st.style.setProperty('--wa-hole', `path(evenodd, "M0 0H${s.width}V${s.height}H0Z M${x} ${y}h${r.width}v${r.height}h${-r.width}Z")`);
  }

  function syncLayoutVars() {
    if (!drawer) return;
    const gap = docked() ? 0 : 4;
    drawer.style.left = left() + gap + 'px';
    drawer.style.top = (settings.orientation === 'side' ? 48 : 88) + gap + 'px';
    drawer.style.width = width() + 'px';
    drawer.classList.toggle('docked', docked());
    scrim.classList.toggle('on', W.open && !docked());
    place();
  }

  /* Um painel da moldura passou por cima: a página desce para ele aparecer (e ser desfocada). */
  function occlude(panels) {
    const r = drawer.getBoundingClientRect();
    const below = W.open && panels.some(({ el, r: p }) => !drawer.contains(el) && !el.matches('#tip, #toast') && !el.closest('#stage')
      && p.left < r.right && p.right > r.left && p.top < r.bottom && p.bottom > r.top);
    if (below === W.below) return;
    W.below = below;
    drawer.classList.toggle('under', below);
    place();
  }

  function state() {
    if (!stateEl) return;
    subEl.textContent = W.busy ? 'Agente usando…' : '';
    drawer.classList.toggle('busy', W.busy);
    const btn = $('#b-whatsapp');
    if (!btn) return;
    btn.classList.toggle('open', W.open);
    btn.classList.toggle('connecting', W.busy);
    let badge = btn.querySelector('.wa-rail-badge');
    if (!badge) btn.append(h('span.wa-rail-dot'), badge = h('span.wa-rail-badge'));
    badge.textContent = W.unread > 99 ? '99+' : String(W.unread || '');
    badge.classList.toggle('show', W.unread > 0);
    btn.setAttribute('aria-label', W.unread ? `WhatsApp, ${W.unread} conversas não lidas` : 'WhatsApp');
  }

  function open({ silent = false } = {}) {
    if (W.open) { place(true); return; }
    if (Pop.cur) Pop.hide({ instant: true, silent: true });
    if (typeof DiscordUI !== 'undefined' && DiscordUI.isOpen()) DiscordUI.close({ silent: true });
    if (typeof AiUI !== 'undefined' && AiUI.isOpen()) AiUI.close({ silent: true });
    W.open = true;
    drawer.classList.add('open');
    syncLayoutVars();
    if (!silent) Sound.play('open');
    layout(); Overlay.sync({ focusPage: false });
    place(true);
    state();
  }

  function close({ silent = false } = {}) {
    if (!W.open) return;
    W.open = false;
    W.below = false;
    drawer.classList.remove('open', 'under');
    syncLayoutVars();
    if (!silent) Sound.play('shut');
    layout(); Overlay.sync();
    BlurSync.kick(200);
    state();
  }

  function setDocked(v) {
    settings.waPin = v;
    save('settings');
    dockBtn.classList.toggle('active', v);
    syncLayoutVars(); layout(); Overlay.sync({ focusPage: false }); place(true);
    Sound.play('whoosh');
  }

  function grip() {
    const el = h('div.wa-resize', { title: 'Arraste para mudar a largura' });
    el.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      el.setPointerCapture(e.pointerId);
      drawer.classList.add('resizing');
      const x0 = e.clientX, w0 = drawer.offsetWidth;
      let raf = 0;
      const mv = (ev) => {
        settings.waPanel = Math.round(w0 + ev.clientX - x0);
        settings.waPanel = width();
        raf ||= requestAnimationFrame(() => { raf = 0; syncLayoutVars(); if (docked()) layout(); });
      };
      const up = () => { drawer.classList.remove('resizing'); el.removeEventListener('pointermove', mv); save('settings'); };
      el.addEventListener('pointermove', mv);
      el.addEventListener('lostpointercapture', up, { once: true });
    });
    return el;
  }

  /* Envio por agente: nada sai sem este cartão. */
  function confirm(d) {
    let done = false;
    const reply = (ok) => { if (done) return; done = true; confirmId = ''; op('aiConfirmReply', { id: d.id, ok }); };
    confirmId = d.id;
    const to = d.phone && d.phone !== d.to ? `${d.to} · ${d.phone}` : d.to;
    sheet('Enviar no WhatsApp?', [
      UI.note(`Um agente da Área de IA quer mandar esta mensagem do seu WhatsApp para ${to}.`),
      h('div.wa-ai-text', null, d.text),
      h('small.wa-ai-hint', null, `Se você não responder em ${d.secs || 120} s, nada é enviado.`),
      h('div.dlg-actions', null,
        UI.button('Cancelar', { onClick: () => { reply(false); Pop.hide(); } }),
        UI.button('Enviar', { variant: 'primary', icon: ICONS.send || null, onClick: () => { reply(true); Pop.hide(); toast(`Enviando para ${d.to}…`); } })),
    ], { width: 460, onClose: () => reply(false) });
  }

  function message(title, text, action) {
    stateEl.hidden = false;
    stateEl.replaceChildren(h('b', null, title), h('span', null, text), action || '');
  }
  const loading = () => message('Abrindo o WhatsApp…', 'Na primeira vez, leia o QR code com o celular.');

  function recv(ev, d) {
    switch (ev) {
      case 'unread': W.unread = d.n || 0; state(); break;
      case 'busy': W.busy = !!d.on; state(); break;
      case 'logged': W.logged = !!d.on; break;
      case 'loaded': W.live = true; stateEl.hidden = true; break;
      case 'off': W.live = false; W.sig = ''; loading(); break;
      case 'failed': message('O WhatsApp não abriu', d.msg || '', UI.button('Tentar de novo', { size: 'sm', onClick: () => { loading(); op('reload'); W.sig = ''; place(true); } })); break;
      case 'aiConfirm': confirm(d); break;
      case 'aiConfirmClose': if (confirmId && confirmId === d.id) { confirmId = ''; Pop.hide(); } break;
      case 'aiReadOnly': W.readOnly = !!d.on; window.onWaAiReadOnly?.(W.readOnly); break;
    }
  }

  function init() {
    drawer = $('#wa-drawer'); scrim = $('#wa-scrim');
    scrim.addEventListener('click', () => close());
    dockBtn = UI.iconButton(ICONS.panelLeft, { label: 'Encaixar ao lado ou flutuar', size: 'sm', active: docked(), onClick: () => setDocked(!docked()) });
    drawer.append(
      h('div.wa-hd', null, h('b', null, 'WhatsApp'), subEl = h('span.wa-sub'),
        UI.iconButton(ICONS.rotateCw, { label: 'Recarregar', size: 'sm', onClick: () => op('reload') }),
        dockBtn,
        UI.iconButton(ICONS.x, { label: 'Fechar', size: 'sm', onClick: () => close() })),
      bodyEl = h('div.wa-body', null, stateEl = h('div.wa-state')),
      grip());
    loading();
    $('#b-whatsapp')?.addEventListener('click', () => (W.open ? close() : open()));
    addEventListener('resize', () => { syncLayoutVars(); if (W.open && docked()) layout(); });
    new MutationObserver(() => place()).observe(body, { attributes: true, attributeFilter: ['class'] });
    syncLayoutVars(); state();
    // Já logado: abre escondido, depois do resto, para chegar aviso e os agentes poderem ler.
    if (W.logged && settings.waAutoConnect !== false) setTimeout(() => op('warm'), 6000);
  }

  return {
    init, open, close, recv, syncLayoutVars, occlude,
    toggle: () => (W.open ? close() : open()),
    openChat: (id) => { open(); if (id) op('note', { id }); },
    openSearch: () => false,
    pageBelow: () => (W.open && W.below ? bodyEl.getBoundingClientRect() : null),
    handleEscape: () => { if (!W.open || docked()) return false; close(); return true; },
    setKeep: (v) => op('keep', { on: v }),
    isOpen: () => W.open,
    aiReadOnly: () => W.readOnly,
    isFloatingOpen: () => W.open && !docked(),
    isLightboxOpen: () => false,
    dockedWidth: () => (W.open && docked() ? width() + 8 : 0),
  };
})();

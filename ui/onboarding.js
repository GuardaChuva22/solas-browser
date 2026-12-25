'use strict';
/* ═══════════════════════════ Solas — boas-vindas ═══════════════════════════
 * Aparece uma vez, no primeiro uso; dá para rever em Configurações › Sobre.
 * Cada escolha vale na hora: o que se vê atrás já é o Solas do jeito escolhido.
 */

const Onboarding = (() => {
  let el = null, step = 0, start = '';

  const MARK = '<svg viewBox="0 0 32 24" aria-hidden="true"><path class="lt" d="M8.094,10.5A12,12 0 0 1 31.906,10.5Z"/><path class="lb" d="M23.906,13.5A12,12 0 0 1 0.094,13.5Z"/></svg>';

  /** Cartões de escolha única. */
  function cards(opts, cur, fn, cls = '') {
    const box = h('div.ob-cards' + (cls ? '.' + cls : ''), { role: 'radiogroup' });
    const all = opts.map(([v, label, sub, art]) => {
      const b = h('button.ob-card' + (v === cur ? '.on' : ''), { type: 'button', role: 'radio', 'aria-checked': String(v === cur) },
        art, h('span.ob-card-t', null, h('b', null, label), sub ? h('small', null, sub) : null));
      b.addEventListener('click', () => {
        all.forEach((x) => { x.classList.toggle('on', x === b); x.setAttribute('aria-checked', String(x === b)); });
        Sound.play('switch'); fn(v);
      });
      return b;
    });
    box.append(...all);
    return box;
  }
  const win = (cls) => h('span.ob-win.' + cls, { 'aria-hidden': 'true' }, h('i'), h('i'), h('i'), h('u'));
  const glyph = (ic) => h('span.ob-glyph', null, svg(ic));
  const apply = () => { applyAppearance(); render(); save('settings'); };

  const STEPS = [
    {
      key: 'hi', title: 'Seu navegador, do seu jeito', text: 'Leve, sem anúncios e com IA, WhatsApp e Discord a um clique. Leva um minuto para deixar com a sua cara.',
      hero: true, next: 'Começar',
    },
    {
      key: 'import', title: 'Traga o que é seu', text: 'Escolha de onde vem e o que trazer. O outro navegador continua como está.',
      body: () => ImportUI.view({ onDone: () => foot() }), leave: (b) => ImportUI.leave(b), later: () => !ImportUI.done(),
    },
    {
      key: 'look', title: 'Deixe com a sua cara', text: 'Tudo muda na hora, e dá para trocar depois nas configurações.',
      body: () => h('div.ob-stack', null,
        h('h3', null, 'Tema'),
        cards([['auto', 'Sistema', '', win('auto')], ['dark', 'Escuro', '', win('dark')], ['light', 'Claro', '', win('light')]], settings.theme, (v) => { settings.theme = v; apply(); }),
        h('h3', null, 'Abas'),
        cards([['top', 'No topo', 'Como você já conhece', win('top')], ['side', 'Na lateral', 'Boa para muitas abas', win('side')]], settings.orientation, (v) => { settings.orientation = v; apply(); }, 'two')),
    },
    {
      key: 'shield', title: 'Sem anúncios, com as suas extensões', text: 'O uBlock Origin já vem ligado. As extensões da Chrome Web Store também entram aqui.',
      body: () => h('div.ob-stack', null,
        UI.row('Bloquear anúncios e rastreadores', 'uBlock Origin em todas as abas', UI.toggle(settings.shield, (v) => { settings.shield = v; syncShield(); renderAddress(); }, { label: 'Bloquear anúncios' })),
        h('h3', null, 'Boas para começar'),
        ...SUGGEST.map(([id, name, sub]) => {
          const has = ExtUI.has(id);
          const b = UI.button(has ? 'Instalada' : 'Adicionar', { size: 'sm', disabled: has, onClick: () => ExtUI.add(id) });
          return UI.row(name, sub, b);
        })),
    },
    {
      key: 'system', title: 'Sempre à mão', text: 'Escolha como o Solas vive no seu Windows.',
      body: () => h('div.ob-stack', null,
        UI.row('Navegador padrão', 'Links de outros programas abrem no Solas', UI.button('Definir', { onClick: () => send({ t: 'defaultBrowser', open: true }) })),
        UI.row('Iniciar com o Windows', 'Abre discreto, na bandeja', UI.toggle(!!sysStatus.autostart, (v) => { sysStatus.autostart = v; send({ t: 'autostart', v }); }, { label: 'Iniciar com o Windows' })),
        UI.row('Continuar na bandeja ao fechar', 'O que está tocando segue tocando', UI.toggle(settings.bgRun, (v) => { settings.bgRun = v; save('settings'); }, { label: 'Continuar na bandeja' })),
        UI.row('Oferecer para salvar senhas', 'Ficam criptografadas, só neste PC', UI.toggle(settings.pwOffer, (v) => { settings.pwOffer = v; save('settings'); PwUI.sync(); }, { label: 'Salvar senhas' }))),
    },
    {
      key: 'go', title: 'Tudo pronto. Por onde começar?', text: 'O resto fica na barra da esquerda, para quando você quiser.', next: 'Abrir o Solas',
      body: () => {
        start = '';
        return cards([
          ['', 'Só navegar', 'Ir direto para a página inicial', glyph(I.globe)],
          ['ai', 'Área de IA', 'Conectar Claude, Codex e outros', glyph(I.ai)],
          ['wa', 'WhatsApp', 'Entrar com o QR code', glyph(I.whatsapp)],
          ['dc', 'Discord', 'Entrar na sua conta', glyph(I.discord)],
        ], '', (v) => { start = v; }, 'two');
      },
    },
  ];
  const SUGGEST = [
    ['eimadpbcbfnmbkopoojfekhnkhdbieeh', 'Dark Reader', 'Tema escuro em qualquer site'],
    ['mnjggcdmjocbbbhaepdhchncahnbgone', 'SponsorBlock', 'Pula patrocínios dentro dos vídeos do YouTube'],
  ];

  function foot() {
    if (!el) return;
    const s = STEPS[step];
    const lastStep = step === STEPS.length - 1;
    $('.ob-foot', el).replaceChildren(
      step ? UI.button('Voltar', { variant: 'ghost', onClick: () => show(step - 1) }) : UI.button('Pular', { variant: 'ghost', onClick: () => finish() }),
      h('div.ob-dots', { role: 'img', 'aria-label': `Passo ${step + 1} de ${STEPS.length}` }, STEPS.map((_, i) => h('i' + (i === step ? '.on' : i < step ? '.past' : '')))),
      UI.button(s.later && s.later() ? 'Agora não' : s.next || 'Continuar', { variant: s.later && s.later() ? '' : 'primary', onClick: () => (lastStep ? finish(start) : show(step + 1)) }));
  }

  let shown = null; // { step, body }
  function show(i) {
    const back = i < step;
    if (shown && shown.step.leave) shown.step.leave(shown.body);
    step = clamp(i, 0, STEPS.length - 1);
    const s = STEPS[step];
    const body = s.body ? s.body() : null;
    shown = { step: s, body };
    const pane = h('div.ob-pane' + (back ? '.back' : '') + (s.hero ? '.hero' : ''), { 'data-step': s.key },
      s.hero ? h('div.ob-mark', { html: MARK }) : null,
      h('h1', { tabindex: '-1' }, s.title), h('p.ob-text', null, s.text), body ? h('div.ob-body', null, body) : null);
    $('.ob-main', el).replaceChildren(pane);
    foot();
    $('h1', pane).focus({ preventScroll: true });
    Sound.play(i ? 'whoosh' : 'open');
  }

  function open() {
    if (el || BOOT.incognito) return;
    Pop.hide({ instant: true, silent: true });
    const ctl = (a, label, d) => h('button.wc' + (a === 'close' ? '.close' : ''), { type: 'button', 'aria-label': label, html: `<svg viewBox="0 0 10 10">${d}</svg>`, onclick: () => (a === 'close' ? quit() : send({ t: 'win', a })) });
    el = h('section#onboarding', { role: 'dialog', 'aria-modal': 'true', 'aria-label': 'Boas-vindas ao Solas' },
      h('div.ob-sky', { 'aria-hidden': 'true' }, h('i'), h('i'), h('i')),
      h('div.ob-top.drag', null, h('div.ob-wc', null,
        ctl('min', 'Minimizar', '<path d="M1 5h8"/>'), ctl('max', 'Maximizar', '<rect x="1.5" y="1.5" width="7" height="7" rx="1.2"/>'), ctl('close', 'Fechar', '<path d="M1.5 1.5l7 7M8.5 1.5l-7 7"/>'))),
      h('div.ob-main'), h('div.ob-foot'));
    document.body.append(el);
    $('#app').inert = true;
    Overlay.open('dim');
    step = 0; show(0);
    requestAnimationFrame(() => el && el.classList.add('in'));
  }

  function finish(where = '') {
    if (!el) return;
    if (shown && shown.step.leave) shown.step.leave(shown.body);
    shown = null;
    const old = el; el = null;
    settings.onboarded = true; settings.news = News.v; save('settings', 0);
    $('#app').inert = false;
    old.classList.remove('in'); old.classList.add('out');
    setTimeout(() => old.remove(), 420);
    Overlay.close();
    render(); syncStage();
    Sound.play('star');
    setTimeout(() => { if (where === 'ai') AiUI.open(); else if (where === 'wa') WhatsappUI.open(); else if (where === 'dc') DiscordUI.open(); }, 380);
  }

  /** Só no primeiro uso de verdade: quem já tem histórico ou favoritos não é interrompido. */
  function init() {
    if (!BOOT.incognito && !settings.onboarded && !history.length && !bookmarks.length) open();
  }
  return { init, open, isOpen: () => !!el };
})();

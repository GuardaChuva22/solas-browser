/* ═══════════════════════════ Solas — kit de componentes ═══════════════════════════
 *
 * Um só lugar para todo controle da interface. Cada componente devolve um elemento
 * pronto, já com sons, teclado, acessibilidade e o visual do tema (kit.css).
 * Nada de controles nativos do sistema (select, range…) na UI do Solas.
 *
 *   UI.button('Salvar', { variant: 'primary', icon: I.check, onClick })
 *   UI.iconButton(I.x, { label: 'Fechar', size: 'sm', onClick })
 *   UI.toggle(on, (v) => …)
 *   UI.seg([['a', 'A'], ['b', 'B']], 'a', (v) => …)
 *   UI.select([['google', 'Google', { hint: 'google.com' }], …], cur, (v) => …)
 *   UI.slider({ min: 0, max: 1, step: .05, value, onInput, onChange })
 *   UI.field({ placeholder, value, icon: I.search, onEnter, onInput })   → el.input
 *   UI.row(label, sub, control) · UI.section(title, ...kids) · UI.actions(...btns)
 *   UI.chip(label, onRemove) · UI.chips(items) · UI.kbd('Ctrl+T') · UI.badge(text, tone)
 *   UI.note(text) · UI.empty(text) · UI.swatch('#ff4d4f', { on, label, onClick })
 *   UI.track({ value, gradient, label, onInput, onChange })  → el.set(v), el.setGradient(css), el.setKnob(cor)
 *
 * Depende de h(), svg(), Sound e #layers (app.js); só é chamado depois do boot.
 */

const KI = {
  chev: ICONS.chevronDown,
  check: ICONS.check,
  x: ICONS.x,
};

const UI = {
  /* ── botões ── */
  button(label, { variant = '', icon = null, size = '', onClick = null, title = null, disabled = false } = {}) {
    const cls = ['button.btn', variant, size].filter(Boolean).join('.');
    const b = h(cls, { type: 'button', title, disabled }, icon ? svg(icon) : null, label ? h('span', null, label) : null);
    if (onClick) b.addEventListener('click', (e) => { Sound.play('click'); onClick(e); });
    return b;
  },
  iconButton(icon, { label = '', size = 'sm', onClick = null, active = false } = {}) {
    const b = h('button.ib' + (size ? '.' + size : '') + (active ? '.on' : ''), { type: 'button', 'aria-label': label, title: label || null }, svg(icon));
    if (onClick) b.addEventListener('click', (e) => { Sound.play('click'); onClick(e); });
    return b;
  },

  /* ── interruptor ── */
  toggle(on, fn, { label = '' } = {}) {
    const b = h('button.tg' + (on ? '.on' : ''), { type: 'button', role: 'switch', 'aria-checked': String(!!on), 'aria-label': label || null });
    b.addEventListener('click', () => {
      const v = !b.classList.contains('on');
      b.classList.toggle('on', v); b.setAttribute('aria-checked', String(v));
      Sound.play('toggle'); fn && fn(v);
    });
    return b;
  },

  /* ── segmentado com indicador deslizante ── */
  seg(opts, cur, fn, { size = '' } = {}) {
    const s = h('div.seg' + (size ? '.' + size : ''), { role: 'radiogroup' });
    const thumb = h('span.seg-thumb');
    s.append(thumb);
    const place = (b, anim = true) => {
      if (!b || !b.offsetWidth) return;
      if (!anim) thumb.style.transition = 'none';
      thumb.style.width = b.offsetWidth + 'px';
      thumb.style.transform = `translateX(${b.offsetLeft - 2}px)`;
      thumb.classList.add('on');
      if (!anim) { thumb.offsetWidth; thumb.style.transition = ''; }
    };
    for (const [v, label] of opts) {
      const b = h('button' + (v === cur ? '.on' : ''), { type: 'button', role: 'radio', 'aria-checked': String(v === cur) }, label);
      b.addEventListener('click', () => {
        if (b.classList.contains('on')) return;
        $$('button', s).forEach((x) => { x.classList.toggle('on', x === b); x.setAttribute('aria-checked', String(x === b)); });
        place(b); Sound.play('click'); fn && fn(v);
      });
      s.append(b);
    }
    // posiciona quando entrar no DOM (e se a fonte/tamanho mudar)
    new ResizeObserver(() => place($('button.on', s), false)).observe(s);
    return s;
  },

  /* ── dropdown próprio ── */
  _dd: null,
  select(opts, cur, fn, { width = null, placeholder = 'Escolher…', label = '' } = {}) {
    const norm = opts.map(([value, text, extra = {}]) => ({ value, text, ...extra }));
    let value = cur;
    const txt = h('span.sel-v');
    const ico = h('span.sel-i');
    const trig = h('button.select', { type: 'button', 'aria-haspopup': 'listbox', 'aria-expanded': 'false', 'aria-label': label || null, style: width ? `width:${width}px` : null },
      ico, txt, h('span.sel-c', null, svg(KI.chev)));
    const paint = () => {
      const o = norm.find((x) => x.value === value);
      txt.textContent = o ? o.text : placeholder;
      txt.classList.toggle('ph', !o);
      ico.replaceChildren(...(o && o.icon ? [typeof o.icon === 'string' && o.icon.startsWith('<') ? svg(o.icon) : document.createTextNode(o.icon)] : []));
      ico.hidden = !(o && o.icon);
    };
    paint();
    trig.addEventListener('click', () => (UI._dd && UI._dd.trig === trig ? UI.closeDropdown() : UI._openDropdown(trig, norm, () => value, (v) => { value = v; paint(); fn && fn(v); })));
    trig.addEventListener('keydown', (e) => {
      if (['ArrowDown', 'ArrowUp', 'Enter', ' '].includes(e.key) && !UI._dd) { e.preventDefault(); trig.click(); }
    });
    Object.defineProperty(trig, 'value', { get: () => value, set: (v) => { value = v; paint(); } });
    return trig;
  },
  _openDropdown(trig, opts, getValue, choose) {
    UI.closeDropdown(true);
    const list = h('div.glass.dd', { role: 'listbox' });
    let sel = Math.max(0, opts.findIndex((o) => o.value === getValue()));
    const items = opts.map((o, i) => {
      const it = h('div.dd-o' + (o.value === getValue() ? '.cur' : ''), { role: 'option', 'aria-selected': String(o.value === getValue()) },
        o.icon ? h('span.dd-i', null, typeof o.icon === 'string' && o.icon.startsWith('<') ? svg(o.icon) : o.icon) : null,
        h('span.dd-t', null, o.text),
        o.hint ? h('span.dd-h', null, o.hint) : null,
        h('span.dd-k', null, svg(KI.check)));
      it.addEventListener('mouseenter', () => mark(i, false));
      it.addEventListener('mousedown', (e) => e.preventDefault());
      it.addEventListener('click', () => pick(i));
      return it;
    });
    list.append(...items);
    const mark = (i, scroll = true) => {
      sel = (i + items.length) % items.length;
      items.forEach((x, j) => x.classList.toggle('sel', j === sel));
      if (scroll) items[sel].scrollIntoView({ block: 'nearest' });
    };
    const pick = (i) => {
      const o = opts[i];
      UI.closeDropdown(true);
      if (o.value !== getValue()) { choose(o.value); Sound.play('switch'); } else Sound.play('click');
      trig.focus();
    };
    let typed = '', typedAt = 0;
    const key = (e) => {
      switch (e.key) {
        case 'Escape': UI.closeDropdown(); trig.focus(); return true;
        case 'ArrowDown': mark(sel + 1); Sound.play('tick'); return true;
        case 'ArrowUp': mark(sel - 1); Sound.play('tick'); return true;
        case 'Home': mark(0); return true;
        case 'End': mark(items.length - 1); return true;
        case 'Enter': case ' ': pick(sel); return true;
        case 'Tab': UI.closeDropdown(); return false;
      }
      if (e.key.length === 1 && !e.ctrlKey && !e.altKey) { // busca por digitação
        const now = performance.now();
        typed = (now - typedAt > 700 ? '' : typed) + e.key.toLowerCase(); typedAt = now;
        const i = opts.findIndex((o) => String(o.text).toLowerCase().startsWith(typed));
        if (i >= 0) mark(i);
        return true;
      }
      return false;
    };
    const inModal = !!trig.closest('.ai-modal-bg, .wa-modal-wrap, #vault-drawer');
    (inModal ? document.body : $('#layers')).append(list);
    if (inModal) list.classList.add('over-modal');
    // posiciona: abaixo do gatilho, ou acima se não couber
    const r = trig.getBoundingClientRect();
    list.style.minWidth = r.width + 'px';
    const lh = list.offsetHeight, lw = list.offsetWidth;
    const below = innerHeight - r.bottom - 10 >= lh || r.top < lh + 10;
    list.style.left = clamp(r.left, 8, innerWidth - lw - 8) + 'px';
    list.style.top = (below ? r.bottom + 6 : r.top - lh - 6) + 'px';
    list.classList.toggle('up', !below);
    mark(sel);
    trig.classList.add('open'); trig.setAttribute('aria-expanded', 'true');
    requestAnimationFrame(() => { list.classList.add('in'); window.syncBlur && syncBlur(220); });
    Sound.play('open');
    UI._dd = { trig, list, key };
  },
  closeDropdown(silent = false) {
    const d = UI._dd; if (!d) return;
    UI._dd = null;
    d.trig.classList.remove('open'); d.trig.setAttribute('aria-expanded', 'false');
    d.list.classList.remove('in'); d.list.classList.add('out');
    window.syncBlur && syncBlur(160);
    setTimeout(() => { d.list.remove(); window.syncBlur && syncBlur(40); }, 130);
    if (!silent) Sound.play('shut');
  },

  /* ── slider ── */
  slider({ min = 0, max = 1, step = 0.01, value = 0, width = 150, onInput = null, onChange = null, label = '', vertical = false } = {}) {
    const r = h('input.range' + (vertical ? '.vert' : ''), { type: 'range', min, max, step, value, 'aria-label': label || null, style: `${vertical ? 'height' : 'width'}:${width}px` });
    const fill = () => r.style.setProperty('--p', ((r.value - min) / (max - min)) * 100 + '%');
    fill();
    r.addEventListener('input', () => { fill(); onInput && onInput(+r.value); });
    r.addEventListener('change', () => { onChange && onChange(+r.value); });
    r.set = (v) => { r.value = v; fill(); };
    return r;
  },

  /* ── campo de texto ── */
  field({ placeholder = '', value = '', icon = null, onEnter = null, onInput = null, width = null, autofocus = false } = {}) {
    const input = h('input', { placeholder, value, spellcheck: 'false', autocomplete: 'off' });
    const clear = h('button.f-clear', { type: 'button', 'aria-label': 'Limpar', tabindex: -1 }, svg(KI.x));
    const el = h('label.field' + (icon ? '.has-i' : ''), { style: width ? `width:${width}px` : null }, icon ? svg(icon) : null, input, clear);
    const sync = () => el.classList.toggle('filled', !!input.value);
    input.addEventListener('input', () => { sync(); onInput && onInput(input.value); });
    input.addEventListener('keydown', (e) => { if (e.key === 'Enter' && onEnter) { e.preventDefault(); onEnter(input.value); } });
    clear.addEventListener('mousedown', (e) => e.preventDefault());
    clear.addEventListener('click', () => { input.value = ''; sync(); onInput && onInput(''); input.focus(); Sound.play('tick'); });
    sync();
    el.input = input;
    if (autofocus) setTimeout(() => input.focus(), 60);
    return el;
  },

  /* ── estrutura ── */
  row: (label, sub, ctl) => h('div.row', null, h('div.rl', null, label, sub ? h('small', null, sub) : null), ctl || null),
  section: (title, ...kids) => h('div.sec', null, title ? h('h3', null, title) : null, ...kids.flat()),
  actions: (...btns) => h('div.dlg-actions', null, ...btns),
  note: (text) => h('p.note', null, text),
  empty: (text) => h('div.empty', null, text),

  /* ── pequenos ── */
  chip(label, onRemove = null) {
    return h('span.chip', null, label, onRemove ? h('button', { type: 'button', 'aria-label': 'Remover', onclick: () => { Sound.play('close'); onRemove(); } }, svg(KI.x)) : null);
  },
  chips: (items) => h('div.chips', null, items),
  /* ── trilho com gradiente (cor, brilho, matiz…) ──
   * UI.track({ value: .5, gradient: 'linear-gradient(90deg,#000,#f00)', label, onInput, onChange })
   * → el.set(v) · el.setGradient(css) · el.setKnob(cor) */
  track({ value = 0, gradient = '', label = '', onInput = null, onChange = null } = {}) {
    const knob = h('span.trk-k');
    const t = h('div.trk', { role: 'slider', tabindex: 0, 'aria-label': label || null, 'aria-valuemin': 0, 'aria-valuemax': 100 }, h('span.trk-bg'), knob);
    let v = clamp(value, 0, 1);
    const paint = () => { knob.style.left = (v * 100) + '%'; t.setAttribute('aria-valuenow', Math.round(v * 100)); };
    const from = (e) => { const r = t.getBoundingClientRect(); v = clamp((e.clientX - r.left) / r.width, 0, 1); paint(); onInput && onInput(v); };
    t.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      t.setPointerCapture(e.pointerId); t.classList.add('drag'); from(e);
      const mv = (ev) => from(ev);
      const up = () => { t.classList.remove('drag'); t.removeEventListener('pointermove', mv); t.removeEventListener('pointerup', up); onChange && onChange(v); };
      t.addEventListener('pointermove', mv); t.addEventListener('pointerup', up);
    });
    t.addEventListener('keydown', (e) => {
      const st = e.shiftKey ? 0.1 : 0.01;
      if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') v = clamp(v - st, 0, 1);
      else if (e.key === 'ArrowRight' || e.key === 'ArrowUp') v = clamp(v + st, 0, 1);
      else return;
      e.preventDefault(); paint(); onInput && onInput(v); onChange && onChange(v);
    });
    t.set = (nv) => { v = clamp(nv, 0, 1); paint(); };
    t.setGradient = (g) => t.style.setProperty('--trk', g);
    t.setKnob = (c) => knob.style.setProperty('--kc', c);
    if (gradient) t.setGradient(gradient);
    paint();
    return t;
  },
  swatch(color, { on = false, label = '', onClick = null } = {}) {
    const b = h('button.sw-k' + (on ? '.on' : ''), { type: 'button', 'aria-label': label || color, title: label || null, style: `--c:${color}` });
    if (onClick) b.addEventListener('click', (e) => { Sound.play('tick'); onClick(e); });
    return b;
  },
  kbd: (combo) => h('span.kbds', null, String(combo).split('+').map((k) => h('kbd', null, k))),
  badge: (text, tone = '') => h('span.badge-k' + (tone ? '.' + tone : ''), null, text),
};

// teclado do dropdown: tratado no topo do keydown global (app.js). Aqui: cliques fora.
addEventListener('mousedown', (e) => {
  const d = UI._dd; if (!d) return;
  if (d.list.contains(e.target) || d.trig.contains(e.target)) return;
  UI.closeDropdown(true);
  // clicar fora fecha só a lista, não o painel/modal por trás
  if (e.target.id === 'scrim' || e.target.classList?.contains('ai-modal-bg') || e.target.classList?.contains('wa-modal-wrap')) { e.preventDefault(); e.stopImmediatePropagation(); }
}, true);
addEventListener('wheel', (e) => { if (UI._dd && !UI._dd.list.contains(e.target)) UI.closeDropdown(true); }, { capture: true, passive: true });
addEventListener('resize', () => UI.closeDropdown(true));

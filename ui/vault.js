'use strict';
/* ═══════════════════════════ Solas — Cofre (senhas + autenticador) ═══════════════════════════
 * Toda a cripto fica no Rust (src/cofre.rs): PBKDF2-SHA256 600k + AES-256-GCM, senha mestra.
 * Aqui só a interface: gaveta com lateral de filtros, cards no estilo do Omniarch, códigos TOTP
 * ao vivo, importação (Google Authenticator/QR, Aegis, 2FAS, Bitwarden, CSV, JSON) e senhas do
 * navegador → Cofre. Senhas/segredos só chegam aqui quando o dono pede (mostrar/copiar/editar).
 * Só componentes do kit (UI.*).
 */

const VaultUI = (() => {
  const CATS = ['Redes Sociais', 'Email', 'Streaming', 'Banco', 'Trabalho', 'Jogos', 'Compras', 'Outros'];
  const KEY_ICO = '<path d="M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z"/><circle cx="16.5" cy="7.5" r=".5" fill="currentColor"/>';
  const V = {
    open: false, exists: null, unlocked: false, items: [], codes: {}, browser: [],
    view: 'login', cat: null, q: '', revealed: new Map(), lastAct: Date.now(), after: null, busy: false,
  };
  let drawer = null, scrim = null, sideEl = null, mainEl = null, gridEl = null, modalEl = null, tickT = 0, lockT = 0;
  const waits = new Map();
  const rings = new Map(); // id → { ring, num, period }

  // Quando pedir a senha mestra: 'once' (só uma vez neste PC) · 'start' (ao abrir o Solas) · minutos parado
  const askMode = () => settings.vaultAsk ?? 'once';
  const trust = () => askMode() === 'once';
  const lockMin = () => Number(askMode()) || 0;
  function setAsk(v) { settings.vaultAsk = v; save('settings'); if (V.unlocked) vsend('vaultTrust', { on: trust() }); }
  const vsend = (t, o = {}) => send({ t, ...o });
  // replaceChildren escreve "null" para filhos nulos: filtra antes.
  const put = (el, ...kids) => el.replaceChildren(...kids.filter((x) => x != null && x !== false && x !== ''));

  /* ── marca / ícone ── */
  // apelidos → chave da biblioteca de marcas (BRAND_LOGOS)
  const ALIAS = {
    twitter: 'x', fb: 'facebook', ig: 'instagram', insta: 'instagram', yt: 'youtube', gmail: 'gmail', googlemail: 'gmail',
    hotmail: 'microsoft', outlook: 'microsoft', live: 'microsoft', msn: 'microsoft', office: 'microsoft', office365: 'microsoft', microsoftonline: 'microsoft', xboxlive: 'microsoft',
    mercadolibre: 'mercadolivre', mercadopagocom: 'mercadopago', gemini: 'googlegemini', psn: 'playstation', playstationnetwork: 'playstation', sonyentertainmentnetwork: 'playstation',
    epic: 'epicgames', unrealengine: 'epicgames', riot: 'riotgames', lol: 'leagueoflegends', blizzard: 'battledotnet', battlenet: 'battledotnet', gog: 'gogdotcom',
    protonme: 'proton', pm: 'protonmail', nu: 'nubank', nuconta: 'nubank', hbomax: 'max', icloudcom: 'icloud', appleid: 'apple', steampowered: 'steam', steamcommunity: 'steam',
    pagbank: 'pagseguro', uol: 'pagseguro', claudeai: 'claude', bsky: 'bluesky', fbmessenger: 'messenger', wa: 'whatsapp', web: '', accounts: '', login: '', app: '', www: '', mail: '',
    amex: 'americanexpress', github: 'github', githubcom: 'github', hf: 'huggingface', ml: 'mercadolivre', mercadolivrecombr: 'mercadolivre',
  };
  // marcas sem ícone livre: ao menos a cor oficial na inicial
  const TINT = {
    itau: '#EC7000', bradesco: '#CC092F', santander: '#EC0000', bancodobrasil: '#F8D117', bb: '#F8D117', caixa: '#005CA9', inter: '#FF7A00', bancointer: '#FF7A00', c6: '#2B2B2B', c6bank: '#2B2B2B',
    amazon: '#FF9900', primevideo: '#1A98FF', disney: '#113CCF', disneyplus: '#113CCF', xbox: '#107C10', openai: '#10A37F', chatgpt: '#10A37F', adobe: '#FA0F00', yahoo: '#6001D2',
    globo: '#F15A24', globoplay: '#F15A24', shein: '#2B2B2B', magalu: '#0086FF', magazineluiza: '#0086FF', nintendo: '#E60012', minecraft: '#62B47A', skype: '#00AFF0', teams: '#6264A7',
    booking: '#003580', rappi: '#FF441F', '99': '#FFC800', '99app': '#FFC800', hotmart: '#F04E23', stone: '#00A868', claro: '#DA291C', tim: '#004691', oi: '#F7B500', govbr: '#1351B4', gov: '#1351B4',
    americanas: '#E60014', casasbahia: '#0033A0', kabum: '#FF6500', serasa: '#E80070', next: '#00FF5F', neon: '#00E5FF', sicredi: '#33A02C', sicoob: '#003641', btg: '#0D2240', xp: '#2B2B2B',
    rockstar: '#FCAF17', microsoft: '#00A4EF', linkedin: '#0A66C2', mercadolivre: '#FFE600', aliexpress: '#FF4747', slack: '#E01E5A', apify: '#97D700', pluggy: '#50E2C6', zapier: '#FF4F00', monday: '#FF3D57', ea: '#FF4747', unimed: '#00995D', canva: '#7D2AE8', capcut: '#2B2B2B', kwai: '#FF7E00', temu: '#FB7701',
  };
  const norm = (s) => String(s || '').toLowerCase().normalize('NFD').replace(/[^a-z0-9]/g, '');
  function brandKey(it) {
    const host = (it.host || it.url || '').toLowerCase().replace(/^[a-z]+:\/\//, '').split(/[/:?#]/)[0];
    const parts = host.split('.').filter(Boolean);
    const sld = parts.length >= 2 ? parts[parts.length - (parts.length > 2 && /^(com|co|net|org|gov|edu)$/.test(parts[parts.length - 2]) ? 3 : 2)] : parts[0];
    const words = [it.issuer, it.title].flatMap((s) => String(s || '').toLowerCase().split(/[\s.\-_/|:()]+/)).map(norm).filter((w) => w.length > 1);
    const cands = [sld, norm(it.issuer), norm(it.title), ...parts.map(norm), ...words].filter(Boolean);
    const ok = (k) => typeof BRAND_LOGOS !== 'undefined' && BRAND_LOGOS.has(k);
    for (const c of cands) {
      const a = Object.prototype.hasOwnProperty.call(ALIAS, c) ? ALIAS[c] : c;
      if (a && ok(a)) return { k: a };
      if (a && TINT[a]) return { tint: TINT[a] };
    }
    return {};
  }
  const lum = (hex) => {
    const m = /^#?([0-9a-f]{6})$/i.exec(hex || ''); if (!m) return .5;
    const n = parseInt(m[1], 16); const c = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => { v /= 255; return v <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; });
    return .2126 * c[0] + .7152 * c[1] + .0722 * c[2];
  };
  function logo(it) {
    const { k, tint } = brandKey(it);
    const name = it.title || it.issuer || it.host || '?';
    const color = k ? TINT[k] || BRAND_LOGOS.color(k) : tint || letterColor(name);
    const L = lum(color);
    const box = h('div.vt-logo' + (L < .045 ? '.ink' : '') + (L > .6 ? '.pale' : ''), { style: `--b:${color}` });
    if (k) box.append(BRAND_LOGOS.createEl(k, name));
    else if (it.kind === 'note') box.append(svg(ICONS.fileText));
    else box.append(h('span', null, (name.trim()[0] || '•').toUpperCase()));
    return { box, color: L < .045 ? 'var(--text2)' : color };
  }

  /* ── utilidades ── */
  const fmtCode = (c) => (!c ? '——' : c.length === 6 ? `${c.slice(0, 3)} ${c.slice(3)}` : c.length === 8 ? `${c.slice(0, 4)} ${c.slice(4)}` : c);
  function copy(text, msg) {
    navigator.clipboard?.writeText(text).then(() => {
      toast(msg); Sound.play('pop');
      // limpa a área de transferência depois de 30 s, se ainda for o mesmo conteúdo
      setTimeout(() => navigator.clipboard?.readText().then((cur) => { if (cur === text) navigator.clipboard.writeText(''); }).catch(() => {}), 30000);
    }).catch(() => toast('Não consegui copiar'));
  }
  function reveal(id, field = 'pass', copyFlag = false) {
    return new Promise((res) => { waits.set(id + ':' + field, res); vsend('vaultReveal', { id, field, copy: copyFlag }); });
  }
  function gen(len = 20, sym = true) {
    const sets = ['abcdefghijkmnopqrstuvwxyz', 'ABCDEFGHJKLMNPQRSTUVWXYZ', '23456789', sym ? '!@#$%&*-_=+?' : ''].filter(Boolean);
    const all = sets.join('');
    const r = new Uint32Array(len); crypto.getRandomValues(r);
    const out = [...r].map((x) => all[x % all.length]);
    sets.forEach((s, i) => { const x = new Uint32Array(1); crypto.getRandomValues(x); out[i] = s[x[0] % s.length]; });
    for (let i = out.length - 1; i > 0; i--) { const x = new Uint32Array(1); crypto.getRandomValues(x); const j = x[0] % (i + 1); [out[i], out[j]] = [out[j], out[i]]; }
    return out.join('');
  }
  function strength(p) {
    if (!p) return 0;
    let s = 0;
    if (p.length >= 8) s++;
    if (p.length >= 12) s++;
    if (p.length >= 16) s++;
    const cls = [/[a-z]/, /[A-Z]/, /\d/, /[^a-zA-Z0-9]/].filter((r) => r.test(p)).length;
    if (cls >= 3) s++;
    return Math.min(4, Math.max(1, s - (cls < 2 ? 1 : 0)));
  }
  const textarea = (value = '', placeholder = '') => {
    const t = h('textarea.vt-ta', { placeholder, spellcheck: 'false' });
    t.value = value;
    return t;
  };
  const label = (text, ctl) => h('label.vt-lbl', null, h('span', null, text), ctl);

  /* ── estrutura da gaveta ── */
  function ensureDom() {
    if (drawer) return;
    drawer = $('#vault-drawer'); scrim = $('#vault-scrim');
    scrim.addEventListener('click', () => close());
    const bump = () => { V.lastAct = Date.now(); };
    drawer.addEventListener('pointerdown', bump, true);
    drawer.addEventListener('keydown', bump, true);
    drawer.addEventListener('paste', onPaste);
  }

  function layoutVars() {
    const rail = settings.railHidden ? 0 : 52;
    const l = settings.orientation === 'side' ? rail + (settings.vcollapsed ? 52 : 236) : (rail || 8);
    const t = settings.orientation === 'side' ? 48 : 88;
    drawer.style.setProperty('--vt-left', l + 4 + 'px');
    drawer.style.setProperty('--vt-top', t + 4 + 'px');
    drawer.style.setProperty('--vt-w', Math.max(520, Math.min(1180, innerWidth - l - 16)) + 'px');
  }

  function open() {
    ensureDom();
    if (V.open) return;
    if (typeof Pop !== 'undefined' && Pop.cur) Pop.hide({ instant: true, silent: true });
    if (typeof DiscordUI !== 'undefined' && DiscordUI.isOpen()) DiscordUI.close({ silent: true });
    if (typeof WhatsappUI !== 'undefined' && WhatsappUI.isOpen?.()) WhatsappUI.close({ silent: true });
    if (typeof AiUI !== 'undefined' && AiUI.isOpen()) AiUI.close({ silent: true });
    V.open = true;
    layoutVars();
    drawer.classList.add('open'); scrim.classList.add('on');
    Sound.play('open');
    Overlay.sync(); BlurSync.kick(320);
    render();
    vsend('vaultState');
    startTick();
    $('#b-vault')?.classList.add('open');
  }

  function close({ silent = false } = {}) {
    if (!V.open) return;
    V.open = false;
    UI.closeDropdown(true);
    closeModal();
    V.revealed.clear();
    drawer.classList.remove('open'); scrim.classList.remove('on');
    if (!silent) Sound.play('shut');
    Overlay.sync(); BlurSync.kick(260);
    clearInterval(tickT); tickT = 0;
    $('#b-vault')?.classList.remove('open');
  }

  const toggle = () => (V.open ? close() : open());

  function handleEscape() {
    if (!V.open) return false;
    if (modalEl) { closeModal(); return true; }
    close(); return true;
  }

  // Outros botões da lateral fecham o Cofre.
  addEventListener('click', (e) => {
    if (V.open && e.target.closest?.('#b-ai, #b-whatsapp, #b-discord, #b-settings')) close({ silent: true });
  }, true);

  /* ── render ── */
  function render() {
    if (!drawer) return;
    UI.closeDropdown(true);
    if (V.exists === null) { drawer.replaceChildren(h('div.vt-gate', null, h('div.vt-spin'))); return; }
    if (!V.unlocked) { drawer.replaceChildren(gate()); return; }
    sideEl = h('aside.vt-side');
    mainEl = h('div.vt-main');
    drawer.replaceChildren(sideEl, mainEl);
    drawSide(); drawMain();
  }

  function gate() {
    const creating = !V.exists;
    const f1 = UI.field({ placeholder: creating ? 'Crie uma senha mestra' : 'Senha mestra', icon: ICONS.lock, autofocus: true, onEnter: () => submit() });
    f1.input.type = 'password';
    const f2 = creating ? UI.field({ placeholder: 'Repita a senha mestra', icon: ICONS.lock, onEnter: () => submit() }) : null;
    if (f2) f2.input.type = 'password';
    const errEl = h('div.vt-err');
    const meter = h('div.vt-meter', null, h('i'));
    if (creating) f1.input.addEventListener('input', () => { meter.dataset.s = strength(f1.input.value); });
    const btn = UI.button(creating ? 'Criar cofre' : 'Destrancar', { variant: 'primary', icon: creating ? ICONS.shieldCheck : ICONS.lock, onClick: () => submit() });
    function submit() {
      const m = f1.input.value;
      errEl.textContent = '';
      if (creating) {
        if (m.length < 8) { errEl.textContent = 'Use pelo menos 8 caracteres (o ideal são 12+).'; return; }
        if (m !== f2.input.value) { errEl.textContent = 'As senhas não batem.'; return; }
      } else if (!m) return;
      V.busy = true; btn.disabled = true; btn.querySelector('span').textContent = creating ? 'Criando…' : 'Abrindo…';
      vsend(creating ? 'vaultCreate' : 'vaultUnlock', { master: m, trust: trust() });
      f1.input.value = ''; if (f2) f2.input.value = '';
    }
    gate.err = (msg) => { errEl.textContent = msg; btn.disabled = false; btn.querySelector('span').textContent = creating ? 'Criar cofre' : 'Destrancar'; f1.input.focus(); drawer.querySelector('.vt-gate-card')?.classList.add('shake'); setTimeout(() => drawer.querySelector('.vt-gate-card')?.classList.remove('shake'), 420); };
    return h('div.vt-gate', null,
      h('div.vt-gate-card', null,
        h('div.vt-gate-ico', null, svg(creating ? ICONS.shieldCheck : ICONS.lock)),
        h('h2', null, creating ? 'Criar seu Cofre' : 'Cofre trancado'),
        h('p', null, creating
          ? 'Senhas, autenticador 2FA e notas seguras, criptografados com AES-256 a partir da sua senha mestra. Ela nunca é gravada: se esquecer, não há como recuperar.'
          : 'Digite a senha mestra para abrir suas senhas e códigos.'),
        f1, f2, creating ? meter : null, errEl,
        UI.row('Não pedir de novo neste PC', 'Abre junto com o Solas neste usuário do Windows', UI.toggle(trust(), (on) => setAsk(on ? 'once' : 'start'), { label: 'Não pedir a senha mestra de novo neste PC' })),
        h('div.vt-gate-act', null, btn),
        h('small', null, 'PBKDF2-SHA256 · 600.000 iterações · AES-256-GCM · só neste PC')));
  }

  const counts = () => {
    const c = { all: V.items.length, fav: 0, login: 0, totp: 0, note: 0, cats: {} };
    for (const it of V.items) {
      if (it.fav) c.fav++;
      c[it.kind] = (c[it.kind] || 0) + 1;
      if (it.hasTotp && it.kind === 'login') c.totp++;
      if (it.kind !== 'totp') c.cats[it.category || 'Outros'] = (c.cats[it.category || 'Outros'] || 0) + 1;
    }
    return c;
  };

  function drawSide() {
    if (!sideEl) return;
    const c = counts();
    const nav = (id, icon, text, n, cat = null) => {
      const on = cat ? V.view === 'cat' && V.cat === cat : V.view === id;
      return h('button.vt-nav' + (on ? '.on' : ''), { type: 'button', onclick: () => { V.view = cat ? 'cat' : id; V.cat = cat; Sound.play('tick'); if (id === 'browser') vsend('pwList'); drawSide(); drawMain(); } },
        typeof icon === 'string' && icon.startsWith('<') ? svg(icon) : icon, h('span', null, text), n ? h('em', null, String(n)) : null);
    };
    const cats = [...new Set([...CATS, ...Object.keys(c.cats)])].filter((k) => c.cats[k]);
    put(sideEl, 
      h('div.vt-brand', null, h('div.vt-brand-ico', null, svg(ICONS.shieldCheck)), h('div', null, h('b', null, 'Cofre'), h('small', null, 'Criptografado · AES-256'))),
      h('div.vt-navs', null,
        nav('login', KEY_ICO, 'Senhas', c.login),
        nav('all', ICONS.layoutGrid, 'Todos os itens', c.all),
        nav('fav', ICONS.star, 'Favoritos', c.fav),
        nav('totp', ICONS.clock, 'Autenticador', c.totp),
        nav('note', ICONS.fileText, 'Notas seguras', c.note),
        cats.length ? h('div.vt-sec', null, 'Categorias') : null,
        ...cats.map((k) => nav('cat', ICONS.tag, k, c.cats[k], k)),
        h('div.vt-sec', null, 'Navegador'),
        nav('browser', ICONS.globe, 'Senhas do navegador', V.browser.length)),
      h('div.vt-side-foot', null,
        UI.button('Trancar', { icon: ICONS.lock, onClick: () => { vsend('vaultLock'); Sound.play('shut'); } }),
        UI.iconButton(ICONS.download, { label: 'Importar', onClick: () => importModal() }),
        UI.iconButton(ICONS.settings, { label: 'Ajustes do Cofre', onClick: () => settingsModal() })));
  }

  const viewTitle = () => ({ all: ['Todos os itens', 'Clique num card para copiar a senha'], fav: ['Favoritos', 'Seus itens marcados com estrela'], login: ['Senhas', 'Clique num card para copiar a senha · passe o mouse para mais ações'], totp: ['Autenticador', 'Códigos 2FA que se renovam sozinhos · clique para copiar'], note: ['Notas seguras', 'Textos criptografados'], browser: ['Senhas do navegador', 'Salvas pelo Solas fora do Cofre (DPAPI) · mova para o Cofre'], cat: [V.cat, 'Categoria'] }[V.view]);

  function drawMain() {
    if (!mainEl) return;
    const [t, sub] = viewTitle();
    const q = UI.field({ placeholder: V.view === 'browser' ? 'Buscar site ou usuário' : 'Buscar no Cofre', icon: ICONS.search, value: V.q, onInput: (v) => { V.q = v; drawGrid(); } });
    q.classList.add('vt-search');
    const addBtn = V.view === 'browser'
      ? UI.button('Mover todas', { variant: 'primary', icon: ICONS.arrowRightLeft, onClick: () => moveAllModal() })
      : UI.button(V.view === 'totp' ? 'Adicionar conta' : V.view === 'note' ? 'Nova nota' : 'Novo item', { variant: 'primary', icon: ICONS.plus, onClick: () => editModal(null, V.view === 'totp' ? 'totp' : V.view === 'note' ? 'note' : 'login') });
    gridEl = h('div.vt-list');
    put(mainEl, 
      h('header.vt-head', null,
        h('div.vt-title', null, h('h2', null, t), h('small', null, sub)),
        q, V.view === 'totp' ? UI.button('Importar', { icon: ICONS.download, onClick: () => importModal('otp') }) : null, addBtn,
        UI.iconButton(ICONS.x, { label: 'Fechar', onClick: () => close() })),
      h('div.vt-scroll', null, gridEl));
    drawGrid();
  }

  function filtered() {
    const q = V.q.trim().toLowerCase();
    let list = V.items.filter((it) => {
      switch (V.view) {
        case 'fav': return it.fav;
        case 'login': return it.kind === 'login';
        case 'totp': return it.kind === 'totp' || it.hasTotp;
        case 'note': return it.kind === 'note';
        case 'cat': return it.kind !== 'totp' && (it.category || 'Outros') === V.cat;
        default: return true;
      }
    });
    if (q) list = list.filter((it) => [it.title, it.host, it.email, it.user, it.issuer, it.account, it.category].some((x) => (x || '').toLowerCase().includes(q)));
    return list.sort((a, b) => (b.fav - a.fav) || (a.title || a.issuer || '').localeCompare(b.title || b.issuer || '', 'pt-BR'));
  }

  const CAT_ICO = { 'Redes Sociais': 'users', Email: 'atSign', Streaming: 'film', Banco: 'pix', Trabalho: 'folder', Jogos: 'gamepad', Compras: 'tag', Outros: 'layers', Autenticador: 'clock', Notas: 'fileText' };
  const groupOf = (it) => (it.kind === 'totp' ? 'Autenticador' : it.kind === 'note' && !it.category ? 'Notas' : it.category || 'Outros');

  function drawGrid() {
    if (!gridEl) return;
    rings.clear();
    if (V.view === 'browser') return drawBrowser();
    const list = filtered();
    if (!list.length) {
      const empty = V.items.length === 0;
      gridEl.replaceChildren(h('div.vt-empty', null,
        h('div.vt-empty-ico', null, svg(V.view === 'totp' ? ICONS.clock : ICONS.shieldCheck)),
        h('b', null, V.q ? 'Nada encontrado' : empty ? 'Seu Cofre está vazio' : 'Nenhum item aqui'),
        h('small', null, V.q ? 'Tente outra busca.' : V.view === 'totp' ? 'Importe do Google Authenticator (print do QR), Aegis, 2FAS ou cole links otpauth://.' : 'Adicione um item, importe de outro gerenciador ou traga as senhas do navegador.'),
        V.q ? null : h('div.vt-empty-act', null,
          UI.button('Importar', { icon: ICONS.download, onClick: () => importModal(V.view === 'totp' ? 'otp' : 'pw') }),
          V.browser.length && V.view !== 'totp' ? UI.button('Trazer do navegador', { icon: ICONS.globe, onClick: () => { V.view = 'browser'; drawSide(); drawMain(); } }) : null)));
      return;
    }
    const mk = (it) => (V.view === 'totp' || it.kind === 'totp' ? otpCard(it) : card(it));
    let i = 0;
    const stag = (el) => { el.style.animationDelay = Math.min(i++ * 18, 260) + 'ms'; return el; };
    if (V.view === 'totp' || V.view === 'cat' || V.view === 'note') {
      gridEl.replaceChildren(h(V.view === 'totp' ? 'div.vt-grid.otp' : 'div.vt-grid', null, ...list.map((it) => stag(mk(it)))));
    } else {
      const groups = new Map();
      for (const it of list) { const g = groupOf(it); if (!groups.has(g)) groups.set(g, []); groups.get(g).push(it); }
      const order = [...CATS, 'Notas', 'Autenticador'];
      const rank = (g) => { const n = order.indexOf(g); return n < 0 ? 99 : n; };
      const keys = [...groups.keys()].sort((a, b) => (rank(a) - rank(b)) || a.localeCompare(b, 'pt-BR'));
      gridEl.replaceChildren(...keys.map((g) => h('section.vt-group', null,
        h('div.vt-group-h', null, svg(ICONS[CAT_ICO[g]] || ICONS.tag), h('span', null, g), h('em', null, String(groups.get(g).length))),
        h(g === 'Autenticador' ? 'div.vt-grid.otp' : 'div.vt-grid', null, ...groups.get(g).map((it) => stag(mk(it)))))));
    }
    paintRings();
  }

  function starBtn(it) {
    return h('button.vt-act.vt-star' + (it.fav ? '.on' : ''), { type: 'button', title: it.fav ? 'Tirar dos favoritos' : 'Favoritar', onclick: (e) => { e.stopPropagation(); vsend('vaultFav', { id: it.id }); Sound.play('tick'); } }, svg(it.fav ? ICONS.starSolid : ICONS.star));
  }

  function ring(it, big = false) {
    const r = big ? 15 : 9;
    const C = 2 * Math.PI * r;
    const el = h('span.vt-ring' + (big ? '.big' : ''));
    el.innerHTML = `<svg viewBox="0 0 ${r * 2 + 6} ${r * 2 + 6}"><circle class="bg" cx="${r + 3}" cy="${r + 3}" r="${r}"/><circle class="fg" cx="${r + 3}" cy="${r + 3}" r="${r}" stroke-dasharray="${C}"/></svg><b></b>`;
    rings.set(it.id + (big ? ':b' : ''), { el, C, period: (it.otp && it.otp.period) || it.period || 30 });
    return el;
  }

  function copyField(text, what) {
    return h('button.vt-copyf', { type: 'button', title: `Copiar ${what}`, onclick: (e) => { e.stopPropagation(); copy(text, `${what[0].toUpperCase() + what.slice(1)} copiado`); e.currentTarget.classList.remove('sheen'); void e.currentTarget.offsetWidth; e.currentTarget.classList.add('sheen'); } }, text);
  }

  const act = (icon, label, fn, cls = '') => h('button.vt-act' + cls, { type: 'button', title: label, 'aria-label': label, onclick: (e) => { e.stopPropagation(); fn(e); } }, svg(icon));
  function actions(it, extra = []) {
    return h('div.vt-acts', null, ...extra,
      it.url ? act(ICONS.externalLink, 'Abrir site', () => { newTab(/^https?:/.test(it.url) ? it.url : 'https://' + it.url); close({ silent: true }); }) : null,
      act(ICONS.pencil, 'Editar', () => editModal(it)),
      act(ICONS.trash, 'Apagar', () => deleteModal(it), '.danger'));
  }

  function card(it) {
    const { box, color } = logo(it);
    const who = it.email || it.user;
    const shown = V.revealed.get(it.id);
    const el = h('div.vt-card', { tabindex: 0, style: `--b:${color}`, title: it.kind === 'note' ? 'Abrir nota' : 'Clique para copiar a senha' });
    const run = async () => {
      if (it.kind === 'note') return editModal(it);
      if (!it.hasPass) { toast('Este item não tem senha'); return; }
      const p = await reveal(it.id, 'pass', true);
      if (p != null) { copy(p, 'Senha copiada'); el.classList.remove('flash'); void el.offsetWidth; el.classList.add('flash'); }
    };
    el.addEventListener('click', run);
    el.addEventListener('keydown', (e) => { if (e.target === el && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); run(); } });
    // linha da senha: mostrar/ocultar atualiza só este card (sem redesenhar a lista)
    let passRow = null;
    if (it.kind === 'login' && it.hasPass) {
      const txt = h('span.vt-pw' + (shown != null ? '.on' : ''), null, shown != null ? shown : '••••••••••');
      const eye = act(shown != null ? ICONS.eyeOff : ICONS.eye, shown != null ? 'Ocultar senha' : 'Mostrar senha', async () => {
        let on = V.revealed.has(it.id);
        if (on) V.revealed.delete(it.id);
        else { const p = await reveal(it.id); if (p == null) return; V.revealed.set(it.id, p); }
        on = !on;
        txt.textContent = on ? V.revealed.get(it.id) : '••••••••••';
        txt.classList.toggle('on', on);
        eye.replaceChildren(svg(on ? ICONS.eyeOff : ICONS.eye));
        eye.title = on ? 'Ocultar senha' : 'Mostrar senha';
      });
      passRow = h('div.vt-pwrow', null, txt, eye, act(ICONS.copy, 'Copiar senha', run));
    }
    const sub = it.kind === 'note' ? h('small', null, 'Nota segura') : who ? copyField(who, it.email ? 'e-mail' : 'usuário') : h('small', null, it.host || '—');
    let otp = null;
    if (it.hasTotp) {
      const code = V.codes[it.id]?.code || it.otp?.code;
      otp = h('button.vt-c-otp', { type: 'button', title: 'Copiar código 2FA', onclick: (e) => { e.stopPropagation(); const c = V.codes[it.id]?.code || it.otp?.code; if (c) copy(c, 'Código copiado'); } },
        h('span.vt-code', { 'data-id': it.id }, fmtCode(code)), ring(it));
    }
    el.append(
      h('div.vt-c-top', null, box,
        h('div.vt-c-meta', null,
          h('div.vt-c-title', null, h('span', null, it.title || it.host || '(sem nome)')),
          sub),
        otp, starBtn(it)),
      h('div.vt-c-foot', null, passRow || h('span.vt-pwrow.none', null, it.kind === 'note' ? 'Nota segura' : 'Sem senha'), actions(it)));
    return el;
  }

  function otpCard(it) {
    const { box, color } = logo(it);
    const code = V.codes[it.id]?.code || it.otp?.code;
    const el = h('div.vt-card.vt-otp', { tabindex: 0, style: `--b:${color}`, title: 'Clique para copiar o código' });
    const run = () => { const c = V.codes[it.id]?.code || it.otp?.code; if (c) { copy(c, 'Código copiado'); el.classList.remove('flash'); void el.offsetWidth; el.classList.add('flash'); } };
    el.addEventListener('click', run);
    el.addEventListener('keydown', (e) => { if (e.target === el && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); run(); } });
    el.append(
      h('div.vt-c-top', null, box,
        h('div.vt-c-meta', null,
          h('div.vt-c-title', null, h('span', null, it.issuer || it.title || '(sem emissor)')),
          h('small', null, it.account || it.email || it.user || (it.algo === 'STEAM' ? 'Steam Guard' : 'Autenticador'))),
        starBtn(it)),
      h('div.vt-otp-row', null, h('span.vt-code.big', { 'data-id': it.id }, fmtCode(code)), ring(it, true)),
      h('div.vt-c-foot', null, h('span.vt-pwrow.none', null, it.kind === 'login' ? 'Login + 2FA' : 'Autenticador'), actions(it)));
    return el;
  }

  function paintRings() {
    const now = Date.now() / 1000;
    for (const [key, r] of rings) {
      const left = r.period - (now % r.period);
      const fg = r.el.querySelector('.fg');
      fg.style.strokeDashoffset = String(r.C * (1 - left / r.period));
      r.el.querySelector('b').textContent = Math.ceil(left);
      r.el.classList.toggle('low', left <= 5);
      const code = gridEl?.querySelector(`.vt-code[data-id="${key.replace(':b', '')}"]`);
      code?.classList.toggle('low', left <= 5);
    }
  }

  let lastWin = 0;
  function startTick() {
    clearInterval(tickT);
    tickT = setInterval(() => {
      if (!V.open || !V.unlocked) return;
      const win = Math.floor(Date.now() / 1000 / 30);
      const anyOtp = V.items.some((i) => i.hasTotp);
      if (anyOtp && (win !== lastWin || V.items.some((i) => i.hasTotp && i.otp && i.otp.period !== 30 && Math.floor(Date.now() / 1000) % i.otp.period === 0))) { lastWin = win; vsend('vaultCodes'); }
      paintRings();
    }, 1000);
  }

  // Auto-trancar por inatividade (roda mesmo com a gaveta fechada).
  function startLockWatch() {
    clearInterval(lockT);
    lockT = setInterval(() => {
      const m = lockMin();
      if (V.unlocked && m > 0 && Date.now() - V.lastAct > m * 60000) { vsend('vaultLock'); toast('Cofre trancado por inatividade'); }
    }, 20000);
  }

  /* ── senhas do navegador ── */
  function drawBrowser() {
    const q = V.q.trim().toLowerCase();
    const list = q ? V.browser.filter((c) => c.host.includes(q) || (c.user || '').toLowerCase().includes(q)) : V.browser;
    if (!list.length) { gridEl.replaceChildren(h('div.vt-empty', null, h('div.vt-empty-ico', null, svg(ICONS.globe)), h('b', null, V.browser.length ? 'Nada encontrado' : 'Nenhuma senha do navegador'), h('small', null, 'Quando o Solas perguntar “Salvar a senha?”, escolha “Salvar no Cofre”.'))); return; }
    gridEl.replaceChildren(h('div.vt-blist', null, ...list.map((c) => h('div.vt-brow', null,
      favEl('', c.origin, c.host),
      h('div.vt-c-meta', null, h('div.vt-c-title', null, c.host), h('small', null, c.user || '(sem usuário)')),
      h('span.vt-src', null, c.src || 'Solas'),
      UI.button('Mover para o Cofre', { size: 'sm', icon: ICONS.lock, onClick: () => { vsend('vaultFromBrowser', { pid: c.id, remove: !!settings.vaultMoveRemove }); } })))));
  }

  function moveAllModal() {
    if (!V.browser.length) { toast('Nenhuma senha do navegador'); return; }
    modal('Mover todas para o Cofre', [
      UI.note(`${V.browser.length} senha${V.browser.length > 1 ? 's' : ''} do navegador vão para o Cofre (mesmo site + usuário atualiza a existente).`),
      UI.row('Apagar do navegador depois', 'Ficam só no Cofre, atrás da senha mestra. O preenchimento automático continua funcionando com o Cofre destrancado.', UI.toggle(!!settings.vaultMoveRemove, (v) => { settings.vaultMoveRemove = v; save('settings'); })),
      UI.actions(UI.button('Cancelar', { onClick: closeModal }), UI.button('Mover todas', { variant: 'primary', icon: ICONS.arrowRightLeft, onClick: () => { vsend('vaultFromBrowser', { all: true, remove: !!settings.vaultMoveRemove }); closeModal(); } })),
    ], 460);
  }

  /* ── modal dentro da gaveta ── */
  function modal(title, kids, width = 520) {
    closeModal();
    const box = h('div.vt-modal', { style: `width:min(${width}px, calc(100% - 32px))` },
      h('div.vt-modal-head', null, h('h3', null, title), UI.iconButton(ICONS.x, { label: 'Fechar', onClick: closeModal })),
      h('div.vt-modal-body', null, ...kids.filter(Boolean)));
    modalEl = h('div.vt-modal-wrap', { onmousedown: (e) => { if (e.target === modalEl) closeModal(); } }, box);
    drawer.append(modalEl);
    requestAnimationFrame(() => modalEl?.classList.add('in'));
    return box;
  }
  function closeModal() {
    UI.closeDropdown(true);
    if (!modalEl) return;
    const m = modalEl; modalEl = null;
    m.classList.remove('in');
    setTimeout(() => m.remove(), 160);
  }

  function deleteModal(it) {
    modal('Apagar item?', [
      UI.note(`“${it.title || it.issuer}” será apagado do Cofre. Não dá para desfazer.`),
      it.hasTotp ? UI.note('Atenção: este item tem um autenticador 2FA. Sem ele você pode perder o acesso à conta.') : null,
      UI.actions(UI.button('Cancelar', { onClick: closeModal }), UI.button('Apagar', { variant: 'danger', icon: ICONS.trash, onClick: () => { vsend('vaultDelete', { id: it.id }); closeModal(); toast('Item apagado'); } })),
    ], 420);
  }

  async function editModal(it, kind = 'login') {
    const isNew = !it;
    kind = it ? it.kind : kind;
    const st = { kind, fav: it?.fav || false, category: it?.category || (kind === 'note' ? 'Outros' : 'Outros'), digits: it?.digits || 6, period: it?.period || 30, algo: it?.algo || 'SHA1', passTouched: false, secretTouched: false, secretRemove: false };
    const body = h('div.vt-form');
    const fTitle = UI.field({ placeholder: 'Ex.: Instagram pessoal', value: it?.title || '' });
    const fUrl = UI.field({ placeholder: 'instagram.com', value: it?.url || '', icon: ICONS.globe });
    const fEmail = UI.field({ placeholder: 'voce@email.com', value: it?.email || '', icon: ICONS.atSign });
    const fUser = UI.field({ placeholder: 'usuário', value: it?.user || '', icon: ICONS.user });
    const fPass = UI.field({ placeholder: isNew ? 'Senha' : 'Carregando…', icon: ICONS.lock });
    fPass.input.type = 'password';
    const meter = h('div.vt-meter', null, h('i'));
    const syncMeter = () => { meter.dataset.s = strength(fPass.input.value); };
    fPass.input.addEventListener('input', () => { st.passTouched = true; syncMeter(); });
    let genLen = settings.vaultGenLen || 20, genSym = settings.vaultGenSym !== false;
    const eye = UI.iconButton(ICONS.eye, { label: 'Mostrar', onClick: () => { fPass.input.type = fPass.input.type === 'password' ? 'text' : 'password'; } });
    const doGen = () => { fPass.input.value = gen(genLen, genSym); fPass.input.type = 'text'; st.passTouched = true; fPass.classList.add('filled'); syncMeter(); Sound.play('tick'); };
    const genBtn = UI.iconButton(ICONS.sparkles, { label: 'Gerar senha forte', onClick: doGen });
    const genRow = h('div.vt-genrow', null,
      h('small', null, 'Gerador'),
      UI.slider({ min: 8, max: 64, step: 1, value: genLen, width: 160, label: 'Tamanho', onInput: (v) => { genLen = Math.round(v); lenLbl.textContent = genLen; }, onChange: () => { settings.vaultGenLen = genLen; save('settings'); doGen(); } }),
      h('b.vt-len', null, String(genLen)),
      h('small', null, 'Símbolos'),
      UI.toggle(genSym, (v) => { genSym = v; settings.vaultGenSym = v; save('settings'); doGen(); }, { label: 'Símbolos' }));
    const lenLbl = genRow.querySelector('.vt-len');
    const fIssuer = UI.field({ placeholder: 'Ex.: Google, GitHub, Binance', value: it?.issuer || it?.title || '' });
    const fAccount = UI.field({ placeholder: 'conta@email.com', value: it?.account || '', icon: ICONS.user });
    const fSecret = UI.field({ placeholder: it?.hasTotp ? 'Configurado · digite para trocar' : 'Chave (base32) ou link otpauth://', icon: KEY_ICO });
    fSecret.input.addEventListener('input', () => { st.secretTouched = true; });
    const notes = textarea('', kind === 'note' ? 'Escreva sua nota segura…' : 'Observações (opcional)');
    if (kind === 'note') notes.classList.add('big');
    const catSel = UI.select(CATS.map((c) => [c, c]), st.category, (v) => { st.category = v; }, { width: 220 });
    const adv = h('div.vt-adv', null,
      label('Dígitos', UI.select([[6, '6'], [8, '8']], st.digits, (v) => { st.digits = +v; }, { width: 90 })),
      label('Período', UI.select([[30, '30 s'], [60, '60 s']], st.period, (v) => { st.period = +v; }, { width: 100 })),
      label('Algoritmo', UI.select([['SHA1', 'SHA1'], ['SHA256', 'SHA256'], ['SHA512', 'SHA512'], ['STEAM', 'Steam Guard']], st.algo, (v) => { st.algo = v; }, { width: 150 })));
    const errEl = h('div.vt-err');

    const draw = () => {
      const k = st.kind;
      put(body, 
        isNew ? UI.seg([['login', 'Senha'], ['totp', 'Autenticador'], ['note', 'Nota segura']], k, (v) => { st.kind = v; notes.classList.toggle('big', v === 'note'); draw(); }) : null,
        k === 'totp' ? h('div.vt-cols', null, label('Emissor', fIssuer), label('Conta', fAccount)) : label('Nome', fTitle),
        k === 'login' ? label('Site', fUrl) : null,
        k === 'login' ? h('div.vt-cols', null, label('E-mail', fEmail), label('Usuário', fUser)) : null,
        k === 'login' ? label('Senha', h('div.vt-passrow', null, fPass, eye, genBtn)) : null,
        k === 'login' ? meter : null,
        k === 'login' ? genRow : null,
        k !== 'note' ? label(k === 'totp' ? 'Chave secreta' : 'Autenticador 2FA (opcional)', h('div.vt-passrow', null, fSecret,
          it?.hasTotp && k === 'login' ? UI.iconButton(ICONS.trash, { label: 'Remover 2FA', onClick: () => { st.secretRemove = true; fSecret.input.value = ''; fSecret.input.placeholder = 'Será removido ao salvar'; } }) : null)) : null,
        k !== 'note' ? h('details.vt-details', null, h('summary', null, 'Opções avançadas do código'), adv) : null,
        k !== 'totp' ? label('Categoria', catSel) : null,
        label(k === 'note' ? 'Conteúdo' : 'Notas', notes),
        UI.row('Favorito', null, UI.toggle(st.fav, (v) => { st.fav = v; })),
        errEl,
        UI.actions(UI.button('Cancelar', { onClick: closeModal }), UI.button(isNew ? 'Salvar no Cofre' : 'Salvar', { variant: 'primary', icon: ICONS.check, onClick: submit })));
    };
    function submit() {
      errEl.textContent = '';
      const k = st.kind;
      const item = { id: it?.id || '', kind: k, fav: st.fav, notes: notes.value };
      if (k === 'totp') {
        Object.assign(item, { issuer: fIssuer.input.value, account: fAccount.input.value, title: fIssuer.input.value });
        if (isNew && !fSecret.input.value.trim()) { errEl.textContent = 'Cole a chave secreta ou o link otpauth://.'; return; }
      } else {
        Object.assign(item, { title: fTitle.input.value, category: st.category });
        if (!item.title.trim() && !(k === 'login' && fUrl.input.value.trim())) { errEl.textContent = 'Dê um nome ao item.'; return; }
      }
      if (k === 'login') {
        Object.assign(item, { url: fUrl.input.value, email: fEmail.input.value, user: fUser.input.value });
        if (isNew || st.passTouched) item.pass = fPass.input.value;
      }
      if (k !== 'note') {
        if (st.secretRemove && !fSecret.input.value.trim()) item.secret = '';
        else if (st.secretTouched && fSecret.input.value.trim()) item.secret = fSecret.input.value;
        Object.assign(item, { digits: st.digits, period: st.period, algo: st.algo });
      }
      modal.onErr = (m) => { errEl.textContent = m; };
      modal.onOk = () => { closeModal(); toast(isNew ? 'Salvo no Cofre' : 'Alterações salvas'); Sound.play('star'); };
      vsend('vaultSave', { item });
    }
    draw();
    modal(isNew ? 'Novo item' : 'Editar item', [body], 560);
    setTimeout(() => (kind === 'totp' ? fIssuer : fTitle).input.focus(), 60);
    if (!isNew) {
      if (it.kind === 'login' && it.hasPass) reveal(it.id).then((p) => { if (p != null && !st.passTouched) { fPass.input.value = p; fPass.classList.add('filled'); syncMeter(); } fPass.input.placeholder = 'Senha'; });
      else fPass.input.placeholder = 'Senha';
      if (it.notes) reveal(it.id, 'notes').then((n) => { if (n != null && !notes.value) notes.value = n; });
    }
  }

  /* ── importação ── */
  function importModal(tab = 'otp') {
    let cur = tab;
    const body = h('div.vt-form');
    const ta = textarea('', '');
    const fileBtn = (text, accept, handler) => UI.button(text, { icon: ICONS.download, onClick: () => {
      const inp = h('input', { type: 'file', accept, style: 'display:none' });
      inp.addEventListener('change', () => { const f = inp.files && inp.files[0]; inp.remove(); if (f) handler(f); });
      document.body.append(inp); inp.click();
    } });
    const readText = (f) => f.text().then((t) => { lastImport = t; vsend('vaultImport', { text: t }); toast('Lendo arquivo…'); });
    const draw = () => {
      ta.placeholder = cur === 'otp' ? 'Cole aqui links otpauth:// ou otpauth-migration:// (um por linha)' : 'Cole aqui um CSV ou JSON exportado';
      put(body, 
        UI.seg([['otp', 'Autenticador'], ['pw', 'Senhas']], cur, (v) => { cur = v; draw(); }),
        cur === 'otp'
          ? h('div.vt-steps', null,
            h('div', null, h('b', null, 'Google Authenticator'), h('small', null, 'No app: ☰ › Transferir contas › Exportar. Tire um print do QR e cole aqui (Ctrl+V) ou escolha a imagem.')),
            h('div', null, h('b', null, 'Aegis · 2FAS'), h('small', null, 'Exporte o backup em JSON sem criptografia e escolha o arquivo. Depois apague o arquivo.')),
            h('div', null, h('b', null, 'Qualquer site'), h('small', null, 'Ao ativar o 2FA, use “não consigo ler o QR” para ver a chave, ou leia o QR do print.')))
          : h('div.vt-steps', null,
            h('div', null, h('b', null, 'Omniarch · JSON'), h('small', null, 'Lista com title, email, username, password, url, category, notes.')),
            h('div', null, h('b', null, 'Bitwarden · Dashlane · 1Password · Proton'), h('small', null, 'Exportação em CSV ou JSON (sem criptografia).')),
            h('div', null, h('b', null, 'Chrome · Edge · Firefox'), h('small', null, 'CSV de senhas exportado pelo navegador.'))),
        ta,
        h('div.dlg-actions', null,
          cur === 'otp' ? fileBtn('Imagem do QR', 'image/*', (f) => qrFromBlob(f)) : null,
          fileBtn(cur === 'otp' ? 'Arquivo JSON' : 'Arquivo CSV/JSON', '.json,.csv,.txt,application/json,text/csv', readText),
          UI.button('Importar texto', { variant: 'primary', icon: ICONS.check, onClick: () => { if (!ta.value.trim()) { toast('Cole algo primeiro'); return; } lastImport = ta.value; vsend('vaultImport', { text: ta.value }); ta.value = ''; } })),
        h('small.vt-hint', null, 'Tudo é lido localmente e gravado criptografado. Apague os arquivos exportados depois.'));
    };
    draw();
    modal('Importar para o Cofre', [body], 600);
  }

  function onPaste(e) {
    if (!V.unlocked) return;
    const f = [...(e.clipboardData?.items || [])].find((i) => i.type.startsWith('image/'))?.getAsFile();
    if (!f) return;
    e.preventDefault();
    qrFromBlob(f);
  }

  function qrFromBlob(blob) {
    const url = URL.createObjectURL(blob);
    const img = new Image();
    img.onload = () => {
      const k = Math.min(1, 1600 / Math.max(img.width, img.height));
      const w = Math.max(1, Math.round(img.width * k)), hh = Math.max(1, Math.round(img.height * k));
      const cv = document.createElement('canvas'); cv.width = w; cv.height = hh;
      const cx = cv.getContext('2d', { willReadFrequently: true });
      cx.drawImage(img, 0, 0, w, hh);
      const d = cx.getImageData(0, 0, w, hh).data;
      const g = new Uint8Array(w * hh);
      for (let i = 0, j = 0; j < g.length; i += 4, j++) g[j] = (d[i] * 77 + d[i + 1] * 150 + d[i + 2] * 29) >> 8;
      let bin = '';
      for (let i = 0; i < g.length; i += 0x8000) bin += String.fromCharCode.apply(null, g.subarray(i, i + 0x8000));
      URL.revokeObjectURL(url);
      vsend('vaultQr', { w, h: hh, gray: btoa(bin) });
      toast('Lendo QR…');
    };
    img.onerror = () => { URL.revokeObjectURL(url); toast('Imagem inválida'); };
    img.src = url;
  }

  // Arquivo do Omniarch: pede a senha mestra de lá para abrir as senhas na importação.
  let lastImport = '';
  function omniPrompt(err) {
    if (!lastImport) return;
    const f = UI.field({ placeholder: 'Senha mestra do Omniarch', icon: ICONS.lock, autofocus: true, onEnter: () => go() });
    f.input.type = 'password';
    const go = () => { if (!f.input.value) return; vsend('vaultImport', { text: lastImport, ext: f.input.value }); f.input.value = ''; toast('Abrindo senhas do Omniarch…'); };
    modal('Importar do Omniarch', [
      UI.note('As senhas do Omniarch estão criptografadas com a senha mestra de lá. Digite-a para abrir e regravar no Cofre.'),
      f, err ? h('div.vt-err', null, err) : null,
      UI.actions(UI.button('Cancelar', { onClick: () => { lastImport = ''; closeModal(); } }), UI.button('Importar', { variant: 'primary', icon: ICONS.check, onClick: go })),
    ], 460);
  }

  /* ── ajustes ── */
  function settingsModal() {
    const fOld = UI.field({ placeholder: 'Senha mestra atual', icon: ICONS.lock }); fOld.input.type = 'password';
    const fNew = UI.field({ placeholder: 'Nova senha mestra', icon: ICONS.lock }); fNew.input.type = 'password';
    const fNew2 = UI.field({ placeholder: 'Repita a nova', icon: ICONS.lock }); fNew2.input.type = 'password';
    const fExp = UI.field({ placeholder: 'Senha mestra', icon: ICONS.lock }); fExp.input.type = 'password';
    const errEl = h('div.vt-err');
    modal('Ajustes do Cofre', [
UI.row('Pedir a senha mestra', '“Só uma vez”: quem usar seu usuário do Windows abre o Cofre. Trancar à mão volta a pedir.',
        UI.select([['once', 'Só uma vez neste PC'], ['start', 'Ao abrir o Solas'], [60, 'Após 1 hora parado'], [30, 'Após 30 minutos'], [15, 'Após 15 minutos'], [5, 'Após 5 minutos']], askMode(), setAsk, { width: 200, label: 'Quando pedir a senha mestra' })),
      UI.row('Preencher com o Cofre', 'Logins e códigos 2FA aparecem nos campos dos sites', UI.toggle(settings.pwFill !== false, (v) => { settings.pwFill = v; save('settings'); PwUI.sync(); })),
      h('div.vt-sec2', null, 'Alterar senha mestra'),
      fOld, h('div.vt-cols', null, fNew, fNew2),
      h('div.dlg-actions', null, UI.button('Alterar senha mestra', { icon: KEY_ICO, onClick: () => {
        errEl.textContent = '';
        if (fNew.input.value.length < 8) { errEl.textContent = 'A nova senha precisa de 8+ caracteres.'; return; }
        if (fNew.input.value !== fNew2.input.value) { errEl.textContent = 'As novas senhas não batem.'; return; }
        modal.onErr = (m) => { errEl.textContent = m; };
        modal.onOk = (m) => { closeModal(); toast(m); };
        vsend('vaultMaster', { old: fOld.input.value, new: fNew.input.value });
        toast('Recriptografando…');
      } })),
      h('div.vt-sec2', null, 'Exportar (backup sem criptografia)'),
      UI.note('Gera um JSON com tudo aberto, inclusive links otpauth. Guarde em local seguro e apague depois.'),
      h('div.vt-passrow', null, fExp, UI.button('Exportar', { icon: ICONS.download, onClick: () => { modal.onErr = (m) => { errEl.textContent = m; }; vsend('vaultExport', { master: fExp.input.value }); fExp.input.value = ''; } })),
      errEl,
    ], 560);
  }

  /* ── integração com o aviso "Salvar a senha?" ── */
  function unlockThen(master, cb) { V.after = cb; vsend('vaultUnlock', { master, trust: trust() }); }

  /* ── mensagens do Rust ── */
  function recv(m) {
    switch (m.t) {
      case 'vaultState': {
        const was = V.unlocked;
        V.exists = !!m.exists; V.unlocked = !!m.unlocked; V.busy = false;
        if (V.unlocked && !was) { V.lastAct = Date.now(); startLockWatch(); vsend('pwList'); if (V.after) { const f = V.after; V.after = null; f(); } }
        if (!V.unlocked) { V.items = []; V.codes = {}; V.revealed.clear(); clearInterval(lockT); if (was) closeModal(); }
        if (V.open && (was !== V.unlocked || !drawer.firstChild || drawer.querySelector('.vt-spin'))) render();
        break;
      }
      case 'vaultList':
        V.items = m.items || [];
        for (const it of V.items) if (it.otp) V.codes[it.id] = it.otp;
        if (V.open && V.unlocked) { if (!sideEl || !drawer.contains(sideEl)) render(); else { drawSide(); drawGrid(); } }
        break;
      case 'vaultCodes':
        V.codes = m.codes || {};
        if (gridEl) gridEl.querySelectorAll('.vt-code').forEach((el) => { const c = V.codes[el.dataset.id]; if (c) el.textContent = fmtCode(c.code); });
        break;
      case 'vaultReveal': {
        const k = m.id + ':' + m.field;
        const f = waits.get(k); waits.delete(k);
        if (f) f(m.value);
        break;
      }
      case 'vaultErr':
        if (m.msg === 'OMNI_MASTER' || /Omniarch incorreta/.test(m.msg)) { omniPrompt(m.msg === 'OMNI_MASTER' ? '' : m.msg); break; }
        if (V.after && !V.unlocked) { V.after = null; toast(m.msg, 2600); Sound.play('error'); break; }
        if (!V.unlocked && V.open && gate.err) { gate.err(m.msg); Sound.play('error'); break; }
        if (modalEl && modal.onErr) modal.onErr(m.msg); else toast(m.msg, 3200);
        Sound.play('error');
        break;
      case 'vaultOk':
        if (modalEl && modal.onOk) { const f = modal.onOk; modal.onOk = null; f(m.msg); } else toast(m.msg);
        break;
      case 'vaultImported': {
        const n = (m.logins || 0) + (m.otps || 0);
        toast(n ? `Importado: ${m.otps ? `${m.otps} autenticador${m.otps > 1 ? 'es' : ''}` : ''}${m.otps && m.logins ? ' · ' : ''}${m.logins ? `${m.logins} item${m.logins > 1 ? 's' : ''}` : ''}` : 'Nada novo para importar', 3200);
        lastImport = '';
        if (n) { Sound.play('star'); closeModal(); if (m.otps && !m.logins) { V.view = 'totp'; drawSide(); drawMain(); } }
        break;
      }
      case 'vaultExport': {
        const a = h('a', { href: URL.createObjectURL(new Blob([m.text], { type: 'application/json' })), download: `solas-cofre-${new Date().toISOString().slice(0, 10)}.json` });
        document.body.append(a); a.click(); a.remove();
        closeModal(); toast('Backup exportado em Downloads. Apague depois de guardar!', 3600);
        break;
      }
      case 'pwList':
        V.browser = m.items || [];
        if (V.open && V.unlocked) { drawSide(); if (V.view === 'browser') drawGrid(); }
        break;
    }
  }

  // Estado inicial (para o aviso "Salvar no Cofre" saber se o cofre existe).
  setTimeout(() => vsend('vaultState'), 400);

  return {
    open, close, toggle, recv, handleEscape, unlockThen,
    isOpen: () => V.open,
    exists: () => !!V.exists,
    unlocked: () => V.unlocked,
  };
})();

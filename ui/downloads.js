'use strict';
/* ═══════════════════════════ Solas — Downloads: núcleo ═══════════════════════════
 * Um modelo só para downloads do navegador, acelerados e torrents; miniaturas do Windows,
 * arrastar para fora, botão da barra e janelinha. A página completa mora em downloads-page.js.
 */

const DownloadsUI = (() => {
  const URL_PAGE = 'solas://downloads';
  const RING = 2 * Math.PI * 13; // r=13 no SVG do botão
  const MAX = 500;

  let items = loadInitial();
  /** torrents: retrato do motor, nunca salvo aqui */
  let tors = [];
  const net = { down: 0, up: 0, alt: false, nodes: 0, port: 0, cfg: {} };
  const existsMap = new Map(); // id → o arquivo ainda está lá?
  const speedMap = new Map(); // id → { bytes, at, bps }
  const hist = []; // bytes/s, um ponto por segundo
  const info = { dir: BOOT.dlDir || '', free: null, handler: false, proxy: false };
  const ears = new Set(); // quem mais quer saber (a página)
  let unread = false;
  let pop = null; // { el, list, sub, rows }

  const DL_DEFAULTS = { accel: true, conns: 8, max: 4, limit: 0, dir: '', byType: false, awake: true, openTorrent: true };
  const prefs = () => Object.assign({}, DL_DEFAULTS, settings.dl || {});
  function setPref(k, v) {
    settings.dl = Object.assign(prefs(), { [k]: v });
    save('settings');
    syncSys();
  }

  function loadInitial() {
    const seen = new Set(), out = [];
    for (const d of Array.isArray(BOOT.downloads) ? BOOT.downloads : []) {
      if (!d || typeof d !== 'object') continue;
      const id = String(d.id || `dl_legacy_${out.length}`);
      if (seen.has(id)) continue;
      seen.add(id);
      const it = blank(Object.assign({}, d, { id }));
      // Ativo numa sessão anterior: espera o motor e o disco dizerem o que houve.
      if (['in_progress', 'paused', 'queued'].includes(it.state)) it._stale = true;
      out.push(it);
      if (out.length >= MAX) break;
    }
    return out;
  }
  function blank(d) {
    return Object.assign({ id: '', name: 'arquivo', path: '', url: '', mime: '', received: 0, total: 0, state: 'completed', reason: '', canResume: false, ts: Date.now(), source: 'browser' }, d);
  }

  /* ── leitura do estado ── */

  const PHASE = {
    in_progress: 'run', queued: 'wait', paused: 'pause', completed: 'done', cancelled: 'fail', interrupted: 'fail',
    meta: 'run', checking: 'run', downloading: 'run', stalled: 'run', seeding: 'done', done: 'done', error: 'fail',
  };
  const isTor = (it) => it.kind === 'torrent';
  function phase(it) {
    if (it._stale) return 'wait';
    if (isTor(it) && it.state === 'paused' && it.doneAt) return 'done';
    return PHASE[it.state] || 'done';
  }
  const isOpen = (it) => ['run', 'wait', 'pause'].includes(phase(it));
  const all = () => [...tors, ...items];
  const find = (id) => tors.find((x) => x.id === id) || items.find((x) => x.id === id);
  const missing = (it) => phase(it) === 'done' && existsMap.get(it.id) === false;
  /** Arquivo pronto e no lugar: dá para abrir, arrastar, copiar. */
  const ready = (it) => phase(it) === 'done' && !!it.path && !missing(it);

  function speedOf(it) {
    if (isTor(it)) return it.down || 0;
    const s = speedMap.get(it.id);
    return it.state === 'in_progress' && s && performance.now() - s.at < 4000 ? s.bps : 0;
  }
  const totalSpeed = () => net.down + items.reduce((n, it) => n + speedOf(it), 0);
  function track(id, received) {
    const now = performance.now(), cur = speedMap.get(id);
    if (!cur) { speedMap.set(id, { bytes: received, at: now, bps: 0 }); return; }
    const dt = (now - cur.at) / 1000, db = received - cur.bytes;
    if (dt >= 0.25 && db >= 0) {
      const inst = db / dt;
      cur.bps = cur.bps > 0 ? cur.bps * 0.65 + inst * 0.35 : inst;
      cur.bytes = received; cur.at = now;
    }
  }

  const num = (n, d) => n.toFixed(d).replace('.', ',');
  function fmtSize(bytes) {
    const b = Number(bytes) || 0;
    if (b <= 0) return '0 B';
    if (b < 1024) return `${Math.round(b)} B`;
    if (b < 1048576) return `${num(b / 1024, b < 10240 ? 1 : 0)} KB`;
    if (b < 1073741824) return `${num(b / 1048576, b < 104857600 ? 1 : 0)} MB`;
    if (b < 1099511627776) return `${num(b / 1073741824, 2)} GB`;
    return `${num(b / 1099511627776, 2)} TB`;
  }
  const fmtSpeed = (bps) => (bps >= 1024 ? `${fmtSize(bps)}/s` : '');
  function fmtTime(sec) {
    if (!Number.isFinite(sec) || sec <= 0) return '';
    if (sec < 60) return `${Math.ceil(sec)} s`;
    const min = Math.floor(sec / 60);
    if (min < 60) return min < 5 && sec % 60 >= 1 ? `${min} min ${Math.floor(sec % 60)} s` : `${min} min`;
    const hr = Math.floor(min / 60);
    return hr < 48 ? `${hr} h ${min % 60} min` : `${Math.floor(hr / 24)} dias`;
  }
  const etaOf = (it) => {
    if (isTor(it)) return it.eta || 0;
    const s = speedOf(it);
    return s > 1024 && it.total > it.received ? (it.total - it.received) / s : 0;
  };
  const pct = (it) => (it.total > 0 ? Math.max(0, Math.min(100, (it.received / it.total) * 100)) : null);
  /** 99,9% nunca aparece como 100%. */
  const fmtPct = (p) => (p >= 100 ? '100%' : `${p >= 99 ? num(Math.floor(p * 10) / 10, 1) : Math.floor(p)}%`);

  const extOf = (name) => (String(name || '').toLowerCase().match(/\.([a-z0-9]{1,10})$/) || [])[1] || '';
  const TYPES = [
    ['videos', /^(mp4|mkv|webm|mov|avi|m4v|flv|wmv|ts|mpe?g|m2ts|ogv)$/, 'video/'],
    ['images', /^(png|jpe?g|gif|webp|svg|avif|bmp|ico|heic|tiff?|psd)$/, 'image/'],
    ['audio', /^(mp3|wav|ogg|flac|aac|m4a|opus|wma)$/, 'audio/'],
    ['docs', /^(pdf|docx?|xlsx?|pptx?|txt|md|csv|rtf|od[tsp]|epub|json|xml|html?)$/, 'text/'],
    ['archives', /^(zip|rar|7z|tar|gz|bz2|xz|zst|iso|img|cab)$/, null],
    ['programs', /^(exe|msi|msix|appx|apk|bat|cmd|ps1|jar|dmg|deb)$/, null],
  ];
  function category(it) {
    const e = extOf(it.name), m = String(it.mime || '').toLowerCase();
    if (isTor(it) && it.files > 1) return 'other';
    for (const [k, re, mime] of TYPES) if (re.test(e) || (!e && mime && m.startsWith(mime))) return k;
    return m.includes('pdf') ? 'docs' : 'other';
  }
  const CAT_ICON = { videos: 'film', images: 'image', audio: 'music', docs: 'fileText', archives: 'archive', programs: 'box', other: 'download' };
  const iconFor = (it) => (isTor(it) && it.files > 1 ? ICONS.folder : ICONS[CAT_ICON[category(it)]] || ICONS.download);

  function hostLabel(url) {
    try { return new URL(String(url || '').replace(/^blob:/i, '')).hostname.replace(/^www\./, ''); } catch { return ''; }
  }
  const isWeb = (u) => /^https?:\/\//i.test(String(u || '').trim());
  const isMagnet = (u) => /^magnet:\?/i.test(String(u || '').trim());
  /** Magnet, link .torrent ou arquivo .torrent do PC. */
  const isTorrentRef = (u) => isMagnet(u) || /^[a-z]:[\\/].*\.torrent$/i.test(u) || (isWeb(u) && /\.torrent$/i.test(String(u).split(/[?#]/)[0]));

  /** O que está acontecendo com este item, em uma linha. */
  function status(it, short = false) {
    if (it._stale) return 'Verificando…';
    const p = pct(it), sp = fmtSpeed(speedOf(it)), eta = fmtTime(etaOf(it));
    const size = it.total > 0 ? `${fmtSize(it.received)} de ${fmtSize(it.total)}` : it.received > 0 ? fmtSize(it.received) : '';
    const join = (...a) => a.filter(Boolean).join(' · ');
    if (isTor(it)) {
      switch (it.state) {
        case 'meta': return 'Procurando a lista de arquivos…';
        case 'checking': return join('Conferindo o que já existe', it.total > 0 && fmtPct(p));
        case 'queued': return join('Na fila', size);
        case 'stalled': return join(fmtPct(p || 0), it.peers ? 'esperando peças' : 'procurando quem tenha o arquivo', !short && size);
        case 'downloading': return join(fmtPct(p || 0), sp, eta && `faltam ${eta}`, !short && size);
        case 'paused': return it.doneAt ? join('Concluído', fmtSize(it.total)) : join('Pausado', fmtPct(p || 0), size);
        case 'seeding': return join('Compartilhando', it.up >= 1024 && `↑ ${fmtSpeed(it.up)}`, fmtSize(it.total));
        case 'error': return it.error || 'Parou com erro';
        default: return missing(it) ? 'Movido ou apagado' : join('Concluído', fmtSize(it.total));
      }
    }
    switch (phase(it)) {
      case 'run': if (it.source === 'fast' && !sp) return it.received ? join(fmtPct(p || 0), 'esperando o servidor', !short && size) : 'Conectando…';
        return p == null ? join('Baixando', size, sp) || 'Começando…' : join(fmtPct(p), sp, eta && `faltam ${eta}`, !short && size);
      case 'wait': return join('Na fila', it.received > 0 && size);
      case 'pause': return join('Pausado', p != null && fmtPct(p), size);
      case 'fail': return it.state === 'cancelled' ? 'Cancelado' : it.reason || 'Interrompido';
      default: return missing(it) ? 'Movido ou apagado' : fmtSize(Math.max(it.total, it.received)).replace(/^0 B$/, 'Concluído');
    }
  }

  function when(ts) {
    const d = new Date(ts || Date.now()), now = new Date(), diff = now - d;
    if (diff < 60e3) return 'agora';
    if (diff < 36e5) return `há ${Math.floor(diff / 60e3)} min`;
    const hm = d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
    return d.toDateString() === now.toDateString() ? hm : d.toLocaleDateString('pt-BR', { day: '2-digit', month: 'short' }).replace('.', '');
  }

  /* ── miniaturas e ícones do Windows ── */

  const thumbs = new Map(); // chave → { img, content }
  const waiting = new Map(); // chave → elementos esperando
  const eye = new IntersectionObserver((list) => {
    for (const x of list) if (x.isIntersecting) { eye.unobserve(x.target); ask(x.target); }
  }, { rootMargin: '160px' });

  function thumb(it, size = 96) {
    const el = h('span.dl-th', { 'aria-hidden': 'true' });
    paint(el, it, size);
    return el;
  }
  /** Repinta só quando o que se vê muda (terminou de baixar, foi renomeado, sumiu). */
  function paint(el, it, size) {
    const real = it.path && !missing(it) && (phase(it) === 'done' || (isTor(it) && it.files > 1 && it.state !== 'meta'));
    // Sem o arquivo pronto: o ícone do tipo, que o Windows sabe pela extensão.
    const path = real ? it.path : `*.${extOf(it.name)}`;
    const key = `${path}|${real ? it.total : ''}|${size}`;
    if (el._key === key) return;
    el._key = key; el._ask = { path, size };
    const hit = thumbs.get(key);
    if (hit) { dress(el, hit); return; }
    if (!el.firstChild) el.replaceChildren(svg(iconFor(it)));
    eye.observe(el);
  }
  function ask(el) {
    const key = el._key, hit = thumbs.get(key);
    if (hit) { dress(el, hit); return; }
    const w = waiting.get(key);
    if (w) { w.push(el); return; }
    waiting.set(key, [el]);
    send({ t: 'dlThumb', key, path: el._ask.path, size: el._ask.size });
  }
  function dress(el, t) {
    if (!t.img) return;
    el.classList.toggle('photo', !!t.content);
    el.replaceChildren(h('img', { src: t.img, alt: '', draggable: 'false' }));
  }
  function onThumb(m) {
    const t = { img: m.img, content: m.content };
    thumbs.set(m.key, t);
    if (thumbs.size > 600) thumbs.delete(thumbs.keys().next().value);
    for (const el of waiting.get(m.key) || []) if (el._key === m.key) dress(el, t);
    waiting.delete(m.key);
  }

  /* ── arrastar para sites, pastas e outros programas ── */

  let dragging = false;
  const HINT = 'Solte num site, numa pasta ou em outro programa';
  /** `paths()` é lido só quando o arrasto começa de verdade. */
  function draggable(el, paths) {
    el.addEventListener('pointerdown', (e) => {
      if (e.button || e.pointerType === 'touch' || e.target.closest('button, a, input')) return;
      const x = e.clientX, y = e.clientY;
      const off = () => { removeEventListener('pointermove', move, true); removeEventListener('pointerup', off, true); removeEventListener('pointercancel', off, true); };
      const move = (m) => {
        if (Math.hypot(m.clientX - x, m.clientY - y) < 7) return;
        off();
        const list = paths();
        if (!list.length) return;
        dragging = true;
        // A janelinha cobre a página: sai da frente para o site poder receber.
        if (pop) Pop.hide({ instant: true, silent: true });
        body.classList.add('dl-dragging');
        send({ t: 'dlDrag', paths: list });
      };
      addEventListener('pointermove', move, true); addEventListener('pointerup', off, true); addEventListener('pointercancel', off, true);
    });
  }
  function dragEnd() {
    dragging = false;
    body.classList.remove('dl-dragging');
    springOff();
  }

  /* Segurar um arquivo sobre uma aba abre a aba: é assim que ele chega no site certo. */
  let spring = null;
  function springOff() { clearTimeout(spring?.timer); spring?.el.classList.remove('spring'); spring = null; }
  document.addEventListener('dragover', (e) => {
    if (!e.dataTransfer?.types.includes('Files')) return;
    const el = e.target.closest?.('#tabstrip [data-id], #vtab-list [data-id]');
    const id = el?.dataset.id;
    if (spring?.el === el) return;
    springOff();
    if (!el || !S.tabs[id] || curWs().active === id) return;
    el.classList.add('spring');
    spring = { el, timer: setTimeout(() => { springOff(); activate_(id, { sound: true }); }, 420) };
  }, true);
  document.addEventListener('drop', springOff, true);
  document.addEventListener('dragleave', (e) => { if (!e.relatedTarget) springOff(); }, true);

  /* ── ordens ── */

  const tor = (op, more) => send(Object.assign({ t: 'tor', op }, more));
  const split = (list) => [list.filter(isTor), list.filter((x) => !isTor(x))];
  const act = {
    pause(list) {
      const [a, b] = split(list.filter((x) => ['run', 'wait'].includes(phase(x)) || (isTor(x) && x.state === 'seeding')));
      if (a.length) tor('pause', { ids: a.map((x) => x.id) });
      b.forEach((x) => send({ t: 'bdlPause', id: x.id }));
    },
    resume(list) {
      const [a, b] = split(list);
      if (a.length) tor('resume', { ids: a.map((x) => x.id) });
      for (const x of b) {
        if (phase(x) === 'pause' || (x.state === 'interrupted' && x.canResume)) send({ t: 'bdlResume', id: x.id });
        else if (phase(x) === 'fail') act.retry(x);
      }
    },
    cancel(it) { if (isTor(it)) DlPage.askRemove([it]); else send({ t: 'bdlCancel', id: it.id }); },
    open(it) {
      if (!ready(it)) {
        if (missing(it)) { toast('Este arquivo foi movido ou apagado'); Sound.play('error'); }
        return;
      }
      send({ t: 'openPath', path: it.path });
    },
    reveal(it) { if (it.path) send({ t: 'revealPath', path: it.path }); },
    retry(it) {
      if (!isWeb(it.url)) { toast('Este arquivo só pode ser baixado de novo pelo site'); return; }
      add(it.url);
      items = items.filter((x) => x.id !== it.id);
      changed();
    },
    copyLink(it) {
      const url = isTor(it) ? it.magnet : it.url;
      if (!url) { if (isTor(it)) { wantMagnet = it.id; tor('detail', { id: it.id }); } return; }
      navigator.clipboard?.writeText(url).then(() => toast(isTor(it) ? 'Link magnet copiado' : 'Link copiado')).catch(() => {});
    },
    copyFiles(list) {
      const paths = list.filter(ready).map((x) => x.path);
      if (paths.length) send({ t: 'dlCopy', paths });
    },
    /** Só tira da lista; o arquivo fica onde está. */
    forget(list) {
      const [a, b] = split(list);
      if (a.length) { DlPage.askRemove(a); }
      if (!b.length) return;
      const ids = new Set(b.map((x) => x.id));
      b.filter((x) => isOpen(x) || (x.source === 'fast' && x.canResume)).forEach((x) => send({ t: 'bdlCancel', id: x.id }));
      items = items.filter((x) => !ids.has(x.id));
      ids.forEach((id) => { existsMap.delete(id); speedMap.delete(id); });
      Sound.play('tick');
      changed();
    },
    trash(list) {
      const [a, b] = split(list);
      if (a.length) DlPage.askRemove(a, true);
      const mine = b.filter(ready);
      if (mine.length) send({ t: 'dlTrash', paths: mine.map((x) => x.path), ids: mine.map((x) => x.id) });
    },
    clear() {
      const before = items.length;
      items = items.filter((x) => isOpen(x) || (x.source === 'fast' && x.canResume));
      if (items.length === before) { toast('Nada para limpar'); return; }
      changed(); toast('Lista limpa. Os arquivos continuam na pasta.'); Sound.play('close');
    },
  };
  let wantMagnet = null;

  /** Qualquer coisa que dê para baixar: magnet, .torrent ou link de arquivo. */
  function add(src) {
    src = String(src || '').trim().replace(/^"(.*)"$/, '$1');
    if (!src) return false;
    if (isMagnet(src) || (isTorrentRef(src) && !isWeb(src))) { tor('add', { src }); return true; }
    if (isWeb(src)) { send({ t: 'dlAdd', url: src, key: src }); toast('Conferindo o link…'); return true; }
    return false;
  }
  function addFile(file) {
    if (!/\.torrent$/i.test(file.name)) return;
    if (file.size > 32 << 20) { toast('Este arquivo é grande demais para ser um .torrent'); return; }
    const r = new FileReader();
    r.onload = () => tor('add', { src: file.name, data: String(r.result).split(',')[1] });
    r.readAsDataURL(file);
  }

  /* ── atualização da tela: junta o que muda no mesmo quadro ── */

  let queued = 0;
  function redraw(full) {
    const first = !queued;
    queued = Math.max(queued, full ? 2 : 1);
    if (!first) return;
    requestAnimationFrame(() => {
      const f = queued === 2; queued = 0;
      renderButton();
      if (pop) f ? drawPop() : pop.rows.forEach((r) => { const it = find(r.id); it && r.upd(it); });
      if (pop) popHead();
      ears.forEach((fn) => fn(f));
    });
  }
  function changed() { persist(); redraw(true); }
  const persist = () => save('downloads', 300);
  function serialize() {
    return items.slice(0, MAX).map((it) => ({
      id: it.id, name: it.name, path: it.path, url: it.url, mime: it.mime, received: Number(it.received) || 0, total: Number(it.total) || 0,
      state: it.state, reason: it.reason || '', canResume: !!it.canResume, ts: it.ts || Date.now(), source: it.source || 'browser',
    }));
  }
  function check(list = items.slice(0, 200), full = false) {
    const rows = [...tors.filter((x) => phase(x) === 'done').map((x) => ({ id: x.id, path: x.path, state: 'completed', received: x.received, total: x.total })),
      ...list.filter((x) => ['completed', 'in_progress', 'paused', 'queued'].includes(x.state)).map((x) => ({ id: x.id, path: x.path || '', state: x.state === 'queued' ? 'paused' : x.state, received: x.received, total: x.total }))];
    send({ t: full ? 'bdlSync' : 'bdlCheckFiles', items: rows });
  }

  // Um ponto por segundo do gráfico; para sozinho quando não há nada andando.
  setInterval(() => {
    const s = totalSpeed();
    if (!s && !hist.length) return;
    hist.push(s);
    if (hist.length > 60) hist.shift();
    if (!hist.some(Boolean)) hist.length = 0;
    if (document.visibilityState === 'visible') redraw(false);
  }, 1000);

  /* ── botão da barra ── */

  function renderButton() {
    const btn = $('#b-downloads');
    if (!btn) return;
    const open = all().filter(isOpen), run = open.filter((x) => phase(x) === 'run'), sp = fmtSpeed(totalSpeed());
    btn.classList.toggle('downloading', run.length > 0);
    btn.classList.toggle('paused', !run.length && open.length > 0);
    btn.classList.toggle('on', !!pop);
    btn.setAttribute('aria-label', run.length ? `Downloads · ${run.length} em andamento${sp ? ` (${sp})` : ''}` : open.length ? `Downloads · ${open.length} em espera` : 'Downloads (Ctrl+J)');
    const badge = $('#dl-count');
    badge.textContent = open.length > 99 ? '99+' : String(open.length);
    badge.classList.toggle('show', open.length > 0);
    $('#dl-dot').classList.toggle('show', unread && !open.length);
    const known = open.filter((x) => x.total > 0), tot = known.reduce((n, x) => n + x.total, 0);
    const frac = !open.length ? 0 : tot ? Math.max(0.05, known.reduce((n, x) => n + x.received, 0) / tot) : 0.28;
    const fg = $('#dl-ring-fg');
    fg.style.strokeDasharray = String(RING);
    fg.style.strokeDashoffset = String(RING * (1 - Math.min(1, frac)));
  }

  /* ── linha: a mesma na janelinha e na página ── */

  const txt = (el, s) => { if (el.textContent !== s) el.textContent = s; };
  /** Botões do momento de cada item. */
  function buttons(it) {
    const b = (icon, label, fn) => UI.iconButton(icon, { label, size: 'sm', onClick: (e) => { e.stopPropagation(); fn(); } });
    const p = phase(it);
    if (p === 'run' || p === 'wait') return [b(ICONS.pause, 'Pausar', () => act.pause([it])), b(ICONS.x, 'Cancelar', () => act.cancel(it))];
    if (p === 'pause') return [b(ICONS.play, 'Retomar', () => act.resume([it])), b(ICONS.x, 'Cancelar', () => act.cancel(it))];
    if (p === 'fail') return [(it.canResume || isTor(it) || isWeb(it.url)) && b(it.canResume || isTor(it) ? ICONS.play : ICONS.rotateCw, it.canResume || isTor(it) ? 'Continuar' : 'Baixar de novo', () => act.resume([it])), b(ICONS.x, 'Tirar da lista', () => act.forget([it]))].filter(Boolean);
    return [
      isTor(it) && it.state === 'seeding' && b(ICONS.pause, 'Parar de compartilhar', () => act.pause([it])),
      missing(it) ? isWeb(it.url) && b(ICONS.rotateCw, 'Baixar de novo', () => act.retry(it)) : b(ICONS.folder, 'Mostrar na pasta', () => act.reveal(it)),
      b(ICONS.x, 'Tirar da lista', () => act.forget([it])),
    ].filter(Boolean);
  }
  function row(it, { size = 96, cls = '' } = {}) {
    const th = thumb(it, size), name = h('div.dl-name'), sub = h('div.dl-sub'), fill = h('i'), bar = h('div.dl-bar', null, fill), side = h('div.dl-side'), acts = h('div.dl-acts');
    const el = h(`div.dl-row${cls}`, { dataset: { id: it.id } }, th, h('div.dl-info', null, name, sub, bar), side, acts);
    let mode = '';
    const upd = (x) => {
      const p = phase(x), gone = missing(x), k = `${x.state}|${gone}|${x.canResume}|${!!x._stale}|${!!x.doneAt}`;
      const at = x.doneAt || x.ts, host = cls && !isOpen(x) && hostLabel(x.url);
      txt(name, x.name); txt(sub, [status(x, true), host].filter(Boolean).join(' · '));
      // Na página o dia já está no título do grupo: aqui basta a hora.
      txt(side, p !== 'done' && p !== 'fail' ? '' : cls ? new Date(at).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' }) : when(at));
      const v = pct(x);
      fill.style.width = v == null ? '' : `${v}%`;
      if (k !== mode) {
        mode = k;
        el.dataset.p = p; el.dataset.s = x.state;
        el.classList.toggle('missing', gone);
        bar.className = `dl-bar${v == null && p === 'run' ? ' indet' : ''}`;
        bar.hidden = !isOpen(x);
        el.title = x.path || x.name;
        acts.replaceChildren(...buttons(x));
      }
      paint(th, x, size);
    };
    upd(it);
    return { id: it.id, el, upd };
  }

  /* ── janelinha ── */

  function popHead() {
    const open = all().filter(isOpen), sp = fmtSpeed(totalSpeed());
    txt(pop.sub, open.length ? `${open.length} em andamento${sp ? ` · ${sp}` : ''}` : all().length ? 'Arraste um arquivo daqui direto para o site' : 'O que você baixar aparece aqui');
  }
  function drawPop() {
    const list = all(), open = list.filter(isOpen);
    const rest = list.filter((x) => !isOpen(x)).sort((a, b) => (b.doneAt || b.ts) - (a.doneAt || a.ts));
    const rows = [...open, ...rest].slice(0, 30).map((it) => {
      const r = pop.rows.get(it.id) || (() => {
        const x = row(it);
        draggable(x.el, () => { const cur = find(it.id); return cur && ready(cur) ? [cur.path] : []; });
        x.el.addEventListener('click', (e) => {
          if (e.target.closest('button')) return;
          const cur = find(it.id);
          if (!cur) return;
          Pop.hide({ instant: true, silent: true });
          if (ready(cur)) act.open(cur); else openManager(cur.id);
        });
        x.el.addEventListener('contextmenu', (e) => { e.preventDefault(); const cur = find(it.id); cur && DlPage.itemMenu([cur], { x: e.clientX, y: e.clientY }); });
        return x;
      })();
      r.upd(it);
      return r;
    });
    pop.rows = new Map(rows.map((r) => [r.id, r]));
    pop.list.replaceChildren(...(rows.length ? rows.map((r) => r.el) : [h('div.dl-none', null, svg(ICONS.download), h('b', null, 'Nenhum download ainda'), h('span', null, 'Cole um link ou um magnet no botão abaixo.'))]));
    if (pop.el.isConnected) { placeAt(pop.el, $('#b-downloads'), 'right'); BlurSync.kick(140); }
  }
  function openPopover() {
    if (typeof Tip !== 'undefined') Tip.hide();
    if (pop && Pop.cur?.el === pop.el) { Pop.hide(); return; }
    unread = false;
    check(items.slice(0, 30), true);
    const leave = (fn) => () => { Pop.hide({ instant: true, silent: true, focusPage: false }); fn(); };
    const list = h('div.dl-pop-list'), sub = h('span.dl-pop-sub');
    const el = h('div.glass.dl-panel', { role: 'dialog', 'aria-label': 'Downloads' },
      h('div.dl-pop-head', null, h('div', null, h('h3', null, 'Downloads'), sub),
        h('div.dl-pop-acts', null,
          UI.iconButton(ICONS.folder, { label: 'Abrir a pasta', onClick: leave(() => send({ t: 'dlFolder' })) }),
          UI.iconButton(ICONS.settings, { label: 'Ajustes de downloads', onClick: leave(() => DlPage.settings()) }))),
      list,
      h('div.dl-pop-foot', null,
        UI.button('Adicionar link', { icon: ICONS.plus, onClick: leave(() => DlPage.addSheet()) }),
        UI.button('Ver tudo', { icon: ICONS.externalLink, onClick: leave(() => openManager()) })));
    pop = { el, list, sub, rows: new Map() };
    popHead(); drawPop(); renderButton();
    Pop.show(el, { mode: 'dim', anchor: $('#b-downloads'), align: 'right', onClose: () => { pop = null; renderButton(); } });
    Sound.play('open');
  }

  function openManager(select = null) {
    if (typeof select === 'string') DlPage.select(select);
    const open = curWs().tabs.find((id) => S.tabs[id]?.url === URL_PAGE);
    if (open) { activate_(open, { sound: true }); DlPage.render(); return; }
    const t = activeTab();
    if (t && !t.url) go(URL_PAGE, t); else newTab(URL_PAGE, { activate: true });
  }

  /* ── o que vem do Rust ── */

  function finished(it) {
    existsMap.set(it.id, true);
    if (!pop && !body.classList.contains('downloads-view')) unread = true;
    Sound.play('star');
    toast(`Pronto: ${it.name}`);
    send({ t: 'dlNotify', name: it.name, path: it.path, size: fmtSize(it.total) });
    if (/\.torrent$/i.test(it.name) && it.path && prefs().openTorrent && !BOOT.incognito) tor('add', { src: it.path });
  }
  function put(it) {
    const i = items.findIndex((x) => x.id === it.id);
    if (i >= 0) items[i] = it; else items.unshift(it);
    if (items.length > MAX) items.length = MAX;
    return i < 0;
  }

  function recv(m) {
    if (m.t === 'tor') { recvTor(m); return; }
    if (m.t !== 'bdl') { recvMisc(m); return; }
    const it = m.id != null ? items.find((x) => x.id === m.id) : null;
    switch (m.ev) {
      case 'start': {
        const { t, ev, tab, blank: empty, ...d } = m;
        if (empty) dropEmptyTab(tab);
        const fresh = put(blank(Object.assign({}, d, { state: d.state || 'in_progress', canResume: !!d.canResume })));
        speedMap.set(m.id, { bytes: Number(m.received) || 0, at: performance.now(), bps: 0 });
        if (fresh) { Sound.play('pop'); toast(`Baixando ${m.name}`); }
        changed();
        return;
      }
      case 'progress': {
        if (!it) return;
        const was = it.state;
        delete it._stale;
        if (Number(m.received) >= 0) { it.received = Number(m.received); track(it.id, it.received); }
        if (Number(m.total) > 0) it.total = Number(m.total);
        if (m.path) it.path = m.path;
        if (m.name) it.name = m.name;
        // Só o acelerador manda conexões: a partir daqui o download é dele.
        if (m.segs) { it.segs = m.segs; it.conns = m.conns; it.source = 'fast'; if (was === 'queued') it.state = 'in_progress'; }
        persist();
        redraw(was !== it.state);
        return;
      }
      case 'state': {
        if (!it) return;
        const was = it.state;
        delete it._stale;
        Object.assign(it, { state: m.state || it.state, reason: m.reason || '', canResume: !!m.canResume });
        if (m.source) it.source = m.source;
        if (m.received != null) it.received = Math.max(0, Number(m.received) || 0);
        if (Number(m.total) > 0) it.total = Number(m.total);
        if (m.path) it.path = m.path;
        if (m.name) it.name = m.name;
        if (it.state !== 'in_progress') { speedMap.delete(it.id); it.conns = 0; }
        if (it.state === 'completed') {
          it.segs = null;
          if (it.total <= 0) it.total = it.received;
          if (was !== 'completed') { it.doneAt = Date.now(); finished(it); }
        } else if (it.state === 'interrupted' && was !== 'interrupted') Sound.play('error');
        changed();
        return;
      }
      case 'done': { // baixador de vídeo do Solas
        const { t, ev, ...d } = m;
        put(blank(Object.assign({}, d, { state: 'completed', source: m.source || 'media' })));
        existsMap.set(m.id, true);
        if (!pop && !body.classList.contains('downloads-view')) unread = true;
        changed();
        return;
      }
      case 'live':
        for (const live of m.items || []) { const x = items.find((y) => y.id === live.id); if (x) { delete x._stale; Object.assign(x, live); } else items.unshift(blank(live)); }
        changed();
        return;
      case 'reconcile': {
        for (const [id, ok] of Object.entries(m.exists || {})) existsMap.set(id, !!ok);
        for (const u of m.updates || []) {
          const x = items.find((y) => y.id === u.id);
          if (!x || (x.source === 'fast' && !x._stale)) continue;
          delete x._stale;
          if (u.state) x.state = u.state;
          if (Number(u.received) > 0) x.received = Number(u.received);
          if (Number(u.total) > 0) x.total = Number(u.total);
          if (u.reason != null) x.reason = u.reason;
          if (u.canResume != null) x.canResume = !!u.canResume;
        }
        for (const x of items) {
          if (!x._stale) continue;
          delete x._stale;
          // O acelerador ainda vai contar o ponto exato em que parou.
          if (x.source !== 'fast') Object.assign(x, { state: 'interrupted', reason: 'Interrompido', canResume: false });
          else x.state = 'paused';
        }
        changed();
        return;
      }
      case 'exists':
        for (const [id, ok] of Object.entries(m.map || {})) existsMap.set(id, !!ok);
        redraw(true);
    }
  }

  function recvTor(m) {
    switch (m.ev) {
      case 'list': {
        const sig = (l) => l.map((x) => `${x.id}${x.state}${!!x.doneAt}`).join();
        const before = sig(tors), old = new Map(tors.map((x) => [x.id, x]));
        tors = m.items.map((x) => Object.assign(blank({ source: 'torrent' }), x, { kind: 'torrent', url: '', magnet: old.get(x.id)?.magnet, det: old.get(x.id)?.det }));
        Object.assign(net, { down: m.down, up: m.up, alt: m.alt, nodes: m.nodes, port: m.port });
        // Removido e adicionado de novo: vale o disco de agora.
        old.forEach((_, id) => { if (!tors.some((x) => x.id === id)) existsMap.delete(id); });
        redraw(before !== sig(tors));
        return;
      }
      case 'done': {
        const it = find(m.id) || blank(m);
        existsMap.set(m.id, true);
        finished(Object.assign({}, it, { name: m.name, path: m.path }));
        return;
      }
      case 'detail': {
        const it = tors.find((x) => x.id === m.id);
        if (!it) return;
        it.magnet = m.magnet;
        const at = performance.now(), was = it.det;
        // Velocidade de cada par: o motor dá o total, a diferença entre dois retratos dá o resto.
        const prev = new Map((was?.peers || []).map((p) => [p[0], p])), dt = was ? (at - was.at) / 1000 : 0;
        m.peers = m.peers.map((p) => { const q = prev.get(p[0]); return [...p, dt && q ? Math.max(0, p[3] - q[3]) / dt : 0, dt && q ? Math.max(0, p[4] - q[4]) / dt : 0]; });
        it.det = Object.assign(m, { at });
        if (wantMagnet === m.id) { wantMagnet = null; act.copyLink(it); }
        redraw(false);
        return;
      }
      case 'cfg': net.cfg = m.cfg; redraw(true); return;
      case 'error': toast(m.message, 5200); Sound.play('error'); return;
      default: DlPage.recvTor(m);
    }
  }

  function recvMisc(m) {
    switch (m.t) {
      case 'dlThumb': onThumb(m); return;
      case 'dlDragEnd': dragEnd(); return;
      case 'dlCopied': toast(m.ok ? 'Copiado. Cole com Ctrl+V onde quiser.' : 'Não deu para copiar o arquivo'); Sound.play(m.ok ? 'tick' : 'error'); return;
      case 'dlAdd':
        if (m.error) { toast(m.error, 4200); Sound.play('error'); }
        else if (m.tab) { newTab(m.tab, { activate: !!m.page }); if (m.page) toast(m.refused ? 'Este servidor só atende o navegador. Abri o link numa aba.' : 'Este link abre uma página. Abri para você baixar por lá.', 4200); }
        return;
      case 'dlTrashed': {
        if (m.error) { toast(m.error, 4200); Sound.play('error'); check(); return; }
        const ids = new Set(m.ids);
        items = items.filter((x) => !ids.has(x.id));
        toast(m.n === 1 ? 'Arquivo na Lixeira' : `${m.n} arquivos na Lixeira`); Sound.play('shut');
        changed();
        return;
      }
      case 'dlRenamed': {
        if (m.error) { toast(m.error, 4200); Sound.play('error'); return; }
        const it = items.find((x) => x.id === m.id);
        if (it) { it.name = m.name; it.path = m.path; changed(); }
        return;
      }
      case 'dlInfo':
        Object.assign(info, Object.fromEntries(['dir', 'free', 'handler', 'proxy'].filter((k) => m[k] !== undefined).map((k) => [k, m[k]])));
        if (m.error) toast('O Windows não deixou mudar o programa padrão');
        DlPage.recvMisc(m); redraw(false);
        return;
      default: DlPage.recvMisc(m);
    }
  }

  function init() {
    renderButton();
    check(items.slice(0, 200), true);
    if (!BOOT.incognito) tor('sync');
  }

  return {
    URL_PAGE, init, recv, serialize, openPopover, openManager, renderButton, add, isTorrentRef,
    renderPage: () => DlPage.render(),
    core: {
      all, find, tors: () => tors, net, info, hist, ears, prefs, setPref, phase, isOpen, isTor, ready, missing, speedOf, totalSpeed, etaOf, pct, category, iconFor, hostLabel, isWeb,
      fmtSize, fmtSpeed, fmtTime, fmtPct, status, when, thumb, paint, row, txt, draggable, dragging: () => dragging, HINT, act, tor, add, addFile, check, extOf, isMagnet,
    },
  };
})();

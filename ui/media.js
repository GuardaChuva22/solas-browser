'use strict';
/* ═══════════════════════════ Solas — vídeos de links copiados ═══════════════════════════
 * Cada link de vídeo copiado no Windows vira um card aqui:
 *   loading → offer (qualidade / MP3) → progress → done
 *   setup/installing (primeira vez: yt-dlp e FFmpeg) · error (com o que fazer)
 * O Rust manda {t:'job', id, state, …} (mesclado no card) e {t:'drop', id}.
 */

const settings = { sounds: true, volume: 0.55 };

const MI = {
  play: ICONS.play,
  down: ICONS.download,
  music: ICONS.music,
  check: ICONS.check,
  warn: ICONS.triangleAlert,
  x: ICONS.x,
  tools: ICONS.wrench,
};

const panel = $('#panel');
const jobs = new Map(); // id → { d, el, timer, left, until }

/* ── formatação ── */
const fmtBytes = (b) => !b ? '' : b < 1048576 ? `${Math.max(1, Math.round(b / 1024))} KB` : `${(b / 1048576).toFixed(b < 104857600 ? 1 : 0).replace('.', ',')} MB`;
const fmtTime = (s) => {
  if (!(s >= 0)) return '';
  s = Math.round(s);
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), x = String(s % 60).padStart(2, '0');
  return h ? `${h}:${String(m).padStart(2, '0')}:${x}` : `${m}:${x}`;
};
const base = (p) => String(p || '').split(/[\\/]/).pop();
const hLabel = (h) => h >= 2160 ? '4K' : h >= 1440 ? '1440p' : `${h}p`;

const NEED = { 'yt-dlp': ['yt-dlp', 18], ffmpeg: ['FFmpeg', 140], deno: ['Deno', 45] };

function siteColor(name, state) {
  if (state === 'error') return '#EF4444';
  const n = String(name || '').toLowerCase();
  if (n.includes('youtube')) return '#FF0033';
  if (n.includes('instagram')) return '#E1306C';
  if (n.includes('tiktok')) return '#FE2C55';
  if (n.includes('twitch')) return '#9146FF';
  if (n.includes('reddit')) return '#FF4500';
  if (n.includes('facebook')) return '#1877F2';
  if (n.includes('pinterest')) return '#E60023';
  if (n.includes('vimeo')) return '#1AB7EA';
  if (n === 'x' || n.includes('twitter')) return '#A1A1AA';
  return '';
}

function errText(d) {
  const n = d.name || 'site';
  switch (d.code) {
    case 'novideo': return ['Não achei vídeo nesse post', 'Pode ser só imagem ou texto.'];
    case 'unsupported': return ['Esse link não tem um vídeo que dê para baixar', ''];
    case 'gone': return ['Post apagado, privado ou link quebrado', ''];
    case 'login': return [`O ${n} pediu login para liberar esse vídeo`, `Entre na sua conta do ${n} pelo Solas e tente de novo — o Solas usa a sua própria sessão, sem senha nenhuma.`];
    case 'net': return [`Sem conexão com o ${n}`, 'Confira a internet e tente de novo.'];
    case 'changed': return [`O ${n} mudou algo por dentro`, 'O yt-dlp já foi atualizado e tentou de novo. Se continuar, a correção costuma sair em poucos dias.'];
    case 'blocked': return [`O ${n} recusou o download`, 'Às vezes é temporário: tente de novo daqui a pouco.'];
    case 'ffmpeg': return ['Faltou o FFmpeg para juntar áudio e vídeo', ''];
    case 'setup': return ['Não deu para instalar as ferramentas', ''];
    default: return ['Não deu para baixar esse vídeo', ''];
  }
}

/* ── ciclo de vida ── */
function upsert(m) {
  let j = jobs.get(m.id);
  const prev = j ? j.d.state : null;
  if (!j) {
    j = { d: {}, el: h('div.job'), timer: null, left: 0, until: 0 };
    jobs.set(m.id, j);
    panel.append(j.el);
    // no máximo quatro cards: o mais antigo que já terminou sai primeiro
    if (jobs.size > 4) {
      const old = [...jobs.entries()].find(([, x]) => x.d.state !== 'progress' && x.d.state !== 'installing');
      if (old) close(old[0]);
    }
  }
  if (m.state === 'progress' && 'done' in m && !('stage' in m)) j.d.stage = null;
  Object.assign(j.d, m);
  if (prev === m.state && (m.state === 'progress' || m.state === 'installing') && j.el.firstChild) tick(j);
  else render(j, prev);
  fit();
}

function render(j, prev) {
  const d = j.d, info = d.info || {};
  const st = d.state;
  const col = siteColor(d.name, st);
  if (col) j.el.style.setProperty('--nt-c', col);
  else j.el.style.removeProperty('--nt-c');
  const thumb = h('div.j-thumb' + (st === 'loading' ? '.wait' : ''));
  if (info.thumb) {
    const img = h('img', { alt: '', referrerpolicy: 'no-referrer', src: info.thumb });
    img.onload = () => img.classList.add('ok');
    img.onerror = () => img.remove();
    thumb.append(svg(info.audio ? MI.music : MI.play), img);
  } else thumb.append(svg(st === 'setup' || st === 'installing' ? MI.tools : MI.play));
  if (info.duration > 0) thumb.append(h('span.j-badge', null, fmtTime(info.duration)));
  if (info.count > 1) thumb.append(h('span.j-badge.l', null, `${info.count} itens`));

  const title = info.title || (st === 'loading' ? 'Procurando o vídeo…' : st === 'setup' || st === 'installing' ? 'Baixar vídeos com o Solas' : prettyUrl(d.url));
  const sub = info.uploader || (st === 'loading' ? prettyUrl(d.url) : '');
  const top = h('div.j-top', null, thumb,
    h('div.j-body', null,
      h('div.j-site', null, svg(MI.down), d.name || 'Vídeo'),
      h('div.j-title', { title: info.title || null }, title),
      sub ? h('div.j-sub', null, sub) : null),
    UI.iconButton(MI.x, { label: 'Fechar', onClick: () => close(d.id, true) }));

  const kids = [top];
  let ms = 0;
  if (st === 'loading') {
    kids.push(h('div.j-bar.busy', null, h('i')));
  } else if (st === 'setup') {
    const need = (d.need || []).map((n) => NEED[n] || [n, 0]);
    const mb = need.reduce((a, [, x]) => a + x, 0);
    kids.push(h('div.j-note', null, 'Primeira vez: o Solas baixa ', h('b', null, need.map(([n]) => n).join(', ').replace(/, ([^,]*)$/, ' e $1')),
      ` (~${mb} MB) direto do GitHub oficial, conferindo o checksum de cada arquivo. Fica guardado para os próximos vídeos.`));
    kids.push(h('div.j-act', null, h('span.sp'),
      UI.button('Agora não', { size: 'sm', onClick: () => { send({ t: 'skip', id: d.id }); } }),
      UI.button('Instalar e baixar', { variant: 'primary', size: 'sm', icon: MI.down, onClick: () => send({ t: 'setup', id: d.id }) })));
  } else if (st === 'installing') {
    kids.push(h('div.j-bar', { style: `--p:${d.p || 0}` }, h('i')), h('div.j-stat', null, h('span.pc'), h('span.sp')));
  } else if (st === 'offer') {
    const opts = qualities(info);
    let sel = pickDefault(opts, d.q);
    const go = () => {
      const audio = sel === 'mp3';
      send({ t: 'get', id: d.id, mode: audio ? 'audio' : 'video', q: audio ? 0 : Number(sel) });
    };
    kids.push(h('div.j-act', null,
      opts.length > 1 ? UI.seg(opts, sel, (v) => { sel = v; }, { size: 'sm' }) : null,
      h('span.sp'),
      UI.button('Baixar', { variant: 'primary', size: 'sm', icon: MI.down, onClick: go })));
    ms = 30000;
  } else if (st === 'progress') {
    kids.push(h('div.j-bar', { style: `--p:${d.p || 0}` }, h('i')),
      h('div.j-stat', null, h('span.pc'), h('span.sp'),
        UI.button('Cancelar', { size: 'sm', onClick: () => send({ t: 'cancel', id: d.id }) })));
  } else if (st === 'done') {
    const files = d.files || [];
    const first = files[0];
    const what = d.mode === 'audio' ? 'Áudio salvo' : files.length > 1 ? `${files.length} vídeos salvos` : 'Vídeo salvo';
    kids.push(h('div.j-ok', null, svg(MI.check), h('span', { title: first || null }, `${what} em Downloads${first && files.length === 1 ? ' · ' + base(first) : ''}`)));
    kids.push(h('div.j-act', null, h('span.sp'),
      UI.button('Mostrar na pasta', { size: 'sm', onClick: () => { first ? send({ t: 'reveal', path: first }) : send({ t: 'open', path: d.dir }); close(d.id); } }),
      first ? UI.button('Abrir', { variant: 'primary', size: 'sm', onClick: () => { send({ t: 'open', path: first }); close(d.id); } }) : null));
    ms = 12000;
  } else if (st === 'error') {
    const [t1, t2] = errText(d);
    kids.push(h('div.j-ok.j-err', null, svg(MI.warn), h('span', { title: t1 }, t1)));
    if (t2) kids.push(h('div.j-note', null, t2));
    if (d.msg && !['login', 'novideo'].includes(d.code)) kids.push(h('div.j-raw', { title: d.msg }, d.msg));
    kids.push(h('div.j-act', null, h('span.sp'),
      d.code === 'login' ? UI.button(`Abrir no Solas`, { size: 'sm', onClick: () => send({ t: 'login', id: d.id }) }) : null,
      ['novideo', 'unsupported', 'gone'].includes(d.code) ? null
        : UI.button('Tentar de novo', { variant: 'primary', size: 'sm', onClick: () => send({ t: 'retry', id: d.id, stage: d.stage }) })));
    ms = d.code === 'login' ? 0 : 16000;
  }
  if (ms) kids.push(h('div.j-time', { style: `animation-duration:${ms}ms` }));
  j.el.replaceChildren(...kids);
  tick(j);
  arm(j, ms);
  if (st !== prev) {
    if (st === 'offer' || st === 'setup' || (st === 'loading' && !prev)) sound('pop');
    else if (st === 'done') sound('star');
    else if (st === 'error') sound('error');
  }
}

/* progresso sem refazer o card */
function tick(j) {
  const d = j.d;
  const bar = $('.j-bar', j.el), pc = $('.j-stat .pc', j.el), sp = $('.j-stat .sp', j.el);
  if (!bar || bar.classList.contains('busy')) return;
  bar.style.setProperty('--p', clamp(d.p || 0, 0, 1));
  if (!pc) return;
  pc.textContent = `${Math.floor(clamp(d.p || 0, 0, 1) * 100)}%`;
  if (d.state === 'installing') { sp.textContent = d.text || ''; return; }
  if (d.stage) { sp.textContent = d.stage; return; }
  const parts = [];
  if (d.n > 1) parts.push(`${d.item}/${d.n}`);
  if (d.total > 0) parts.push(`${fmtBytes(d.done)} de ${fmtBytes(d.total)}`);
  if (d.speed > 0) parts.push(`${fmtBytes(d.speed)}/s`);
  if (d.eta >= 0 && d.speed > 0) parts.push(fmtTime(d.eta));
  sp.textContent = parts.join(' · ') || 'Baixando…';
}

function qualities(info) {
  if (info.audio) return [['mp3', 'MP3']];
  const hs = info.heights || [];
  const out = [];
  if (!hs.length) out.push(['0', 'Vídeo']);
  else {
    const max = hs[0];
    out.push(['0', hLabel(max)]);
    for (const q of [1080, 720, 480]) if (q < max && out.length < 4 && hs.some((x) => x <= q)) out.push([String(q), `${q}p`]);
  }
  out.push(['mp3', 'MP3']);
  return out;
}

function pickDefault(opts, q) {
  if (opts.length === 1) return opts[0][0];
  const hit = opts.find(([v]) => v === String(q));
  return hit ? hit[0] : opts[0][0];
}

function prettyUrl(u) {
  try { const x = new URL(u); return (x.hostname.replace(/^www\./, '') + x.pathname).slice(0, 60); } catch { return u || ''; }
}

/* ── sumir sozinho (pausa enquanto o mouse está no painel) ── */
let hover = false;
function arm(j, ms) {
  clearTimeout(j.timer);
  j.left = ms;
  if (!ms) return;
  j.until = performance.now() + ms;
  if (!hover) j.timer = setTimeout(() => close(j.d.id), ms);
}
panel.addEventListener('mouseenter', () => {
  hover = true;
  for (const j of jobs.values()) if (j.left) { clearTimeout(j.timer); j.left = Math.max(0, j.until - performance.now()); }
});
panel.addEventListener('mouseleave', () => {
  hover = false;
  for (const j of jobs.values()) if (j.left) { const t = Math.max(j.left, 2200); j.until = performance.now() + t; j.timer = setTimeout(() => close(j.d.id), t); }
});

function close(id, user = false) {
  const j = jobs.get(id);
  if (!j) return;
  jobs.delete(id);
  clearTimeout(j.timer);
  if (user) Sound.play('close');
  send({ t: 'close', id });
  j.el.classList.add('out');
  setTimeout(() => { j.el.remove(); fit(); }, 200);
}

function drop(id) {
  const j = jobs.get(id);
  if (!j) return;
  jobs.delete(id);
  clearTimeout(j.timer);
  j.el.remove();
  fit();
}

function sound(n) { Sound.init(); setTimeout(() => Sound.play(n), 30); }

/* a janela tem o tamanho do painel (0 = esconder) */
let lastSize = '';
function fit() {
  requestAnimationFrame(() => {
    const w = jobs.size ? panel.offsetWidth : 0, hh = jobs.size ? panel.offsetHeight : 0;
    const k = `${w}x${hh}`;
    if (k === lastSize) return;
    lastSize = k;
    send({ t: 'size', w, h: hh });
  });
}
new ResizeObserver(() => fit()).observe(panel);

function applyCfg(c) {
  if (!c) return;
  Object.assign(settings, { sounds: c.sounds !== false, volume: c.volume ?? 0.55 });
  const dark = c.dark !== false;
  document.documentElement.className = dark ? 'dark' : 'light';
  body.className = dark ? 'dark' : 'light';
}

window.sub = {
  recv(m) {
    applyCfg(m.cfg);
    if (m.t === 'job') upsert(m);
    else if (m.t === 'drop') drop(m.id);
    else if (m.t === 'poke') {
      const j = jobs.get(m.id);
      if (j) { j.el.classList.remove('poke'); j.el.offsetWidth; j.el.classList.add('poke'); }
    }
  },
  reset() {},
};
send({ t: 'hello' });

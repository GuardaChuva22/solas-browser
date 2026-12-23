'use strict';
/* ═══════════════════════════ Solas — Fichas de contato no chat (```solas-date) ═══════════════════════════
 * A fonte de verdade é o frontmatter YAML do .md da pessoa; o bloco só aponta para ele:
 *   { "src": "C:/…/ana.md" }               → ficha individual ou de grupo
 *   { …campos do frontmatter… }                  → ficha avulsa, sem arquivo
 *   [ …fichas ou caminhos… ]                     → grade
 *   { "title": "…", "sort": "recent|status|none", "items": [ … ] } → grade com título
 *
 * Os campos do arquivo vencem os do bloco. Campo ausente ou inválido some do card, nunca quebra.
 * Nenhum botão daqui envia mensagem.
 */

const AiDate = (() => {
  const MAX_ITEMS = 60;
  const MAX_BYTES = 1024 * 1024;
  const STATUS = {
    encontro: ['Encontro', 'date', 0],
    quente: ['Quente', 'hot', 1],
    morno: ['Morno', 'warm', 2],
    inicial: ['Inicial', 'new', 3],
    pausado: ['Pausado', 'off', 4],
    morto: ['Morto', 'off', 5],
  };
  const ORIGIN = {
    tinder: 'Tinder', instagram: 'Instagram', whatsapp: 'WhatsApp', irl: 'Pessoalmente', other: 'Outra origem',
  };
  const ORIGIN_ALIAS = { insta: 'instagram', ig: 'instagram', whats: 'whatsapp', wpp: 'whatsapp', zap: 'whatsapp', pessoalmente: 'irl', outro: 'other', outra: 'other' };

  /* ───────────────────────────── YAML (o subconjunto usado nas fichas) ───────────────────────────── */

  // Tolerante de propósito: `bio: gosto de: café` é erro no YAML estrito e aqui vira texto.
  function scalar(raw) {
    const s = raw.trim();
    if (!s || s === '~' || /^null$/i.test(s)) return null;
    if (s[0] === '"' && s.length > 1 && s.endsWith('"')) {
      const inner = s.slice(1, -1);
      try { return JSON.parse(`"${inner.replace(/\n/g, '\\n').replace(/\t/g, '\\t')}"`); }
      catch { return inner.replace(/\\"/g, '"'); } // ex.: "C:\Users\…"
    }
    if (s[0] === "'" && s.length > 1 && s.endsWith("'")) return s.slice(1, -1).replace(/''/g, "'");
    if (/^true$/i.test(s)) return true;
    if (/^false$/i.test(s)) return false;
    // zero à esquerda, + e números longos são telefone ou id: continuam texto
    if (/^-?(0|[1-9]\d{0,14})(\.\d+)?$/.test(s)) return Number(s);
    return s;
  }

  // Posição onde começa um comentário (` #` fora de aspas), ou o fim da linha.
  function stripComment(line) {
    let q = '';
    for (let i = 0; i < line.length; i++) {
      const c = line[i];
      if (q) {
        if (c === '\\' && q === '"') i++;
        else if (c === q) q = '';
      } else if ((c === '"' || c === "'") && /(^|[\s:[{,-])$/.test(line.slice(0, i))) q = c;
      else if (c === '#' && (i === 0 || /\s/.test(line[i - 1]))) return line.slice(0, i);
    }
    return line;
  }

  function flow(src) {
    let i = 0;
    const ws = () => { while (i < src.length && /\s/.test(src[i])) i++; };
    const word = (stop) => {
      ws();
      const start = i;
      if (src[i] === '"' || src[i] === "'") {
        const q = src[i++];
        while (i < src.length && src[i] !== q) i += src[i] === '\\' && q === '"' ? 2 : 1;
        i++;
        const out = src.slice(start, i);
        ws();
        return out;
      }
      while (i < src.length && !stop.test(src.slice(i, i + 2))) i++;
      return src.slice(start, i);
    };
    const value = (depth) => {
      ws();
      if (depth < 12 && src[i] === '[') {
        const out = [];
        i++;
        for (ws(); i < src.length && src[i] !== ']'; ws()) {
          const at = i;
          out.push(value(depth + 1));
          ws();
          if (src[i] === ',') i++;
          else if (i === at) i++; // caractere solto: garante avanço
        }
        i++;
        return out;
      }
      if (depth < 12 && src[i] === '{') {
        const out = Object.create(null);
        i++;
        for (ws(); i < src.length && src[i] !== '}'; ws()) {
          const at = i;
          const k = String(scalar(word(/^(:|,|\})/)) ?? '');
          ws();
          let v = null;
          if (src[i] === ':') { i++; v = value(depth + 1); ws(); }
          if (k) out[k] = v;
          if (src[i] === ',') i++;
          else if (i === at) i++;
        }
        i++;
        return out;
      }
      return scalar(word(/^[,\]}]/));
    };
    return value(0);
  }

  const flowOpen = (s) => {
    let q = '', depth = 0;
    for (let i = 0; i < s.length; i++) {
      const c = s[i];
      if (q) { if (c === '\\' && q === '"') i++; else if (c === q) q = ''; }
      else if (c === '"' || (c === "'" && /[\s[{,:]$/.test(s.slice(0, i)))) q = c;
      else if (c === '[' || c === '{') depth++;
      else if (c === ']' || c === '}') depth--;
    }
    return depth > 0;
  };
  const quoteOpen = (s) => {
    const q = s[0];
    if (q !== '"' && q !== "'") return false;
    for (let i = 1; i < s.length; i++) {
      if (s[i] === '\\' && q === '"') i++;
      else if (s[i] === q) { if (q === "'" && s[i + 1] === "'") i++; else return false; }
    }
    return true;
  };

  function parseYaml(text) {
    const lines = String(text || '').replace(/\r\n?/g, '\n').replace(/\t/g, '  ').split('\n');
    const KEY = /^("[^"]*"|'[^']*'|[^\s:#[\]{},"'-][^:#]*?|-[^\s:][^:#]*?)\s*:(?:\s+(.*)|)$/;
    const indentOf = (l) => l.length - l.trimStart().length;
    let n = 0;
    const skip = () => { while (n < lines.length && !stripComment(lines[n]).trim()) n++; };

    // Valor que começa na mesma linha da chave (ou do "-") e pode seguir nas próximas.
    const inlineValue = (first, indent) => {
      let s = first.trim();
      const bl = s.match(/^([|>])([+-]?)\d*\s*(#.*)?$/);
      if (bl) {
        const out = [];
        let base = -1;
        while (n < lines.length) {
          const l = lines[n];
          if (l.trim()) {
            const ind = indentOf(l);
            if (ind <= indent) break;
            if (base < 0) base = ind;
          }
          out.push(l.slice(Math.max(0, base)).trimEnd());
          n++;
        }
        const joined = bl[1] === '|' ? out.join('\n') : out.join('\n').replace(/([^\n])\n(?=[^\n])/g, '$1 ');
        return joined.replace(/\s+$/, '');
      }
      if (quoteOpen(s)) {
        while (n < lines.length && quoteOpen(s)) s += ' ' + lines[n++].trim();
        return scalar(stripComment(s));
      }
      s = stripComment(s).trim();
      if (s[0] === '[' || s[0] === '{') {
        while (n < lines.length && flowOpen(s)) s += ' ' + stripComment(lines[n++]).trim();
        return flow(s);
      }
      // texto simples continuado em linhas mais recuadas
      while (s && n < lines.length && lines[n].trim() && indentOf(lines[n]) > indent && !/^\s*#/.test(lines[n])) {
        s += ' ' + stripComment(lines[n++]).trim();
      }
      return scalar(s);
    };

    const block = (min, depth) => {
      skip();
      if (n >= lines.length || depth > 12) return null;
      const ind = indentOf(lines[n]);
      if (ind < min) return null;
      if (/^\s*-(\s|$)/.test(lines[n])) {
        const arr = [];
        for (skip(); n < lines.length && indentOf(lines[n]) === ind && /^\s*-(\s|$)/.test(lines[n]); skip()) {
          const rest = lines[n].slice(ind + 1);
          const body = stripComment(rest).trim();
          if (!body) { n++; arr.push(block(ind + 1, depth + 1)); continue; }
          if (KEY.test(body) && !/^["'[{]/.test(body)) {
            // "- chave: valor": o item é um mapa que começa na coluna depois do traço
            lines[n] = ' '.repeat(ind + 1) + rest;
            arr.push(block(ind + 1, depth + 1));
          } else { n++; arr.push(inlineValue(rest, ind)); }
        }
        return arr;
      }
      const map = Object.create(null);
      for (skip(); n < lines.length && indentOf(lines[n]) === ind; skip()) {
        const m = lines[n].trim().match(KEY);
        if (!m) { n++; continue; }
        n++;
        const key = String(scalar(m[1]) ?? '');
        const rest = m[2] || '';
        if (stripComment(rest).trim()) map[key] = inlineValue(rest, ind);
        else {
          skip();
          const sameList = n < lines.length && indentOf(lines[n]) === ind && /^\s*-(\s|$)/.test(lines[n]);
          map[key] = block(sameList ? ind : ind + 1, depth + 1);
        }
        // sobra mais recuada que ninguém consumiu
        for (skip(); n < lines.length && indentOf(lines[n]) > ind; skip()) n++;
      }
      return map;
    };
    return block(0, 0);
  }

  function parseFile(text) {
    const src = String(text || '').replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n');
    const m = src.match(/^\s*---[ \t]*\n([\s\S]*?)\n---[ \t]*(?:\n|$)/);
    if (m) {
      const data = parseYaml(m[1]);
      return { data: data && !Array.isArray(data) ? data : {}, body: src.slice(m[0].length).trim() };
    }
    // Ficha antiga (título + "- **Campo:** valor"): aproveita o básico até ser migrada.
    const data = {};
    const h1 = src.match(/^#\s+(.+)$/m);
    if (h1) {
      const na = h1[1].match(/^(.*?),\s*(\d{2})\s*$/);
      data.name = na ? na[1] : h1[1];
      if (na) data.age = Number(na[2]);
      if (/^grupo\b/i.test(h1[1])) data.type = 'group';
    }
    const map = { origem: 'origin', status: 'status', 'cidade / região': 'city', cidade: 'city' };
    for (const b of src.matchAll(/^- \*\*([^*:]+):\*\*[ \t]*(.+)$/gm)) {
      const k = map[b[1].trim().toLowerCase()];
      if (k && !/^[—-]?\s*$/.test(b[2])) data[k] = b[2].trim();
    }
    return { data, body: src.replace(/^#\s+.+\n?/m, '').trim() };
  }

  /* ───────────────────────────── bloco → fichas ───────────────────────────── */

  // Aceita JSON, JSON com barras do Windows sem escapar e YAML. null = mostra o código.
  function parseBlock(code) {
    const src = String(code || '').trim();
    if (!src) return null;
    let v = null;
    if (/^[[{]/.test(src)) {
      const fixed = src.replace(/"((?:[A-Za-z]:|\\)\\[^"\n]*)"/g, (full, p) => (/[^\\]\\[^\\]/.test(p) ? `"${p.replace(/\\+/g, '\\\\')}"` : full));
      try { v = JSON.parse(fixed); } catch { return null; }
    } else {
      v = parseYaml(src.replace(/^---\n|\n---$/g, ''));
    }
    const okItem = (x) => (typeof x === 'string' && x.trim()) || (x && typeof x === 'object' && !Array.isArray(x) && (x.src || x.name));
    if (Array.isArray(v)) v = { items: v };
    if (!v || typeof v !== 'object') return null;
    if (Array.isArray(v.items)) {
      const items = v.items.filter(okItem).slice(0, MAX_ITEMS).map((x) => (typeof x === 'string' ? { src: x } : x));
      return items.length ? { title: text(v.title), sort: text(v.sort), items } : null;
    }
    return okItem(v) ? { items: [v], single: true } : null;
  }

  /* ───────────────────────────── normalização ───────────────────────────── */

  const text = (v, max = 400) => {
    if (v == null || typeof v === 'object' || typeof v === 'boolean') return '';
    const s = String(v).replace(/\s+/g, ' ').trim();
    return s.length > max ? s.slice(0, max - 1).trimEnd() + '…' : s;
  };
  const word = (v) => text(v).toLowerCase().match(/[a-zà-ú]+/)?.[0] || '';
  const list = (v) => (Array.isArray(v) ? v : typeof v === 'string' ? v.split(',') : []);
  const age = (v) => { const n = Number(text(v)); return Number.isInteger(n) && n > 0 && n < 120 ? n : null; };
  const originOf = (v) => { const w = word(v); const k = ORIGIN_ALIAS[w] || w; return ORIGIN[k] ? k : ''; };
  const photoOf = (v) => (typeof v === 'string' ? { url: '', local: '', any: v.trim() } : { url: text(v?.url, 4000), local: text(v?.local, 1000), any: '' });

  function time(v) {
    const s = text(v);
    if (!s) return 0;
    // só a data: meia-noite daqui, não em UTC (senão vira o dia anterior)
    const d = new Date(/^\d{4}-\d{2}-\d{2}$/.test(s) ? `${s}T00:00:00` : s.replace(/^(\d{4}-\d{2}-\d{2}) /, '$1T'));
    return Number.isNaN(d.getTime()) ? 0 : d.getTime();
  }

  function handlesOf(v) {
    const out = [];
    if (!v || typeof v !== 'object' || Array.isArray(v)) return out;
    for (const [k0, raw] of Object.entries(v).slice(0, 8)) {
      const val = text(raw, 120);
      if (!val) continue;
      const k = ORIGIN_ALIAS[k0.toLowerCase()] || k0.toLowerCase();
      if (k === 'instagram') {
        const user = val.replace(/^https?:\/\/(www\.)?instagram\.com\//i, '').replace(/[/?#].*$/, '').replace(/^@/, '');
        const ok = /^[\w.]{1,30}$/.test(user);
        out.push({ kind: k, label: ok ? '@' + user : val, copy: ok ? '@' + user : val, url: ok ? `https://www.instagram.com/${user}/` : '' });
      } else out.push({ kind: k, label: val, copy: val, url: '' });
    }
    return out;
  }

  function personOf(p) {
    if (typeof p === 'string') p = { name: p };
    if (!p || typeof p !== 'object') return null;
    const name = text(p.name, 80);
    if (!name) return null;
    return {
      name, age: age(p.age), role: text(p.role, 60), bio: text(p.bio), photo: photoOf(p.photo),
      handles: handlesOf(p.handles), active: typeof p.active === 'boolean' ? p.active : null,
    };
  }

  function normalize(d) {
    const participants = list(d.participants).map(personOf).filter(Boolean).slice(0, 12);
    const group = word(d.type) === 'group' || word(d.type) === 'grupo' || (!d.type && participants.length > 1);
    const st = word(d.status);
    const dial = Number(text(d.dial));
    const sender = { me: 'me', eu: 'me', them: 'them', partner: 'partner' }[word(d.last_sender)] || '';
    const closed = st === 'morto' || st === 'pausado';
    let turn = '';
    if (!closed) {
      if (d.waiting_reply === true) turn = 'mine';
      else if (sender === 'them') turn = d.waiting_reply === false ? '' : 'mine';
      else if (sender) turn = 'theirs';
    }
    return {
      group, participants,
      name: text(d.name, 80) || participants.map((p) => p.name.split(' ')[0]).join(', ') || 'Sem nome',
      age: group ? null : age(d.age),
      origin: originOf(d.origin),
      status: STATUS[st] || (text(d.status) ? [text(d.status, 24), 'off', 6] : null),
      stage: text(d.stage, 32),
      dial: Number.isFinite(dial) && dial >= 1 ? Math.min(10, Math.round(dial)) : 0,
      city: text(d.city, 60),
      km: text(d.distance_km) && Number.isFinite(Number(d.distance_km)) ? Math.round(Number(d.distance_km)) : null,
      photo: photoOf(d.photo),
      bio: text(d.bio, 600),
      tags: list(d.tags).map((t) => text(t, 40)).filter(Boolean).slice(0, 24),
      handles: handlesOf(d.handles),
      at: time(d.last_activity),
      sender, turn,
      // Quem falou por último num grupo; opcional.
      senderName: text(d.last_sender_name, 40),
      message: text(d.last_message, 300),
      next: text(d.next_step, 240),
      interest: text(d.interest_summary, 240),
    };
  }

  /* ───────────────────────────── arquivos e fotos ───────────────────────────── */

  let hooks = {};
  const live = new Set(); // cards com src montados na tela

  const dirOf = (p) => p.replace(/[\\/][^\\/]*$/, '');
  const isAbs = (p) => /^([A-Za-z]:[\\/]|\\\\)/.test(p);
  const isMd = (p) => /\.(md|markdown)$/i.test(p);
  const samePath = (a, b) => a.replace(/\//g, '\\').toLowerCase() === b.replace(/\//g, '\\').toLowerCase();

  async function readFile(path) {
    if (!isMd(path)) throw new Error('A ficha precisa ser um arquivo .md');
    const r = await fetch(hooks.mediaUrl(path), { cache: 'no-store' }).catch(() => null);
    if (!r?.ok) throw new Error('Ficha não encontrada');
    if (Number(r.headers.get('X-File-Size')) > MAX_BYTES) throw new Error('Ficha grande demais');
    return parseFile(await r.text());
  }

  // Links de foto de rede social expiram: o Rust guarda uma cópia na primeira vez e responde com o caminho.
  const photoWait = new Map(); // url → { promise, done }
  function cachedPhoto(url) {
    const cur = photoWait.get(url);
    if (cur) return cur.promise;
    const entry = {};
    entry.promise = new Promise((res) => { entry.done = res; });
    photoWait.set(url, entry);
    setTimeout(() => entry.done(''), 25000);
    entry.promise.then((p) => { if (!p) photoWait.delete(url); });
    hooks.aiSend('datePhoto', { url });
    return entry.promise;
  }
  function onPhoto(d) { photoWait.get(d?.url)?.done(d.path || ''); }

  // Candidatas na ordem: arquivo do PC, depois a URL (pela cópia guardada).
  function photoSources(photo, base) {
    const out = [];
    for (const v of [photo.local, photo.any, photo.url]) {
      if (!v) continue;
      if (/^https:\/\//i.test(v)) out.push({ url: v });
      else if (/^data:image\/(png|jpe?g|webp|gif|avif);/i.test(v)) out.push({ data: v });
      else if (!/^[a-z]{2,}:/i.test(v)) {
        const path = isAbs(v) ? v : base ? `${base}\\${v.replace(/^\.[\\/]/, '')}` : '';
        if (path) out.push({ path });
      }
    }
    return out;
  }

  const initials = (name) => {
    const w = name.replace(/[^\p{L}\p{N}\s]/gu, ' ').split(/\s+/).filter(Boolean);
    return ((w[0]?.[0] || '?') + (w.length > 1 ? w[w.length - 1][0] : '')).toUpperCase();
  };
  const hue = (name) => { let n = 7; for (const c of name) n = (n * 31 + c.codePointAt(0)) >>> 0; return n % 360; };

  function avatar(person, base, cls = '', short = false) {
    const el = h('span.ai-date-av' + cls, { style: `--h:${hue(person.name)}`, title: person.name }, h('span', { 'aria-hidden': 'true' }, short ? initials(person.name)[0] : initials(person.name)));
    const sources = photoSources(person.photo, base);
    (async () => {
      for (const s of sources) {
        const path = s.path || (s.url ? await cachedPhoto(s.url) : '');
        const url = path ? hooks.mediaUrl(path) : s.data || '';
        if (!url) continue;
        const img = new Image();
        img.alt = person.name;
        img.draggable = false;
        const ok = await new Promise((res) => { img.onload = () => res(true); img.onerror = () => res(false); img.src = url; });
        if (!ok) continue;
        el.append(img);
        el.classList.add('has-img');
        el.setAttribute('role', 'button');
        el.tabIndex = 0;
        const zoom = (e) => {
          e.stopPropagation();
          Sound.play('click');
          hooks.openLightbox([{ id: 'date_photo', source: path ? 'local' : 'data', src: path || url, url, caption: person.name, name: person.name, origin: '' }], 0);
        };
        el.addEventListener('click', zoom);
        el.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); zoom(e); } });
        return;
      }
    })();
    return el;
  }

  /* ───────────────────────────── card ───────────────────────────── */

  function ago(ms) {
    if (!ms) return '';
    const min = Math.floor((Date.now() - ms) / 60000);
    if (min < 1) return 'agora';
    if (min < 60) return `há ${min} min`;
    if (min < 1440) return `há ${Math.floor(min / 60)} h`;
    const days = Math.floor(min / 1440);
    if (days < 7) return days === 1 ? 'há 1 dia' : `há ${days} dias`;
    const d = new Date(ms);
    return d.toLocaleDateString('pt-BR', { day: '2-digit', month: 'short', year: d.getFullYear() === new Date().getFullYear() ? undefined : 'numeric' }).replace(/\./g, '');
  }
  const brand = (kind) => (typeof BRAND_LOGOS !== 'undefined' && BRAND_LOGOS.has(kind) ? h('span.ai-date-brand', { html: BRAND_LOGOS.iconHtml(kind, kind) }) : null);
  const line = (icon, label, value) => (value ? h('div.ai-date-line', { title: label }, svg(icon), h('span', null, value)) : null);

  function handleBtn(x) {
    return h('button.ai-date-chip.link', {
      type: 'button',
      title: x.url ? 'Abrir perfil (botão direito copia)' : 'Copiar',
      onclick: () => {
        Sound.play('click');
        if (x.url) newTab(x.url);
        else copy(x.copy);
      },
      oncontextmenu: (e) => { e.preventDefault(); copy(x.copy); },
    }, brand(x.kind) || svg(ICONS.atSign), h('span', null, x.label));
  }
  function copy(s) {
    navigator.clipboard.writeText(s).then(() => toast('Copiado'), () => toast('Não deu para copiar'));
  }

  function chips(m) {
    if (!m.tags.length && !m.handles.length) return null;
    const box = h('div.ai-date-chips', null, m.handles.map(handleBtn));
    const show = m.tags.slice(0, 5), rest = m.tags.slice(5);
    box.append(...show.map((t) => h('span.ai-date-chip', null, t)));
    if (rest.length) {
      const more = h('button.ai-date-chip.link', { type: 'button', title: rest.join(', '), onclick: () => { Sound.play('tick'); more.replaceWith(...rest.map((t) => h('span.ai-date-chip', null, t))); } }, `+${rest.length}`);
      box.append(more);
    }
    return box;
  }

  function dialBar(m) {
    if (!m.dial && !m.stage) return null;
    return h('div.ai-date-meter', null,
      m.stage ? h('span.ai-date-stage', null, m.stage) : null,
      m.dial ? h('span.ai-date-dial', { role: 'img', 'aria-label': `Dial ${m.dial} de 10`, title: `Dial ${m.dial} de 10` },
        Array.from({ length: 10 }, (_, i) => h('i' + (i < m.dial ? '.on' : '')))) : null,
      m.dial ? h('span.ai-date-num', null, `${m.dial}/10`) : null);
  }

  function peopleList(m, base) {
    if (!m.group || !m.participants.length) return null;
    return h('div.ai-date-people', null, m.participants.map((p) => h('div.ai-date-person' + (p.active === false ? '.quiet' : ''), { title: p.bio || null },
      avatar(p, base, '.sm'),
      h('span.ai-date-pname', null, p.name + (p.age ? `, ${p.age}` : '')),
      p.role ? h('span.ai-date-prole', null, p.role) : null,
      p.handles.map(handleBtn),
      p.active == null ? null : h('span.ai-date-pstate' + (p.active ? '.on' : ''), null, p.active ? 'Na conversa' : 'Em silêncio'))));
  }

  function lastMessage(m) {
    if (!m.message && !m.turn) return m.at ? line(ICONS.clock, 'Última atividade', `Última atividade ${ago(m.at)}`) : null;
    const who = m.senderName || { me: 'Você', partner: 'Sua dupla', them: m.group ? '' : m.name.split(' ')[0] }[m.sender] || '';
    return h('div.ai-date-last' + (m.turn === 'mine' ? '.mine' : ''), null,
      m.message ? h('p', null, who ? h('b', null, `${who}: `) : null, m.message) : null,
      h('div.ai-date-when', null,
        m.turn ? h('span.ai-date-turn', null, svg(m.turn === 'mine' ? ICONS.reply : ICONS.clock), m.turn === 'mine' ? 'Sua vez de responder' : 'Esperando resposta') : null,
        m.at ? h('time', { datetime: new Date(m.at).toISOString(), title: new Date(m.at).toLocaleString('pt-BR') }, ago(m.at)) : null));
  }

  function createCard(item) {
    const path = item.src ? hooks.resolvePath(text(item.src, 1000)) : '';
    const base = path ? dirOf(path) : '';
    const card = h('article.ai-date-card');
    let file = null, open = false, rev = 0;

    const footer = (m) => {
      const hasBody = !!(file?.body || (m && m.bio));
      const details = hasBody ? UI.button(open ? 'Ocultar detalhes' : 'Ver detalhes', { variant: 'ghost', size: 'sm', icon: open ? ICONS.chevronUp : ICONS.chevronDown, onClick: () => { open = !open; paint(); } }) : null;
      details?.setAttribute('aria-expanded', String(open));
      const btns = [
        details,
        path && isMd(path) ? UI.button('Abrir ficha', { variant: 'ghost', size: 'sm', icon: ICONS.fileText, onClick: () => hooks.openFile(path) }) : null,
      ].filter(Boolean);
      return btns.length ? h('div.ai-date-foot', null, btns) : null;
    };

    const paint = () => {
      const m = card.model = normalize({ ...item, ...definedOnly(file?.data) });
      const people = m.participants;
      // Num grupo, a pilha mostra quem é da conversa, com ou sem foto.
      const face = m.group && people.length
        ? h('div.ai-date-stack', null, people.slice(0, 3).map((p) => avatar(p, base, p.active === false ? '.quiet' : '', true)), people.length > 3 ? h('span.ai-date-av.more', null, `+${people.length - 3}`) : null)
        : avatar(m, base, '.lg');
      const place = [m.city, m.km != null ? `${m.km} km` : ''].filter(Boolean).join(' · ');
      card.className = 'ai-date-card' + (m.status ? ` st-${m.status[1]}` : '');
      card.setAttribute('aria-label', m.name);
      card.replaceChildren(...[
        h('header.ai-date-head', null, face,
          h('div.ai-date-id', null,
            h('div.ai-date-name', { title: m.name }, m.name, m.age ? h('span', null, `, ${m.age}`) : null),
            m.origin || place ? h('div.ai-date-sub', null, m.origin ? brand(m.origin) : null, h('span', null, [m.origin ? ORIGIN[m.origin] : '', place].filter(Boolean).join(' · '))) : null),
          m.status ? h('span.ai-date-status', null, m.status[0]) : null),
        dialBar(m),
        peopleList(m, base),
        lastMessage(m),
        line(ICONS.eye, 'Leitura de interesse', m.interest),
        line(ICONS.arrowUpRight, 'Próximo passo', m.next),
        chips(m),
        open ? h('div.ai-date-more', null, m.bio ? h('p.ai-date-bio', null, m.bio) : null, file?.body ? hooks.renderMd(file.body) : null) : null,
        footer(m),
      ].filter(Boolean));
    };

    const load = async () => {
      const mine = ++rev;
      try {
        const next = await readFile(path);
        if (mine !== rev) return;
        const same = file && JSON.stringify(file) === JSON.stringify(next);
        file = next;
        if (!same) paint();
      } catch (e) {
        if (mine !== rev) return;
        if (file || item.name) { if (!file) paint(); return; } // fica com o que já tem
        card.model = null;
        card.className = 'ai-date-card err';
        card.replaceChildren(h('div.ai-date-err', { title: path }, svg(ICONS.triangleAlert),
          h('div', null, h('b', null, e.message), h('span', null, path.split(/[\\/]/).pop())),
          UI.button('Tentar de novo', { variant: 'ghost', size: 'sm', onClick: load })));
      }
    };

    if (path) {
      card.append(h('div.ai-3d-skel', null, h('span.ai-spinner'), h('span', null, 'Abrindo ficha…')));
      // Uma ficha nova na tela quer dizer que o arquivo pode ter mudado: atualiza as outras cópias dela.
      for (const c of live) {
        if (!c.card.isConnected) live.delete(c);
        else if (samePath(c.path, path)) c.load();
      }
      live.add({ card, path, load });
      card.ready = load();
    } else { paint(); card.ready = Promise.resolve(); }
    return card;
  }

  // null no arquivo não apaga o que veio no bloco.
  const definedOnly = (o) => Object.fromEntries(Object.entries(o || {}).filter(([, v]) => v != null));

  function createGrid(spec) {
    const cards = spec.items.map(createCard);
    const grid = h('div.ai-date-grid', null, cards);
    let mode = ['recent', 'status', 'none'].includes(spec.sort) ? spec.sort : 'recent';
    const rank = (c) => c.model?.status?.[2] ?? 9;
    const sort = () => {
      if (mode === 'none') return;
      const recent = (a, b) => (b.model?.at || 0) - (a.model?.at || 0);
      grid.append(...[...cards].sort((a, b) => (mode === 'status' ? rank(a) - rank(b) || recent(a, b) : recent(a, b))));
    };
    Promise.allSettled(cards.map((c) => c.ready)).then(sort);
    const head = h('div.ai-date-ghead', null,
      h('b', null, spec.title || 'Contatos'), h('span', null, String(cards.length)),
      cards.length > 2 && mode !== 'none' ? UI.seg([['recent', 'Recentes'], ['status', 'Status']], mode, (v) => { mode = v; sort(); }, { size: 'sm' }) : null);
    return h('section.ai-date-group', null, head, grid);
  }

  /* ───────────────────────────── ligação com o Markdown ───────────────────────────── */

  const isLang = (l) => l === 'solas-date' || l === 'solas-contact' || l === 'solas-date-grid';

  // Troca os slots pelos cards. `ai-rich-card` + a chave fazem o streaming reaproveitar o card já montado.
  function hydrate(root) {
    for (const slot of root.querySelectorAll('.ai-rich-slot[data-kind="date"]')) {
      let el;
      try {
        const spec = JSON.parse(slot.dataset.payload);
        el = spec.single ? createCard(spec.items[0]) : createGrid(spec);
      } catch (e) {
        console.warn('solas-date', e);
        el = h('div.ai-date-card.err', null, h('div.ai-date-err', null, svg(ICONS.triangleAlert), h('div', null, h('b', null, 'Não deu para montar a ficha'))));
      }
      const wrap = h('div.ai-rich-card.ai-date', { dataset: { richKey: slot.dataset.richKey } }, el);
      slot.replaceWith(wrap);
    }
  }

  return { configure: (x) => { hooks = x; }, isLang, parseBlock, hydrate, onPhoto, parseYaml, parseFile, normalize };
})();

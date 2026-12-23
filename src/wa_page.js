// Leitura da página oficial do WhatsApp Web. Roda em mundo isolado: enxerga o DOM e o banco local da
// página, mas não toca no código dela. Só localiza e lê; clique e teclado são eventos reais (wa_web.rs).
async (op) => {
  const clean = (s) => (s || '').replace(/[\u200b\u200e\u200f\u202a-\u202e\u2066-\u2069\ufeff]/g, '').replace(/\u00a0/g, ' ').trim();
  const fold = (s) => clean(s).normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const at = (el) => { const r = el.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2, w: r.width, h: r.height }; };
  const seen = (el) => { if (!el) return false; const r = el.getBoundingClientRect(); return r.width > 4 && r.height > 4; };
  const side = () => document.querySelector('#side') || document.querySelector('#pane-side')?.parentElement;
  const main = () => document.querySelector('#main');
  // Texto com os emojis, que na página são imagens.
  const text = (el) => {
    let out = '';
    const walk = (n) => {
      if (n.nodeType === 3) out += n.data;
      else if (n.nodeName === 'IMG') out += n.dataset.plainText || n.alt || '';
      else if (n.nodeName === 'BR') out += '\n';
      else n.childNodes.forEach(walk);
    };
    walk(el);
    return clean(out);
  };
  const title = () => {
    for (const el of main()?.querySelectorAll('header [data-testid*="chat-title"], header span[title], header span[dir="auto"]') || []) {
      const t = clean(el.getAttribute('title')) || text(el);
      if (t) return t;
    }
    return '';
  };
  const searchBox = () => [...(side()?.querySelectorAll('input[type="text"], input[role="textbox"], [contenteditable="true"]') || [])].find(seen);
  const composer = () => [...(main()?.querySelectorAll('footer [contenteditable="true"]') || [])].filter(seen).pop();

  // Linhas da lista (conversas ou resultados da busca), de cima para baixo.
  const rows = () => {
    const box = document.querySelector('#pane-side') || side();
    if (!box) return [];
    const els = [...box.querySelectorAll('[role="listitem"], [role="row"]')].filter((e) => !e.parentElement.closest('[role="listitem"], [role="row"]') && seen(e));
    let kind = '';
    return els.map((el) => ({ el, top: el.getBoundingClientRect().top })).sort((a, b) => a.top - b.top).map(({ el }) => {
      const spans = [...el.querySelectorAll('span[title]')];
      const lines = el.innerText.split('\n').map(clean).filter(Boolean);
      if (!spans.length && lines.length === 1) { kind = fold(lines[0]); return null; }
      const name = clean(spans[0]?.getAttribute('title')) || lines[0] || '';
      const when = lines.find((l) => l !== name && /^(\d{1,2}:\d{2}|\d{1,2}\/\d{1,2}\/\d{2,4}|ontem|hoje|yesterday|today|\S+-feira|sábado|domingo)/i.test(l)) || '';
      const body = clean(spans[1]?.getAttribute('title')) || lines.filter((l) => l !== name && l !== when && !/^\d{1,4}$/.test(l)).join(' ');
      return { name, when, body, kind, at: at(el) };
    }).filter(Boolean);
  };

  const db = () => new Promise((ok) => {
    const r = indexedDB.open('model-storage');
    r.onupgradeneeded = () => r.transaction.abort(); // não existe ainda: não cria
    r.onerror = () => ok(null);
    r.onsuccess = () => ok(r.result);
  });
  const all = (d, name) => new Promise((ok) => {
    if (!d.objectStoreNames.contains(name)) return ok([]);
    const r = d.transaction(name).objectStore(name).getAll();
    r.onsuccess = () => ok(r.result); r.onerror = () => ok([]);
  });
  const sid = (v) => (typeof v === 'string' ? v : v?._serialized || (v?.user ? `${v.user}@${v.server}` : ''));

  // Autor, data e tipo direto do banco local: a tela não diz quem mandou uma foto e confunde respostas.
  const MEDIA = { image: 'imagem', video: 'vídeo', gif: 'gif', ptv: 'vídeo', ptt: 'áudio', audio: 'áudio', document: 'arquivo', sticker: 'figurinha', location: 'localização', vcard: 'contato', multi_vcard: 'contatos', poll_creation: 'enquete', revoked: 'mensagem apagada' };
  const records = async (ids, jid) => {
    const out = new Map(), d = await db();
    if (!d) return out;
    const ask = (name, f) => new Promise((ok) => {
      try { const r = f(d.transaction(name).objectStore(name)); r.onsuccess = () => ok(r.result); r.onerror = () => ok(null); } catch { ok(null); }
    });
    // O data-id da página pode ser a chave inteira ou só o trecho do meio (`true_<conversa>_<ID>_<autor>`).
    const keys = new Map(), short = ids.filter((id) => !/^(true|false)_/.test(id));
    for (const id of ids) if (/^(true|false)_/.test(id)) keys.set(id, id);
    if (short.length && jid) {
      // Figurinhas em sequência viram um bloco só, com os IDs juntos: vale o autor da primeira.
      const want = new Map(short.map((id) => [id.startsWith('grouped-') ? id.match(/[0-9A-F]{16,}/i)?.[0] : id, id]));
      for (const side of ['true', 'false']) {
        const pre = `${side}_${jid}_`;
        for (const k of await ask('message', (s) => s.getAllKeys(IDBKeyRange.bound(pre, `${pre}\uffff`))) || []) {
          const id = String(k).slice(pre.length).split('_')[0];
          if (want.has(id)) keys.set(want.get(id), k);
        }
      }
    }
    const names = new Map();
    const nameOf = async (who) => {
      if (!who) return '';
      if (!names.has(who)) {
        const p = await ask('contact', (s) => s.get(who)) || {}, phone = sid(p.phoneNumber);
        const q = !p.name && phone && phone !== who ? await ask('contact', (s) => s.get(phone)) || {} : {};
        const n = (phone || (/@c\.us$/.test(who) ? who : '')).split('@')[0].replace(/\D/g, '');
        names.set(who, clean(p.name || q.name || p.verifiedName || p.pushname || q.pushname || (n && `+${n}`)));
      }
      return names.get(who);
    };
    for (const [id, key] of keys) {
      const m = await ask('message', (s) => s.get(key));
      if (!m) continue;
      const mine = typeof m.id?.fromMe === 'boolean' ? m.id.fromMe : String(key).startsWith('true_');
      const t = m.t ? new Date(m.t * 1000) : null, two = (n) => String(n).padStart(2, '0');
      out.set(id, { mine, who: mine ? '' : await nameOf(sid(m.author) || sid(m.id?.participant) || sid(m.from)), quoted: !!m.quotedStanzaID,
        media: m.type ? MEDIA[m.type] || '' : undefined,
        when: t ? `${two(t.getHours())}:${two(t.getMinutes())}, ${two(t.getDate())}/${two(t.getMonth() + 1)}/${t.getFullYear()}` : '' });
    }
    d.close();
    return out;
  };

  // Largura da lista de conversas: a página fixa em ~40% e não deixa mudar. Alça na divisa; dois cliques voltam ao padrão.
  const resizer = () => {
    if (document.querySelector('#solas-grip')) return;
    const KEY = 'solas-side', MIN = 76, SNAP = 150, root = document.documentElement;
    const css = document.createElement('style');
    css.textContent = `
      html[data-solas-side]:not([data-solas-busy]) [data-solas-col="list"] { flex: 0 0 var(--solas-side) !important; width: var(--solas-side) !important; min-width: 0 !important; max-width: none !important; overflow: hidden !important; }
      html[data-solas-side]:not([data-solas-busy]) [data-solas-col="chat"] { flex: 1 1 0 !important; width: auto !important; min-width: 0 !important; max-width: none !important; }
      #solas-grip { position: fixed; z-index: 9999; width: 9px; cursor: col-resize; touch-action: none; }
      #solas-grip::after { content: ""; position: absolute; inset: 0 3px; border-radius: 2px; background: #25d366; opacity: 0; transition: opacity .15s; }
      #solas-grip:hover::after, #solas-grip.on::after { opacity: .8; }`;
    const grip = document.createElement('div');
    grip.id = 'solas-grip'; grip.hidden = true; grip.title = 'Arraste para mudar a largura · dois cliques: padrão';
    document.head.append(css); document.body.append(grip);
    let col = null, row = null, want = 0;
    try { want = +localStorage.getItem(KEY) || 0; } catch { /* sem acesso */ }
    const watch = new ResizeObserver(() => put());
    const put = () => {
      const r = col?.isConnected && col.getBoundingClientRect();
      grip.hidden = !r || r.width < 20 || r.right > innerWidth - 60;
      if (!grip.hidden) Object.assign(grip.style, { left: `${r.right - 4}px`, top: `${r.top}px`, height: `${r.height}px` });
    };
    const set = (w) => {
      want = w && Math.round(w < SNAP ? MIN : Math.min(w, Math.max(SNAP, (row?.clientWidth || innerWidth) - 320)));
      root.toggleAttribute('data-solas-side', !!want);
      if (want) root.style.setProperty('--solas-side', `${want}px`);
      put();
    };
    // Coluna = o ancestral de #side que divide a linha com a conversa.
    const find = () => {
      const s = document.querySelector('#side');
      if (!s || (col?.isConnected && col.contains(s))) return;
      const a = s.getBoundingClientRect();
      if (a.width < 20) return;
      const beside = (el) => [...el.parentElement.children].filter((e) => { const b = e.getBoundingClientRect(); return e !== el && b.width > 100 && b.height > a.height / 2 && b.left >= el.getBoundingClientRect().right - 4; });
      let el = s;
      while (el.parentElement && el.parentElement !== document.body && !beside(el).length) el = el.parentElement;
      const chat = el.parentElement ? beside(el) : [];
      if (!chat.length) return;
      const c = el.getBoundingClientRect();
      col = el; row = el.parentElement;
      // Camadas dos painéis que abrem por cima (nova conversa, configurações) têm as mesmas duas colunas:
      // fora da largura nova, a borda delas vira uma linha solta no meio da conversa.
      for (const e of [...row.children].flatMap((k) => [k, ...(getComputedStyle(k).position === 'absolute' ? k.children : [])])) {
        const b = e.getBoundingClientRect();
        if (b.height < c.height / 2) continue;
        if (e === el || (Math.abs(b.left - c.left) < 3 && Math.abs(b.width - c.width) < 3)) e.dataset.solasCol = 'list';
        else if (Math.abs(b.left - c.right) < 3 && b.width > 100) e.dataset.solasCol = 'chat';
      }
      chat[0].dataset.solasCol = 'chat';
      watch.disconnect(); watch.observe(col); watch.observe(row);
      set(want);
    };
    grip.addEventListener('pointerdown', (e) => {
      if (e.button) return;
      e.preventDefault(); e.stopPropagation();
      grip.setPointerCapture(e.pointerId); grip.classList.add('on');
      const x = e.clientX, w = col.getBoundingClientRect().width;
      const move = (ev) => { if (Math.abs(ev.clientX - x) > 2 || want) set(w + ev.clientX - x); };
      grip.addEventListener('pointermove', move);
      grip.addEventListener('lostpointercapture', () => {
        grip.classList.remove('on'); grip.removeEventListener('pointermove', move);
        try { localStorage.setItem(KEY, want || ''); } catch { /* sem acesso */ }
      }, { once: true });
    });
    grip.addEventListener('dblclick', () => { set(0); try { localStorage.removeItem(KEY); } catch { /* sem acesso */ } });
    addEventListener('resize', () => set(want));
    find(); setInterval(find, 1000);
  };

  switch (op.op) {
    case 'state': {
      if (!globalThis.__solasKeys) {
        globalThis.__solasKeys = 1; globalThis.__solasLast = 0;
        addEventListener('keydown', () => { if (!globalThis.__solasBusy) globalThis.__solasLast = Date.now(); }, true);
      }
      resizer();
      if ('busy' in op) {
        globalThis.__solasBusy = op.busy;
        // Agente usando: largura normal, senão a busca some na lista estreita.
        document.documentElement.toggleAttribute('data-solas-busy', !!op.busy);
      }
      let me = '';
      try { me = (localStorage.getItem('last-wid-md') || localStorage.getItem('last-wid') || '').match(/\d{8,}/)?.[0] || ''; } catch { /* sem acesso */ }
      return { logged: !!document.querySelector('#pane-side'), me, title: title(), idle: globalThis.__solasLast ? Date.now() - globalThis.__solasLast : 1e9 };
    }
    case 'chats': {
      const d = await db();
      const [chats, contacts, groups] = d ? [await all(d, 'chat'), await all(d, 'contact'), await all(d, 'group-metadata')] : [[], [], []];
      d?.close();
      const people = new Map(contacts.map((c) => [sid(c.id), c]));
      const subj = new Map(groups.map((g) => [sid(g.id), g.subject]));
      const shown = new Map(rows().map((r) => [r.name, r]));
      const skip = /@(broadcast|newsletter|bot|call)$|^status@/;
      const out = [], used = new Set();
      const add = (jid, c) => {
        if (!jid || skip.test(jid) || used.has(jid)) return;
        used.add(jid);
        const p = people.get(jid) || {};
        const phone = (sid(p.phoneNumber) || (jid.endsWith('@c.us') ? jid : '')).split('@')[0].replace(/\D/g, '');
        const name = clean(p.name || c?.name || subj.get(jid) || p.verifiedName || p.pushname || (phone && `+${phone}`) || jid.split('@')[0]);
        const r = c && shown.get(name);
        const mute = c?.muteExpiration || 0;
        out.push({ jid, name, phone, group: jid.endsWith('@g.us'), chat: !!c, unread: Math.max(0, c?.unreadCount || 0), t: c?.t || 0,
          muted: mute < 0 || mute * 1000 > Date.now(), archived: !!c?.archive, pinned: !!c?.pin, preview: r?.body || '' });
      };
      for (const c of chats) add(sid(c.id), c);
      for (const c of contacts) if (c.name && !out.some((o) => o.phone && o.phone === sid(c.phoneNumber).split('@')[0])) add(sid(c.id), null);
      if (!chats.length) for (const r of rows()) out.push({ jid: r.name, name: r.name, phone: '', group: false, chat: true, unread: 0, t: 0, muted: false, archived: false, pinned: false, preview: r.body });
      return { list: out };
    }
    case 'row': {
      const want = fold(op.name);
      const list = rows().filter((r) => !/^(mensagens|messages)$/.test(r.kind));
      const hits = list.filter((r) => fold(r.name) === want);
      const hit = hits[0] || (op.first ? list[0] : null);
      return { at: hit?.at || null, name: hit?.name || '', dup: hits.length > 1 };
    }
    case 'results': return { list: rows().filter((r) => /^(mensagens|messages)$/.test(r.kind)).map(({ name, when, body }) => ({ name, when, body })) };
    case 'search': { const b = searchBox(); return { at: b ? at(b) : null, text: b ? clean(b.value ?? b.innerText) : '' }; }
    case 'clear': {
      const b = [...(side()?.querySelectorAll('button, [role="button"]') || [])].find((e) => seen(e) && (e.querySelector('[data-icon*="x-alt"], [data-icon*="search-cancel"], [data-icon*="close"]') || /^(cancelar|limpar|cancel|clear)/i.test(e.getAttribute('aria-label') || '')));
      return { at: b ? at(b) : null };
    }
    case 'title': return { title: title() };
    case 'composer': { const c = composer(); return { at: c ? at(c) : null, text: c ? clean(c.innerText) : '', focused: !!c && c.contains(document.activeElement) }; }
    case 'up': case 'end': {
      let el = main()?.querySelector('[data-id]');
      while (el && el !== main() && !(el.scrollHeight > el.clientHeight + 40 && /auto|scroll/.test(getComputedStyle(el).overflowY))) el = el.parentElement;
      if (!el || el === main()) return { more: false };
      if (op.op === 'end') { el.scrollTop = el.scrollHeight; return { more: false }; }
      // Uma tela por vez: a página só desenha o que está visível, e pular ao topo deixa o meio vazio.
      const h = el.scrollHeight, top = el.scrollTop;
      el.scrollTop = Math.max(0, top - el.clientHeight * 0.8);
      await sleep(180);
      if (top < 2) for (let i = 0; i < 10 && el.scrollHeight === h; i++) await sleep(150);
      return { more: el.scrollHeight !== h || el.scrollTop < top };
    }
    case 'messages': {
      const els = [...(main()?.querySelectorAll('[data-id]') || [])].filter((el) => !el.parentElement.closest('#main [data-id]'));
      const info = await records(els.map((el) => el.dataset.id), op.jid);
      const out = els.map((el) => {
        const r = info.get(el.dataset.id);
        // A citação traz nome, texto e até foto de outra mensagem: sai antes de ler qualquer coisa.
        const cites = new Set([...el.querySelectorAll('[aria-label="Mensagem citada" i], [aria-label="Quoted message" i], [data-testid*="quoted" i], .quoted-mention')].map((q) => q.closest('[role="button"]') || q));
        for (const q of [...cites]) if (!el.contains(q) || q.contains(el.querySelector('[data-pre-plain-text]'))) cites.delete(q);
        const bodies = (list) => list.filter((e) => ![...cites].some((q) => q.contains(e)) && !e.parentElement.closest('.selectable-text'));
        const all = (sel) => bodies([...el.querySelectorAll(sel)]);
        const texts = all('.selectable-text, [data-testid="selectable-text"]');
        // Citação que a página não identificou: o texto da mensagem vem sempre depois dela.
        const lost = !cites.size && r?.quoted && texts.length > 1;
        const body = lost ? texts[texts.length - 1] : texts[0];
        const cite = [...cites][0];
        const quote = cite ? cite.innerText.split('\n').map(clean).filter(Boolean).join(': ').slice(0, 160) : lost ? text(texts[0]).slice(0, 160) : '';

        const m = (el.querySelector('[data-pre-plain-text]')?.dataset.prePlainText || '').match(/^\[(.+?)\]\s*(.*?):?\s*$/);
        const label = clean(all('span[aria-label]').map((s) => s.getAttribute('aria-label')).find((l) => /:$/.test(clean(l)))).replace(/:$/, '');
        const mine = r ? r.mine : el.dataset.id.startsWith('true_') || !!el.querySelector('.message-out') || /^(você|you)$/i.test(label)
          || all('[data-icon^="msg-check"], [data-icon^="msg-dblcheck"], [data-icon="msg-time"]').length > 0;
        const has = (sel) => all(sel).length > 0;
        const media = r?.media ?? (has('[data-icon*="audio"], [data-icon*="ptt"], [aria-label*="mensagem de voz" i]') ? 'áudio'
          : has('[data-icon*="document"], [title^="Baixar"], [title^="Download"]') ? 'arquivo'
          : has('video, [data-icon*="video"], [data-icon="media-play"]') ? 'vídeo'
          : has('[data-testid*="sticker"], img[alt*="igurinha"], img[alt*="ticker"]') ? 'figurinha'
          : has('img[src^="blob:"], [aria-label*="foto" i], [aria-label*="picture" i]') ? 'imagem' : '');
        const lines = el.innerText.split('\n').map(clean).filter(Boolean);
        const hour = [...lines].reverse().find((l) => /^\d{1,2}:\d{2}/.test(l)) || '';
        return { id: el.dataset.id, out: mine, who: clean(m?.[2]) || r?.who || label, when: r?.when || clean(m?.[1]) || hour, quote,
          text: body ? text(body) : media || cite ? '' : lines.filter((l) => l !== hour).join(' ').slice(0, 600), media,
          blank: !lines.length && !body && !el.querySelector('img, video, canvas') };
      });
      return { list: out, title: title() };
    }
  }
  return { error: 'op' };
}

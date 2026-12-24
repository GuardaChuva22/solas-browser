'use strict';
/* ═══════════════════════════ Solas — conversa com agentes (DM) ═══════════════════════════
 * Pele de rede social para o chat dos agentes: balões por trecho, nuvem de pensamento,
 * "digitando…", envio voando da barra até o balão, presença e resposta citada.
 * As conversas normais da Área de IA não passam por aqui (todo gancho testa DM.on()).
 * Depende de h(), svg(), Sound, UI e do contexto entregue por ai.js.
 */

const createAiDm = (d) => {
  const { AI } = d;
  const FLY_MS = 520;        // voo do balão, da barra até o lugar final
  const HOLD_CHARS = 240;    // trecho curto fica em "digitando…" até fechar; o longo aparece ao vivo
  const HOLD_MS = 1200;      // …ou até o texto parar de chegar
  const PACE_MS = 32;        // cadência do texto ao vivo: os trechos que chegam em blocos viram fluxo contínuo
  const GAP_S = 25 * 60;     // silêncio que merece um novo carimbo de hora

  const st = { convId: null, seen: new Set(), pending: null, flight: null, lastH: 0, reply: null, key: '', color: null, mid: '', thinkMs: new Map() };

  const on = () => !!d.activeAgent();
  const calm = () => body.classList.contains('reduce') || matchMedia('(prefers-reduced-motion: reduce)').matches;
  const play = (name) => { if (AI.open && !document.hidden) Sound.play(name); };
  const secs = (ts) => (ts > 1e12 ? ts / 1000 : ts) || 0;
  const hhmm = (ts) => new Date(secs(ts) * 1000).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });

  /* ───────── cor do agente ───────── */

  // Balão do usuário na cor do agente, sempre com contraste AA entre fundo e texto.
  function palette(hex) {
    const m = /^#?([0-9a-f]{6})$/i.exec(hex || '');
    if (!m) return null;
    let rgb = [0, 2, 4].map((i) => parseInt(m[1].slice(i, i + 2), 16));
    const lum = (c) => c.map((v) => { v /= 255; return v <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; })
      .reduce((s, v, i) => s + v * [.2126, .7152, .0722][i], 0);
    if (lum(rgb) > .36) return { bg: `rgb(${rgb.join(' ')})`, ink: '#101012' };
    while (1.05 / (lum(rgb) + .05) < 4.6) rgb = rgb.map((v) => Math.round(v * .96));
    return { bg: `rgb(${rgb.join(' ')})`, ink: '#ffffff' };
  }

  function skin() {
    const r = d.refs();
    if (!r.main) return;
    const ag = d.activeAgent();
    r.main.classList.toggle('dm', !!ag);
    const key = ag?.id || '';
    if (st.key !== key) { st.key = key; st.lastH = 0; setReply(null); dropFlight(); if (st.pending?.agentId !== key) st.pending = null; }
    const color = ag ? ag.color || '' : null;
    if (color === st.color) return;
    st.color = color;
    const p = palette(color);
    for (const [k, v] of [['--dm-c', color], ['--dm-out', p?.bg], ['--dm-ink', p?.ink]]) {
      if (v) r.main.style.setProperty(k, v); else r.main.style.removeProperty(k);
    }
  }

  /* ───────── presença no topo ───────── */

  function phaseNow() {
    const conv = AI.activeConv;
    if (!conv || !AI.runningConvs.has(conv.id)) return ['', ''];
    if (d.pendingQuestion(conv.id)) return ['wait', 'aguardando sua resposta'];
    const msg = conv.messages?.at(-1);
    const tool = msg?.tools?.findLast((t) => t.status === 'running');
    if (tool) return ['tool', tool.name === 'Terminal' ? 'executando um comando…' : `usando ${tool.name}…`];
    return msg?.content?.trim() ? ['type', 'digitando…'] : ['think', 'pensando…'];
  }

  function syncStatus() {
    const r = d.refs(), ag = d.activeAgent();
    const el = r.topBar?.querySelector('.ai-ag-top-role');
    if (!ag || !el) return;
    const [phase, label] = phaseNow();
    const text = label || d.place() || ag.role || 'Agente';
    if (el.textContent !== text) el.textContent = text;
    r.main.dataset.dmPhase = phase;
    el.classList.toggle('busy', !!phase);
    r.topBar.querySelector('.dm-pres')?.classList.toggle('off', !d.connectedAccounts().length);
  }

  /* ───────── texto → balões ───────── */

  const RICH_RE = /^```\s*(solas-|3d\b|csv\b|tsv\b)/i;
  const IMG_RE = /^!\[[^\]]*\]\([^\n]+\)\s*$/;
  function kindOf(t) {
    const line = t.split('\n', 1)[0];
    if (RICH_RE.test(line)) return 'rich';
    if (/^\s*```/.test(line)) return 'code';
    if (/^#{1,6}\s/.test(line)) return 'head';
    if (/^(-{3,}|\*{3,}|_{3,})\s*$/.test(line)) return 'hr';
    if (/^\s*([-*+•]|\d+[.)])\s/.test(line)) return 'list';
    if (/^\s*\|/.test(line)) return 'table';
    if (/^\s{2,}\S/.test(line)) return 'more';
    if (t.split('\n').every((l) => IMG_RE.test(l.trim()))) return 'img';
    return 'p';
  }

  // Só olha para trás: um balão já mostrado nunca muda de limite enquanto o texto cresce.
  function segments(md) {
    const blocks = [];
    let cur = [], fence = false;
    const flush = () => { if (cur.length) blocks.push(cur.join('\n')); cur = []; };
    for (const line of String(md || '').replace(/\r\n/g, '\n').split('\n')) {
      const tick = /^\s*```/.test(line);
      if (tick && !fence && !/^\s/.test(line)) flush();
      if (!fence && !tick && !line.trim()) { flush(); continue; }
      cur.push(line);
      if (tick) { fence = !fence; if (!fence && !/^\s/.test(line)) flush(); }
    }
    flush();

    const out = [];
    let doc = false, prev = '';
    for (const text of blocks) {
      const kind = kindOf(text);
      if (kind === 'hr') { prev = 'hr'; continue; }
      const last = out.at(-1);
      if (kind === 'head') doc = true;
      const card = !doc && (kind === 'code' || kind === 'table'); // já têm moldura própria
      const solo = kind === 'rich' || kind === 'img' || card;
      const join = last && prev !== 'hr' && (solo ? kind === 'img' && prev === 'img'
        : !last.bare && (kind === 'more' || prev === 'head' || (kind === 'list' && (prev === 'p' || prev === 'list' || prev === 'more'))
          || (doc && kind !== 'head') || (kind === 'p' && out.length > 4 && last.text.length < 600 && !last.wide)));
      if (join) last.text += `\n\n${text}`;
      else out.push({ text, bare: solo, wide: false });
      if (kind === 'code' || kind === 'table' || kind === 'rich') out.at(-1).wide = true;
      prev = kind;
    }
    return out;
  }

  const EMOJI_RE = /^(?:\p{Extended_Pictographic}(?:\uFE0F|\p{Emoji_Modifier}|\u200D\p{Extended_Pictographic})*\s*){1,3}$/u;
  const isJumbo = (t) => EMOJI_RE.test(String(t || '').trim());

  function fillBubble(b, seg) {
    b.className = `dm-b${seg.bare ? ' bare' : ''}${seg.wide ? ' wide' : ''}${isJumbo(seg.text) ? ' jumbo' : ''}${b.classList.contains('pop') ? ' pop' : ''}`;
    if (b._text === seg.text) return;
    b._text = seg.text;
    const html = d.renderMarkdown(seg.text);
    const plain = !/class="[^"]*(slot|card|sheet|rich)/.test(html);
    if (plain && b._plain) {
      // Só o que mudou é trocado: parágrafos prontos, seleção e links ficam parados na tela.
      const tmp = h('div.ai-md', { html });
      d.wireMarkdownInteractions(tmp);
      b._md.querySelector('.ai-cursor')?.remove();
      morph(b._md, tmp);
    } else {
      d.patchMdPreservingRich(b._md, html);
      d.wireMarkdownInteractions(b._md);
    }
    b._plain = plain;
  }

  // Troca apenas os filhos diferentes; nó igual continua no DOM com animação, rolagem e foco intactos.
  function morph(cur, next) {
    const kids = [...next.childNodes];
    kids.forEach((n, i) => {
      const c = cur.childNodes[i];
      if (!c) cur.append(n);
      else if (!c.isEqualNode(n)) c.replaceWith(n);
    });
    while (cur.childNodes.length > kids.length) cur.lastChild.remove();
  }

  // O texto chega em blocos; o balão ao vivo o solta aos poucos e acelera quando fica para trás.
  function pace(art, msg, seg, idx) {
    const s = art._dm, len = seg.text.length;
    if (s.paceIdx !== idx || calm() || document.hidden) { s.paceIdx = idx; s.shown = len; }
    const now = performance.now();
    if (s.shown < len && now - (s.pacedAt || 0) >= PACE_MS - 6) {
      s.shown += Math.max(2, Math.ceil((len - s.shown) * .22));
      s.pacedAt = now;
    }
    s.shown = Math.min(s.shown, len);
    if (s.shown === len) return seg;
    if (/[\uD800-\uDBFF]/.test(seg.text[s.shown - 1])) s.shown++; // não parte um emoji ao meio
    s.paceTimer = setTimeout(() => { if (art.isConnected) d.patchSoon(msg.id); }, PACE_MS - 8);
    return { ...seg, text: seg.text.slice(0, s.shown) };
  }

  function popIn(b, delay = 0) {
    b.style.setProperty('--d', `${delay}ms`);
    b.classList.add('pop');
    setTimeout(() => b.classList.remove('pop'), delay + 700);
  }

  function syncBubbles(art, msg, streaming, animate) {
    const box = art._box, s = art._dm;
    const segs = segments(msg.content);
    const open = streaming ? segs.at(-1) : null;
    if (open && open.text !== s.openText) {
      s.openText = open.text;
      clearTimeout(s.timer);
      s.timer = setTimeout(() => { if (art.isConnected) { s.idleText = open.text; d.patchSoon(msg.id); } }, HOLD_MS);
    }
    const live = open && (segs.length <= s.live || open.wide || open.bare || open.text.length > HOLD_CHARS || s.idleText === open.text);
    if (live) s.live = segs.length;
    if (!segs.length) s.live = 0;
    const shown = open && !live ? segs.slice(0, -1) : segs;
    clearTimeout(s.paceTimer);
    if (live && !open.bare && !open.wide) shown[shown.length - 1] = pace(art, msg, open, segs.length);
    else s.paceIdx = 0;

    const els = [...box.children].filter((el) => !el.classList.contains('leave'));
    let fresh = 0;
    shown.forEach((seg, i) => {
      let b = els[i];
      if (!b) {
        const md = h('div.ai-md');
        b = h('div.dm-b', null, md);
        b._md = md;
        box.append(b);
        if (animate) popIn(b, fresh++ * 110);
      }
      fillBubble(b, seg);
      const caret = b._md.querySelector('.ai-cursor');
      const want = live && i === shown.length - 1 && !seg.bare;
      if (want && !caret) {
        let end = b._md.lastElementChild;
        while (end?.matches('ul, ol') && end.lastElementChild) end = end.lastElementChild;
        // O cursor nasce de novo a cada trecho: entrar na mesma fase evita que ele pisque.
        (end?.matches('p, li') ? end : b._md).append(h('span.ai-cursor', { style: `animation-delay:-${Math.round(performance.now() % 1000)}ms` }));
      }
      else if (!want) caret?.remove();
    });
    // Rascunho que virou raciocínio (o agente foi usar uma ferramenta): o balão volta para a nuvem.
    for (const b of els.slice(shown.length)) {
      if (!animate) { b.remove(); continue; }
      b.classList.add('leave');
      setTimeout(() => b.remove(), 200);
    }
    if (fresh) play('recv');

    const typing = !!open && !live;
    if (typing !== !!art._typing) {
      if (typing) {
        art._typing = h('div.dm-typing', { role: 'status', 'aria-label': 'Digitando' }, h('i'), h('i'), h('i'));
        box.after(art._typing);
        if (animate) play('tick');
      } else { art._typing.remove(); art._typing = null; }
    }
  }

  /* ───────── nuvem de pensamento ───────── */

  const cleanLine = (t) => String(t || '').replace(/^\s*[-•]\s+/, '').replace(/[*_`#>]+/g, '').trim();

  function thought(old, part, streaming, openStepIds) {
    const waiting = streaming && d.pendingQuestion(AI.activeConvId);
    const running = (part.tools || []).filter((t) => t.status === 'running');
    const live = streaming && !waiting && (running.length > 0 || !part.content?.trim());
    // Texto chegando no balão não muda as etapas: nada a refazer aqui.
    const sig = JSON.stringify([streaming, waiting, live, (part.thinking || '').length,
      (part.tools || []).map((t) => [t.id, t.name, t.status, t.summary, (t.output || '').length]), (part.media || []).map((m) => m.status)]);
    if (old && old._sig === sig) return old;
    const built = d.buildActivityEl(part, streaming, { prevOpen: false, openStepIds });
    if (!built && !live) return null;

    let el = old;
    if (!el) {
      const chev = svg(ICONS.chevronRight); chev.classList.add('chev');
      el = h('details.ai-activity.dm-th', null,
        h('summary', null,
          h('span.dm-orb', { 'aria-hidden': 'true' }),
          h('span.dm-th-txt', null, h('span.dm-th-lbl'), h('span.dm-th-sub')),
          h('span.dm-th-time'), chev,
          h('i.dm-th-dot.a'), h('i.dm-th-dot.b')),
        h('div.ai-act-list'));
      el._key = `${st.mid}:${part.start || 0}`;
      el._ms = st.thinkMs.get(el._key) || 0; // sobrevive à reconstrução do feed
      el.addEventListener('toggle', () => { if (el.open) el._late?.(); });
      el.firstElementChild.addEventListener('click', () => { el._late?.(); if (AI.atBottom) followBottom(320); });
      if (live) {
        el.classList.add('enter');
        setTimeout(() => { if (el.isConnected && el.classList.contains('live')) play('think'); }, 420);
      }
    }
    el._sig = sig;
    const q = (s) => el.querySelector(`:scope > summary ${s}`);
    const elapsed = () => Math.round((el._ms + (el._t0 ? performance.now() - el._t0 : 0)) / 1000);
    if (live && !el._t0) {
      el._t0 = performance.now();
      clearInterval(el._tick);
      el._tick = setInterval(() => {
        if (!el.isConnected || !el._t0) { clearInterval(el._tick); return; }
        const n = elapsed();
        if (n >= 3) q('.dm-th-time').textContent = n < 60 ? `${n}s` : `${Math.floor(n / 60)}m ${String(n % 60).padStart(2, '0')}s`;
      }, 1000);
    } else if (!live && el._t0) {
      el._ms += performance.now() - el._t0;
      el._t0 = 0;
      st.thinkMs.set(el._key, el._ms);
      clearInterval(el._tick);
      q('.dm-th-time').textContent = '';
    }

    const n = (part.tools || []).length;
    const acts = n ? `${n} ${n === 1 ? 'ação' : 'ações'}` : '';
    const failed = !live && !!built?.classList.contains('has-err');
    let label, sub = '';
    if (waiting) label = 'Aguardando sua resposta';
    else if (live) {
      label = running.length > 1 ? `Fazendo ${running.length} coisas ao mesmo tempo`
        : running.length ? (running[0].name === 'Terminal' ? 'Executando um comando' : `Usando ${running[0].name}`) : 'Pensando';
      sub = running.length ? built?.querySelector('.ai-act-preview')?.textContent
        : cleanLine(String(part.thinking || '').trimEnd().split('\n').findLast((l) => l.trim()));
    } else {
      const t = Math.round(el._ms / 1000);
      const did = part.thinking?.trim() ? (t >= 1 ? `Pensou por ${t < 60 ? `${t}s` : `${Math.floor(t / 60)}min`}` : 'Pensou') : '';
      label = [did, acts].filter(Boolean).join(' · ');
      if (failed) sub = 'com falha';
    }
    el.classList.toggle('live', live);
    el.classList.toggle('has-err', failed);
    el.classList.toggle('empty', !built?.querySelector('.ai-act-list'));
    if (q('.dm-th-lbl').textContent !== label) q('.dm-th-lbl').textContent = label;
    if (q('.dm-th-sub').textContent !== (sub || '')) q('.dm-th-sub').textContent = sub || '';

    const list = built?.querySelector('.ai-act-list');
    const cur = el.querySelector(':scope > .ai-act-list');
    el._late = null;
    if (list && !live && !el.open && !cur.childElementCount) {
      // Fechado: as etapas só viram elementos quando ele abre.
      el._late = () => { el._late = null; fillSteps(el, built, list, cur, false); };
    } else if (list) fillSteps(el, built, list, cur, live);
    else cur.replaceChildren();
    return el;
  }

  function fillSteps(el, built, list, cur, live) {
    built._fill?.();
    const pinned = cur.scrollHeight - cur.scrollTop - cur.clientHeight < 40;
    const top = cur.scrollTop;
    for (const t of list.querySelectorAll('.ai-tl-think')) {
      const bits = t.textContent.split(/\*\*([^*\n]+)\*\*/);
      if (bits.length > 1) t.replaceChildren(...bits.map((s, i) => (i % 2 ? h('b', null, s) : s)));
    }
    morph(cur, list);
    cur.scrollTop = live && pinned ? cur.scrollHeight : top;
  }

  /* ───────── mensagem do agente ───────── */

  function metaFor(msg, streaming) {
    if (streaming || !(msg.content || msg.media?.length || msg.error)) return null;
    const act = (icon, label, fn) => UI.iconButton(icon, { label, onClick: fn });
    return h('div.dm-meta', null,
      msg.ts ? h('time', null, hhmm(secs(msg.ts) + (msg.durationMs || 0) / 1000)) : null,
      h('span.dm-acts', null,
        msg.durationMs > 0 ? h('span', null, `${(msg.durationMs / 1000).toFixed(1).replace('.', ',')}s`) : null,
        msg.content ? act(ICONS.copy, 'Copiar resposta', () => { navigator.clipboard?.writeText(msg.content); toast('Copiado'); }) : null,
        msg.content ? act(ICONS.book, 'Guardar nos Documentos', () => d.saveDoc(msg.content, d.activeAgent()?.id)) : null,
        msg.content ? act(ICONS.reply, 'Responder a esta mensagem', () => {
          const sel = window.getSelection();
          const art = d.refs().feedInner?.querySelector(`.ai-msg[data-mid="${CSS.escape(msg.id)}"]`);
          const picked = sel && !sel.isCollapsed && art?.contains(sel.anchorNode) ? sel.toString() : '';
          setReply(picked || art?._box?.innerText || msg.content);
        }) : null));
  }

  function syncAssistant(art, msg, animate) {
    const streaming = d.isMsgStreaming(msg);
    const col = art._col;
    st.mid = msg.id;
    art._msg = msg;
    d.syncActivityTimeline(art._timeline, msg, streaming);

    const answers = col.querySelector(':scope > .ai-answers');
    if (msg.questions?.length && answers?.childElementCount !== msg.questions.length) {
      answers?.remove();
      art._box.before(d.questionHistory(msg));
    }
    syncBubbles(art, msg, streaming, animate);

    const gal = d.buildMediaGalleryEl(msg);
    const old = art._gal;
    if ((gal?.dataset.sig || '') !== (old?.dataset.sig || '')) {
      if (gal && old) {
        // Mantém os skeletons vivos para não reiniciar a animação de geração.
        const live = new Map([...old.querySelectorAll('.ai-skel-card[data-media-id]')].map((k) => [k.dataset.mediaId, k]));
        for (const k of gal.querySelectorAll('.ai-skel-card[data-media-id]')) if (live.has(k.dataset.mediaId)) k.replaceWith(live.get(k.dataset.mediaId));
        old.replaceWith(gal);
      } else if (gal) col.append(gal);
      else old.remove();
      art._gal = gal;
    }

    if ((art._err?.textContent || '') !== (msg.error || '')) {
      art._err?.remove();
      art._err = msg.error ? h('div.ai-err-box', null, msg.error) : null;
      if (art._err) col.append(art._err);
    }

    art.classList.toggle('busy', streaming);
    if (streaming === !!art._meta || !art._meta) {
      art._meta?.remove();
      art._meta = metaFor(msg, streaming);
      if (art._meta) art.append(art._meta);
    }
    if (streaming) markSeen(art, msg);
    syncStatus();
  }

  // "Visto" é literal: o agente começou a trabalhar na mensagem.
  function markSeen(art, msg) {
    if (!(msg.thinking || msg.content || msg.tools?.length)) return;
    let prev = art.previousElementSibling;
    while (prev && !prev.classList.contains('dm-msg')) prev = prev.previousElementSibling;
    prev?.querySelector(':scope > .dm-meta .dm-tick')?.classList.add('seen');
  }

  function build(msg) {
    if (msg.role === 'user') return buildUser(msg);
    const ag = d.activeAgent();
    const timeline = h('div.ai-turn-timeline'), box = h('div.dm-bubbles');
    const col = h('div.dm-col', null, timeline, d.originChip(msg), d.recalled(msg), box, d.approvals(msg));
    const art = h('article.ai-msg.assistant.dm-msg', { dataset: { mid: msg.id }, 'aria-label': ag.name },
      h('span.dm-av', null, d.makeAgentAvatarEl(ag, 'xs')), col);
    Object.assign(art, { _timeline: timeline, _box: box, _col: col, _dm: { live: 0, openText: '', idleText: '', timer: 0 } });
    syncAssistant(art, msg, false);
    return art;
  }

  function patch(art, msg) {
    if (art._box) syncAssistant(art, msg, true);
    else art.replaceWith(build(msg));
  }

  /* ───────── mensagem do usuário ───────── */

  function splitQuote(text) {
    const m = /^((?:> ?[^\n]*(?:\n|$))+)\n*([\s\S]*)$/.exec(text || '');
    return m ? { quote: m[1].replace(/^> ?/gm, '').trim(), rest: m[2] } : { quote: '', rest: text || '' };
  }

  function wasSeen(msg) {
    const list = AI.activeConv?.messages || [];
    const next = list[list.findIndex((m) => m.id === msg.id) + 1];
    return msg.id !== 'dm-pending' && !!(!next || next.role !== 'assistant' || !d.isMsgStreaming(next) || next.thinking || next.content || next.tools?.length);
  }

  function buildUser(msg) {
    const { quote, rest } = splitQuote(msg.content);
    const art = d.buildMessageEl({ ...msg, content: rest, _dm: true });
    art.classList.add('dm-msg');
    let bubble = art.querySelector(':scope > .ai-user-bubble');
    if (quote) {
      if (!bubble) { bubble = h('div.ai-user-bubble'); art.append(bubble); }
      bubble.prepend(h('div.dm-quote', null, h('b', null, d.activeAgent()?.name || ''), h('span', null, quote)));
    } else if (bubble && isJumbo(rest)) bubble.classList.add('jumbo');

    art._msg = msg;
    const seen = wasSeen(msg);
    const failed = msg.failed;
    if (msg.ts || failed) {
      art.append(h(`div.dm-meta${failed ? '.fail' : ''}`, null,
        failed ? h('span', null, 'Não enviada') : h('time', null, hhmm(msg.ts)),
        failed ? null : h(`span.dm-tick${seen ? '.seen' : ''}`, { title: 'Enviada e vista pelo agente' }, svg(ICONS.checkCheck))));
    }
    if (st.convId && msg.id && !st.seen.has(msg.id) && msg.id !== 'dm-pending') { st.seen.add(msg.id); art.classList.add('dm-new'); }
    return art;
  }

  /* ───────── feed: carimbos de hora, altura e reconstrução ───────── */

  function separator(prev, msg) {
    if (!on() || !msg.ts) return null;
    const a = secs(prev?.ts), b = secs(msg.ts);
    const day = (s) => new Date(s * 1000).toDateString();
    if (prev && b - a < GAP_S && day(a) === day(b)) return null;
    const date = new Date(b * 1000), days = Math.round((new Date().setHours(0, 0, 0, 0) - new Date(b * 1000).setHours(0, 0, 0, 0)) / 864e5);
    const label = days === 0 ? 'Hoje' : days === 1 ? 'Ontem'
      : date.toLocaleDateString('pt-BR', days < 7 ? { weekday: 'long' } : { day: 'numeric', month: 'long', ...(days > 330 ? { year: 'numeric' } : {}) });
    return h('div.dm-stamp', { role: 'separator' }, h('b', null, label), ` ${hhmm(msg.ts)}`);
  }

  // Mesma conversa na tela: as mensagens prontas ficam onde estão e só o que mudou é tocado.
  // Refazer tudo a cada envio recarregava imagens e engasgava o voo do balão.
  function keepFeed(fresh) {
    const ag = d.activeAgent(), conv = AI.activeConv;
    const face = ag ? JSON.stringify([ag.id, ag.name, ag.avatarData, ag.color, ag.isRightHand]) : '';
    const ok = !fresh && ag && conv?.messages?.length && st.convId === conv.id && st.face === face;
    st.face = face;
    st.keep = ok ? new Map([...d.refs().feedInner.querySelectorAll(':scope > .dm-msg[data-mid]')].map((el) => [el.dataset.mid, el])) : null;
    return !!ok;
  }

  function reuse(msg) {
    const art = st.keep?.get(msg.id);
    if (!art || (msg.role === 'assistant') !== !!art._box) return null;
    const same = art._msg === msg || JSON.stringify(art._msg) === JSON.stringify(msg);
    if (!art._box) {
      if (!same) return null;
      art.querySelector(':scope > .dm-meta .dm-tick')?.classList.toggle('seen', wasSeen(msg));
      return art;
    }
    art.querySelector('.gd-slot')?._fill?.();
    if (!same || art.classList.contains('busy') !== !!d.isMsgStreaming(msg)) syncAssistant(art, msg, true);
    return art;
  }

  function beginFeed() {
    skin();
    if (!on()) { st.convId = null; return; }
    const conv = AI.activeConv;
    if (!conv || st.convId === conv.id) return;
    st.convId = conv.id;
    st.lastH = 0;
    const ids = (conv.messages || []).map((m) => m.id);
    st.seen = new Set(st.pending ? ids.slice(0, -2) : ids);
  }

  function endFeed() {
    if (!on()) return;
    const p = st.pending;
    if (p) {
      const art = [...d.refs().feedInner.querySelectorAll(':scope > .ai-msg.user')].at(-1);
      const id = art?.dataset.mid;
      if (art && !p.before.has(id)) {
        art.classList.remove('dm-new');
        st.pending = null;
        if (st.flight) aim(art);
      } else renderPending();
    }
    syncStatus();
  }

  // Fim real da conversa: scrollHeight incluiria o deslocamento do settle() em andamento.
  function bottom() {
    const { feed, feedInner } = d.refs(), css = getComputedStyle(feed);
    return Math.max(0, feedInner.offsetHeight + parseFloat(css.paddingTop) + parseFloat(css.paddingBottom) - feed.clientHeight);
  }

  // Abrir a nuvem no fim da conversa mantém o fim à vista enquanto ela cresce.
  function followBottom(ms) {
    const t0 = performance.now(), { feed, feedInner } = d.refs();
    const step = () => {
      feed.scrollTop = bottom();
      st.lastH = feedInner.offsetHeight;
      if (performance.now() - t0 < ms) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }

  // Altura que já foi para a tela por outro caminho (nuvem abrindo, janela mudando): não é salto a suavizar.
  function measured() {
    if (on()) st.lastH = d.refs().feedInner.offsetHeight;
  }

  // Suaviza o salto quando algo novo empurra a conversa para cima, ou some e a deixa descer.
  function settle() {
    const inner = d.refs().feedInner;
    if (!inner || !on()) return;
    const height = inner.offsetHeight;
    const dh = st.lastH ? height - st.lastH : 0;
    st.lastH = height;
    if (Math.abs(dh) > 3 && Math.abs(dh) < 480 && !calm() && !document.hidden) {
      inner.animate([{ transform: `translateY(${dh}px)` }, { transform: 'none' }],
        { duration: 360, easing: 'cubic-bezier(.22, 1, .36, 1)', composite: 'add' });
    }
  }

  /* ───────── envio: a mensagem sai da barra e enche o balão ───────── */

  function grab() {
    const r = d.refs();
    const box = r.input.getBoundingClientRect(), css = getComputedStyle(r.input);
    return { x: box.left + parseFloat(css.paddingLeft), y: box.top + parseFloat(css.paddingTop) - r.input.scrollTop, bottom: box.bottom };
  }

  function launch(from, text, attachments, queued) {
    setReply(null);
    play('send');
    d.refs().composer?.animate([{ transform: 'none' }, { transform: 'scale(.995, .975)' }, { transform: 'none' }],
      { duration: calm() ? 0 : 320, easing: 'cubic-bezier(.22, 1, .36, 1)' });
    if (queued) return;
    st.pending = {
      agentId: st.key, at: performance.now(), before: new Set((AI.activeConv?.messages || []).map((m) => m.id)),
      msg: { id: 'dm-pending', role: 'user', content: text, attachments, ts: Date.now() / 1000 },
    };
    renderPending();
    d.scrollBottomIfPinned();
    const art = d.refs().feedInner.querySelector('[data-mid="dm-pending"]');
    if (art) fly(art, from, text);
  }

  // Mostra a mensagem antes da confirmação do backend; o turnStart troca pela definitiva.
  function renderPending() {
    const p = st.pending, r = d.refs();
    if (!p || p.agentId !== st.key || !r.feedInner) return false;
    r.feedInner.querySelector('[data-mid="dm-pending"]')?.remove();
    r.feedInner.querySelector('.ai-empty-hero')?.remove();
    r.bodyArea.classList.remove('empty');
    const art = buildUser(p.msg);
    r.feedInner.append(art);
    if (st.flight) aim(art);
    return true;
  }

  function fail() {
    if (!st.pending) return;
    st.pending.msg.failed = true;
    dropFlight();
    renderPending();
  }

  const aim = (art) => {
    st.flight.art?.classList.remove('dm-flying');
    st.flight.art = art;
    art.classList.add('dm-flying');
  };

  function dropFlight() {
    const f = st.flight;
    if (!f) return;
    cancelAnimationFrame(f.raf);
    f.clone.remove();
    f.art?.classList.remove('dm-flying');
    st.flight = null;
  }

  function fly(art, from, text) {
    dropFlight();
    const bubble = art.querySelector(':scope > .ai-user-bubble');
    if (!bubble || calm() || text.length > 700 || bubble.classList.contains('jumbo')) { art.classList.add('dm-new'); return; }
    const host = d.refs().bodyArea;
    const clone = bubble.cloneNode(true);
    clone.classList.add('dm-fly');
    clone.style.width = `${Math.ceil(bubble.getBoundingClientRect().width)}px`;
    clone.style.setProperty('--fly', `${FLY_MS}ms`);
    host.append(clone);
    const f = st.flight = { clone, art: null, raf: 0, t0: performance.now() };
    aim(art);
    const pad = 14, padY = 9;
    const step = (now) => {
      const goal = f.art?.querySelector(':scope > .ai-user-bubble');
      if (!goal?.isConnected) { dropFlight(); return; }
      const p = Math.min(1, (now - f.t0) / FLY_MS);
      const to = goal.getBoundingClientRect(), base = host.getBoundingClientRect();
      // Eixos em ritmos diferentes desenham o arco; o Y passa um tico do ponto e volta.
      const ex = p < .5 ? 4 * p ** 3 : 1 - (-2 * p + 2) ** 3 / 2;
      const c = 1.15, q = p - 1, ey = 1 + (c + 1) * q ** 3 + c * q ** 2;
      const x = from.x - pad + (to.left - from.x + pad) * ex;
      const y = from.y - padY + (to.top - from.y + padY) * ey;
      clone.style.transform = `translate3d(${(x - base.left).toFixed(2)}px, ${(y - base.top).toFixed(2)}px, 0)`;
      if (p < 1) { f.raf = requestAnimationFrame(step); return; }
      const landed = f.art;
      dropFlight();
      landed.classList.add('dm-land');
      setTimeout(() => landed.classList.remove('dm-land'), 420);
    };
    step(f.t0);
  }

  /* ───────── responder citando ───────── */

  function setReply(text) {
    const slot = d.refs().replySlot;
    st.reply = String(text || '').replace(/\s+/g, ' ').trim().slice(0, 220) || null;
    if (!slot) return;
    if (!st.reply) { slot.replaceChildren(); return; }
    slot.replaceChildren(h('div.dm-reply', null,
      svg(ICONS.reply),
      h('div.dm-quote', null, h('b', null, d.activeAgent()?.name || ''), h('span', null, st.reply)),
      UI.iconButton(ICONS.x, { label: 'Cancelar resposta', onClick: () => setReply(null) })));
    d.refs().input?.focus();
  }
  const withReply = (text) => (on() && st.reply ? `> ${st.reply}${text ? `\n\n${text}` : ''}` : text);

  /* ───────── barra: botão + ───────── */

  function plusButton(attachBtn, ultraBtn) {
    const n = AI.pendingAttachments.length;
    const btn = UI.iconButton(ICONS.plus, { label: 'Anexos, conexões e skills', onClick: () => {
      if (AI.popoverKind === 'dm-plus') { d.closePopover(); return; }
      d.closePopover();
      const item = (icon, name, sub, fn, end) => h('button.ai-mpick-opt', { type: 'button', onclick: () => { d.closePopover(); fn(); } },
        svg(icon), h('div.ai-mpick-opt-main', null, h('div.ai-mpick-opt-name', null, name), h('div.ai-mpick-opt-desc', null, sub)), end || null);
      const insert = (ch) => () => {
        const input = d.refs().input;
        input.focus(); d.placeCaretAtEnd(input);
        const tail = input.textContent;
        d.insertTextAtCaret(tail && !/\s$/.test(tail) ? ` ${ch}` : ch);
        d.syncInputEmptyClass(); d.updateSendButtonState(); d.checkMentionTrigger();
      };
      const pop = h('div.ai-popover.dm-plus-menu', null,
        item(ICONS.paperclip, 'Fotos e arquivos', 'Ou arraste, ou cole com Ctrl+V', () => attachBtn.click()),
        item(ICONS.plug, 'Conexões', 'Chame um app conectado com @', insert('@')),
        item(ICONS.sparkles, 'Skills', 'Use uma habilidade com /', insert('/')),
        item(ICONS.zap, 'Ultra Eficiente', 'Economiza tokens e tempo', () => ultraBtn.click(),
          AI.ultraEfficient ? h('span.dm-on', null, 'Ligado') : null));
      AI.popoverEl = pop; AI.popoverKind = 'dm-plus';
      d.placePopover(pop, btn, true);
    } });
    btn.classList.add('dm-plus');
    if (n) btn.append(h('span.ai-attach-cnt', null, String(n)));
    return btn;
  }

  return {
    on, skin, syncStatus, segments, thought, build, patch, separator, keepFeed, reuse, beginFeed, endFeed, measured, settle, bottom,
    grab, launch, renderPending, fail, withReply, plusButton,
  };
};

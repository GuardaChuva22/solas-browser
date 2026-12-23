// Visual AI agent overlay (glowing frame, smooth cursor, click ripple, element spotlight, status pill, Set-of-Marks).
// Mounted in a closed Shadow DOM with pointer-events:none so it never interferes with page layout, CSS or hit-testing.
(function solasAgentOverlay(cmd) {
  'use strict';
  const HOST_ID = '__solas_agent_host';

  function destroy() {
    const existing = document.getElementById(HOST_ID);
    if (existing) existing.remove();
    clearTimeout(globalThis.__solasAgentFade);
    globalThis.__solasAgentState = null;
  }

  if (cmd.op === 'destroy') {
    destroy();
    return { ok: true };
  }

  function ensure() {
    let st = globalThis.__solasAgentState;
    let host = document.getElementById(HOST_ID);
    if (host && st && st.root) return st;
    if (host) host.remove();
    host = document.createElement('div');
    host.id = HOST_ID;
    host.setAttribute('data-solas-overlay', '1');
    host.style.cssText = 'position:fixed;inset:0;width:100vw;height:100vh;pointer-events:none!important;z-index:2147483647!important;overflow:hidden;';
    const root = host.attachShadow({ mode: 'closed' });
    root.innerHTML = `<style>
      :host{all:initial;pointer-events:none!important}
      .aura{position:fixed;inset:0;pointer-events:none;border-radius:0;box-shadow:inset 0 0 0 2px rgba(139,92,246,.55),inset 0 0 28px rgba(139,92,246,.22),inset 0 0 60px rgba(56,189,248,.10);opacity:1;transition:opacity .35s ease;animation:solasPulse 2.8s ease-in-out infinite}
      .aura.idle{opacity:0}
      @keyframes solasPulse{0%,100%{box-shadow:inset 0 0 0 2px rgba(139,92,246,.52),inset 0 0 26px rgba(139,92,246,.20),inset 0 0 56px rgba(56,189,248,.10)}50%{box-shadow:inset 0 0 0 2.5px rgba(56,189,248,.65),inset 0 0 34px rgba(139,92,246,.28),inset 0 0 72px rgba(56,189,248,.16)}}
      .spot{position:fixed;left:0;top:0;width:0;height:0;border-radius:8px;border:2px solid rgba(139,92,246,.92);background:rgba(139,92,246,.12);box-shadow:0 0 0 3px rgba(139,92,246,.18),0 6px 20px rgba(139,92,246,.22);opacity:0;transition:opacity .22s ease,transform .22s cubic-bezier(.22,1,.36,1),width .2s ease,height .2s ease;pointer-events:none}
      .spot.on{opacity:1}
      .cursor{position:fixed;left:0;top:0;width:28px;height:28px;margin-left:-3px;margin-top:-2px;pointer-events:none;opacity:0;transform:translate3d(-40px,-40px,0);transition:transform .26s cubic-bezier(.22,1,.36,1),opacity .22s ease;filter:drop-shadow(0 3px 8px rgba(15,23,42,.55)) drop-shadow(0 0 10px rgba(139,92,246,.65))}
      .cursor.on{opacity:1}
      .cursor.press svg{transform:scale(.84)}
      .cursor svg{width:26px;height:26px;display:block;transition:transform .1s ease}
      .cursor-tag{position:absolute;left:20px;top:18px;padding:2px 7px;border-radius:999px;background:rgba(15,17,26,.92);border:1px solid rgba(139,92,246,.65);color:#f8fafc;font:600 10px/1.3 -apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif;white-space:nowrap;box-shadow:0 4px 12px rgba(0,0,0,.35)}
      .ripple{position:fixed;width:14px;height:14px;margin-left:-7px;margin-top:-7px;border-radius:999px;border:2.5px solid #a78bfa;background:rgba(139,92,246,.28);pointer-events:none;animation:solasRip .55s cubic-bezier(.16,1,.3,1) forwards}
      @keyframes solasRip{0%{transform:scale(.6);opacity:.95}100%{transform:scale(3.6);opacity:0}}
      .pill{position:fixed;left:50%;bottom:16px;transform:translateX(-50%) translateY(10px);display:flex;align-items:center;gap:8px;padding:7px 14px;border-radius:999px;background:rgba(15,17,26,.88);backdrop-filter:blur(12px);border:1px solid rgba(167,139,250,.45);color:#f1f5f9;font:500 12px/1.2 -apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif;box-shadow:0 10px 30px rgba(0,0,0,.42),0 0 0 1px rgba(255,255,255,.06) inset;opacity:0;transition:opacity .22s ease,transform .22s cubic-bezier(.22,1,.36,1);max-width:70vw;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;pointer-events:none}
      .pill.on{opacity:1;transform:translateX(-50%) translateY(0)}
      .dot{width:8px;height:8px;border-radius:999px;background:linear-gradient(135deg,#a78bfa,#38bdf8);box-shadow:0 0 10px #a78bfa;flex:none;animation:solasDot 1.2s ease-in-out infinite}
      @keyframes solasDot{0%,100%{transform:scale(1);opacity:1}50%{transform:scale(1.35);opacity:.65}}
      .marks{position:fixed;inset:0;pointer-events:none}
      .m-box{position:fixed;box-sizing:border-box;border:1.5px solid rgba(244,63,94,.88);background:rgba(244,63,94,.06);border-radius:4px;pointer-events:none}
      .m-tag{position:fixed;padding:0 4px;min-width:16px;height:16px;border-radius:4px;background:#e11d48;color:#fff;font:700 10px/16px ui-monospace,SFMono-Regular,Consolas,monospace;text-align:center;box-shadow:0 1px 4px rgba(0,0,0,.55);pointer-events:none;white-space:nowrap}
    </style>
    <div class="aura"></div>
    <div class="marks"></div>
    <div class="spot"></div>
    <div class="cursor">
      <svg viewBox="0 0 24 24" fill="none">
        <path d="M4.5 2.5L19.8 11.4L12.7 13.3L9.4 20.3L4.5 2.5Z" fill="#8b5cf6" stroke="#ffffff" stroke-width="1.8" stroke-linejoin="round"/>
      </svg>
      <span class="cursor-tag">IA</span>
    </div>
    <div class="pill"><span class="dot"></span><span class="pill-text">Solas IA ativo</span></div>`;
    (document.documentElement || document.body).appendChild(host);
    st = globalThis.__solasAgentState = {
      host, root,
      aura: root.querySelector('.aura'),
      marks: root.querySelector('.marks'),
      spot: root.querySelector('.spot'),
      cursor: root.querySelector('.cursor'),
      pill: root.querySelector('.pill'),
      pillText: root.querySelector('.pill-text'),
      x: Math.round(innerWidth * 0.5),
      y: Math.round(innerHeight * 0.4),
    };
    st.cursor.style.transform = `translate3d(${st.x}px,${st.y}px,0)`;
    return st;
  }

  const st = ensure();

  function touch(label) {
    st.aura.classList.remove('idle');
    if (label) {
      st.pillText.textContent = 'Solas IA · ' + String(label).slice(0, 88);
      st.pill.classList.add('on');
    }
    clearTimeout(globalThis.__solasAgentFade);
    globalThis.__solasAgentFade = setTimeout(() => {
      st.spot.classList.remove('on');
      st.pill.classList.remove('on');
      st.aura.classList.add('idle');
    }, 7500);
  }

  if (cmd.op === 'marks') {
    st.marks.textContent = '';
    const palette = ['#e11d48', '#7c3aed', '#0284c7', '#059669', '#d97706'];
    const items = Array.isArray(cmd.items) ? cmd.items : [];
    for (let i = 0; i < items.length; i++) {
      const it = items[i];
      if (!it || !Array.isArray(it.bounds)) continue;
      const [bx, by, bw, bh] = it.bounds;
      if (bw < 2 || bh < 2 || bx + bw < 0 || by + bh < 0 || bx > innerWidth || by > innerHeight) continue;
      const color = palette[i % palette.length];
      const box = document.createElement('div');
      box.className = 'm-box';
      box.style.cssText = `left:${Math.max(0, bx)}px;top:${Math.max(0, by)}px;width:${Math.min(bw, innerWidth - Math.max(0, bx))}px;height:${Math.min(bh, innerHeight - Math.max(0, by))}px;border-color:${color};`;
      const tag = document.createElement('div');
      tag.className = 'm-tag';
      const label = String(it.ref || ('e' + i)).replace(/^e/, '');
      tag.textContent = label;
      const ty = by >= 17 ? by - 16 : Math.max(2, by);
      const tx = Math.min(Math.max(2, bx), Math.max(2, innerWidth - 28));
      tag.style.cssText = `left:${tx}px;top:${ty}px;background:${color};`;
      st.marks.appendChild(box);
      st.marks.appendChild(tag);
    }
    st.aura.classList.add('idle');
    st.pill.classList.remove('on');
    st.cursor.classList.remove('on');
    return { ok: true, count: items.length };
  }

  if (cmd.op === 'clear_marks') {
    st.marks.textContent = '';
    return { ok: true };
  }

  if (cmd.op === 'hide') {
    st.host.style.display = 'none';
    return { ok: true };
  }

  if (cmd.op === 'show') {
    st.host.style.display = '';
    return { ok: true };
  }

  st.host.style.display = '';
  touch(cmd.label || 'Navegando…');

  if (Array.isArray(cmd.bounds) && cmd.bounds.length === 4) {
    const [bx, by, bw, bh] = cmd.bounds;
    st.spot.style.transform = `translate3d(${Math.round(bx - 3)}px,${Math.round(by - 3)}px,0)`;
    st.spot.style.width = Math.max(8, Math.round(bw + 6)) + 'px';
    st.spot.style.height = Math.max(8, Math.round(bh + 6)) + 'px';
    st.spot.classList.add('on');
  } else if (cmd.op === 'status') {
    st.spot.classList.remove('on');
  }

  if (typeof cmd.x === 'number' && typeof cmd.y === 'number') {
    const x = Math.max(0, Math.min(innerWidth, Math.round(cmd.x)));
    const y = Math.max(0, Math.min(innerHeight, Math.round(cmd.y)));
    st.x = x;
    st.y = y;
    st.cursor.classList.add('on');
    // Force layout before moving so transition animates smoothly from previous position
    void st.cursor.offsetWidth;
    st.cursor.style.transform = `translate3d(${x}px,${y}px,0)`;

    if (cmd.ripple) {
      setTimeout(() => {
        st.cursor.classList.add('press');
        const rip = document.createElement('div');
        rip.className = 'ripple';
        rip.style.left = x + 'px';
        rip.style.top = y + 'px';
        st.root.appendChild(rip);
        setTimeout(() => {
          st.cursor.classList.remove('press');
          rip.remove();
        }, 560);
      }, 150);
    }
  }

  return { ok: true, x: st.x, y: st.y };
})

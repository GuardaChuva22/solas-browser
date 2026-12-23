// Lê a página aberta e devolve o texto principal em Markdown, para guardar nos Documentos.
(() => {
  const SKIP = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'SVG', 'CANVAS', 'IFRAME', 'FORM', 'NAV', 'BUTTON', 'INPUT', 'TEXTAREA', 'SELECT', 'TEMPLATE', 'DIALOG', 'ASIDE']);
  const abs = (u) => { try { const x = new URL(u, location.href); return /^https?:$/.test(x.protocol) ? x.href : ''; } catch { return ''; } };
  const size = (e) => (e?.innerText || '').trim().length;
  const pick = () => {
    const all = size(document.body);
    const c = [...document.querySelectorAll('article, main, [role="main"], #content, .post-content, .entry-content')].sort((a, b) => size(b) - size(a))[0];
    return c && size(c) > Math.max(400, all * 0.3) ? c : document.body;
  };
  let left = 300000;
  const shown = (e) => e.checkVisibility ? e.checkVisibility({ checkVisibilityCSS: true }) : e.offsetParent !== null;
  const inline = (n) => {
    if (n.nodeType === 3) return n.nodeValue.replace(/\s+/g, ' ');
    if (n.nodeType !== 1 || SKIP.has(n.tagName)) return '';
    const t = [...n.childNodes].map(inline).join('');
    const s = t.trim();
    if (!s) return n.tagName === 'BR' ? '\n' : t ? ' ' : '';
    if (n.tagName === 'A') { const u = abs(n.getAttribute('href') || ''); return u && s.length < 200 ? `[${s.replace(/[[\]]/g, '')}](${u.replace(/\)/g, '%29')})` : t; }
    if (/^(B|STRONG)$/.test(n.tagName)) return `**${s}** `;
    if (n.tagName === 'CODE') return `\`${s}\``;
    return t;
  };
  const BLOCK = 'p,div,section,article,main,h1,h2,h3,h4,h5,h6,ul,ol,table,pre,blockquote,figure,header,footer,li,dl';
  const walk = (n, out, pad = '') => {
    if (left <= 0) return;
    if (n.nodeType === 3) { const t = n.nodeValue.replace(/\s+/g, ' ').trim(); if (t) add(out, t); return; }
    if (n.nodeType !== 1 || SKIP.has(n.tagName) || n.getAttribute('aria-hidden') === 'true' || !shown(n)) return;
    const tag = n.tagName;
    if (/^H[1-6]$/.test(tag)) { const t = inline(n).trim(); if (t) add(out, `${'#'.repeat(+tag[1])} ${t.replace(/\n/g, ' ')}`); return; }
    if (tag === 'PRE') { add(out, '```\n' + n.innerText.trimEnd() + '\n```'); return; }
    if (tag === 'UL' || tag === 'OL') {
      const items = [...n.children].filter((x) => x.tagName === 'LI' && shown(x)).map((li, i) => {
        const sub = [...li.querySelectorAll(':scope > ul, :scope > ol')];
        const own = [...li.childNodes].filter((c) => !sub.includes(c)).map(inline).join('').replace(/\s+/g, ' ').trim();
        const kids = []; sub.forEach((u) => walk(u, kids, pad + '  '));
        return own || kids.length ? `${pad}${tag === 'OL' ? `${i + 1}.` : '-'} ${own}${kids.length ? '\n' + kids.join('\n') : ''}` : '';
      }).filter(Boolean);
      if (items.length) add(out, items.join('\n'));
      return;
    }
    if (tag === 'TABLE') {
      const rows = [...n.rows].slice(0, 400).map((r) => [...r.cells].map((c) => inline(c).replace(/\s+/g, ' ').replace(/\|/g, '/').trim()));
      const w = Math.max(0, ...rows.map((r) => r.length));
      if (rows.length > 1 && w > 1) { const line = (r) => `| ${Array.from({ length: w }, (_, i) => r[i] || '').join(' | ')} |`; add(out, [line(rows[0]), `|${' --- |'.repeat(w)}`, ...rows.slice(1).map(line)].join('\n')); return; }
    }
    if (tag === 'BLOCKQUOTE') { const q = []; [...n.childNodes].forEach((c) => walk(c, q)); if (q.length) add(out, q.join('\n\n').split('\n').map((l) => `> ${l}`).join('\n')); return; }
    if (!n.querySelector(BLOCK)) { const t = inline(n).replace(/[ \t]+/g, ' ').trim(); if (t) add(out, t); return; }
    [...n.childNodes].forEach((c) => walk(c, out, pad));
  };
  const add = (out, t) => { out.push(t); left -= t.length; };
  const out = [];
  walk(pick(), out);
  // Página de login: nem o texto em volta entra.
  const login = [...document.querySelectorAll('input[type="password"], input[autocomplete^="cc-"]')].some(shown);
  return { title: (document.querySelector('meta[property="og:title"]')?.content || document.title || location.hostname).trim(), url: location.href, login, body: out.filter((t, i) => t !== out[i - 1]).join('\n\n') };
})()

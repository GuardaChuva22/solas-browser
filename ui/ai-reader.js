/* ═══════════════════════════ Solas — Leitor de Arquivos da Área de IA ═══════════════════════════
 * Renderizador lateral limpo e robusto para Markdown (.md), Texto (.txt), PDF (.pdf),
 * CSV/TSV e código-fonte — acoplado à direita da gaveta de IA, flutuando sobre o navegador.
 */

window.AiReader = (() => {
  'use strict';

  const MD_EXTS = new Set(['md', 'markdown', 'mdx', 'mkd']);
  const PDF_EXTS = new Set(['pdf']);
  const TXT_EXTS = new Set(['txt', 'log']);
  const SHEET_EXTS = new Set(['csv', 'tsv']);
  const CODE_EXTS = new Set([
    'json', 'jsonc', 'jsonl', 'yaml', 'yml', 'toml', 'xml', 'ini', 'cfg', 'conf', 'env',
    'sql', 'html', 'htm', 'css', 'scss', 'sass', 'less',
    'js', 'mjs', 'cjs', 'jsx', 'ts', 'tsx', 'py', 'rs', 'go', 'java',
    'c', 'cpp', 'cc', 'h', 'hpp', 'cs', 'php', 'rb', 'lua', 'luau',
    'swift', 'kt', 'r', 'sh', 'bash', 'zsh', 'ps1', 'bat', 'cmd',
    'diff', 'patch', 'tex', 'bib', 'gitignore', 'gitattributes', 'editorconfig', 'lock', 'properties',
  ]);
  const EXTENSIONLESS_TEXT = new Set([
    'readme', 'license', 'changelog', 'dockerfile', 'makefile',
    '.env', '.gitignore', '.gitattributes', '.editorconfig', '.npmrc', '.prettierrc',
  ]);
  const IMG_EXTS = new Set(['png', 'jpg', 'jpeg', 'jfif', 'webp', 'gif', 'bmp', 'svg', 'avif', 'ico']);

  const PREVIEW_BYTE_LIMIT = 512 * 1024;   // 512 KB inicial para arquivos enormes
  const LARGE_FILE_THRESHOLD = 1536 * 1024; // 1.5 MB dispara aviso de truncamento

  const state = {
    open: false,
    docs: [],       // [{ key, path, name, ext, kind, mode, text, size, mtime, truncated, loading, error, rev, headings, tocOpen, scrollTop, wrap, lineNums, prettyJson }]
    activeKey: '',
    expanded: false,
    findOpen: false,
    findQuery: '',
    findMatches: [],
    findIdx: -1,
    hooks: {},
  };

  let readerEl = null;
  let tabsEl = null;
  let headEl = null;
  let subbarEl = null;
  let findEl = null;
  let bannerEl = null;
  let stageEl = null;
  let footEl = null;
  let findInputEl = null;
  let findCountEl = null;
  let syncRaf = 0;

  /* ───────────────────────────── Utilitários ───────────────────────────── */

  function normPath(raw) {
    let s = String(raw || '').trim();
    if (!s) return '';
    if ((s.startsWith('"') && s.endsWith('"')) || (s.startsWith("'") && s.endsWith("'"))) s = s.slice(1, -1).trim();
    if (/^file:\/\//i.test(s)) {
      s = s.replace(/^file:\/\/\/?/i, '');
      try { s = decodeURIComponent(s); } catch {}
    }
    return s.split(/[?#]/)[0].trim();
  }

  function docKey(p) {
    return normPath(p).replace(/\//g, '\\').toLowerCase();
  }

  function baseName(p) {
    const clean = normPath(p).replace(/[\\/]+$/, '');
    const parts = clean.split(/[\\/]/);
    return parts[parts.length - 1] || 'arquivo';
  }

  function dirName(p) {
    const clean = normPath(p).replace(/[\\/]+$/, '');
    const i = Math.max(clean.lastIndexOf('\\'), clean.lastIndexOf('/'));
    return i >= 0 ? clean.slice(0, i) : '';
  }

  function extOf(p) {
    const bn = baseName(p).toLowerCase();
    if (bn.startsWith('.') && bn.indexOf('.', 1) === -1) return '';
    const dot = bn.lastIndexOf('.');
    return dot > 0 ? bn.slice(dot + 1) : '';
  }

  function classify(p) {
    const ext = extOf(p);
    if (MD_EXTS.has(ext)) return 'md';
    if (PDF_EXTS.has(ext)) return 'pdf';
    if (SHEET_EXTS.has(ext)) return 'sheet';
    if (TXT_EXTS.has(ext)) return 'txt';
    if (CODE_EXTS.has(ext)) return 'code';
    if (!ext && EXTENSIONLESS_TEXT.has(baseName(p).toLowerCase())) return 'txt';
    return null;
  }

  function canOpen(p) {
    return !!classify(p);
  }

  function encodeB64Url(str) {
    const bytes = new TextEncoder().encode(String(str || ''));
    let bin = '';
    for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
    return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  }

  function mediaUrl(localPath, rev = 0) {
    return `/__ai-media/${encodeB64Url(normPath(localPath))}?v=${rev || Date.now()}`;
  }

  function escHtml(s) {
    return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  }

  function fmtSize(n) {
    if (n == null || Number.isNaN(n)) return '';
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(n < 10240 ? 1 : 0)} KB`;
    return `${(n / (1024 * 1024)).toFixed(1)} MB`;
  }

  function fmtMtime(secs) {
    if (!secs) return '';
    const d = new Date(secs * 1000);
    if (Number.isNaN(d.getTime())) return '';
    return d.toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit' }) + ' ' +
      d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
  }

  function slugify(txt) {
    return String(txt || '')
      .toLowerCase()
      .normalize('NFD').replace(/[\u0300-\u036f]/g, '')
      .replace(/[^a-z0-9\s_-]/g, '')
      .trim()
      .replace(/\s+/g, '-') || 'sec';
  }

  function resolveRelativePath(baseFile, rel) {
    const r = String(rel || '').trim().replace(/^<|>$/g, '');
    if (!r || /^https?:\/\//i.test(r) || r.startsWith('#') || r.startsWith('data:')) return null;
    if (/^[a-zA-Z]:[\\/]/.test(r) || r.startsWith('\\\\')) return normPath(r);
    if (/^file:\/\//i.test(r)) return normPath(r);
    const dir = dirName(baseFile);
    if (!dir) return null;
    const baseParts = dir.replace(/\//g, '\\').split('\\').filter((x, i) => i === 0 || x.length > 0);
    const relParts = r.split(/[?#]/)[0].replace(/\//g, '\\').split('\\');
    for (const seg of relParts) {
      if (!seg || seg === '.') continue;
      if (seg === '..') { if (baseParts.length > 1) baseParts.pop(); }
      else baseParts.push(seg);
    }
    return baseParts.join('\\');
  }

  function activeDoc() {
    return state.docs.find((d) => d.key === state.activeKey) || null;
  }

  function fontScale() {
    return clamp(Number(settings.aiReaderFontScale) || 1, 0.85, 1.35);
  }

  function setFontScale(v) {
    settings.aiReaderFontScale = Math.round(clamp(v, 0.85, 1.35) * 100) / 100;
    save('settings');
    if (readerEl) readerEl.style.setProperty('--ai-reader-scale', String(settings.aiReaderFontScale));
    renderSubbar();
  }

  /* ───────────────────────────── Destaque de sintaxe leve e seguro ───────────────────────────── */

  const KW_SETS = {
    js: new Set(['const', 'let', 'var', 'function', 'return', 'if', 'else', 'for', 'while', 'do', 'switch', 'case', 'break', 'continue', 'try', 'catch', 'finally', 'throw', 'new', 'class', 'extends', 'import', 'export', 'from', 'default', 'async', 'await', 'of', 'in', 'typeof', 'instanceof', 'true', 'false', 'null', 'undefined', 'this', 'super', 'interface', 'type', 'enum', 'implements', 'public', 'private', 'readonly']),
    rs: new Set(['fn', 'let', 'mut', 'pub', 'struct', 'enum', 'impl', 'trait', 'for', 'in', 'while', 'loop', 'if', 'else', 'match', 'return', 'use', 'mod', 'crate', 'super', 'self', 'Self', 'where', 'async', 'await', 'move', 'unsafe', 'const', 'static', 'type', 'ref', 'true', 'false', 'Some', 'None', 'Ok', 'Err']),
    py: new Set(['def', 'class', 'return', 'if', 'elif', 'else', 'for', 'while', 'in', 'not', 'and', 'or', 'is', 'import', 'from', 'as', 'try', 'except', 'finally', 'raise', 'with', 'yield', 'lambda', 'pass', 'break', 'continue', 'async', 'await', 'True', 'False', 'None', 'self']),
    sql: new Set(['SELECT', 'FROM', 'WHERE', 'INSERT', 'INTO', 'VALUES', 'UPDATE', 'SET', 'DELETE', 'CREATE', 'TABLE', 'ALTER', 'DROP', 'JOIN', 'LEFT', 'RIGHT', 'INNER', 'OUTER', 'ON', 'GROUP', 'BY', 'ORDER', 'ASC', 'DESC', 'LIMIT', 'AS', 'AND', 'OR', 'NOT', 'NULL', 'IN', 'IS', 'DISTINCT', 'COUNT', 'SUM', 'AVG']),
    sh: new Set(['if', 'then', 'else', 'elif', 'fi', 'for', 'do', 'done', 'while', 'case', 'esac', 'function', 'return', 'export', 'local', 'echo', 'exit', 'true', 'false']),
  };

  function kwLang(ext) {
    const e = String(ext || '').toLowerCase();
    if (['js', 'mjs', 'cjs', 'jsx', 'ts', 'tsx', 'java', 'cs', 'c', 'cpp', 'cc', 'h', 'hpp', 'go', 'swift', 'kt', 'php', 'lua', 'luau'].includes(e)) return 'js';
    if (e === 'rs') return 'rs';
    if (['py', 'rb'].includes(e)) return 'py';
    if (e === 'sql') return 'sql';
    if (['sh', 'bash', 'zsh', 'ps1', 'bat', 'cmd'].includes(e)) return 'sh';
    return '';
  }

  function highlightLine(line, ext) {
    const e = String(ext || '').toLowerCase();
    if (!line) return ' ';
    if (e === 'json' || e === 'jsonc' || e === 'jsonl') {
      return escHtml(line).replace(
        /(\/\/.*$)|("(?:\\.|[^"\\])*")(\s*:)?|\b(true|false|null)\b|\b(-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)\b/g,
        (m, com, str, colon, kw, num) => {
          if (com) return `<span class="tok-com">${com}</span>`;
          if (str) return colon ? `<span class="tok-key">${str}</span>${colon}` : `<span class="tok-str">${str}</span>`;
          if (kw) return `<span class="tok-kw">${kw}</span>`;
          if (num) return `<span class="tok-num">${num}</span>`;
          return m;
        }
      );
    }
    if (e === 'yaml' || e === 'yml' || e === 'toml' || e === 'ini' || e === 'cfg' || e === 'conf' || e === 'env') {
      return escHtml(line).replace(
        /(#.*$)|^(\s*[\w.-]+)(\s*[:=])|(&quot;(?:\\.|[^&])*?&quot;|&#39;[^&#]*?&#39;|'(?:\\.|[^'\\])*')|\b(true|false|null|yes|no)\b|\b(\d+(?:\.\d+)?)\b/g,
        (m, com, key, sep, str, kw, num) => {
          if (com) return `<span class="tok-com">${com}</span>`;
          if (key) return `<span class="tok-key">${key}</span>${sep}`;
          if (str) return `<span class="tok-str">${str}</span>`;
          if (kw) return `<span class="tok-kw">${kw}</span>`;
          if (num) return `<span class="tok-num">${num}</span>`;
          return m;
        }
      );
    }
    if (e === 'html' || e === 'htm' || e === 'xml' || e === 'svg') {
      return escHtml(line).replace(
        /(&lt;!--[\s\S]*?--&gt;)|(&lt;\/?[a-zA-Z][\w:-]*)|(&quot;[^&]*?&quot;)|(\s[a-zA-Z_:][\w:.-]*)(=)/g,
        (m, com, tag, str, attr, eq) => {
          if (com) return `<span class="tok-com">${com}</span>`;
          if (tag) return `<span class="tok-tag">${tag}</span>`;
          if (str) return `<span class="tok-str">${str}</span>`;
          if (attr) return `<span class="tok-key">${attr}</span>${eq}`;
          return m;
        }
      );
    }
    if (e === 'css' || e === 'scss' || e === 'sass' || e === 'less') {
      return escHtml(line).replace(
        /(\/\*[\s\S]*?\*\/|\/\/.*$)|(&quot;[^&]*?&quot;|'[^']*?')|(--[\w-]+)|([a-z-]+)(\s*:)|(#[0-9a-fA-F]{3,8}\b|\b\d+(?:\.\d+)?(?:px|em|rem|%|vh|vw|s|ms|deg)?\b)/g,
        (m, com, str, v, prop, col, num) => {
          if (com) return `<span class="tok-com">${com}</span>`;
          if (str) return `<span class="tok-str">${str}</span>`;
          if (v) return `<span class="tok-key">${v}</span>`;
          if (prop) return `<span class="tok-key">${prop}</span>${col}`;
          if (num) return `<span class="tok-num">${num}</span>`;
          return m;
        }
      );
    }
    const lang = kwLang(e);
    if (!lang) return escHtml(line);
    const kws = KW_SETS[lang];
    const comRe = (lang === 'py' || lang === 'sh') ? '(#.*$)' : (lang === 'sql' ? '(--.*$)' : '(\\/\\/.*$|\\/\\*[\\s\\S]*?\\*\\/)');
    const re = new RegExp(`${comRe}|(&quot;(?:\\\\.|[^&])*?&quot;|'(?:\\\\.|[^'\\\\])*'|\`(?:\\\\.|[^\`\\\\])*\`)|\\b(\\d+(?:\\.\\d+)?)\\b|\\b([A-Za-z_][A-Za-z0-9_]*)\\b`, 'g');
    return escHtml(line).replace(re, (m, com, str, num, id) => {
      if (com) return `<span class="tok-com">${com}</span>`;
      if (str) return `<span class="tok-str">${str}</span>`;
      if (num) return `<span class="tok-num">${num}</span>`;
      if (id) {
        if (kws.has(id) || (lang === 'sql' && kws.has(id.toUpperCase()))) return `<span class="tok-kw">${id}</span>`;
      }
      return m;
    });
  }

  /* ───────────────────────────── Renderizador Markdown Completo ───────────────────────────── */

  function extractFrontmatter(src) {
    const m = src.match(/^---\r?\n([\s\S]*?)\r?\n---(?:\r?\n|$)/);
    if (!m) return { fm: null, body: src };
    const entries = [];
    for (const line of m[1].split(/\r?\n/)) {
      const kv = line.match(/^\s*([A-Za-z0-9_.-]+)\s*:\s*(.+?)\s*$/);
      if (kv) {
        let val = kv[2].trim();
        if ((val.startsWith('"') && val.endsWith('"')) || (val.startsWith("'") && val.endsWith("'"))) val = val.slice(1, -1);
        entries.push([kv[1], val]);
      }
    }
    return { fm: entries.length ? entries : null, body: src.slice(m[0].length) };
  }

  function splitTableRow(row) {
    let s = String(row || '').trim();
    if (s.startsWith('|')) s = s.slice(1);
    if (s.endsWith('|') && !s.endsWith('\\|')) s = s.slice(0, -1);
    const cells = [];
    let cur = '', inCode = false;
    for (let i = 0; i < s.length; i++) {
      const ch = s[i];
      if (ch === '\\' && s[i + 1] === '|' && !inCode) { cur += '|'; i++; continue; }
      if (ch === '`') inCode = !inCode;
      if (ch === '|' && !inCode) { cells.push(cur.trim()); cur = ''; }
      else cur += ch;
    }
    cells.push(cur.trim());
    return cells;
  }

  function renderDocMarkdown(doc) {
    const raw = String(doc.text || '').replace(/\r\n/g, '\n');
    const { fm, body } = extractFrontmatter(raw);
    const headings = [];
    const slugCounts = new Map();

    const nextSlug = (text) => {
      const base = slugify(text);
      const n = slugCounts.get(base) || 0;
      slugCounts.set(base, n + 1);
      return n ? `${base}-${n}` : base;
    };

    const renderInline = (line) => {
      let s = String(line || '');
      const tokens = [];
      const stash = (html) => `\x00T${tokens.push(html) - 1}\x00`;

      // Inline code
      s = s.replace(/`([^`\n]+)`/g, (_, code) => stash(`<code>${escHtml(code)}</code>`));

      // Images
      s = s.replace(/!\[([^\]]*)\]\((<[^>\n]+>|[^)\n]+)\)/g, (full, alt, targetRaw) => {
        const t = targetRaw.trim().replace(/^<|>$/g, '').trim();
        if (/^https?:\/\//i.test(t) || /^data:image\//i.test(t)) {
          return stash(`<img class="ai-reader-inline-img" src="${escHtml(t)}" alt="${escHtml(alt)}" data-src="${escHtml(t)}" data-source="url" loading="lazy">`);
        }
        const resolved = resolveRelativePath(doc.path, t);
        if (resolved && IMG_EXTS.has(extOf(resolved))) {
          const url = mediaUrl(resolved, doc.rev);
          return stash(`<img class="ai-reader-inline-img" src="${escHtml(url)}" alt="${escHtml(alt)}" data-src="${escHtml(resolved)}" data-source="local" loading="lazy">`);
        }
        return escHtml(full);
      });

      // Links (external, #anchor, local/relative file)
      s = s.replace(/\[([^\]]+)\]\((<[^>\n]+>|[^)\n]+)\)/g, (_, label, targetRaw) => {
        const t = targetRaw.trim().replace(/^<|>$/g, '').trim();
        if (t.startsWith('#')) {
          return stash(`<a href="${escHtml(t)}" data-anchor="${escHtml(t.slice(1))}">${escHtml(label)}</a>`);
        }
        if (/^https?:\/\//i.test(t) && !/\s/.test(t)) {
          return stash(`<a data-href="${escHtml(t)}">${escHtml(label)}</a>`);
        }
        const resolved = resolveRelativePath(doc.path, t);
        if (resolved) {
          return stash(`<a class="ai-file-link" data-path="${escHtml(resolved)}" title="${escHtml(resolved)}">${ICONS.fileText}<span>${escHtml(label)}</span></a>`);
        }
        return escHtml(label);
      });

      // Auto-links http(s)
      s = s.replace(/(^|[\s(])(https?:\/\/[^\s<>)\]]+)/g, (_, pre, url) => `${pre}${stash(`<a data-href="${escHtml(url)}">${escHtml(url)}</a>`)}`);

      s = escHtml(s);
      s = s.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
      s = s.replace(/__([^_]+)__/g, '<strong>$1</strong>');
      s = s.replace(/(^|[^*])\*([^*\n]+)\*/g, '$1<em>$2</em>');
      s = s.replace(/~~([^~]+)~~/g, '<del>$1</del>');
      s = s.replace(/\x00T(\d+)\x00/g, (_, i) => tokens[Number(i)]);
      return s;
    };

    const blocks = [];
    const fenceRe = /```([^\n`]*)\n([\s\S]*?)(```|$)/g;
    let last = 0, m;
    while ((m = fenceRe.exec(body)) !== null) {
      if (m.index > last) blocks.push({ type: 'text', text: body.slice(last, m.index) });
      blocks.push({ type: 'code', lang: (m[1] || '').trim(), code: m[2].replace(/\n$/, '') });
      last = fenceRe.lastIndex;
    }
    if (last < body.length) blocks.push({ type: 'text', text: body.slice(last) });

    let html = '';
    if (fm) {
      html += `<div class="ai-reader-fm">${fm.map(([k, v]) => `<span class="ai-reader-fm-item"><span class="ai-reader-fm-k">${escHtml(k)}</span><span class="ai-reader-fm-v">${escHtml(v)}</span></span>`).join('')}</div>`;
    }

    for (const blk of blocks) {
      if (blk.type === 'code') {
        const lang = blk.lang || '';
        const highlighted = blk.code.split('\n').map((l) => highlightLine(l, lang)).join('\n');
        html += `<div class="ai-codeblock"><div class="ai-code-head"><span>${escHtml(lang || 'código')}</span><button type="button" class="ai-code-copy">${ICONS.copy}<span>Copiar</span></button></div><pre><code class="ai-code-body">${highlighted}</code></pre></div>`;
        continue;
      }

      const lines = blk.text.split('\n');
      let i = 0;
      while (i < lines.length) {
        const line = lines[i];
        if (!line.trim()) { i++; continue; }

        const hm = line.match(/^(#{1,6})\s+(.+?)\s*#*$/);
        if (hm) {
          const level = hm[1].length;
          const rawTitle = hm[2].replace(/`([^`]+)`/g, '$1').replace(/\*\*([^*]+)\*\*/g, '$1').replace(/\[([^\]]+)\]\([^)]+\)/g, '$1').trim();
          const id = nextSlug(rawTitle);
          headings.push({ level, text: rawTitle, id });
          html += `<h${level} id="${escHtml(id)}">${renderInline(hm[2])}</h${level}>`;
          i++;
          continue;
        }

        if (/^(\s*[-*_]\s*){3,}$/.test(line)) { html += '<hr>'; i++; continue; }

        if (line.startsWith('>')) {
          const qLines = [];
          while (i < lines.length && lines[i].startsWith('>')) { qLines.push(lines[i].replace(/^>\s?/, '')); i++; }
          const cm = qLines[0]?.match(/^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*(.*)$/i);
          if (cm) {
            const kind = cm[1].toLowerCase();
            const titles = { note: 'Nota', tip: 'Dica', important: 'Importante', warning: 'Atenção', caution: 'Cuidado' };
            const bLines = cm[2] ? [cm[2], ...qLines.slice(1)] : qLines.slice(1);
            html += `<div class="ai-callout ${kind}"><div class="ai-callout-hd">${titles[kind] || cm[1]}</div><div class="ai-callout-body">${bLines.map(renderInline).join('<br>')}</div></div>`;
          } else {
            html += `<blockquote>${qLines.map(renderInline).join('<br>')}</blockquote>`;
          }
          continue;
        }

        if (line.includes('|') && i + 1 < lines.length && /^\s*\|?[\s:-]+\|[\s|:-]*$/.test(lines[i + 1])) {
          const headers = splitTableRow(line);
          const aligns = splitTableRow(lines[i + 1]).map((c) => {
            const t = c.trim();
            if (t.startsWith(':') && t.endsWith(':')) return 'center';
            if (t.endsWith(':')) return 'right';
            return 'left';
          });
          i += 2;
          const rows = [];
          while (i < lines.length && lines[i].includes('|') && lines[i].trim()) { rows.push(splitTableRow(lines[i])); i++; }
          const th = headers.map((c, ci) => `<th${aligns[ci] !== 'left' ? ` style="text-align:${aligns[ci]}"` : ''}>${renderInline(c)}</th>`).join('');
          const tb = rows.map((r) => `<tr>${headers.map((_, ci) => `<td${aligns[ci] !== 'left' ? ` style="text-align:${aligns[ci]}"` : ''}>${renderInline(r[ci] ?? '')}</td>`).join('')}</tr>`).join('');
          html += `<div class="ai-md-table-wrap"><table><thead><tr>${th}</tr></thead><tbody>${tb}</tbody></table></div>`;
          continue;
        }

        if (/^\s*[-*+]\s+/.test(line)) {
          const items = [];
          while (i < lines.length && /^\s*[-*+]\s+/.test(lines[i])) { items.push(lines[i].replace(/^\s*[-*+]\s+/, '')); i++; }
          const isTask = items.some((it) => /^\[[ xX]\]\s+/.test(it));
          if (isTask) {
            html += `<ul class="ai-task-list">${items.map((it) => {
              const tm = it.match(/^\[([ xX])\]\s+([\s\S]+)$/);
              if (!tm) return `<li>${renderInline(it)}</li>`;
              const done = tm[1].toLowerCase() === 'x';
              return `<li class="ai-task-item${done ? ' done' : ''}"><span class="ai-task-box">${done ? ICONS.check : ''}</span><span class="ai-task-txt">${renderInline(tm[2])}</span></li>`;
            }).join('')}</ul>`;
          } else {
            html += `<ul>${items.map((it) => `<li>${renderInline(it)}</li>`).join('')}</ul>`;
          }
          continue;
        }

        if (/^\s*\d+\.\s+/.test(line)) {
          const items = [];
          while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) { items.push(lines[i].replace(/^\s*\d+\.\s+/, '')); i++; }
          html += `<ol>${items.map((it) => `<li>${renderInline(it)}</li>`).join('')}</ol>`;
          continue;
        }

        const pLines = [];
        while (
          i < lines.length
          && lines[i].trim()
          && !/^(#{1,6}\s|>|\s*[-*+]\s|\s*\d+\.\s)/.test(lines[i])
          && !/^(\s*[-*_]\s*){3,}$/.test(lines[i])
        ) {
          if (lines[i].includes('|') && i + 1 < lines.length && /^\s*\|?[\s:-]+\|[\s|:-]*$/.test(lines[i + 1])) break;
          pLines.push(lines[i]);
          i++;
        }
        if (!pLines.length) {
          html += `<p>${renderInline(lines[i])}</p>`;
          i++;
        } else {
          html += `<p>${pLines.map(renderInline).join('<br>')}</p>`;
        }
      }
    }

    doc.headings = headings;
    return html;
  }

  /* ───────────────────────────── Carregamento de arquivo via /__ai-media/ ───────────────────────────── */

  async function loadDoc(doc, { full = false } = {}) {
    doc.loading = true;
    doc.error = '';
    doc.rev = Date.now();
    renderAll();

    const url = mediaUrl(doc.path, doc.rev);
    try {
      const head = await fetch(url, { method: 'HEAD' });
      if (!head.ok) {
        doc.loading = false;
        doc.error = 'Arquivo não encontrado, movido ou sem permissão de leitura.';
        renderAll();
        return;
      }
      const sizeHdr = Number(head.headers.get('X-File-Size') || head.headers.get('Content-Length') || 0);
      const mtimeHdr = Number(head.headers.get('X-File-Mtime') || 0);
      doc.size = sizeHdr;
      doc.mtime = mtimeHdr;

      if (doc.kind === 'pdf') {
        doc.loading = false;
        doc.truncated = false;
        renderAll();
        return;
      }

      const shouldTruncate = !full && sizeHdr > LARGE_FILE_THRESHOLD;
      const headers = shouldTruncate ? { Range: `bytes=0-${PREVIEW_BYTE_LIMIT - 1}` } : {};
      const res = await fetch(url, { headers });
      if (!res.ok && res.status !== 206) {
        doc.loading = false;
        doc.error = `Não foi possível ler o arquivo (HTTP ${res.status}).`;
        renderAll();
        return;
      }
      doc.text = await res.text();
      doc.truncated = shouldTruncate;
      doc.loading = false;
      renderAll();
      if (state.findOpen && state.findQuery) applyFind();
    } catch (err) {
      doc.loading = false;
      doc.error = `Falha ao carregar arquivo: ${err?.message || 'erro desconhecido'}`;
      renderAll();
    }
  }

  /* ───────────────────────────── Posicionamento & Compositor Nativo ───────────────────────────── */

  function desiredWidth() {
    if (state.expanded) {
      return clamp(Math.round(innerWidth * 0.56), 540, Math.min(1080, innerWidth - 160));
    }
    return clamp(Number(settings.aiReaderWidth) || 580, 360, Math.min(980, innerWidth - 120));
  }

  function syncLayout() {
    if (!readerEl) return;
    const drawer = $('#ai-drawer');
    if (!state.open || !drawer || !drawer.classList.contains('open')) {
      drawer?.classList.remove('has-reader');
      send({ t: 'uiOverlayRect', on: false });
      return;
    }

    const dr = drawer.getBoundingClientRect();
    const floating = !drawer.classList.contains('docked');
    const wantW = desiredWidth();
    const minRightW = 360;
    const availRight = innerWidth - dr.right - 8;

    let left, width, detached = false;
    if (availRight >= minRightW) {
      left = Math.round(dr.right - 1);
      width = Math.round(Math.min(wantW, availRight + 1));
    } else {
      // Janela estreita ou gaveta de IA muito larga: encosta à direita sem sair da tela
      detached = true;
      width = Math.round(clamp(wantW, minRightW, Math.max(minRightW, innerWidth - dr.left - 96)));
      left = Math.round(Math.max(dr.left + 80, innerWidth - width - 8));
    }

    readerEl.style.setProperty('--ai-reader-top', `${Math.round(dr.top)}px`);
    readerEl.style.setProperty('--ai-reader-left', `${left}px`);
    readerEl.style.setProperty('--ai-reader-w', `${width}px`);
    readerEl.style.setProperty('--ai-reader-scale', String(fontScale()));
    readerEl.classList.toggle('floating', floating);
    readerEl.classList.toggle('detached', detached);
    drawer.classList.toggle('has-reader', !detached);

    send({
      t: 'uiOverlayRect',
      on: true,
      x: left,
      y: Math.round(dr.top),
      w: width,
      h: Math.round(dr.height),
    });

    if (typeof syncBlur === 'function') syncBlur(220);
  }

  function scheduleSync() {
    if (syncRaf) return;
    syncRaf = requestAnimationFrame(() => {
      syncRaf = 0;
      syncLayout();
    });
  }

  /* ───────────────────────────── Busca Interna ───────────────────────────── */

  function clearFindHighlights() {
    if (!stageEl) return;
    const marks = stageEl.querySelectorAll('mark.ai-reader-hl');
    for (const m of marks) {
      const p = m.parentNode;
      if (!p) continue;
      p.replaceChild(document.createTextNode(m.textContent || ''), m);
      p.normalize();
    }
    state.findMatches = [];
    state.findIdx = -1;
  }

  function applyFind() {
    clearFindHighlights();
    const q = state.findQuery.trim();
    if (!q || !stageEl) {
      updateFindCount();
      return;
    }
    const scrollEl = stageEl.querySelector('.ai-reader-scroll');
    if (!scrollEl) { updateFindCount(); return; }

    const needle = q.toLowerCase();
    const walker = document.createTreeWalker(scrollEl, NodeFilter.SHOW_TEXT, {
      acceptNode(node) {
        if (!node.nodeValue || !node.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
        const p = node.parentElement;
        if (!p || p.closest('.ai-reader-ln, .ai-code-head, button, script, style')) return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      },
    });
    const textNodes = [];
    let cur;
    while ((cur = walker.nextNode())) textNodes.push(cur);

    const marks = [];
    for (const node of textNodes) {
      const txt = node.nodeValue;
      const low = txt.toLowerCase();
      let idx = low.indexOf(needle);
      if (idx === -1) continue;
      const frag = document.createDocumentFragment();
      let pos = 0;
      while (idx !== -1 && marks.length < 1200) {
        if (idx > pos) frag.append(txt.slice(pos, idx));
        const mk = document.createElement('mark');
        mk.className = 'ai-reader-hl';
        mk.textContent = txt.slice(idx, idx + q.length);
        frag.append(mk);
        marks.push(mk);
        pos = idx + q.length;
        idx = low.indexOf(needle, pos);
      }
      if (pos < txt.length) frag.append(txt.slice(pos));
      node.parentNode.replaceChild(frag, node);
    }

    state.findMatches = marks;
    state.findIdx = marks.length ? 0 : -1;
    if (marks.length) focusMatch(0);
    updateFindCount();
  }

  function focusMatch(idx) {
    const ms = state.findMatches;
    if (!ms.length) return;
    if (state.findIdx >= 0 && ms[state.findIdx]) ms[state.findIdx].classList.remove('cur');
    state.findIdx = ((idx % ms.length) + ms.length) % ms.length;
    const target = ms[state.findIdx];
    target.classList.add('cur');
    target.scrollIntoView({ block: 'center', behavior: 'smooth' });
    updateFindCount();
  }

  function updateFindCount() {
    if (!findCountEl) return;
    if (!state.findQuery.trim()) {
      findCountEl.textContent = '';
      findCountEl.classList.remove('none');
      return;
    }
    const total = state.findMatches.length;
    if (!total) {
      findCountEl.textContent = '0 / 0';
      findCountEl.classList.add('none');
    } else {
      findCountEl.textContent = `${state.findIdx + 1} / ${total}`;
      findCountEl.classList.remove('none');
    }
  }

  function toggleFind(on) {
    const doc = activeDoc();
    if (!doc || doc.kind === 'pdf') return;
    state.findOpen = on == null ? !state.findOpen : !!on;
    if (!state.findOpen) {
      clearFindHighlights();
      state.findQuery = '';
    }
    renderFindBar();
    renderHeader();
    if (state.findOpen) {
      setTimeout(() => { findInputEl?.focus(); findInputEl?.select(); }, 20);
    }
  }

  /* ───────────────────────────── Construção da UI (Design Kit) ───────────────────────────── */

  function ensureDom() {
    if (readerEl) return;
    readerEl = $('#ai-doc-reader');
    if (!readerEl) return;

    const rz = h('div.ai-reader-resize', { title: 'Arraste para redimensionar' });
    rz.addEventListener('pointerdown', (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      rz.setPointerCapture(e.pointerId);
      readerEl.classList.add('resizing');
      const startX = e.clientX;
      const startW = readerEl.getBoundingClientRect().width;
      const mv = (ev) => {
        state.expanded = false;
        settings.aiReaderWidth = Math.round(clamp(startW + (ev.clientX - startX), 360, Math.min(980, innerWidth - 120)));
        syncLayout();
      };
      const up = () => {
        readerEl.classList.remove('resizing');
        rz.removeEventListener('pointermove', mv);
        rz.removeEventListener('pointerup', up);
        rz.removeEventListener('pointercancel', up);
        save('settings');
        syncLayout();
      };
      rz.addEventListener('pointermove', mv);
      rz.addEventListener('pointerup', up);
      rz.addEventListener('pointercancel', up);
    });

    tabsEl = h('div.ai-reader-tabs');
    headEl = h('header.ai-reader-hd');
    subbarEl = h('div.ai-reader-subbar');
    findEl = h('div.ai-reader-find', { style: 'display:none' });
    bannerEl = h('div.ai-reader-banner', { style: 'display:none' });
    stageEl = h('div.ai-reader-stage');
    footEl = h('footer.ai-reader-foot');

    readerEl.replaceChildren(tabsEl, headEl, subbarEl, findEl, bannerEl, stageEl, footEl, rz);

    // Ctrl+F dentro do leitor abre a busca interna do documento
    readerEl.addEventListener('keydown', (e) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
        const doc = activeDoc();
        if (doc && doc.kind !== 'pdf') {
          e.preventDefault();
          e.stopPropagation();
          toggleFind(true);
        }
      }
    });
  }

  function renderTabs() {
    if (!tabsEl) return;
    if (state.docs.length <= 1) {
      tabsEl.replaceChildren();
      return;
    }
    tabsEl.replaceChildren(...state.docs.map((d) => {
      const active = d.key === state.activeKey;
      const tab = h(`div.ai-reader-tab${active ? '.active' : ''}`, {
        title: d.path,
        onclick: () => switchDoc(d.key),
        onauxclick: (e) => { if (e.button === 1) { e.preventDefault(); closeDoc(d.key); } },
      },
        h(`span.ai-reader-tab-dot.${d.kind}`),
        h('span.ai-reader-tab-name', null, d.name),
        h('button.ai-reader-tab-x', {
          type: 'button',
          title: 'Fechar aba',
          onclick: (e) => { e.stopPropagation(); closeDoc(d.key); },
        }, svg(ICONS.x)),
      );
      return tab;
    }));
  }

  function renderHeader() {
    if (!headEl) return;
    const doc = activeDoc();
    if (!doc) { headEl.replaceChildren(); return; }

    const ico = doc.kind === 'code' ? ICONS.code : ICONS.fileText;
    const extBadge = (doc.ext || doc.kind || 'TXT').toUpperCase();
    const metaParts = [extBadge];
    if (doc.size != null && !doc.loading) metaParts.push(fmtSize(doc.size));
    if (doc.kind !== 'pdf' && doc.text != null && !doc.loading) {
      const lines = doc.text ? doc.text.split(/\r?\n/).length : 0;
      metaParts.push(`${lines.toLocaleString('pt-BR')} ${lines === 1 ? 'linha' : 'linhas'}`);
      if (doc.kind === 'md' || doc.kind === 'txt') {
        const words = (doc.text.trim().match(/\S+/g) || []).length;
        if (words >= 80) metaParts.push(`${Math.max(1, Math.round(words / 220))} min`);
      }
    }
    if (doc.mtime) metaParts.push(fmtMtime(doc.mtime));

    const acts = [];
    if (doc.kind !== 'pdf') {
      acts.push(UI.iconButton(ICONS.search, {
        label: 'Buscar no arquivo (Ctrl+F)',
        active: state.findOpen,
        onClick: () => toggleFind(),
      }));
    }
    acts.push(UI.iconButton(ICONS.rotateCw, {
      label: 'Recarregar do disco',
      onClick: () => loadDoc(doc, { full: !doc.truncated }),
    }));
    if (doc.kind !== 'pdf' && doc.text != null) {
      acts.push(UI.iconButton(ICONS.copy, {
        label: 'Copiar conteúdo',
        onClick: () => {
          navigator.clipboard?.writeText(doc.text || '');
          toast('Conteúdo copiado');
        },
      }));
    }
    acts.push(UI.iconButton(ICONS.folder, {
      label: 'Mostrar na pasta',
      onClick: () => send({ t: 'revealPath', path: doc.path }),
    }));
    acts.push(UI.iconButton(ICONS.externalLink, {
      label: 'Abrir no aplicativo padrão',
      onClick: () => send({ t: 'openPath', path: doc.path }),
    }));
    acts.push(h('span.ai-reader-sep'));
    acts.push(UI.iconButton(state.expanded ? ICONS.minimize : ICONS.maximize, {
      label: state.expanded ? 'Restaurar largura' : 'Expandir leitor',
      active: state.expanded,
      onClick: () => {
        state.expanded = !state.expanded;
        syncLayout();
        renderHeader();
      },
    }));
    acts.push(UI.iconButton(ICONS.x, {
      label: 'Fechar leitor (Esc)',
      onClick: () => close(),
    }));

    headEl.replaceChildren(
      h('div.ai-reader-id', null,
        h(`span.ai-reader-badge.${doc.kind}`, null, svg(ico)),
        h('div.ai-reader-titles', null,
          h('div.ai-reader-name', { title: doc.path }, doc.name),
          h('div.ai-reader-meta', null, metaParts.join(' · ')),
        ),
      ),
      h('div.ai-reader-acts', null, ...acts),
    );
  }

  function renderSubbar() {
    if (!subbarEl) return;
    const doc = activeDoc();
    if (!doc || doc.loading || doc.error || doc.kind === 'pdf') {
      subbarEl.replaceChildren();
      return;
    }

    const left = [];
    const right = [];

    if (doc.kind === 'md') {
      left.push(UI.seg([['render', 'Leitura'], ['raw', 'Código']], doc.mode, (v) => {
        doc.mode = v;
        renderSubbar();
        renderStage();
        if (state.findOpen && state.findQuery) applyFind();
      }, { size: 'sm' }));
      if (doc.mode === 'render' && (doc.headings?.length || 0) >= 2) {
        left.push(UI.button('Sumário', {
          size: 'sm',
          variant: doc.tocOpen ? '' : 'ghost',
          icon: ICONS.panelLeft,
          title: 'Mostrar/ocultar sumário',
          onClick: () => {
            doc.tocOpen = !doc.tocOpen;
            renderSubbar();
            renderStage();
          },
        }));
      }
    } else if (doc.kind === 'txt') {
      left.push(UI.seg([['prose', 'Leitura'], ['raw', 'Texto puro']], doc.mode, (v) => {
        doc.mode = v;
        renderSubbar();
        renderStage();
        if (state.findOpen && state.findQuery) applyFind();
      }, { size: 'sm' }));
    } else if (doc.kind === 'sheet') {
      left.push(UI.seg([['table', 'Tabela'], ['raw', 'Bruto']], doc.mode, (v) => {
        doc.mode = v;
        renderSubbar();
        renderStage();
        if (state.findOpen && state.findQuery) applyFind();
      }, { size: 'sm' }));
    } else if (doc.kind === 'code' && (doc.ext === 'json' || doc.ext === 'jsonc')) {
      left.push(UI.seg([['pretty', 'Formatado'], ['raw', 'Original']], doc.prettyJson ? 'pretty' : 'raw', (v) => {
        doc.prettyJson = v === 'pretty';
        renderStage();
        if (state.findOpen && state.findQuery) applyFind();
      }, { size: 'sm' }));
    }

    const isCodeView = doc.mode === 'raw' || (doc.kind === 'code' && doc.mode !== 'prose');
    if (isCodeView) {
      right.push(UI.button(doc.wrap ? 'Quebra: On' : 'Quebra: Off', {
        size: 'sm',
        variant: 'ghost',
        title: 'Alternar quebra automática de linha',
        onClick: () => {
          doc.wrap = !doc.wrap;
          renderSubbar();
          stageEl?.querySelector('.ai-reader-code-wrap')?.classList.toggle('wrap', doc.wrap);
        },
      }));
      right.push(UI.button('Linhas', {
        size: 'sm',
        variant: doc.lineNums ? '' : 'ghost',
        icon: ICONS.hash,
        title: 'Mostrar/ocultar números de linha',
        onClick: () => {
          doc.lineNums = !doc.lineNums;
          renderSubbar();
          stageEl?.querySelector('.ai-reader-code-wrap')?.classList.toggle('no-ln', !doc.lineNums);
        },
      }));
    }

    if (doc.kind !== 'sheet' || doc.mode === 'raw') {
      const pct = Math.round(fontScale() * 100);
      right.push(h('div.ai-reader-zoom', null,
        UI.iconButton(ICONS.minus, { label: 'Diminuir fonte', onClick: () => setFontScale(fontScale() - 0.1) }),
        h('span.ai-reader-zoom-val', { title: 'Clique para resetar (100%)', onclick: () => setFontScale(1) }, `${pct}%`),
        UI.iconButton(ICONS.plus, { label: 'Aumentar fonte', onClick: () => setFontScale(fontScale() + 0.1) }),
      ));
    }

    subbarEl.replaceChildren(
      h('div.ai-reader-sub-l', null, ...left),
      h('div.ai-reader-sub-r', null, ...right),
    );
  }

  function renderFindBar() {
    if (!findEl) return;
    if (!state.findOpen) {
      findEl.style.display = 'none';
      findEl.replaceChildren();
      findInputEl = null;
      findCountEl = null;
      return;
    }
    findEl.style.display = 'flex';
    const fld = UI.field({
      placeholder: 'Buscar no documento…',
      value: state.findQuery,
      icon: ICONS.search,
      onInput: (val) => {
        state.findQuery = val;
        applyFind();
      },
      onEnter: () => focusMatch(state.findIdx + 1),
    });
    findInputEl = fld.querySelector('input');
    findInputEl.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); toggleFind(false); }
      else if (e.key === 'Enter' && e.shiftKey) { e.preventDefault(); focusMatch(state.findIdx - 1); }
    });
    findCountEl = h('span.ai-reader-find-count');
    findEl.replaceChildren(
      fld,
      findCountEl,
      UI.iconButton(ICONS.chevronUp, { label: 'Anterior (Shift+Enter)', onClick: () => focusMatch(state.findIdx - 1) }),
      UI.iconButton(ICONS.chevronDown, { label: 'Próximo (Enter)', onClick: () => focusMatch(state.findIdx + 1) }),
      UI.iconButton(ICONS.x, { label: 'Fechar busca (Esc)', onClick: () => toggleFind(false) }),
    );
    updateFindCount();
  }

  function renderBanner() {
    if (!bannerEl) return;
    const doc = activeDoc();
    if (!doc || !doc.truncated || doc.loading || doc.error) {
      bannerEl.style.display = 'none';
      bannerEl.replaceChildren();
      return;
    }
    bannerEl.style.display = 'flex';
    bannerEl.replaceChildren(
      h('span', null, `Arquivo grande (${fmtSize(doc.size)}) · exibindo primeiros ${fmtSize(PREVIEW_BYTE_LIMIT)}.`),
      h('div.ai-reader-banner-acts', null,
        UI.button('Carregar tudo', { size: 'sm', variant: 'ghost', onClick: () => loadDoc(doc, { full: true }) }),
        UI.button('Abrir externo', { size: 'sm', onClick: () => send({ t: 'openPath', path: doc.path }) }),
      ),
    );
  }

  function buildCodeEl(text, doc) {
    let content = text || '';
    if (doc.kind === 'code' && (doc.ext === 'json' || doc.ext === 'jsonc') && doc.prettyJson) {
      try { content = JSON.stringify(JSON.parse(content), null, 2); } catch {}
    }
    const wrap = h(`div.ai-reader-code-wrap${doc.wrap ? '.wrap' : ''}${doc.lineNums ? '' : '.no-ln'}`);
    const lines = content.replace(/\r\n/g, '\n').split('\n');
    const frag = document.createDocumentFragment();
    for (let i = 0; i < lines.length; i++) {
      const row = document.createElement('div');
      row.className = 'ai-reader-code-line';
      const ln = document.createElement('span');
      ln.className = 'ai-reader-ln';
      ln.textContent = String(i + 1);
      const code = document.createElement('span');
      code.className = 'ai-reader-code-txt';
      code.innerHTML = highlightLine(lines[i], doc.ext);
      row.append(ln, code);
      frag.append(row);
    }
    wrap.append(frag);
    return wrap;
  }

  function renderStage() {
    if (!stageEl) return;
    const doc = activeDoc();
    if (!doc) { stageEl.replaceChildren(); return; }

    if (doc.loading) {
      stageEl.replaceChildren(
        h('div.ai-reader-state', null,
          h('span.ai-spinner'),
          h('div.ai-reader-state-title', null, `Carregando ${doc.name}…`),
        ),
      );
      return;
    }

    if (doc.error) {
      stageEl.replaceChildren(
        h('div.ai-reader-state', null,
          h('div.ai-reader-state-ico', null, svg(ICONS.fileText)),
          h('div.ai-reader-state-title', null, 'Não foi possível abrir o arquivo'),
          h('div.ai-reader-state-sub', null, doc.error),
          h('div.ai-reader-state-acts', null,
            UI.button('Tentar novamente', { size: 'sm', icon: ICONS.rotateCw, onClick: () => loadDoc(doc) }),
            UI.button('Mostrar na pasta', { size: 'sm', variant: 'ghost', icon: ICONS.folder, onClick: () => send({ t: 'revealPath', path: doc.path }) }),
          ),
        ),
      );
      return;
    }

    if (doc.kind === 'pdf') {
      const url = `${mediaUrl(doc.path, doc.rev)}#navpanes=0&view=FitH`;
      const frame = h('iframe.ai-reader-pdf', {
        src: url,
        title: doc.name,
      });
      stageEl.replaceChildren(h('div.ai-reader-pdf-wrap', null, frame));
      return;
    }

    if (!doc.text || !doc.text.length) {
      stageEl.replaceChildren(
        h('div.ai-reader-state', null,
          h('div.ai-reader-state-ico', null, svg(ICONS.fileText)),
          h('div.ai-reader-state-title', null, 'Arquivo vazio'),
          h('div.ai-reader-state-sub', null, doc.path),
        ),
      );
      return;
    }

    const scrollEl = h('div.ai-reader-scroll');
    let tocEl = null;

    if (doc.kind === 'md' && doc.mode === 'render') {
      const mdEl = h('article.ai-reader-md-wrap.ai-md');
      mdEl.innerHTML = renderDocMarkdown(doc);

      // Tabelas interativas via AiRich (se disponível)
      if (typeof AiRich !== 'undefined' && typeof AiRich.enhanceTableWrap === 'function') {
        for (const tw of mdEl.querySelectorAll('.ai-md-table-wrap')) {
          AiRich.enhanceTableWrap(tw, { title: doc.name });
        }
      }

      // Interações dentro do Markdown
      for (const a of mdEl.querySelectorAll('a[data-href]')) {
        a.addEventListener('click', (e) => {
          e.preventDefault();
          if (a.dataset.href && typeof newTab === 'function') newTab(a.dataset.href);
        });
      }
      for (const a of mdEl.querySelectorAll('a[data-anchor]')) {
        a.addEventListener('click', (e) => {
          e.preventDefault();
          const target = mdEl.querySelector(`#${CSS.escape(a.dataset.anchor)}`);
          target?.scrollIntoView({ behavior: 'smooth', block: 'start' });
        });
      }
      for (const a of mdEl.querySelectorAll('a[data-path]')) {
        a.addEventListener('click', (e) => {
          e.preventDefault();
          const p = a.dataset.path;
          if (!p) return;
          if (canOpen(p)) open(p);
          else send({ t: 'openPath', path: p });
        });
      }
      for (const img of mdEl.querySelectorAll('img.ai-reader-inline-img')) {
        img.addEventListener('click', () => {
          if (typeof state.hooks.openLightbox === 'function') {
            const src = img.dataset.src || img.src;
            const source = img.dataset.source || 'url';
            state.hooks.openLightbox([{
              id: 'reader_img',
              source,
              src,
              url: img.src,
              caption: img.alt || baseName(src),
              name: baseName(src),
            }], 0);
          }
        });
      }
      for (const btn of mdEl.querySelectorAll('.ai-code-copy')) {
        btn.addEventListener('click', () => {
          const code = btn.closest('.ai-codeblock')?.querySelector('.ai-code-body')?.textContent || '';
          navigator.clipboard?.writeText(code);
          btn.classList.add('copied');
          const sp = btn.querySelector('span');
          if (sp) sp.textContent = 'Copiado';
          setTimeout(() => { btn.classList.remove('copied'); if (sp) sp.textContent = 'Copiar'; }, 1400);
        });
      }

      scrollEl.append(mdEl);

      // Sumário (TOC)
      if (doc.tocOpen && doc.headings.length >= 2) {
        const items = doc.headings.map((hd) =>
          h(`button.ai-reader-toc-item.l${hd.level}`, {
            type: 'button',
            dataset: { hid: hd.id },
            title: hd.text,
            onclick: () => {
              const t = mdEl.querySelector(`#${CSS.escape(hd.id)}`);
              t?.scrollIntoView({ behavior: 'smooth', block: 'start' });
            },
          }, hd.text),
        );
        tocEl = h('nav.ai-reader-toc', { 'aria-label': 'Sumário' },
          h('div.ai-reader-toc-hd', null, 'Sumário'),
          ...items,
        );
        scrollEl.addEventListener('scroll', () => {
          doc.scrollTop = scrollEl.scrollTop;
          const top = scrollEl.scrollTop + 48;
          let curId = doc.headings[0]?.id;
          for (const hd of doc.headings) {
            const el = mdEl.querySelector(`#${CSS.escape(hd.id)}`);
            if (el && el.offsetTop <= top) curId = hd.id;
          }
          for (const b of items) b.classList.toggle('active', b.dataset.hid === curId);
        }, { passive: true });
      }
    } else if (doc.kind === 'txt' && doc.mode === 'prose') {
      scrollEl.append(h('div.ai-reader-prose', null, doc.text));
    } else if (doc.kind === 'sheet' && doc.mode === 'table' && typeof AiRich !== 'undefined' && typeof AiRich.createSpreadsheetCard === 'function') {
      const card = AiRich.createSpreadsheetCard({
        raw: doc.text,
        sep: doc.ext === 'tsv' ? '\t' : null,
        title: doc.name,
      }, {});
      scrollEl.append(h('div.ai-reader-sheet-wrap', null, card));
    } else {
      scrollEl.append(buildCodeEl(doc.text, doc));
    }

    scrollEl.addEventListener('scroll', () => { doc.scrollTop = scrollEl.scrollTop; }, { passive: true });
    stageEl.replaceChildren(...(tocEl ? [tocEl, scrollEl] : [scrollEl]));
    if (doc.scrollTop > 0) scrollEl.scrollTop = doc.scrollTop;
  }

  function renderFooter() {
    if (!footEl) return;
    const doc = activeDoc();
    if (!doc) { footEl.replaceChildren(); return; }
    const rightInfo = doc.kind === 'pdf'
      ? 'PDF nativo'
      : (doc.text != null ? `${(doc.text.length).toLocaleString('pt-BR')} caracteres` : '');
    footEl.replaceChildren(
      h('span.ai-reader-foot-path', {
        title: `${doc.path}\nClique para copiar caminho`,
        onclick: () => {
          navigator.clipboard?.writeText(doc.path);
          toast('Caminho copiado');
        },
      }, doc.path),
      h('span.ai-reader-foot-stat', null, rightInfo),
    );
  }

  function syncActivePillHighlight() {
    const cur = state.open ? state.activeKey : '';
    const drawer = $('#ai-drawer');
    if (!drawer) return;
    for (const el of drawer.querySelectorAll('.reader-active')) el.classList.remove('reader-active');
    if (!cur) return;
    for (const el of drawer.querySelectorAll('.ai-ref-pill.path[data-path], .ai-file-link[data-path], .ai-doc-pill[data-path]')) {
      const raw = el.dataset.path;
      const p = raw && typeof state.hooks.resolvePath === 'function' ? state.hooks.resolvePath(raw) : raw;
      if (p && docKey(p) === cur) el.classList.add('reader-active');
    }
  }

  function renderAll() {
    renderTabs();
    renderHeader();
    renderBanner();
    renderStage();
    renderSubbar();
    renderFindBar();
    renderFooter();
    syncActivePillHighlight();
  }

  /* ───────────────────────────── API Pública ───────────────────────────── */

  function open(rawPath, opts = {}) {
    const clean = normPath(rawPath);
    const kind = classify(clean);
    if (!clean || !kind) return false;

    ensureDom();
    if (!readerEl) return false;

    const key = docKey(clean);
    let doc = state.docs.find((d) => d.key === key);
    const isNew = !doc;
    if (!doc) {
      doc = {
        key,
        path: clean,
        name: baseName(clean),
        ext: extOf(clean),
        kind,
        mode: kind === 'md' ? 'render' : (kind === 'txt' ? 'prose' : (kind === 'sheet' ? 'table' : 'raw')),
        text: null,
        size: null,
        mtime: 0,
        truncated: false,
        loading: true,
        error: '',
        rev: Date.now(),
        headings: [],
        tocOpen: false,
        scrollTop: 0,
        wrap: kind === 'txt' || kind === 'md' || ['log', 'json', 'yaml', 'yml'].includes(extOf(clean)),
        lineNums: true,
        prettyJson: true,
      };
      state.docs.push(doc);
      // Limite gentil de 12 abas abertas no leitor
      if (state.docs.length > 12) state.docs.shift();
    }

    const wasOpen = state.open;
    state.activeKey = key;
    state.open = true;
    state.findOpen = false;
    state.findQuery = '';

    readerEl.classList.add('open');
    syncLayout();
    if (!wasOpen) Sound.play('open');
    else Sound.play('click');

    if (isNew || opts.reload || doc.error) {
      loadDoc(doc);
    } else {
      renderAll();
    }

    requestAnimationFrame(() => syncLayout());
    setTimeout(() => syncLayout(), 240);
    return true;
  }

  function switchDoc(key) {
    if (!state.docs.some((d) => d.key === key)) return;
    state.activeKey = key;
    state.findOpen = false;
    state.findQuery = '';
    Sound.play('click');
    renderAll();
  }

  function closeDoc(key) {
    const idx = state.docs.findIndex((d) => d.key === key);
    if (idx === -1) return;
    state.docs.splice(idx, 1);
    if (!state.docs.length) {
      close();
      return;
    }
    if (state.activeKey === key) {
      state.activeKey = state.docs[Math.min(idx, state.docs.length - 1)].key;
    }
    Sound.play('click');
    renderAll();
  }

  function close({ silent = false } = {}) {
    if (!state.open) return;
    state.open = false;
    state.findOpen = false;
    state.findQuery = '';
    state.expanded = false;
    clearFindHighlights();
    readerEl?.classList.remove('open');
    $('#ai-drawer')?.classList.remove('has-reader');
    send({ t: 'uiOverlayRect', on: false });
    syncActivePillHighlight();
    if (!silent) Sound.play('shut');
    if (typeof syncBlur === 'function') syncBlur(220);
  }

  function handleEscape() {
    if (!state.open) return false;
    if (state.findOpen) { toggleFind(false); return true; }
    close();
    return true;
  }

  function configure(hooks = {}) {
    state.hooks = { ...state.hooks, ...hooks };
  }

  addEventListener('resize', () => {
    if (state.open) scheduleSync();
  });

  return {
    canOpen,
    open,
    close,
    openFind: () => toggleFind(true),
    handleEscape,
    syncLayout: scheduleSync,
    configure,
    isOpen: () => state.open,
    activePath: () => activeDoc()?.path || '',
  };
})();

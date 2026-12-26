// Runs in the page's own world on the value returned by `eval`. Turns it into something that fits in JSON.
async function (forFile) {
  const LIMIT = 64 * 1024 * 1024;
  const v = await this;
  const tag = x => Object.prototype.toString.call(x).slice(8, -1);
  const kind = tag(v);
  let blob = null;
  if (kind === 'Blob' || kind === 'File') blob = v;
  else if (kind === 'Response') blob = await v.blob();
  else if (kind === 'ArrayBuffer') blob = new Blob([v]);
  // Uma vista de memória compartilhada (WASM com threads) precisa de cópia antes de virar Blob.
  else if (ArrayBuffer.isView(v)) blob = new Blob([tag(v.buffer) === 'SharedArrayBuffer' ? new Uint8Array(v.buffer, v.byteOffset, v.byteLength).slice() : v]);
  if (blob) {
    if (blob.size > LIMIT) throw new Error('Resultado de ' + blob.size + ' bytes. O limite é 64 MB.');
    if (!forFile) return { kind: 'json', data: JSON.stringify({ type: kind, bytes: blob.size, mime: blob.type }), binary: true };
    if (!blob.size) return { kind: 'bytes', data: '' };
    const url = await new Promise((ok, no) => {
      const r = new FileReader();
      r.onload = () => ok(r.result);
      r.onerror = () => no(r.error);
      r.readAsDataURL(blob);
    });
    return { kind: 'bytes', data: url.slice(url.indexOf(',') + 1) };
  }
  if (typeof v === 'string') return { kind: 'text', data: v };
  if (v === undefined) return { kind: 'none' };
  if (typeof v === 'function' || typeof v === 'symbol' || typeof v === 'bigint') return { kind: 'text', data: String(v) };
  const isNode = x => !!x && typeof x === 'object' && typeof x.nodeType === 'number' && typeof x.nodeName === 'string';
  if (isNode(v)) return { kind: 'text', data: v.outerHTML ?? v.documentElement?.outerHTML ?? v.textContent ?? v.nodeName };
  if (v instanceof Error) return { kind: 'text', data: String(v.stack || v) };
  const plain = seen => (_, x) => {
    if (typeof x === 'bigint') return x.toString() + 'n';
    if (typeof x === 'function') return '[função ' + (x.name || 'anônima') + ']';
    if (!x || typeof x !== 'object') return x;
    if (isNode(x)) return '<' + x.nodeName.toLowerCase() + '>';
    if (x instanceof Error) return String(x);
    if (seen) {
      if (seen.has(x)) return '[repetido]';
      seen.add(x);
    }
    const t = tag(x);
    if (t === 'Map') return Array.from(x);
    if (t === 'Set' || t === 'NodeList' || t === 'HTMLCollection') return Array.from(x);
    return x;
  };
  let data;
  try { data = JSON.stringify(v, plain(null)); }
  catch { data = JSON.stringify(v, plain(new WeakSet())); }
  return data === undefined ? { kind: 'none' } : { kind: 'json', data };
}

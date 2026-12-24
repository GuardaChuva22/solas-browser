'use strict';
/* ═══════════════════════════ Solas — faixa do endereço dos pop-ups ═══════════════════════════
 * O Rust manda o endereço confirmado pelo motor: pop.set({ url, cfg }).
 */
window.pop = {
  set({ url, cfg }) {
    const dark = cfg?.dark !== false;
    document.documentElement.className = body.className = dark ? 'dark' : 'light';
    let u = null;
    try { u = new URL(url); } catch { /* vazio */ }
    const web = !!u && /^https?:$/.test(u.protocol);
    const local = web && /^(localhost|127\.0\.0\.1|\[::1\])$/.test(u.hostname);
    const bad = web && u.protocol === 'http:' && !local;
    $('#pop').classList.toggle('bad', bad);
    $('.pp-warn').hidden = !bad;
    $('.pp-ico').innerHTML = bad ? ICONS.triangleAlert : web && !local ? ICONS.lock : ICONS.globe;
    $('.pp-host bdi').textContent = web ? u.host : url || 'about:blank';
    $('.pp-path').textContent = web && u.pathname !== '/' ? u.pathname : '';
    $('#pop').title = url || '';
  },
};
send({ t: 'hello' });

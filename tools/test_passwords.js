// node tools/test_passwords.js [pasta-para-prints]
// Roda src/tab_passwords.js num Chrome headless, com perfil temporário e um chrome.webview de mentira.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs'), os = require('node:os'), path = require('node:path'), http = require('node:http');
const { spawn } = require('node:child_process');
const exe = ['C:/Program Files/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe'].find(fs.existsSync);
const shots = process.argv[2];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const TAB = fs.readFileSync(path.join(__dirname, '../src/tab_passwords.js'), 'utf8');
const MOCK = `(()=>{const l=[];window.__sent=[];window.chrome=window.chrome||{};chrome.webview={postMessage:m=>__sent.push(m),addEventListener:(t,f)=>l.push(f)};window.__recv=m=>l.forEach(f=>f({data:m}))})();`;
const login = '<form id=f action="/login"><input name=email type=email id=u><input type=password id=p autocomplete=current-password><button id=go>Entrar</button></form>';
const PAGES = {
  '/login': login,
  '/spa': login + '<script nonce=x>f.addEventListener("submit",()=>setTimeout(()=>f.remove(),200))</script>',
  '/eye': login + '<button id=eye type=button>Mostrar senha</button><script nonce=x>eye.onclick=()=>p.type="text"</script>',
  '/signin': '<form><input id=u name=identifier autocomplete=username type=email><button id=go type=button>Avançar</button></form>',
  '/news': '<form action="/newsletter"><input id=u type=email name=email><button id=go type=button>Assinar</button></form>',
  '/change': '<form><input type=password id=a><input type=password id=b><input type=password id=c><button id=go>Alterar senha</button></form>',
  '/otp': '<form>' + '<input class=o maxlength=1 inputmode=numeric style="width:30px">'.repeat(6) + '</form>',
  '/shadow': '<x-l></x-l><script nonce=x>const mk=(t,i)=>{const d=document.createElement("div");d.attachShadow({mode:"open"}).innerHTML=`<input type=${t} id=${i} name=${i=="u"?"username":"pw"}>`;return d};const r=document.querySelector("x-l").attachShadow({mode:"open"});window.U=mk("text","u");window.P=mk("password","p");r.append(U,P)</script>',
};
(async () => {
  const srv = http.createServer((q, r) => {
    const tt = q.url === '/shadow' ? '' : ";require-trusted-types-for 'script'";
    r.setHeader('Content-Security-Policy', `default-src 'none';script-src 'nonce-x';style-src-attr 'unsafe-inline'${tt}`);
    r.setHeader('Content-Type', 'text/html; charset=utf-8'); r.end('<!doctype html><title>t</title><body style="padding:40px">' + (PAGES[q.url] || 'ok') + '<script nonce=x>addEventListener("submit",e=>e.preventDefault())</script>');
  }).listen(0, '127.0.0.1');
  await new Promise((r) => srv.once('listening', r));
  const base = `http://127.0.0.1:${srv.address().port}`;
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'solas-pw-'));
  const ch = spawn(exe, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${dir}`, '--no-first-run', '--disable-background-timer-throttling', '--disable-renderer-backgrounding', '--disable-backgrounding-occluded-windows', '--window-size=900,600', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
  try {
    const ws = await new Promise((res, rej) => { let b = ''; ch.stderr.on('data', (d) => { b += d; const m = /ws:\/\/\S+/.exec(b); if (m) res(m[0]); }); setTimeout(() => rej(new Error('Chrome não abriu')), 15000).unref(); });
    const port = new URL(ws).port;
    // Uma aba por caso, todas ao mesmo tempo.
    const page = async (url) => {
      const t = await (await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: 'PUT' })).json();
      const s = new WebSocket(t.webSocketDebuggerUrl); await new Promise((r) => { s.onopen = r; });
      let n = 0; const wait = new Map();
      s.onmessage = (e) => { const m = JSON.parse(e.data); if (m.id) { wait.get(m.id)(m); wait.delete(m.id); } };
      const cmd = (method, params = {}) => new Promise((r) => { wait.set(++n, r); s.send(JSON.stringify({ id: n, method, params })); });
      const ev = async (x) => { const r = (await cmd('Runtime.evaluate', { expression: x, returnByValue: true, awaitPromise: true, userGesture: true })).result; if (r.exceptionDetails) throw new Error(url + ': ' + (r.exceptionDetails.exception?.description || r.exceptionDetails.text)); return r.result.value; };
      await cmd('Page.enable'); await cmd('Emulation.setFocusEmulationEnabled', { enabled: true });
      await cmd('Page.addScriptToEvaluateOnNewDocument', { source: MOCK + TAB });
      await cmd('Page.navigate', { url: base + url });
      // 'page' sai 1,2 s depois do load: a essa altura a varredura inicial já rodou.
      const until = async (x) => { for (let i = 0; i < 100; i++) { if (await ev(x).catch(() => false)) return; await sleep(100); } throw new Error(url + ': esperei demais por ' + x); };
      await until(`location.pathname===${JSON.stringify(url)}&&__sent.some(m=>m.t==='page')`);
      const key = async (k) => { for (const type of ['rawKeyDown', 'keyUp']) await cmd('Input.dispatchKeyEvent', { type, key: k, code: k, windowsVirtualKeyCode: { ArrowDown: 40, Enter: 13, Escape: 27 }[k] }); };
      const sent = (t) => ev(`JSON.stringify(__sent.filter(m=>m.t===${JSON.stringify(t)}))`).then(JSON.parse);
      const shot = async (f) => { if (shots) fs.writeFileSync(path.join(shots, f), Buffer.from((await cmd('Page.captureScreenshot')).result.data, 'base64')); };
      return { ev, key, sent, shot, until };
    };
    const items = '[{id:"1",user:"caio@x.com",sub:"Site"},{id:"2",user:"outra@x.com",sub:"Site"}]';
    const tests = {
      async 'preenche ao abrir e abre o menu (CSP + Trusted Types)'() {
        const t = await page('/login');
        assert.equal((await t.sent('scan')).length, 1);
        await t.ev('u.focus()'); assert.equal((await t.sent('q')).length, 1);
        await t.ev(`__recv({solasPw:'list',items:${items},accent:'#7c9cff'})`); await sleep(250); await t.shot('menu.png');
        await t.key('ArrowDown'); await t.key('ArrowDown'); await t.key('Enter');
        assert.deepEqual((await t.sent('pick')).map((m) => [m.id, m.pw]), [['2', true]]);
        await t.ev(`__recv({solasPw:'fill',user:'a@x.com',pass:'s',auto:true})`);
        assert.equal(await t.ev('u.value+"|"+p.value'), 'a@x.com|s');
        await t.ev(`__recv({solasPw:'fill',user:'b@x.com',pass:'z',auto:true})`);
        assert.equal(await t.ev('u.value+"|"+p.value'), 'a@x.com|s', 'auto não troca o que já está escrito');
      },
      async 'login que deu certo avisa; o que falhou não'() {
        const [a, b] = await Promise.all([page('/spa'), page('/login')]);
        for (const t of [a, b]) await t.ev('u.value="c@x.com";p.value="1";go.click()');
        await sleep(2600);
        assert.deepEqual((await a.sent('sub')).map((m) => [m.user, m.pass]), [['c@x.com', '1']]);
        assert.equal((await a.sent('ok')).length, 1);
        assert.equal((await b.sent('sub')).length, 1); assert.equal((await b.sent('ok')).length, 0);
      },
      async 'mostrar a senha não conta como envio'() {
        const t = await page('/eye'); await t.ev('p.value="1";eye.click()'); await sleep(1500);
        assert.equal((await t.sent('sub')).length, 0); assert.equal((await t.sent('ok')).length, 0);
      },
      async 'etapa só de usuário; newsletter fica quieta'() {
        const [a, b] = await Promise.all([page('/signin'), page('/news')]);
        assert.deepEqual((await a.sent('scan')).map((m) => m.pw), [false]);
        await a.ev('u.value="c@x.com";go.click()'); assert.equal((await a.sent('user'))[0].user, 'c@x.com');
        await b.ev('u.focus()'); assert.equal((await b.sent('scan')).length + (await b.sent('q')).length, 0);
      },
      async 'troca de senha manda a antiga e a nova'() {
        const t = await page('/change'); assert.equal((await t.sent('scan')).length, 0);
        await t.ev('a.value="velha";b.value=c.value="nova";go.click()');
        assert.deepEqual((await t.sent('sub')).map((m) => [m.pass, m.old, m.nw]), [['nova', 'velha', true]]);
        await t.until(`__sent.some(m=>m.t==='ok')`);
      },
      async 'código 2FA em seis caixas'() {
        const t = await page('/otp'); await t.ev('document.querySelector(".o").focus()');
        assert.equal((await t.sent('q'))[0].otp, 1);
        await t.ev(`__recv({solasPw:'otp',code:'123456'})`);
        assert.equal(await t.ev('[...document.querySelectorAll(".o")].map(e=>e.value).join("")'), '123456');
      },
      async 'campos em shadow DOM'() {
        const t = await page('/shadow'); await t.ev('U.shadowRoot.querySelector("input").focus()');
        assert.equal((await t.sent('q')).length, 1);
        await t.ev(`__recv({solasPw:'fill',user:'a',pass:'s'})`);
        assert.equal(await t.ev('U.shadowRoot.querySelector("input").value+P.shadowRoot.querySelector("input").value'), 'as');
      },
    };
    const res = await Promise.allSettled(Object.values(tests).map((f) => f()));
    Object.keys(tests).forEach((n, i) => { const r = res[i]; console.log(r.status === 'fulfilled' ? 'ok  ' : 'ERRO', n, r.reason ? '\n     ' + r.reason.message.split('\n').slice(0, 6).join('\n     ') : ''); if (r.reason) process.exitCode = 1; });
  } finally {
    ch.kill(); srv.close(); srv.closeAllConnections(); await sleep(500);
    try { fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5 }); } catch { /* Chrome ainda soltando arquivos */ }
  }
  process.exit();
})().catch((e) => { console.error(e); process.exit(1); });

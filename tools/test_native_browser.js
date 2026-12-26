// node tools/test_native_browser.js [path-to-solas.exe]
// Exercise the real workspace functions and optionally the real stdio hub, with no user profile.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const net = require('node:net');
const { spawn } = require('node:child_process');
const { once } = require('node:events');
const path = require('node:path');

const panel = fs.readFileSync(path.join(__dirname,'../ui/devtools.js'),'utf8');
assert.doesNotMatch(panel, /<select|type\s*[:=]\s*['"](?:time|date|datetime-local|color|number|range)['"]|window\.(?:confirm|alert|prompt)|innerHTML/);
assert.match(panel,/UI\.closeDropdown\(true\)/);
const source = fs.readFileSync(path.join(__dirname, '../ui/app.js'), 'utf8');
const slice = (start, end) => {
  const a = source.indexOf(start), b = source.indexOf(end, a);
  assert(a >= 0 && b > a);
  return source.slice(a,b);
};
const sent = [];
const ctx = vm.createContext({
  BOOT: {}, renderRail() {}, renderTabs() {}, save() {}, send(m) { sent.push(m); },
  hostOf: url => new URL(url).hostname
});
vm.runInContext([
  slice('function freshSession()', 'function save(key,'),
  slice('function rt(t)', 'function touchMru('),
  "S.ws[0].active='t1'; S.ws[0].tabs.push('t1'); S.tabs.t1={id:'t1',ws:'w1',url:'https://example.org/',title:'Personal'}; rt(S.tabs.t1).live=true;",
  'globalThis.state=S;'
].join('\n'),ctx);
const first = JSON.stringify(ctx.state.ws[0]);
for (const id of ['b1','b2','b1']) ctx.browserOpened({ id, url:'https://example.org/work' });
assert.equal(ctx.state.activeWs,'w1');
assert.equal(JSON.stringify(ctx.state.ws[0]),first);
assert.equal(ctx.state.ws.length,2);
assert.equal(ctx.browserSpace().tabs.length,2);
assert.equal(ctx.rt(ctx.state.tabs.b2).muted,true);
assert.deepEqual(Array.from(ctx.browserChoices(), x=>x.id),['t1']);
ctx.browserClosed('t1');
ctx.browserClosed('b1');
assert(ctx.state.tabs.t1 && !ctx.state.tabs.b1);
assert.equal(ctx.browserSpace().active,'b2');
assert.equal(sent.length,0);
ctx.BOOT.session = JSON.parse(JSON.stringify(ctx.serialize('session')));
assert(!ctx.BOOT.session.tabs.b2);
assert(ctx.loadSession().ws[1].aiSpace);
ctx.revokeBrowser(ctx.state.tabs.b2);
assert.equal(sent[0].t,'browserRevoke');
console.log('Workspace isolation, reuse, session, mute, revoke OK');

async function hub(exe) {
  const actions = [{action:'list'},{action:'inspect',tab:'b1',selector:'#title'},
    {action:'edit',tab:'b1',selector:'#title',kind:'css',name:'color',value:'red'},
    {action:'responsive',tab:'b1',sizes:[[390,844]]},{action:'compare',tab:'b1'}];
  let received=0;
  const server=net.createServer(socket=>{
    socket.setEncoding('utf8');
    let raw='';
    socket.on('data',chunk=>{
      raw+=chunk;
      if (!raw.endsWith('\n')) return;
      const args=actions[received++];
      assert.deepEqual(JSON.parse(raw),{key:'test-only',browser:args});
      socket.end(JSON.stringify({content:[{type:'text',text:'test-'+args.action},...(args.action==='compare'?[{type:'image',mimeType:'image/png',data:'AQID'}]:[])],isError:false})+'\n');
    });
  });
  server.listen(0,'127.0.0.1');
  await once(server,'listening');
  try {
    for (const connected of [false,true]) {
      const env={...process.env,SOLAS_QUESTION_CHANNEL:connected ? String(server.address().port)+':test-only' : ''};
      const proc=spawn(exe,['--mcp-hub',__dirname,'--questions-only'],{windowsHide:true,env,timeout:10000});
      let out='';
      proc.stdout.on('data',chunk=>{out+=chunk;});
      const done=once(proc,'close');
      const req=(id,method,params)=>JSON.stringify({jsonrpc:'2.0',id,method,params})+'\n';
      proc.stdin.end(req(1,'tools/list',{})+(connected?actions:actions.slice(0,1)).map((args,i)=>req(i+2,'tools/call',{name:'solas_browser',arguments:args})).join(''));
      assert.equal((await done)[0],0);
      const rows=out.trim().split('\n').map(line=>JSON.parse(line).result);
      assert.equal(rows[0].tools.some(tool=>tool.name==='solas_browser'),connected);
      assert.equal(rows[1].isError,!connected);
      if (connected) {
        const schema=rows[0].tools.find(tool=>tool.name==='solas_browser').inputSchema;
        assert.equal(schema.additionalProperties,false);
        for(const a of ['html','styles','rules','trace_start','network','console','storage','performance','responsive','edit','baseline','compare','undo','redo','save_overrides','clear_overrides','export_html','export_css']) assert(schema.properties.action.enum.includes(a),a);
        for(const k of ['text','file','init_script']) assert.equal(schema.properties[k].type,'string',k);
        assert(schema.properties.action.enum.includes('eval'));
        for(const a of ['project','confirm_project','undo_project','evaluate','cdp','replay']) assert(!schema.properties.action.enum.includes(a));
        assert.equal(received,actions.length);
        actions.forEach((a,i)=>assert.equal(rows[i+1].content[0].text,'test-'+a.action));
        assert.equal(rows.at(-1).content[1].mimeType,'image/png');
      }
    }
    console.log('MCP tools/list and tools/call with and without live channel OK');
  } finally { server.close(); }
}
if (process.argv[2]) hub(process.argv[2]).catch(e=>{ console.error(e); process.exitCode=1; });


// Executed in the private WebView2 smoke test, with the real core, kit and panel.
const requests = [];
window.ipc = { postMessage: raw => requests.push(JSON.parse(raw)) };
Sound.play = () => {};
const tab = { id:'b1', url:'https://example.org/', managed:true };
const rt = t => t, hostOf = url => new URL(url).hostname;
let dismiss;
function sheet(title, content, options) {
  document.body.replaceChildren(...content);
  dismiss = options.onClose;
}
function click(label) {
  const btn = $$('button').find(b => b.textContent === label);
  if (!btn) throw Error(label);
  btn.click();
}
function reply(action,data) {
  const req = requests.at(-1);
  if (req?.action !== action || req.url !== tab.url) throw Error(action);
  DevPanel.reply({id:tab.id,seq:req.seq,result:{data}});
}
DevPanel.open(tab);
click('HTML');
reply('html',{content:'<strong>texto</strong>',next:16000});
if ($('.dev-results strong') || $('.dev-results pre').textContent !== '<strong>texto</strong>') throw Error('HTML');
click('Próxima parte');
if (requests.at(-1).offset !== 16000) throw Error('offset');
reply('html',{content:'fim'});
click('Editar');
const fields = $$('.dev-controls input');
['#title','color','red'].forEach((v,i)=>fields[i].value=v);
click('Aplicar na aba');
if (requests.at(-1).selector !== '#title' || requests.at(-1).name !== 'color') throw Error('edit');
reply('edit',{undo:1,redo:0,edits:[requests.at(-1)]});
click('Diagnóstico');
click('Iniciar captura');
reply('trace_start',{fromActivation:true});
click('Testar');
reply('responsive',{results:[{viewport:[390,844],pageWidth:400,overflowX:true}],restored:{viewport:[800,600]}});
if (!$('.dev-results').textContent.includes('Excede')) throw Error('responsive');
click('Overrides');
click('Listar');
reply('overrides',{saved:[{selector:'#title',kind:'css',name:'color',value:'red'}]});
click('Remover');
reply('remove_override',{saved:[]});
click('Projeto');
click('Escolher arquivo e ver diff');
const preview = {file:'teste.css',removed:'',added:'h1 { color:red }',key:11};
reply('project',preview);
if (requests.at(-1).action !== 'project') throw Error('consent');
click('Confirmar gravação local');
reply('confirm_project',{...preview,undo:true,key:12});
dismiss();
DevPanel.open(tab);
click('Projeto');
click('Confirmar reversão');
reply('undo_project',{restored:true});
dismiss();
DevPanel.open({...tab,managed:false,canEdit:false});
if ($$('button').some(b=>['Editar','Projeto'].includes(b.textContent))) throw Error('readonly');
dismiss();

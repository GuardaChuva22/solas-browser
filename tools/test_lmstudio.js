const src = require('node:fs').readFileSync(require('node:path').join(__dirname, '../ui/ai.js'), 'utf8');
const assert = require('node:assert/strict');
const local = {provider:'lmstudio', id:'lmstudio-1234', models:[]};
const AI = {accounts:[{id:'cloud',status:'connected',models:[{id:'cloud'}]},local], selectedAccountId:local.id, selectedModel:'local'};
const findAccount = id => AI.accounts.find(a => a.id===id);
const connectedAccounts = () => AI.accounts.filter(a => a.status==='connected');
const functions = src.slice(src.indexOf('  function localStatus('), src.indexOf('  function selectAccountAndModel('));
const {localStatus, ensureSelection, unavailableLocal} = new Function('AI','findAccount','connectedAccounts',functions+';return {localStatus,ensureSelection,unavailableLocal}')(AI,findAccount,connectedAccounts);
for (const [status,label,loaded] of [['checking','…'],['empty','Vazio'],['connected','Ocioso',false],['connected','Pronto',true],['offline','Off'],['connected','Pronto',true]]) {
  local.status = status;
  local.models = status==='connected' ? [{id:'local',local:{loaded}}] : [];
  ensureSelection();
  assert.equal(AI.selectedAccountId,local.id);
  assert.equal(localStatus(local),label);
  assert.equal(unavailableLocal(),status!=='connected');
}
local.models[0].id='another';
ensureSelection();
assert(unavailableLocal());
AI.accounts.pop();
ensureSelection();
assert(unavailableLocal());
console.log('LM Studio gauge, reconnect and local selection OK');

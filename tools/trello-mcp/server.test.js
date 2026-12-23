'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { handle, call } = require('./server');

process.env.TRELLO_API_KEY = 'test-key';
process.env.TRELLO_TOKEN = 'test-token';
const requests = [];
global.fetch = async (url, options) => {
  requests.push({ url, ...options });
  return new Response('{"username":"ana"}');
};

test('stdio MCP, descoberta e notificações', () => {
  const messages = ['initialize', 'notifications/initialized', 'tools/list', 'ping']
    .map((method, id) => JSON.stringify({ jsonrpc: '2.0', method, id: id === 1 ? undefined : id }));
  const child = spawnSync(process.execPath, [require.resolve('./server')], {
    input: messages.join('\n') + '\n', encoding: 'utf8', env: { ...process.env, TRELLO_VERIFY: '0' }
  });
  assert.equal(child.status, 0);
  const replies = child.stdout.trim().split('\n').map(line => JSON.parse(line));
  assert.deepEqual(replies.map(r => r.id), [0, 2, 3]);
  assert.equal(replies[1].result.tools.length, 37);
});

test('todas as ferramentas aceitam os argumentos obrigatórios e usam somente o Trello', async () => {
  const { result } = await handle({ method: 'tools/list' });
  for (const { name, inputSchema, annotations } of result.tools) {
    const args = Object.fromEntries(inputSchema.required.map(k => [k, 'abc']));
    if ('confirm' in args) args.confirm = true;
    if (name === 'trello_api') Object.assign(args, { path: 'boards/abc', method: 'GET' });
    const response = await handle({ method: 'tools/call', params: { name, arguments: args } });
    assert.ok(!response.result.isError, name);
    const req = requests.at(-1);
    assert.equal(req.url.origin, 'https://api.trello.com');
    assert.ok(!req.url.href.includes('test-token'));
    assert.equal(req.redirect, 'error');
    assert.match(req.headers.Authorization, /oauth_token="test-token"/);
    if (annotations.readOnlyHint) assert.equal(req.method, 'GET');
  }
});

test('move cartão preservando booleanos e texto fora da URL', async () => {
  await call('trello_update_card', { card: '123', idList: '456', desc: 'a & b', closed: false });
  const req = requests.at(-1);
  assert.equal(req.url.href, 'https://api.trello.com/1/cards/123');
  assert.equal(req.method, 'PUT');
  assert.deepEqual(JSON.parse(req.body), { idList: '456', desc: 'a & b', closed: false });
});

test('bloqueia rotas externas, credenciais e exclusão sem confirmação', async () => {
  const count = requests.length;
  for (const path of ['https://example.com', 'cards/../tokens', 'cards/%2f', 'tokens/me']) {
    await assert.rejects(call('trello_api', { path, method: 'GET' }));
  }
  await assert.rejects(call('trello_card', { card: '../me' }));
  await assert.rejects(call('trello_api', { path: 'cards/abc', method: 'DELETE' }));
  await assert.rejects(call('trello_delete_card', { card: 'abc', confirm: false }));
  await assert.rejects(call('trello_boards', { params: { token: 'other' } }));
  assert.equal(requests.length, count);
});

test('confere conta ao conectar e trata erros de autenticação e limite', async () => {
  process.env.TRELLO_VERIFY = '1';
  const init = () => handle({ method: 'initialize' });
  assert.equal((await init()).result.serverInfo.title, 'Trello @ana');
  global.fetch = async () => new Response('test-token', { status: 401 });
  assert.match((await init()).error.message, /inválido/);
  global.fetch = async () => new Response('', { status: 429 });
  await assert.rejects(call('trello_me'), /Limite/);
});

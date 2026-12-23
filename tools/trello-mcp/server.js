'use strict';
const readline = require('node:readline');

const routes = new Map();
const object = { type: 'object', additionalProperties: true };
const bools = new Set(['closed', 'dueComplete', 'checked', 'defaultLists', 'subscribed']);
function route(name, description, method, path, required = '', optional = '', defaults = {}) {
  const keys = path.match(/:\w+/g)?.map(k => k.slice(1)) || [];
  const need = keys.concat(required.split(' ').filter(Boolean));
  const properties = {};
  for (const field of need.concat(optional.split(' ').filter(Boolean))) {
    properties[field] = { type: bools.has(field) ? 'boolean' : field === 'limit' ? 'integer' : 'string' };
  }
  properties.params = { ...object, description: 'Parâmetros adicionais da API Trello. Listas de IDs separadas por vírgulas.' };
  if (method === 'DELETE') {
    properties.confirm = { type: 'boolean', const: true, description: 'Somente após autorização explícita para excluir.' };
    need.push('confirm');
  }
  const tool = {
    name: 'trello_' + name, description,
    annotations: { readOnlyHint: method === 'GET', destructiveHint: method === 'DELETE' || method === 'PUT' },
    inputSchema: { type: 'object', properties, required: need, additionalProperties: false },
  };
  routes.set(tool.name, { tool, method, path, defaults });
}

route('me', 'Perfil da conta conectada.', 'GET', 'members/me', '', 'fields', { fields: 'username,fullName,url' });
route('workspaces', 'Espaços de trabalho da conta.', 'GET', 'members/me/organizations', '', 'fields', { fields: 'name,displayName,url' });
route('boards', 'Quadros da conta. filter=open ou all.', 'GET', 'members/me/boards', '', 'filter fields', { filter: 'open', fields: 'name,url,closed,idOrganization' });
route('board', 'Detalhes do quadro. Aceita ID ou código curto.', 'GET', 'boards/:board', '', 'fields lists cards');
route('lists', 'Listas do quadro.', 'GET', 'boards/:board/lists', '', 'filter cards fields');
route('members', 'Membros do quadro.', 'GET', 'boards/:board/members', '', 'fields');
route('labels', 'Etiquetas do quadro.', 'GET', 'boards/:board/labels', '', 'limit');
route('custom_fields', 'Campos personalizados do quadro.', 'GET', 'boards/:board/customFields');
const cardFields = 'name,shortUrl,idList,due,dueComplete,idMembers,labels,closed';
route('board_cards', 'Cartões do quadro.', 'GET', 'boards/:board/cards', '', 'fields filter', { fields: cardFields });
route('list_cards', 'Cartões de uma lista.', 'GET', 'lists/:list/cards', '', 'fields', { fields: cardFields });
route('card', 'Cartão por ID ou código curto, com checklists, anexos e campos personalizados.', 'GET', 'cards/:card', '', 'fields checklists attachments', { checklists: 'all', attachments: true, customFieldItems: true });
route('search', 'Pesquisa Trello. Use modelTypes para limitar a cards,boards etc.', 'GET', 'search', 'query', 'modelTypes idBoards', { card_fields: cardFields });
route('comments', 'Comentários do cartão, paginados por before.', 'GET', 'cards/:card/actions', '', 'before limit', { filter: 'commentCard' });
route('activity', 'Histórico do quadro.', 'GET', 'boards/:board/actions', '', 'filter before since limit');
route('notifications', 'Notificações da conta.', 'GET', 'members/me/notifications', '', 'filter before limit');
route('create_board', 'Criar quadro.', 'POST', 'boards', 'name', 'desc idOrganization defaultLists');
route('update_board', 'Editar ou arquivar quadro com closed.', 'PUT', 'boards/:board', '', 'name desc closed');
route('create_list', 'Criar lista.', 'POST', 'lists', 'idBoard name', 'pos');
route('update_list', 'Editar, mover ou arquivar lista com closed.', 'PUT', 'lists/:list', '', 'name closed pos idBoard');
const edits = 'desc due start pos idMembers idLabels';
route('create_card', 'Criar cartão. Datas ISO 8601, pos top/bottom ou número como texto.', 'POST', 'cards', 'idList name', edits + ' idCardSource');
route('update_card', 'Editar, mover (idList), arquivar (closed) ou concluir (dueComplete). idMembers e idLabels substituem os conjuntos.', 'PUT', 'cards/:card', '', edits + ' name closed dueComplete idList idBoard subscribed');
route('delete_card', 'Excluir cartão permanentemente.', 'DELETE', 'cards/:card');
route('comment', 'Adicionar comentário.', 'POST', 'cards/:card/actions/comments', 'text');
route('update_comment', 'Editar comentário.', 'PUT', 'cards/:card/actions/:action/comments', 'text');
route('delete_comment', 'Excluir comentário.', 'DELETE', 'cards/:card/actions/:action/comments');
route('create_label', 'Criar etiqueta.', 'POST', 'labels', 'idBoard name color');
route('add_label', 'Adicionar etiqueta pelo ID em value.', 'POST', 'cards/:card/idLabels', 'value');
route('remove_label', 'Remover etiqueta do cartão.', 'DELETE', 'cards/:card/idLabels/:label');
route('add_member', 'Atribuir cartão ao membro pelo ID em value.', 'POST', 'cards/:card/idMembers', 'value');
route('remove_member', 'Remover responsável do cartão.', 'DELETE', 'cards/:card/idMembers/:member');
route('checklists', 'Listar checklists e itens.', 'GET', 'cards/:card/checklists');
route('create_checklist', 'Criar checklist.', 'POST', 'cards/:card/checklists', 'name', 'pos');
route('add_item', 'Adicionar item a uma checklist.', 'POST', 'checklists/:checklist/checkItems', 'name', 'checked pos');
route('update_item', 'Marcar item (state complete/incomplete) ou editar.', 'PUT', 'cards/:card/checkItem/:item', '', 'state name pos');
route('delete_item', 'Excluir item da checklist.', 'DELETE', 'checklists/:checklist/checkItems/:item');
route('attach_url', 'Anexar link ao cartão.', 'POST', 'cards/:card/attachments', 'url', 'name');
route('api', 'Operação avançada da API oficial. path relativo a /1, ex. cards/ID/customField/ID/item. params na URL, body JSON opcional. DELETE exige confirm=true.', 'POST', '', 'path method', 'confirm');
const advanced = routes.get('trello_api').tool;
Object.assign(advanced.inputSchema.properties, {
  method: { enum: ['GET', 'POST', 'PUT', 'DELETE'], type: 'string' }, body: object, confirm: { type: 'boolean' }
});
advanced.annotations.destructiveHint = true;

function check(ok, message) {
  if (!ok) throw new Error(message);
}
function record(v) {
  return v !== null && typeof v === 'object' && !Array.isArray(v);
}
async function call(name, args = {}) {
  const entry = routes.get(name);
  check(entry && record(args), 'Ferramenta ou argumentos inválidos.');
  const { properties, required } = entry.tool.inputSchema;
  for (const key of required) check(Object.hasOwn(args, key), 'Informe ' + key);
  for (const [key, value] of Object.entries(args)) {
    const type = properties[key]?.type;
    check(type && (type === 'object' ? record(value) : type === 'integer' ? Number.isInteger(value) :
      typeof value === type && (type !== 'string' || value.trim() || !required.includes(key))), 'Campo inválido: ' + key);
  }
  const { params = {}, body, confirm, ...fields } = args;
  const method = entry.path ? entry.method : fields.method;
  check(['GET','POST','PUT','DELETE'].includes(method), 'Método inválido.');
  check(method !== 'DELETE' || confirm === true, 'Confirme a exclusão com o usuário.');
  check(!body || method === 'PUT' || method === 'POST', 'Corpo JSON exige POST ou PUT.');
  const path = entry.path ? entry.path.replace(/:(\w+)/g, (_, key) => {
    const value = fields[key];
    check(/^[\w-]+$/.test(value), 'ID inválido: ' + key);
    delete fields[key];
    return value;
  }) : fields.path;
  check(/^(boards|cards|lists|checklists|labels|members|organizations|actions|notifications|customFields|search|webhooks|enterprises|emoji|plugins|reactions|stickers|limits)(\/[\w-]+)*$/.test(path), 'Rota Trello inválida ou indisponível.');
  const url = new URL('https://api.trello.com/1/' + path);
  const payload = entry.path && (method === 'POST' || method === 'PUT') ? fields : body;
  const query = { ...entry.defaults, ...params, ...(entry.path && !payload ? fields : {}) };
  for (const [key, value] of Object.entries(query)) {
    check(/^[\w.-]+$/.test(key) && !/^(key|token|oauth.*|_?method|callback|access_token|authorization)$/i.test(key)
      && ['string','boolean','number'].includes(typeof value), 'Parâmetro inválido: ' + key);
    url.searchParams.set(key, String(value));
  }
  const key = process.env.TRELLO_API_KEY?.trim();
  const token = process.env.TRELLO_TOKEN?.trim();
  check(/^[\w-]+$/.test(key || '') && /^[\w.-]+$/.test(token || ''), 'Confira a chave e o token do Trello.');
  const headers = { Authorization: 'OAuth oauth_consumer_key="' + key + '", oauth_token="' + token + '"' };
  if (payload) headers['Content-Type'] = 'application/json';
  const response = await fetch(url, {
    headers, method, redirect: 'error', signal: AbortSignal.timeout(20000),
    body: payload ? JSON.stringify(payload) : undefined
  });
  const errors = {
    401: 'Chave ou token inválido ou expirado. Reconecte o Trello.',
    403: 'Sem permissão para esta ação. Confira a conta e o escopo do token.',
    404: 'Recurso indisponível. Confira o ID e as permissões.',
    429: 'Limite do Trello atingido. Aguarde antes de tentar novamente.'
  };
  check(response.ok, errors[response.status] || 'Trello HTTP ' + response.status + '. Confira os parâmetros.');
  const raw = await response.text();
  return raw ? raw.replaceAll(token, '[token]').replaceAll(key, '[chave]') : '{"ok":true}';
}

async function handle({ id, method, params = {} }) {
  const reply = { jsonrpc: '2.0', id };
  try {
    if (method === 'initialize') {
      let title = 'Trello';
      if (process.env.TRELLO_VERIFY === '1') {
        const profile = JSON.parse(await call('trello_me'));
        check(profile.username, 'Resposta inválida do Trello.');
        title += ' @' + profile.username;
      }
      reply.result = { protocolVersion: params.protocolVersion || '2024-11-05', capabilities: { tools: {} },
        serverInfo: { name: 'trello-solas', version: '1.0.0', title } };
    } else if (method === 'ping') reply.result = {};
    else if (method === 'tools/list') reply.result = { tools: Array.from(routes.values(), r => r.tool) };
    else if (method === 'tools/call') {
      reply.result = { content: [{ type: 'text', text: await call(params.name, params.arguments) }] };
    } else reply.error = { code: -32601, message: 'Método desconhecido.' };
  } catch (err) {
    if (method === 'tools/call') reply.result = { isError: true, content: [{ type: 'text', text: err.message }] };
    else reply.error = { code: -32000, message: err.message };
  }
  return reply;
}
if (require.main === module) {
  readline.createInterface({ input: process.stdin }).on('line', async line => {
    let request;
    try { request = JSON.parse(line); } catch { return; }
    if (request?.id !== undefined) console.log(JSON.stringify(await handle(request)));
  });
}
module.exports = { handle, call };

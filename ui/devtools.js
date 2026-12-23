// Trusted shell. Page strings are text nodes only. Project consent never travels over MCP.
const DevPanel = (() => {
  let session = null, serial = 0;
  const undo = new Map();
  const close = id => {
    undo.delete(id);
    if (session?.id === id) Pop.hide();
  };
  function open(tab) {
    const { id, url } = tab, write = rt(tab).managed || rt(tab).canEdit;
    const selector = UI.field({ placeholder: 'Seletor CSS único, por exemplo #titulo' });
    const name = UI.field({ placeholder: 'Propriedade ou atributo' });
    const value = UI.field({ placeholder: 'Valor ou fragmento visual' });
    const controls = h('div.dev-controls'), output = h('div.dev-results');
    const activity = h('div.dev-label', { 'aria-live': 'polite' }, 'Alterações locais nesta aba');
    const state = { id, activity, pending: null };
    const button = (label, onClick, variant = '') => UI.button(label, { size:'sm', variant, onClick });
    const code = text => h('pre', { dir:'ltr' }, text);
    let kind = 'css', current = 'dom';
    function run(action, extra = {}, receive = show) {
      if (session !== state || state.pending) return;
      const seq = ++serial;
      state.pending = { seq, receive, action, extra };
      output.replaceChildren(UI.note(action === 'project' ? 'Escolha um arquivo CSS ou HTML…' : 'Consultando a aba…'));
      send({ t:'devPanel', id, url, seq, action, selector:selector.input.value.trim(), ...extra });
    }
    const act = (label, action, variant) => button(label, () => run(action), variant);
    function project(data) {
      output.replaceChildren(UI.note(data.undo ? 'Reversão da última gravação disponível por uma hora nesta página. Confira o diff inverso.' : 'Confira o arquivo e as linhas antes de confirmar. A prévia vale por 5 minutos.'),
        code(data.file), code((data.removed ? '− ' + data.removed.split('\n').join('\n− ') + '\n' : '') + '+ ' + data.added.split('\n').join('\n+ ')),
        UI.actions(button(data.undo ? 'Confirmar reversão' : 'Confirmar gravação local', () => run(data.undo ? 'undo_project' : 'confirm_project', { key:data.key }), 'primary'),
          button('Cancelar', () => output.replaceChildren())));
    }
    function show(data, action, extra) {
      if (data.file) {
        if (data.undo) undo.set(id, data);
        return project(data);
      }
      if (data.restored === true) {
        undo.delete(id);
        output.replaceChildren(UI.note('Arquivo restaurado.'));
        return;
      }
      if (data.png) {
        output.replaceChildren(UI.note('Antes · Depois · Diferenças em destaque — ' + data.percent.toFixed(2) + '% dos pixels mudaram'),
          h('img', { src:'data:image/png;base64,' + data.png, alt:'Antes, depois e mapa de diferenças' }));
        return;
      }
      if (data.baseline) return output.replaceChildren(UI.note('Captura inicial salva. Aplique uma edição e clique em Comparar.'));
      if (data.fromActivation) return output.replaceChildren(UI.note('Captura em andamento. Reproduza o problema e consulte Rede ou Console.'));
      if (action === 'trace_stop') return output.replaceChildren(UI.note('Captura encerrada. Os eventos continuam disponíveis nesta sessão.'));
      if (Array.isArray(data.edits)) {
        output.replaceChildren(UI.note('Edições aplicadas · ' + data.undo + '     Disponíveis para refazer · ' + data.redo));
        for (const op of data.edits) output.append(UI.row(op.selector, [op.kind,op.name,op.value ?? 'Remoção'].filter(Boolean).join(' · ')));
        return;
      }
      if (Array.isArray(data.results)) {
        output.replaceChildren(...data.results.map(r=>UI.row(r.viewport.join(' × ') + ' px',
          'Conteúdo com ' + r.pageWidth + ' px de largura', UI.badge(r.overflowX ? 'Excede a largura' : 'Cabe na tela'))),
          UI.note('Tamanho restaurado · ' + data.restored.viewport.join(' × ') + ' px'));
        if (data.results.some(r=>r.element)) output.append(code(JSON.stringify(data.results,null,2)));
        return;
      }
      if (Array.isArray(data.saved) && write) {
        output.replaceChildren(UI.note('Após recarregar · ' + data.saved.length + ' alterações salvas'));
        data.saved.forEach((op, offset) => output.append(UI.row(op.selector, [op.kind, op.name, op.value].filter(Boolean).join(' · '),
          button('Remover', () => run('remove_override', { offset })))));
        return;
      }
      const text = data.css ?? (typeof data.content === 'string' ? data.content : JSON.stringify(data,null,2));
      output.replaceChildren(code(text || 'Nenhum resultado.'));
      if (data.skipped?.length) output.append(UI.note('Seletores ou remoções omitidos · ' + data.skipped.join(', ')));
      const actions = [];
      if (text) actions.push(button('Copiar', async () => {
        try { await navigator.clipboard.writeText(text); toast('Copiado'); } catch { toast('Selecione e copie o texto manualmente'); }
      }));
      if (data.next != null) actions.push(button('Próxima parte', () => run(action, { ...extra, offset:data.next })));
      output.append(UI.actions(...actions));
    }
    function render(view) {
      current = view;
      state.pending = null;
      output.replaceChildren();
      controls.replaceChildren();
      if (view === 'dom') {
        controls.append(selector, UI.actions(act('Estrutura','inspect','primary'),act('HTML','html'),act('Estilos','styles'),act('Regras','rules')),
          UI.note('Sem seletor, inspeciona o documento. O HTML omite scripts, endereços e campos privados.'));
      } else if (view === 'edit') {
        name.hidden=!['css','attribute'].includes(kind);
        controls.append(selector,UI.seg([['css','CSS'],['text','Texto'],['attribute','Atributo'],['html','HTML']],kind,v=>{
          kind=v; name.hidden=!['css','attribute'].includes(kind);
        }),name,value);
        if (write) controls.append(UI.actions(act('Capturar antes','baseline'),button('Aplicar na aba',()=>run('edit',{kind,name:name.input.value.trim(),value:value.input.value}),'primary'),
          button('Remover propriedade ou atributo',()=>['css','attribute'].includes(kind) ? run('edit',{kind,name:name.input.value.trim()}) : toast('Escolha CSS ou Atributo')),
          act('Comparar','compare'),act('Desfazer','undo'),act('Refazer','redo'),act('Restaurar','reset')));
        controls.append(UI.actions(act('Histórico','history')), UI.note('Até 40 edições. Compare o mesmo enquadramento. Conteúdo dinâmico também pode mudar.'));
      } else if (view === 'trace') {
        controls.append(UI.note('Capture antes de reproduzir o problema. Até 5 minutos e 300 eventos por lista, sem cabeçalhos, corpos ou argumentos.'),
          UI.actions(act('Iniciar captura','trace_start','primary'),act('Parar','trace_stop'),act('Rede','network'),act('Console','console')),
          UI.actions(act('Cache e armazenamento','storage'),act('Desempenho','performance')));
        if(write) controls.append(selector,UI.row('Larguras de 390, 768 e 1440 px','Seletor opcional. Restaura o tamanho ao terminar.',act('Testar','responsive')));
      } else if (view === 'local') {
        controls.append(UI.note('Overrides valem para este endereço exato. Expiram ao fechar a aba ou encerrar o compartilhamento. Remover afeta a próxima carga.'),
          UI.actions(act('Listar','overrides'),...(write?[act('Salvar histórico','save_overrides','primary'),act('Limpar salvos','clear_overrides')]:[])),
          selector,UI.actions(act('Exportar CSS','export_css'),act('Exportar HTML','export_html')),
          UI.note('Copie o CSS das edições ou o HTML sanitizado por partes. Deixe o seletor vazio para o documento.'));
      } else {
        controls.append(UI.note('CSS recebe as regras exportáveis no fim do arquivo. HTML substitui a última edição simples se o trecho anterior aparecer uma única vez. Sem deploy.'),
          UI.note('A gravação pode acionar ferramentas que monitoram seu projeto. Só a última gravação pode ser revertida.'));
        if (write) controls.append(UI.actions(act('Escolher arquivo e ver diff','project','primary')));
        if (write && undo.has(id)) project(undo.get(id));
      }
    }
    state.reply = m => {
      const p = state.pending;
      if (!p || m.seq !== p.seq) return;
      state.pending = null;
      if (m.result.error) output.replaceChildren(UI.note(m.result.error));
      else p.receive(m.result.data, p.action, p.extra);
    };
    const panel = h('div.dev-ia',null, UI.row(hostOf(url),write?'Leitura e interação':'Somente leitura',button('Revogar',()=>{revokeBrowser(tab); renderTabs(); close(id);},'danger')),
      UI.seg([['dom','Inspecionar'],...(write?[['edit','Editar']]:[]),['trace','Diagnóstico'],['local','Overrides'],...(write?[['project','Projeto']]:[])],current,render),
      controls,activity,output);
    render(current);
    sheet('DevTools IA',[panel],{width:760,onClose:()=>{UI.closeDropdown(true); if(session===state) session=null;}});
    session = state;
  }
  return { open, close,
    activity(m) { if (session?.id === m.id) session.activity.textContent = 'Última ação na aba · ' + m.action; },
    reply(m) {
      if (m.result.data?.undo === true && m.result.data.file) undo.set(m.id,m.result.data);
      if (m.result.data?.restored === true) undo.delete(m.id);
      if (!m.seq && m.result.error) toast('Overrides · ' + m.result.error);
      if (session?.id === m.id) session.reply(m);
    }
  };
})();

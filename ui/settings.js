/* ═══════════════════════════ Solas — Configurações (solas://settings) ═══════════════════════════
 * Página em aba, com menu lateral, busca e endereço próprio por seção (solas://settings/aparencia).
 * Cada seção devolve grupos: { title, note, rows }. Tudo montado com o kit (UI.*).
 */

const isSettingsUrl = (u) => /^solas:\/\/settings(\/|$)/.test(u || '');

const SettingsUI = (() => {
  const URL_PAGE = 'solas://settings';
  let query = '', sig = '', shown = '';
  let refs = null;      // { nav, main, search }
  let deps = [];        // [linha, condição]: linhas que só valem com outra opção ligada

  /* ── montagem das linhas ── */

  const row = (label, sub, ctl, words = '') => {
    const r = UI.row(label, sub, ctl);
    if (words) r.dataset.words = words;
    if (ctl?.matches?.('.tg')) ctl.setAttribute('aria-label', label);
    return r;
  };
  const when = (cond, r) => { deps.push([r, cond]); return r; };
  const syncDeps = () => { for (const [r, cond] of deps) r.inert = !cond(); };

  /* grava uma opção; `after` aplica o efeito na hora */
  function put(key, v, { after = null, now = false } = {}) {
    settings[key] = v;
    sig = signature(); // a mudança é daqui: não redesenha
    after && after(v);
    syncDeps();
    save('settings', now ? 0 : undefined);
  }
  const look = { after: () => { applyAppearance(); render(); } };
  const toggle = (key, label, sub, opts = {}, words) => row(label, sub, UI.toggle(settings[key] ?? true, (v) => put(key, v, opts)), words);
  const seg = (key, label, sub, choices, opts = {}, words) => row(label, sub, UI.seg(choices, settings[key], (v) => put(key, v, opts)), words);
  const link = (label, sub, text, onClick, words, icon = null) => row(label, sub, UI.button(text, { icon, onClick }), words);

  function prtNote() {
    if (!settings.capPrtSc) return 'Desligada: a tecla volta para o Windows';
    if (sysStatus.prt !== false) return 'PrtSc copia na hora · Shift+PrtSc abre o editor';
    return h('span', null, 'Não deu para pegar a tecla. Se o Windows abrir a Ferramenta de Captura, desligue “Usar a tecla Print Screen para abrir a captura de tela”. ',
      h('button.linkish', { type: 'button', onclick: () => send({ t: 'openKeyboardSettings' }) }, 'Abrir essa opção'));
  }

  /* ── seções ── */

  const SECTIONS = [
    { id: 'geral', name: 'Geral', icon: ICONS.settings, groups: () => [
      { title: 'Navegação', rows: [
        row('Navegador padrão', sysStatus.defaultBrowser ? 'O Solas abre os links dos outros programas' : 'Confirme a escolha nas configurações do Windows',
          UI.button(sysStatus.defaultBrowser ? 'Gerenciar' : 'Definir como padrão', {
            variant: sysStatus.defaultBrowser ? '' : 'primary', onClick: () => send({ t: 'defaultBrowser', open: true }),
          })),
        row('Mecanismo de pesquisa', 'Usado na barra de endereço e na página inicial',
          UI.select(Object.entries(SEARCH).map(([k, v]) => [k, v.name, { hint: new URL(v.url).hostname.replace(/^www\./, '') }]), settings.search,
            (v) => put('search', v), { label: 'Mecanismo de pesquisa' }), 'busca buscador google'),
        toggle('suggest', 'Sugestões ao digitar', 'O que você digita na barra vai para o buscador · nunca na janela anônima', {}, 'busca autocompletar privacidade'),
        link('Buscas com atalho', 'Digite “yt gatos” para buscar direto no YouTube', 'Gerenciar', () => enginesPanel(), 'buscador personalizado'),
      ] },
      { title: 'Inicialização', rows: [
        row('Iniciar com o Windows', 'Abre discreto, direto na bandeja',
          UI.toggle(!!sysStatus.autostart, (v) => { sysStatus.autostart = v; sig = signature(); send({ t: 'autostart', v }); }), 'boot ligar'),
        toggle('bgRun', 'Continuar na bandeja ao fechar', 'O que está tocando segue tocando e a captura fica à mão', {}, 'segundo plano'),
      ] },
      { title: 'Seus dados', rows: [
        link('Backup', 'Um arquivo com favoritos, abas, configurações e a Área de IA, sem senhas', 'Salvar…', () => Backup.panel(), 'exportar cópia segurança'),
        link('Restaurar um backup', 'Traz de volta o que estiver faltando', 'Escolher arquivo…', () => Backup.pick(), 'importar recuperar'),
        link('Importar de outro navegador', 'Favoritos, histórico, senhas, abas, endereços e extensões', 'Importar', () => ImportUI.panel(), 'chrome brave edge firefox migrar'),
        link('Limpar dados de navegação', 'Histórico, cookies e cache, por período', 'Limpar…', () => clearDataPanel(), 'apagar privacidade'),
      ] },
    ] },

    { id: 'aparencia', name: 'Aparência e som', icon: ICONS.palette, groups: () => [
      { title: 'Tema', rows: [
        seg('theme', 'Tema', null, [['auto', 'Sistema'], ['dark', 'Escuro'], ['light', 'Claro']], look, 'cor modo noturno'),
        seg('material', 'Material da janela', 'Acrylic desfoca o que está atrás · Mica tinge com o papel de parede',
          [['acrylic', 'Acrylic'], ['mica', 'Mica'], ['solid', 'Sólido']],
          { after: (v) => { send({ t: 'material', v, dark: body.classList.contains('dark') }); look.after(); } }, 'vidro transparência'),
      ] },
      { title: 'Layout', rows: [
        seg('orientation', 'Posição das abas', 'Vale para todos os espaços', [['top', 'No topo'], ['side', 'Na lateral']], look, 'vertical horizontal'),
        row('Barra de espaços', 'Mostra os espaços na lateral esquerda', UI.toggle(!settings.railHidden, (v) => put('railHidden', !v, look)), 'lateral'),
        toggle('tabCards', 'Prévia ao passar o mouse nas abas', 'Mostra uma miniatura da página', {}, 'cartão miniatura'),
        toggle('bmBar', 'Barra de favoritos', 'Abaixo do endereço · Ctrl+Shift+B', { after: () => layout() }),
      ] },
      { title: 'Página inicial', rows: [
        link('Personalizar a página inicial', 'Fundo, saudação, atalhos de sites e listas', 'Personalizar', () => Home.panel(), 'fundo imagem papel de parede relógio nome ascii'),
      ] },
      { title: 'Movimento', rows: [
        row('Reduzir movimento', 'Corta as animações da interface', UI.toggle(settings.reduceMotion, (v) => put('reduceMotion', v, look)), 'acessibilidade animação'),
      ] },
      { title: 'Som', rows: [
        toggle('sounds', 'Sons da interface', 'Cliques, abas e transições', {}, 'áudio'),
        when(() => settings.sounds, row('Volume', null, UI.slider({ min: 0, max: 1, step: 0.05, value: settings.volume, label: 'Volume', onInput: (v) => put('volume', v), onChange: () => Sound.play('star') }), 'som áudio')),
      ] },
    ] },

    { id: 'atalhos', name: 'Atalhos de teclado', icon: ICONS.keyboard, groups: () => [
      ...Keys.groups(row),
      { title: 'Todos', rows: [link('Atalhos originais', 'Desfaz todas as trocas desta página', 'Restaurar', () => Keys.reset(), 'padrão')] },
    ] },

    { id: 'senhas', name: 'Senhas e preenchimento', icon: ICONS.lock, groups: () => [
      { title: 'Guardados', rows: [
        link('Senhas salvas', 'Criptografadas com o Windows · só este usuário do PC abre', 'Gerenciar', () => PwUI.panel(), 'login dpapi'),
        link('Endereços salvos', 'Aparecem ao preencher um formulário de entrega ou cadastro', 'Gerenciar', () => addressPanel()),
        link('Cofre', 'Senhas, autenticador 2FA e notas seguras com senha mestra', 'Abrir Cofre', () => VaultUI.open(), 'aes totp'),
      ] },
      { title: 'Preenchimento', rows: [
        toggle('pwOffer', 'Oferecer para salvar senhas', 'Pergunta depois do login, só se a senha for nova ou tiver mudado', { after: () => PwUI.sync() }),
        toggle('pwFill', 'Sugerir logins', 'Ao clicar no campo de login aparecem as contas salvas daquele site', { after: () => PwUI.sync() }, 'preencher'),
        toggle('pwAuto', 'Preencher sozinho', 'Usuário e senha entram assim que a página de login abre', { after: () => PwUI.sync() }, 'automático'),
      ] },
    ] },

    { id: 'protecao', name: 'Proteção e extensões', icon: ICONS.shield, groups: () => [
      { title: 'Anúncios e rastreadores', rows: [
        row('Bloquear anúncios', shieldReady ? 'uBlock Origin em todas as abas' : 'Baixando o uBlock Origin…',
          UI.toggle(settings.shield, (v) => put('shield', v, { after: () => { syncShield(); renderAddress(); } })), 'ublock adblock privacidade'),
        shieldReady && link('Painel do uBlock', 'Listas, filtros e sites liberados', 'Abrir', () => openUbo()),
      ] },
      { title: 'Sites perigosos', rows: [
        toggle('smartScreen', 'Proteção contra golpes (SmartScreen)', 'A Microsoft confere endereços e downloads suspeitos · vale após reiniciar', { now: true, after: () => toast('Reinicie o Solas para aplicar') }, 'phishing vírus segurança'),
      ] },
      { title: 'Extensões', rows: [
        link('Extensões do Chrome', 'Instale da Chrome Web Store, fixe na barra, ligue e desligue', 'Gerenciar', () => ExtUI.panel(), 'plugin'),
      ] },
    ] },

    { id: 'downloads', name: 'Downloads', icon: ICONS.download, groups: () => [
      { title: 'Arquivos', rows: [
        link('Gerenciador de downloads', 'Tudo o que você baixou no Solas', 'Abrir', () => DownloadsUI.openManager()),
        link('Pasta de downloads', null, 'Abrir pasta', () => send({ t: 'dlFolder' })),
        link('Velocidade, torrents e pastas', 'Acelerador, limites, fila, magnets do Windows', 'Ajustar', () => DlPage.settings(), 'torrent magnet acelerador conexões limite velocidade semear pasta por tipo'),
      ] },
      { title: 'Vídeos de links copiados', note: 'Se o post pedir login, entre no site pelo Solas uma vez: o download usa a sua sessão daqui.', rows: [
        toggle('dlWatch', 'Oferecer download ao copiar um link', 'YouTube, X, Instagram, TikTok, Facebook, Reddit, Twitch e outros', { now: true }, 'pinterest vimeo threads bluesky vídeo'),
        when(() => settings.dlWatch, row('Qualidade preferida', 'O card sempre deixa trocar na hora',
          UI.seg([['0', 'Máxima'], ['1080', '1080p'], ['720', '720p'], ['480', '480p']], String(settings.dlQ), (v) => put('dlQ', Number(v), { now: true })), 'resolução vídeo')),
        when(() => settings.dlWatch, toggle('dlFx', 'Plano B no X', 'Se o X esconder o vídeo, pergunta ao fxtwitter.com · só o link do post é enviado', { now: true }, 'twitter fxtwitter')),
        link('Ferramentas de download', 'yt-dlp, FFmpeg e Deno · o yt-dlp se atualiza todo dia', 'Atualizar agora', () => send({ t: 'dlUpdate' })),
      ] },
    ] },

    { id: 'captura', name: 'Captura e cores', icon: ICONS.scan, groups: () => [
      { title: 'Captura de tela', rows: [
        link('Capturar agora', 'Funciona em qualquer lugar do Windows, não só no Solas', 'Capturar', () => send({ t: 'capture' }), 'print screenshot'),
        row('Tecla Print Screen', prtNote(), UI.toggle(settings.capPrtSc, (v) => { put('capPrtSc', v, { now: true }); draw(); }), 'prtsc atalho'),
        row('Atalho alternativo', 'Abre o editor · sempre ativo', UI.kbd('Alt+Shift+S')),
        toggle('capSave', 'Salvar uma cópia', 'Além de copiar, guarda o PNG em Imagens › Solas'),
      ] },
      { title: 'Seletor de cor', rows: [
        toggle('colorKey', 'Win+C abre o conta-gotas', 'Clique copia a cor · botão direito abre o painel completo', { now: true }, 'atalho'),
        link('Painel de cores', 'Roda de cor, variações, contraste e todos os formatos', 'Abrir', () => send({ t: 'picker' })),
      ] },
    ] },

    { id: 'integracoes', name: 'IA e mensagens', icon: ICONS.sparkles, groups: () => [
      { title: 'Área de IA', rows: [
        link('Assinaturas de IA', 'Contas do Claude Code e do Codex com medidor de quota ao vivo', 'Abrir Área de IA', () => AiUI.open(), 'claude codex agente'),
        toggle('aiDone', 'Avisar quando a resposta ficar pronta', 'Um card no canto da tela, só para respostas longas e com o Solas fora da frente', {}, 'notificação ia aviso'),
      ] },
      { title: 'WhatsApp', rows: [
        link('WhatsApp na gaveta', 'A página oficial, com a sessão guardada só neste PC', 'Abrir WhatsApp', () => WhatsappUI.open()),
        toggle('waAutoConnect', 'Receber em segundo plano', 'Avisos com a gaveta fechada · desligado, fecha após 2 min e libera a memória', { after: (v) => WhatsappUI.setKeep(v) }, 'whatsapp notificação'),
      ] },
      { title: 'Discord', rows: [
        link('Discord na gaveta', 'Cliente nativo, sem Discord Web · token protegido pelo Windows', 'Abrir Discord', () => DiscordUI.open()),
        row('Estilo visual', null, UI.seg([['glass', 'Vidro Solas'], ['classic', 'Clássico']], settings.dcTheme || 'glass',
          (v) => put('dcTheme', v, { after: () => DiscordUI.syncLayoutVars() })), 'discord tema'),
        toggle('dcAutoConnect', 'Conectar ao iniciar', 'Mantém avisos de DMs e menções em segundo plano', {}, 'discord notificação'),
      ] },
    ] },

    { id: 'desempenho', name: 'Desempenho', icon: ICONS.cpu, groups: () => [
      { title: 'Memória', rows: [
        toggle('suspendBg', 'Suspender abas em segundo plano', 'Abas paradas há 30 s dormem e acordam na hora · nunca as que tocam som', { after: syncPower }, 'ram'),
        link('Medidor de memória', 'Quanto cada parte do Solas está usando', 'Abrir', () => perfPanel(), 'ram processos'),
      ] },
      { title: 'Economia', rows: [
        toggle('autoEco', 'Ultraeconomia automática', 'Entra com jogo ou app em tela cheia, ou memória apertada · não pausa mídia', { after: syncPower }),
        row('Modo ultraleve', 'Menos processos e rasterização econômica · vale após reiniciar',
          UI.toggle(settings.ultraLight, (v) => { put('ultraLight', v, { now: true }); toast('Reinicie o Solas para aplicar'); }), 'leve'),
      ] },
    ] },

    { id: 'sobre', name: 'Sobre o Solas', icon: ICONS.info, groups: () => [
      { rows: [
        h('div.row.set-about', null, $('#brand .logo').cloneNode(true),
          h('div.rl', null, h('b', null, 'Solas'), h('small', null, BOOT.version ? `Versão ${BOOT.version}` : 'Versão de desenvolvimento')),
          UI.button('Checar atualizações', { onClick: () => { send({ t: 'updateCheck' }); toast('Procurando atualizações…'); } })),
        toggle('autoUpdate', 'Atualizar automaticamente', 'Baixa em segundo plano e aplica ao reiniciar, sem interromper você', {}, 'versão'),
      ] },
      { title: 'Mais', note: 'Motor WebView2 (Chromium do sistema). Seus dados ficam em %LOCALAPPDATA%\\Solas.', rows: [
        link('Novidades', 'O que chegou nesta versão', 'Ver', () => News.panel(), 'versão mudanças'),
        link('Boas-vindas', 'Refaça a apresentação e a importação inicial', 'Rever', () => Onboarding.open(), 'tutorial'),
      ] },
    ] },
  ];

  /* ── navegação ── */

  const sectionOf = (url) => SECTIONS.find((s) => s.id === String(url || '').slice(URL_PAGE.length + 1)) || SECTIONS[0];
  const visible = () => { const t = activeTab(); return !!t && isSettingsUrl(t.url); };

  function open(section) {
    Pop.hide({ instant: true, silent: true, focusPage: false });
    // gaveta flutuante cobriria a página
    for (const d of [DiscordUI, WhatsappUI, AiUI]) if (d.isFloatingOpen()) d.close();
    if (VaultUI.isOpen()) VaultUI.close();
    const url = typeof section === 'string' ? `${URL_PAGE}/${section}` : '';
    const has = curWs().tabs.find((id) => isSettingsUrl(S.tabs[id]?.url));
    const t = activeTab();
    if (has) {
      if (url) S.tabs[has].url = url;
      activate_(has, { sound: true });
    } else if (t && !t.url) go(url || URL_PAGE, t);
    else newTab(url || URL_PAGE);
  }

  function goTo(id) {
    const t = activeTab(); if (!t) return;
    t.url = `${URL_PAGE}/${id}`;
    query = '';
    refs.search.input.value = ''; refs.search.classList.remove('filled');
    renderPage(); renderAddress(); save('session');
  }

  /* ── desenho ── */

  // Tudo que a página mostra e que também muda fora dela (menus, atalhos, Rust).
  const KEYS = ['theme', 'material', 'orientation', 'railHidden', 'asciiBg', 'reduceMotion', 'sounds', 'volume', 'search', 'shield', 'bgRun',
    'capPrtSc', 'capSave', 'colorKey', 'dlWatch', 'dlQ', 'dlFx', 'pwOffer', 'pwFill', 'pwAuto', 'dcTheme', 'dcAutoConnect', 'waAutoConnect',
    'suspendBg', 'autoEco', 'ultraLight', 'autoUpdate', 'suggest', 'bmBar', 'smartScreen', 'tabCards', 'keys'];
  const signature = () => JSON.stringify([KEYS.map((k) => settings[k]), shieldReady, sysStatus.autostart, sysStatus.prt, sysStatus.defaultBrowser]);

  const fold = (s) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
  const groupEl = (g) => h('section.set-group', null,
    g.title ? h('h2', null, g.title) : null,
    h('div.set-card', null, g.rows.filter(Boolean)),
    g.note ? h('p.set-note', null, g.note) : null);

  function results(words) {
    const out = [];
    for (const s of SECTIONS) {
      const rows = s.groups().flatMap((g) => g.rows.filter((r) => {
        if (!r) return false;
        const text = fold([s.name, g.title, r.querySelector('.rl')?.textContent, r.dataset.words].join(' '));
        return words.every((w) => text.includes(w));
      }));
      if (rows.length) out.push(groupEl({ title: s.name, rows }));
    }
    return out.length ? out : [h('div.set-empty', null, svg(ICONS.search), h('b', null, 'Nada encontrado'), h('span', null, 'Tente outra palavra, como “tema” ou “senha”.'))];
  }

  function draw() {
    if (!refs) return;
    const cur = sectionOf(activeTab()?.url);
    const words = fold(query).split(/\s+/).filter(Boolean);
    const key = words.length ? 'busca' : cur.id;
    const same = key === shown;
    const { main, nav } = refs;
    const top = main.scrollTop;
    const focusables = () => $$('button, input', main);
    const at = same ? focusables().indexOf(document.activeElement) : -1;

    UI.closeDropdown(true);
    deps = [];
    const col = h('div.set-col' + (same ? '' : '.enter'), null,
      h('h1', null, words.length ? 'Resultados da busca' : cur.name),
      words.length ? results(words) : cur.groups().map(groupEl));
    main.replaceChildren(col);
    syncDeps();
    main.scrollTop = same ? top : 0;
    if (at >= 0) focusables()[at]?.focus({ preventScroll: true });

    for (const b of $$('button', nav)) {
      const on = !words.length && b.dataset.id === cur.id;
      b.classList.toggle('on', on);
      if (on) { b.setAttribute('aria-current', 'page'); b.scrollIntoView({ block: 'nearest', inline: 'nearest' }); } else b.removeAttribute('aria-current');
    }
    shown = key; sig = signature();
  }

  function renderPage() {
    const root = $('#settings-page');
    if (!refs) {
      const search = UI.field({ placeholder: 'Buscar nas configurações', icon: ICONS.search, onInput: (v) => { query = v; draw(); } });
      const nav = h('nav.set-nav', { 'aria-label': 'Seções' }, SECTIONS.map((s) =>
        h('button', { type: 'button', dataset: { id: s.id }, onclick: () => { Sound.play('click'); goTo(s.id); } }, svg(s.icon), h('span', null, s.name))));
      const main = h('div.set-main');
      main.addEventListener('scroll', () => UI.closeDropdown(true), { passive: true });
      refs = { nav, main, search };
      root.replaceChildren(h('div.set-layout', null, h('aside.set-side', null, h('div.set-title', null, 'Configurações'), search, nav), main));
    }
    const key = fold(query).trim() ? 'busca' : sectionOf(activeTab()?.url).id;
    if (key !== shown || sig !== signature()) draw();
  }

  return {
    open, renderPage, redraw: () => draw(),
    /* a página entrou na tela: o navegador padrão pode ter mudado no Windows */
    enter() { send({ t: 'defaultBrowser' }); renderPage(); },
    /* algo mudou fora da página */
    sync() { if (refs && visible() && sig !== signature()) draw(); },
    visible,
    focusSearch() { refs?.search.input.focus(); refs?.search.input.select(); },
  };
})();

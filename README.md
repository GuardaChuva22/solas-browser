<div align="center">

# ✦ Solas

**Seu navegador e espaço de trabalho tudo-em-um para Windows: moldura de vidro na GPU, espaços de trabalho, Área de IA Agêntica, Discord nativo, WhatsApp Web na gaveta, senhas, extensões do Chrome, captura de tela e bloqueio de anúncios.**

Rust · WebView2 · Windows.UI.Composition · ~22 MB

[Baixar a última versão](https://github.com/GuardaChuva22/solas-browser/releases/latest)

</div>

---

O Solas nasceu como uma moldura fina de vidro em volta da web e evoluiu para um **ambiente completo de trabalho no Windows**: além de navegar rápido com pouca memória, você resolve tudo no mesmo lugar — **IA agêntica com suas próprias assinaturas**, **Discord com chamada de voz**, **WhatsApp**, **senhas**, **downloads**, **prints anotados**, **conta-gotas ao vivo** e **downloads de vídeo** — sem precisar deixar dezenas de abas ou apps pesados abertos em segundo plano.

## A proposta do Solas

- **Menos apps pesados abertos.** Em vez de manter Electron/Web apps separados para Discord, WhatsApp e chats de IA, o Solas traz um cliente de Discord **nativo em Rust** e o WhatsApp Web integrados à barra lateral — abrindo instantaneamente numa gaveta de vidro por cima de qualquer site.
- **Vidro real na GPU, sem piscar.** A composição visual usa `Windows.UI.Composition` com desfoque Gaussiano direto na placa de vídeo (`Acrylic`, `Mica` ou sólido). Vídeos e animações continuam rodando ao vivo embaixo de menus, gavetas e painéis transparentes.
- **Privacidade e dados no seu PC.** Senhas, tokens do Discord e segredos das conexões da IA ficam criptografados com **Windows DPAPI** (só a sua conta do Windows consegue abrir). Sessão, histórico, favoritos e conversas ficam em `%LOCALAPPDATA%\Solas`.

---

## O que tem de novo e destaques

### Navegação, espaços e vidro real
- **Espaços de trabalho.** Listas de abas independentes na barra lateral, com nome e ícone. Mova abas entre espaços sem recarregar a página.
- **Abas no topo ou na lateral.** Alterne a qualquer momento com `Ctrl+B` sem perder nada. Arraste para reordenar, fixe, silencie ou reabra abas fechadas (`Ctrl+Shift+T`).
- **Tela dividida (`Ctrl+Shift+E`).** Duas páginas lado a lado: arraste uma aba para a metade da página e ajuste a divisão no meio.
- **Grupos de abas (`Ctrl+Shift+G`).** Com nome e cor, recolhem num clique. Ao parar o mouse numa aba, uma prévia mostra a página.
- **Modo leitura (`F9`) e Ler depois (`Ctrl+Shift+L`).** Só o texto, com fonte, largura e fundo à escolha e leitura em voz alta, e uma lista do que ficou para depois.
- **Do seu jeito.** Troque a tecla de cada atalho, escolha fundo, saudação e listas da página inicial e guarde tudo num arquivo de **backup** (sem senhas nem logins).
- **Paleta de comandos (`Ctrl+L` / `Ctrl+K`).** Busque em abas abertas, favoritos, histórico e comandos do navegador no mesmo lugar. Use `@` para pesquisar em todos os espaços.
- **Proteção embutida.** O [uBlock Origin](https://github.com/gorhill/uBlock) vem instalado e atualizado sozinho, com painel de filtros e sites liberados. O SmartScreen avisa sobre páginas e downloads perigosos (dá para desligar).
- **Painel do site e limpeza de dados.** Permissões, cookies e certificado de cada site num clique, limpeza por período, barra de favoritos e buscas com atalho.
- **Volume por aba.** Ajuste o som de cada aba, não só o mudo.
- **Página inicial viva.** Relógio, busca, sites frequentes e um fundo ASCII animado na GPU que reage ao mouse (pausa automaticamente fora da tela inicial).
- **Modo foco (`Ctrl+Shift+S`).** Esconde toda a moldura e deixa apenas a página.
- **Tema claro, escuro e sons.** Acompanha o sistema automaticamente, com sons de interface próprios e volume ajustável.
- **Sempre à mão na bandeja.** Fechar a janela pode manter o Solas discreto na bandeja do Windows: o que está tocando segue tocando, os atalhos globais continuam ativos e ele pode iniciar junto com o Windows.

---

### Área de IA Agêntica (`Ctrl+Shift+A`)

Uma central completa de assistentes e agentes de IA integrada ao navegador — usando as **suas próprias assinaturas e CLIs locais**, com medidor de limite ao vivo e ferramentas conectadas aos seus apps:

- **Múltiplas contas e provedores:** conecte quantas assinaturas quiser de **Claude Code**, **OpenAI Codex** e **Antigravity (`agy`)**, com importação em 1 clique das sessões já logadas no PC ou perfis isolados por conta.
- **Medidor de quota ao vivo:** acompanhe na barra lateral quanto resta da janela de uso de cada conta e troque de conta, modelo ou nível de esforço (**Rápido**, **Médio**, **Alto**, etc.) antes ou durante qualquer conversa.
- **Perguntar sobre a página (`Ctrl+Shift+Q`):** leve a página aberta ou o texto selecionado para a conversa, também pelo botão direito. Páginas de banco e de login são recusadas.
- **Tentar de novo, ramificar e comparar:** refaça uma resposta com outro modelo sem perder a anterior, continue de qualquer ponto em outra conversa ou mande a mesma pergunta para até quatro modelos lado a lado.
- **Biblioteca:** prompts com campos para preencher, mensagens favoritas, painel de uso por modelo e conta, e lixeira de 30 dias. As conversas têm busca no texto e saem em Markdown, HTML ou PDF.
- **Projetos, pastas e anexos:** organize conversas por projeto/pasta de trabalho e anexe imagens ou arquivos arrastando, colando (`Ctrl+V`) ou pelo seletor. Imagens geradas aparecem direto no chat com visualizador em tela cheia.
- **Equipe de Agentes Especializados (`Braço Direito`):** crie um agente principal (**Braço Direito**) e especialistas dedicados, cada um com seu próprio cérebro (conta + modelo), personalidade (`SOUL.md`), memória persistente (`MEMORY.md`), habilidades (`SKILLS.md`), memória compartilhada da equipe e conversa privada.
- **Cérebro dos agentes:** ative em **Cérebro → Memória** (baixa 332 MB uma vez) e cada agente passa a buscar **por sentido** em memórias, conversas e documentos, num motor que roda no seu PC, sem gastar tokens. Ele lembra sozinho do que importa para a mensagem, mostra o que lembrou (com 👍/👎), guarda o histórico do que mudou e desenha tudo num **mapa 3D**.
- **Documentos:** notas, páginas interativas, sites, conversas, imagens, tabelas e arquivos num só lugar, com busca por sentido, histórico de versões e lixeira de 30 dias. Você e os agentes editam o mesmo documento, e você escolhe quem vê cada um. Cite na conversa com `@`; guarde pelo menu da aba, da mensagem, do arquivo ou do print. Imagens e PDFs são lidos pelo próprio Windows.
- **Autonomia com limites:** agentes tocam **missões** com plano e prazo e, quando rodam sozinhos, ações nos apps conectados viram um **cartão para você aprovar**, a menos que já tenha liberado. Você define o que cada um pode fazer.
- **Automações agendadas:** programe tarefas para rodar sozinhas por intervalo, diariamente, por dias da semana, mensalmente, em data única ou expressão `cron`, escolhendo entre sessão nova ou contínua e mantendo histórico das execuções.
- **60+ Conexões & MCPs:** conecte **Google** (Gmail, Drive, Agenda, Planilhas, Tarefas, Contatos e YouTube), **Instagram**, **LinkedIn**, **Spotify**, **ElevenLabs**, **iFood**, **Mercado Livre**, **Shopee**, **AliExpress**, **Pluggy / Pix / NFS-e**, **Google Flow** (geração de imagens/vídeos), **Notion**, **ClickUp**, **Linear**, **GitHub**, **Supabase**, **Vercel**, **Canva**, **Zapier**, **Make** e servidores MCP locais/remotos customizados (HTTP e Stdio, com OAuth 2.1 + PKCE).
- **Integrado ao WhatsApp do Solas:** a IA pode consultar conversas recentes (com opção de modo **Só leitura**) e, quando você pedir para responder alguém, exibe um **cartão de confirmação na tela** — ela nunca envia uma mensagem sem o seu clique.
- **Modos de segurança e eficiência:** alterne entre modo **Agente** (executa comandos e edita arquivos) e **Leitura** (apenas analisa sem alterar nada), além do **Modo Ultra Eficiente** para economizar tokens e tempo.

---

### Discord nativo embutido (`Ctrl+Shift+D`)

Um cliente Discord completo direto em Rust (sem abrir Discord Web), em gaveta de vidro ou encaixado na lateral:

- **Login seguro:** entre com seu token (salvo criptografado no cofre Windows DPAPI, sem voltar para o JavaScript) ou e-mail e senha (com suporte a verificação em duas etapas).
- **Servidores, pastas, DMs e amigos:** navegue por canais de texto, fóruns, anúncios, mensagens fixadas, threads, busca no canal (`Ctrl+F`), troca rápida (`Ctrl+P`), respostas, reações, edição, encaminhamento e anexos com visualizador de imagens.
- **Chamadas de voz nativas em Rust:** áudio **Opus** 48 kHz estéreo via **WASAPI**, com criptografia ponta a ponta **DAVE** obrigatória, escolha de microfone e saída, teste de microfone, volume individual por participante, detecção de voz (VAD), **Push-to-Talk** / **Push-to-Mute** e **atalhos globais** (`Ctrl+Shift+M` para mutar, `Ctrl+Shift+K` para ensurdecer) que funcionam mesmo dentro de jogos ou com o Solas na bandeja.
- **Visual e sons:** escolha entre o tema **Vidro Solas** ou **Clássico**, com os sons característicos de entrar/sair da chamada, mutar e notificações.

---

### WhatsApp na gaveta (`Ctrl+Shift+W`)

O WhatsApp Web oficial numa gaveta de vidro, com a sessão guardada só neste PC:

- **Sempre à mão:** abre por cima da página ou encaixado ao lado dela.
- **Avisos em segundo plano:** com a gaveta fechada, as notificações continuam chegando (opcional).
- **Ponte com a Área de IA:** a IA consulta conversas quando você pede e só envia depois da sua confirmação.

---

### Extensões do Chrome

O Solas carrega **extensões do Chrome/Chromium** direto no WebView2, com a interface do navegador protegida (nenhuma extensão alcança suas conversas, senhas ou a moldura do Solas):

- **Instale de vários jeitos:** pelo botão **Adicionar ao Solas** na Chrome Web Store, por link/ID, por uma pasta descompactada ou trazendo as já instaladas de outro navegador na importação. As **permissões aparecem antes de instalar**.
- **Gerencie em um lugar:** ative/desative, **fixe na barra**, abra o popup, atualize e remova. A busca por atualizações roda diariamente.
- **Limites do motor:** extensões que dependem de um programa externo no PC (host nativo) ou de APIs não expostas pelo WebView2 podem não funcionar — o Solas avisa antes de instalar.

### Onboarding de boas-vindas

Na primeira execução, uma tela guiada ajuda a deixar tudo pronto: **importar** de outro navegador, escolher **tema ao vivo**, ligar **extensões e proteção**, conectar **IA e WhatsApp** e definir o Solas como **navegador padrão**.

### Gerenciador de senhas, importação e downloads

- **Cofre de senhas local:** ao entrar em um site, o Solas oferece salvar sua senha criptografada com **Windows DPAPI** e exibe as contas salvas ao clicar no campo de login (só preenche quando você clica). Gerencie, revele, copie ou apague em **Configurações → Senhas salvas**.
- **Importação completa em 1 clique:** traga **favoritos (com pastas), histórico, abas abertas, buscador padrão, endereços e senhas** do **Chrome, Edge, Brave, Vivaldi, Opera, Opera GX, Arc** e **Firefox**, além de senhas via **CSV**. As extensões também podem vir junto.
- **Migrar contas logadas:** o Solas traz as **sessões abertas (cookies)** do Chrome, Edge, Brave e Vivaldi **sem precisar da senha** — útil para contas que você só tem logadas em outro navegador. Sem burlar nenhuma chave: o próprio navegador de origem é aberto por alguns segundos, sem janela, sobre uma cópia do perfil, e entrega as sessões já decriptadas (inclusive os cookies novos com *App-Bound Encryption*). Tudo no **mesmo PC e usuário do Windows**.
- **Downloads (`Ctrl+J` ou `solas://downloads`):** miniaturas e ícones reais do Windows, lista ou grade, categorias, busca, gráfico de velocidade, prévia com `Espaço` (imagem, vídeo, áudio e PDF), seleção múltipla, renomear, SHA-256 e Lixeira. **Arraste qualquer download para dentro de um site**, para uma pasta ou para outro programa, também a partir do painel do botão na barra superior.
- **Torrents:** clique num link magnet ou abra um `.torrent`, escolha os arquivos e a pasta e baixe sem outro programa. Tem fila, limites de velocidade, modo econômico com horário, detalhes de peças, arquivos e pares, conferência, troca de pasta, proxy SOCKS5 e regra para parar de compartilhar. O vídeo toca **enquanto baixa**, no Solas ou no seu player. O motor é o [librqbit](https://github.com/ikatson/rqbit), em Rust; ainda não há suporte a torrents só v2, web seeds e criptografia de protocolo.
- **Acelerador:** arquivos a partir de 16 MB são baixados em várias conexões quando o servidor permite, com pausa e retomada mesmo depois de fechar o Solas. Se o servidor recusar, o download comum continua.

---

### Captura de tela do Windows inteiro

Congela todos os monitores na hora, funcionando em qualquer lugar do Windows:

- **Print rápido (`PrtSc`).** Arraste para recortar: a área vai direto para a área de transferência e a tela some. Pressione `E` no meio do caminho para abrir o editor.
- **Capturar e editar (`Shift+PrtSc` ou `Alt+Shift+S`).** Abre o editor por cima de tudo:
  - **Recorte:** a tela escurece suave e só a área escolhida fica nítida. Alças para ajustar, setas para mover pixel a pixel e `Ctrl+A` para pegar a tela inteira.
  - **Anotações:** caneta (`P`), linha (`L`), seta (`A`), retângulo (`R`), marca-texto (`M`), texto (`T`) e desfoque pixelado (`B`), em 6 cores (`1…6`) e 3 espessuras (`[` `]` ou roda do mouse). `Shift` alinha em 45° ou faz quadrado. Desfazer e refazer.
  - **Pronto:** `Enter` ou `Ctrl+C` copia (e, se ativado, salva o PNG em `Imagens\Solas`); `Ctrl+S` apenas salva; `Esc` ou clique direito sai. Um card de vidro confirma com miniatura, **Abrir** e **Mostrar na pasta**.

> O Solas captura a tecla `Print Screen` antes da Ferramenta de Captura do Windows quando a opção está ligada em Configurações. `Alt+PrtSc` e `Win+PrtSc` continuam com o Windows.

---

### Vídeos de links copiados

Copiou um link de vídeo (**YouTube, X, Instagram, TikTok, Facebook, Pinterest, Reddit, Vimeo, Twitch, Threads, Bluesky, Dailymotion, Streamable, Kick, Rumble, Bilibili, LinkedIn…**) em qualquer app do Windows? Um card de vidro aparece no canto da tela com miniatura, título e duração. Escolha a qualidade ou **MP3** e clique em **Baixar** para salvar direto em **Downloads**.

- Links que *certamente* são vídeo (YouTube, Reels, TikTok…) mostram o card na hora; posts que *podem* ter vídeo (X, `/p/` do Instagram, Pinterest, Reddit…) são conferidos em silêncio e o card só aparece se houver vídeo.
- **Posts que pedem login:** o Solas repassa ao `yt-dlp` apenas os cookies da sua sessão no próprio Solas (em arquivo temporário apagado logo após o uso). Entre no site uma vez pelo Solas e pronto.
- **X com plano B:** API padrão → API *syndication* → plano B opcional via `fxtwitter` para posts sensíveis ou citações (pode ser desligado nas Configurações).
- **Sempre em dia:** checagem diária do `yt-dlp` e atualização automática quando algum site muda. No primeiro uso, o card baixa `yt-dlp`, `FFmpeg` e `Deno` do GitHub oficial conferindo o `SHA-256` publicado (ou reaproveita se o Peel já estiver instalado).

---

### Seletor de cor ao vivo (`Win+C`)

`Win+C` exibe uma lente que segue o cursor sobre a tela **ao vivo** (sem congelar nem capturar: vídeos e animações continuam rodando), mostrando o pixel ampliado, o código e o nome da cor.

- **Clique** copia no formato marcado com ★ (`HEX` por padrão). **Botão direito** (ou `Shift+Enter`) abre o painel completo.
- **Roda do mouse** ajusta o zoom da lente; **setas** andam 1 pixel (`Shift`: 10 pixels).
- **Painel de cores:** roda HSV, trilhos de matiz, saturação e brilho, comparação antes/agora, 11 variações do claro ao escuro, contraste WCAG com texto branco e preto, cores recentes e cópia em **HEX, RGB, HSL, HSV, CMYK e OKLCH**.

---

## Navegação da IA

Na Área de IA, os agentes locais usam `solas_browser` para navegar na web geral. O primeiro `open` cria ou reutiliza o espaço **IA**. Você pode entrar nele para acompanhar o trabalho e usar o menu da aba para interromper o acesso. As abas da IA começam silenciadas, usam um perfil privado por conversa e ficam disponíveis durante a sessão do navegador. Ao reiniciar, o espaço permanece e as páginas privadas são descartadas.

Para usar uma página já aberta em outro espaço, peça ao agente para usar a sua aba. Em `request_tab`, escolha uma aba carregada e permita apenas leitura ou também interações. A leitura inclui capturas de tela. O acesso termina ao mudar a URL, ao revogar pelo menu, em `release` ou ao encerrar o turno. O agente não pode fechar a aba pessoal. Serviços com conectores obrigatórios continuam usando seus conectores.

Use `list` para recuperar os IDs autorizados, `observe` para obter texto e referências, `accessibility` para a árvore do Chromium e `screenshot` para a imagem. Interaja com `click`, `fill`, `select`, `press` e `scroll`. Verifique o resultado com `wait` e uma nova leitura. Referências expiram ao observar novamente ou trocar o documento. Abas próprias aceitam `navigate`, `back`, `forward`, `reload` e `close`.

### Código na página

`eval` roda o JavaScript de `text` na própria página e devolve o resultado. Aceita `await`, `return` e Promises, com até 100 mil caracteres e 120 segundos em `timeout_ms`.

```json
{"action":"eval","tab":"b1","text":"return await (await fetch('/modelo.glb')).blob()","file":"meshy/modelo.glb"}
```

- **`file`** salva o resultado dentro da pasta Downloads e devolve o caminho em `saved`. Blob, ArrayBuffer, arrays tipados e data URLs em base64 viram o arquivo binário, até 64 MB. Texto e objetos são gravados como texto. Nada é sobrescrito e caminhos fora de Downloads são recusados.
- **`init_script`** em `open`, `navigate` e `reload` roda antes de qualquer script da página e vale para uma carga só. Ele roda dentro de uma função: exponha valores por `window`. A resposta traz `ok` ou o erro.
- **Downloads** iniciados pela página durante um `eval`, `click` ou `press` da IA vão direto para Downloads. O caminho e o estado aparecem em `downloads`, também em `list`. Fora de uma ação da IA, continuam bloqueados.
- **Permissão:** numa aba pessoal, é preciso compartilhar com interações, e o Solas mostra o código e pergunta na primeira vez em cada site da conversa. A permissão some ao fechar o Solas. As abas da IA não perguntam, porque não têm as suas contas.

### DevTools IA

Abra o menu de uma aba do espaço **IA** ou de uma aba compartilhada e escolha **DevTools IA**. O painel indica a permissão e a última ação enquanto está aberto. **Revogar** interrompe o acesso. A ferramenta usa o WebView2 dessa aba. A execução em segundo plano não seleciona a aba nem abre outro navegador.

| Painel | Como usar | Ações de `solas_browser` |
| --- | --- | --- |
| Inspecionar | Deixe o seletor vazio para o documento ou informe um seletor único. Confira a caixa, os filhos, o HTML sanitizado, os estilos computados e as regras CSS acessíveis. | `inspect`, `html`, `styles`, `rules` |
| Editar | Capture o antes. Aplique texto, HTML simples, atributo visual ou CSS. Compare as duas capturas e o mapa de pixels diferentes. Confira o histórico antes de restaurar. | `baseline`, `edit`, `compare`, `history`, `undo`, `redo`, `reset` |
| Diagnóstico | Inicie a captura antes de reproduzir o problema. Consulte Rede e Console. Pare para paginar um conjunto estável de eventos. | `trace_start`, `network`, `console`, `trace_stop` |
| Diagnóstico | Consulte contagens e uso de armazenamento, cache estimado, tempos e recursos. Teste larguras de 390, 768 e 1440 px, com restauração automática. | `storage`, `performance`, `responsive` |
| Overrides | Salve o histórico para reaplicar ao carregar o endereço exato. Liste e remova itens ou limpe a lista. Copie o CSS exportável e o HTML sanitizado por partes. | `save_overrides`, `overrides`, `remove_override`, `clear_overrides`, `export_css`, `export_html` |
| Projeto | Escolha um arquivo local, confira o diff e confirme a gravação ou a reversão. | Exclusivo da interface do Solas |

Com permissão de interação, obtenha o identificador com `list` e substitua `b1` no exemplo.

```json
{"action":"edit","tab":"b1","selector":"#titulo","kind":"css","name":"color","value":"#2867cc"}
```

- Use `kind` igual a `text`, `html`, `css` ou `attribute`. Omita `value` para remover uma propriedade inline ou um atributo permitido. HTML aceita elementos visuais simples com `class`, `title` ou `aria-label`. Scripts, URLs ativas e manipuladores de eventos não são aceitos. A página pode reagir a alterações do DOM. O histórico interrompe a reversão se o trecho mudou.
- Passe o `next` recebido como `offset`. O HTML do documento principal é limitado a 4 milhões de caracteres, 100 mil nós e 16 mil caracteres por parte. Omite scripts, URLs, formulários protegidos, conteúdo de frames e árvores Shadow DOM. Regras de folhas inacessíveis por origem são contabilizadas. A busca examina até 15 mil regras.
- Cada captura de eventos substitui a anterior. A coleta dura até 5 minutos, com 300 eventos por lista e 60 por consulta, limitada ao endereço e à autorização. O identificador local relaciona solicitação, status, tempos, cache e falhas. Console mostra nível, quantidade de argumentos, classe de erro e localização quando disponíveis. Cabeçalhos, corpos, cookies, valores de armazenamento e argumentos de console ficam fora dos resultados. Filtros de texto e imagem são heurísticos. Evite compartilhar páginas com segredos visíveis.
- `responsive` aceita `sizes` com até 6 pares de 240 a 2560 px. Mede o layout no motor de desktop. Imagens exigem o mesmo tamanho de captura. Rolagem, vídeos e animações podem impedir ou alterar a comparação.
- São até 40 edições e 12 endereços por aba, com 100 KB de overrides por endereço. `remove_override` usa índice a partir de zero em `offset`. Remover afeta a próxima carga. Para mudar também o conteúdo atual, restaure o histórico. O encerramento da aba ou a revogação elimina os overrides. Na aba pessoal isso ocorre também ao encerrar o turno ou mudar a URL. Edições já aplicadas podem permanecer visíveis até recarregar.
- **Projeto** aceita CSS e HTML estático editáveis em UTF-8 de até 2 MB. O CSS é anexado ao final com seletores simples. No HTML, o trecho anterior da última edição compatível precisa ocorrer uma única vez e coincidir literalmente com o arquivo. A prévia dura 5 minutos. A última gravação pode ser revertida por uma hora na mesma aba e URL enquanto o acesso continuar autorizado. O Solas verifica alterações externas antes de gravar e não executa deploy. Monitores externos de arquivos podem reagir à gravação.

Para validar no Windows, rode `cargo check`, `cargo test -- --include-ignored` e `cargo build`. O teste de WebView2 usa perfil temporário, documento local e o painel com respostas de interface simuladas. Rode `node tools/test_native_browser.js caminho\para\solas.exe` para verificar o espaço IA e o hub MCP via stdio com um canal local de teste.

## Pouca memória

O Solas usa o WebView2 (o motor Chromium que já vem no Windows) com várias otimizações para manter o consumo baixo mesmo com muitas abas e ferramentas abertas:

| Técnica | O que faz |
| --- | --- |
| Ambiente único | Um só processo de navegador, GPU e rede compartilhado para todas as abas. |
| Um processo por site | Várias abas do mesmo site dividem o mesmo processo. |
| Abas preguiçosas | Novas abas e abas restauradas não criam página até serem abertas. A página inicial é desenhada pela própria interface. |
| Memória baixa no fundo | Abas ocultas entram no modo de economia de memória do motor. |
| Suspensão em segundo plano | Abas paradas há 30 s dormem (JS congela e superfície de vídeo é liberada) e acordam na hora sem recarregar. **Nunca** suspende abas tocando som. |
| Ultraeconomia automática | Ao detectar jogo ou app em tela cheia, ou memória apertada, suspende abas paradas mais cedo e pausa animações — sem interromper vídeo, música ou podcast. |
| Serviços extras desligados | Telemetria, componentes e processos paralelos desnecessários ficam de fora. |
| Modo ultraleve | Opcional nas Configurações: reduz ainda mais os processos de página e ativa rasterização econômica. |

Acompanhe o consumo real por processo em **Menu ⋯ → Desempenho e memória**.

---

## Instalação

1. Baixe **`Solas-v0.7.2-windows-x64.zip`** (recomendado) ou **`solas.exe`** na [página de versões](https://github.com/GuardaChuva22/solas-browser/releases/latest).
2. Extraia (se baixou o `.zip`) e abra o `solas.exe`. Na primeira vez ele cria os atalhos no Menu Iniciar (aparece na pesquisa do Windows) e na Área de Trabalho. Aberto direto do `.zip` ou da pasta Downloads, ele antes se copia para `%LOCALAPPDATA%\Programs\Solas`.

Feito e testado no **Windows 11 (x64)**; o Windows 10 também funciona. Requer o [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/), que já vem instalado no Windows 11.

> **Atualização automática:** a partir da versão 0.4.0 o Solas verifica novas releases no GitHub em segundo plano, baixa o pacote (conferindo o SHA-256) e **aplica ao fechar** — na próxima abertura já roda a versão nova, sem reinstalar. Um aviso discreto oferece **Reiniciar agora** para quem não quiser esperar. Dá para desligar em **Configurações → Sobre → Atualizar automaticamente**, ou checar na hora em **Checar agora**.

> O executável ainda não é assinado digitalmente, então o Windows SmartScreen pode avisar na primeira vez: clique em **Mais informações → Executar assim mesmo**.

---

## Atalhos

| Atalho | Ação |
| --- | --- |
| `Ctrl+T` / `Ctrl+W` | Nova aba / fechar aba |
| `Ctrl+Shift+T` | Reabrir aba fechada |
| `Ctrl+L` · `Alt+D` · `F6` | Barra de endereço |
| `Ctrl+K` | Paleta de comandos |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Trocar de aba (ordem de uso) |
| `Ctrl+1…8` / `Ctrl+9` | Ir para a aba N / última aba |
| `Alt+1…9` | Ir para o espaço N |
| `Ctrl+D` | Favoritar |
| `Ctrl+F` | Localizar na página (ou na conversa no Discord/WhatsApp/IA) |
| `Ctrl+H` / `Ctrl+J` | Histórico / Downloads |
| `Ctrl+B` | Abas no topo ↔ na lateral |
| `Ctrl+Shift+E` | Dividir a tela / separar |
| `Ctrl+Shift+G` | Agrupar a aba / tirar do grupo |
| `F9` | Modo leitura |
| `Ctrl+Shift+L` | Guardar em Ler depois |
| `Ctrl+Shift+Q` | Perguntar à IA sobre a página |
| `Ctrl+Shift+S` | Modo foco |
| `Ctrl+Shift+M` | Silenciar aba (ou mutar mic no Discord, configurável) |
| `Ctrl+Shift+K` | Ensurdecer áudio no Discord (atalho global) |
| `Ctrl+Shift+A` | Abrir / fechar **Área de IA** |
| `Ctrl+Shift+D` | Abrir / fechar **Discord** |
| `Ctrl+Shift+W` | Abrir / fechar **WhatsApp** |
| `Ctrl+R` · `F5` | Recarregar |
| `Alt+←` / `Alt+→` | Voltar / avançar |
| `Ctrl+,` | Configurações |
| `F11` | Tela cheia |
| `PrtSc` | Print rápido: escolhe a área e copia (em qualquer lugar do Windows) |
| `Shift+PrtSc` · `Alt+Shift+S` | Captura com editor |
| `Win+C` | Seletor de cor ao vivo |

---

## Compilar

Requer [Rust](https://rustup.rs) (stable) no Windows e [Go](https://go.dev): o build compila e embute o motor de conectores nativos (sem Go, o Solas compila, mas sem eles).

```powershell
cargo build --release

# Opcional: a mesma ponte para o Solas Hub no servidor (arm64 ou amd64), ao lado do solas.exe
$env:GOOS="linux"; $env:GOARCH="arm64"; $env:CGO_ENABLED="0"
cd tools\avora-bridge
go build -trimpath -ldflags="-s -w" -o ..\..\target\release\avora-bridge-linux-arm64 .
Remove-Item Env:GOOS, Env:GOARCH, Env:CGO_ENABLED
```

O executável principal sai em `target\release\solas.exe` com toda a interface embutida. Em modo debug (`cargo run`), a interface é lida direto de `ui/`, então mudanças em HTML, CSS e JS exigem apenas reabrir o app.

---

## Arquitetura

```
src/
  main.rs       janela nativa (tao), orquestração de abas, bandeja, atalhos e IPC
  comp.rs       árvore visual Windows.UI.Composition + WebView2 CompositionController (blur GPU e cantos arredondados)
  shield.rs     baixa e atualiza o uBlock Origin, carregado como extensão do WebView2
  site.rs       painel do site (permissões, cookies, certificado), limpeza por período e sugestões de busca
  power.rs      detecção de jogo / tela cheia / memória apertada para ultraeconomia
  system.rs     instância única, iniciar com o Windows, área de transferência, monitores
  capture.rs    congela a tela (GDI), copia e salva o PNG
  eyedrop.rs    conta-gotas ao vivo: lê pixels em volta do cursor com ganchos globais
  dlhub.rs      área de downloads: pastas, preferências e ordens da tela
  fastdl.rs     acelerador: várias conexões, pausa, retomada e limite de velocidade
  torrents/     cliente de torrent sobre o librqbit, nomes seguros no Windows e player durante o download
  shellfx.rs    miniaturas, copiar, arrastar e Lixeira pelo próprio Windows
  media.rs      vídeos copiados: detecção, yt-dlp/FFmpeg/Deno, cookies da sessão
  passwords.rs  cofre de senhas com Windows DPAPI (salvar/preencher ao clicar)
  importer.rs   importa favoritos, histórico, abas, buscador, endereços e senhas de outros navegadores
  cookies.rs    migra contas logadas (cookies) rodando o próprio navegador de origem via CDP, sem burlar chave
  extensions.rs extensões do Chrome/Chromium no WebView2 (loja, link, pasta, importação; permissões e atualização)
  default_browser.rs  registrar e definir o Solas como navegador padrão do Windows
  updater.rs    auto-atualização pelas releases do GitHub (baixa, confere SHA-256 e troca ao sair)
  webfetch.rs   proxy local via WebView2 oculta para conectores atrás de desafio anti-robô e Google Flow
  ai/           Área de IA: contas/quotas, equipes, agendamentos, missões, permissões, mídia/anexos, MCP Hub (--mcp-hub)
    brain/      cérebro dos agentes: SQLite FTS5 + busca por sentido local (llama.cpp), grafo e organização diária
    docs/       Documentos: versões, edição simultânea e leitura de imagens e PDFs pelo Windows
  discord/      cliente Discord nativo: Gateway zlib-stream, REST, cofre DPAPI e voz DAVE E2EE (Opus + WASAPI)
  wa_web.rs     WhatsApp Web na gaveta e ponte segura para a IA
tools/
  avora-bridge/ conectores nativos em Go (Google, Instagram, Spotify, iFood, Mercado Livre, Pluggy/Pix…)
  flow-mcp/     servidor MCP para automação do Google Flow na WebView oculta
ui/
  index.html    estrutura da moldura e gavetas
  core.js       comum a todas as janelas: h(), svg(), ponte com o Rust e sons
  app.js        estado (espaços, abas, sessão), paleta, painéis, atalhos e configurações
  ai*           interface da Área de IA: equipes de agentes, cérebro, Documentos, automações e conexões
  discord*      interface do cliente Discord nativo e controles de voz
  wa-web.*      gaveta do WhatsApp Web
  browse.*      barra de favoritos, limpeza de dados, painel do site e buscas com atalho
  settings.*    página de configurações (solas://settings)
  passwords.js  gerenciador de senhas e aviso de login
  import.js     tela de importação de outro navegador (dados, contas logadas, extensões) e painel de favoritos
  onboarding.*  tela de boas-vindas da primeira execução
  extensions.js gerenciador de extensões do Chrome
  downloads*    painel do botão, página solas://downloads, torrents e arrastar para fora
  capture.*     editor de captura de tela (recorte e anotações)
  float.*       cards de vidro por cima do Windows (notificações, confirmações e menu da bandeja)
  lens.*        lente do conta-gotas ao vivo
  picker.*      painel de cores (roda HSV, variações, contraste e formatos)
  media.*       cards de download de vídeo no canto da tela
  kit.js/css    Design Kit do Solas (botões, toggles, dropdowns, sliders, campos…)
  glow.css      camada de brilhos
  ascii.js      fundo animado da página inicial (WebGL)
  sounds/       efeitos sonoros da interface (tools/render_sounds.py) e alertas de voz/chat
```

- **A interface é dona do estado de navegação.** Espaços, abas, ordem e sessão vivem em `ui/app.js`; o Rust controla as WebViews e conversa por mensagens JSON.
- **Composição visual na GPU.** Em vez de alternar janelas nativas por cima da UI, `src/comp.rs` combina a aba ativa, camadas de `GaussianBlurEffect` e a moldura HTML numa única árvore `Windows.UI.Composition`, permitindo vidro real com vídeo rodando ao vivo embaixo.
- **Núcleo residente.** Processo único para o navegador, bandeja e atalhos globais, além de modo `--mcp-hub` sob demanda para servir ferramentas locais aos agentes de IA.

## Créditos

- [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) · [wry e tao](https://github.com/tauri-apps) · [window-vibrancy](https://github.com/tauri-apps/window-vibrancy)
- [uBlock Origin](https://github.com/gorhill/uBlock) · [EasyList e EasyPrivacy](https://easylist.to) · [EasyList Portuguese](https://easylist.to)
- [davey](https://crates.io/crates/davey) · [rusty-opus](https://crates.io/crates/rusty-opus) · [cpal](https://crates.io/crates/cpal)
- [flow-mcp](tools/flow-mcp/LICENSE-flow-mcp)

## Licença

[MIT](LICENSE)

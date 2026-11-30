<div align="center">

# ✦ Solas

**Um navegador leve para Windows, com moldura de vidro, espaços de trabalho e bloqueio de anúncios embutido.**

Rust · WebView2 · ~5 MB

[Baixar a última versão](https://github.com/GuardaChuva22/solas-browser/releases/latest)

</div>

---

Solas é uma moldura fina em volta da web: abas no topo ou na lateral, espaços de trabalho como no Opera, vidro de verdade (Acrylic do Windows), sons de interface e animações que respondem no primeiro quadro, sem abrir mão de pouca memória.

## Destaques

- **Vidro de verdade.** A janela usa Acrylic do Windows, que desfoca o que está atrás dela, ou Mica ou sólido, à sua escolha. Painéis e menus por cima da página desfocam só o que está atrás deles.
- **Espaços de trabalho.** Listas de abas independentes numa faixa lateral, com nome e ícone. Abas podem ser movidas entre espaços sem recarregar.
- **Abas no topo ou na lateral.** Troca com `Ctrl+B`, sem perder nada. Arrastar para reordenar, fixar, silenciar e reabrir as fechadas.
- **Paleta de comandos.** `Ctrl+L` / `Ctrl+K` buscam em abas abertas, favoritos, histórico e comandos. `@` busca em todos os espaços.
- **Proteção embutida.** [adblock-rust](https://github.com/brave/adblock-rust) (o motor do Brave) com EasyList, EasyPrivacy e lista PT-BR, bloqueando antes da rede, mais filtros cosméticos. Pausa por aba e exceções por site.
- **Sons de interface.** Um kit próprio gerado com [earshot](https://github.com/Leonxlnx/earshot), com volume ajustável.
- **Página inicial viva.** Relógio, busca, sites frequentes e um fundo ASCII animado na GPU que reage ao mouse.
- **Modo foco.** Esconde toda a moldura e deixa só a página (`Ctrl+Shift+S`).
- **Tema claro e escuro.** Segue o sistema, com uma identidade grafite neutra e destaque branco.

## Pouca memória

Solas usa o WebView2 (o Chromium que já vem no Windows) com uma série de cuidados para gastar o mínimo:

| Técnica | O que faz |
| --- | --- |
| Ambiente único | Um só processo de navegador, GPU e rede para todas as abas. |
| Um processo por site | Várias abas do mesmo site dividem o mesmo processo. |
| Abas preguiçosas | Novas abas e abas restauradas não criam página até serem abertas. A página inicial é desenhada pela própria interface, sem custo. |
| Memória baixa no fundo | Abas escondidas entram no modo de memória baixa do motor. |
| Suspensão em segundo plano | Abas paradas há 30 s dormem: o JavaScript congela e a superfície de vídeo é liberada. Acordam na hora, sem recarregar. **Nunca** suspende o que está tocando som. |
| Ultraeconomia automática | Ao detectar um jogo ou app em tela cheia, ou memória do sistema apertada, o Solas suspende o que está parado mais cedo e pausa as animações. Vídeo, música e podcast continuam tocando. |
| Serviços de fundo desligados | Telemetria, componentes e recursos extras do Edge ficam de fora. |
| Modo ultraleve | Opcional: limita os processos de página e liga o modo de baixo consumo do Chromium. |

O medidor em **Menu → Desempenho e memória** mostra o consumo real, separado por processo.

## Instalação

1. Baixe `solas.exe` na [página de versões](https://github.com/GuardaChuva22/solas-browser/releases/latest).
2. Abra. Não precisa instalar.

Feito e testado no Windows 11 (x64); o Windows 10 deve funcionar. Requer o [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/), que já vem no Windows 11. Os seus dados (sessão, histórico, favoritos, configurações e o perfil do navegador) ficam em `%LOCALAPPDATA%\Solas`.

> O executável ainda não é assinado, então o Windows SmartScreen pode avisar na primeira vez: **Mais informações → Executar assim mesmo**.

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
| `Ctrl+F` | Localizar na página |
| `Ctrl+H` | Histórico |
| `Ctrl+B` | Abas no topo ↔ na lateral |
| `Ctrl+Shift+S` | Modo foco |
| `Ctrl+Shift+M` | Silenciar aba |
| `Ctrl+R` · `F5` | Recarregar |
| `Alt+←` / `Alt+→` | Voltar / avançar |
| `Ctrl+,` | Configurações |
| `F11` | Tela cheia |

## Compilar

Requer [Rust](https://rustup.rs) (stable) no Windows.

```powershell
cargo build --release
```

O executável sai em `target\release\solas.exe`, com a interface embutida. Em modo debug (`cargo run`), a interface é lida direto de `ui/`: mudanças em HTML, CSS e JS só pedem reabrir o app, sem recompilar.

## Arquitetura

```
src/
  main.rs     janela nativa (tao) + adaptador do motor (wry/WebView2): uma WebView por aba
  shield.rs   bloqueador: listas compiladas e cacheadas em disco, consulta por requisição
  power.rs    detecção de jogo / tela cheia / memória apertada para a ultraeconomia
ui/
  index.html  estrutura da moldura
  app.js      estado (espaços, abas, sessão), paleta, painéis, atalhos
  kit.js/css  kit de componentes: botões, interruptores, dropdown, slider, campos…
  glow.css    camada de brilhos
  ascii.js    fundo animado da página inicial (WebGL)
  sounds/     kit de sons (earshot)
```

- **A interface é dona do estado.** Espaços, abas, ordem e sessão vivem em `ui/app.js`. O Rust só cria e controla as páginas e conversa com a interface por mensagens JSON. Assim o motor pode ser trocado no futuro sem refazer a interface.
- **Camada congelada.** As páginas são janelas nativas e ficam sempre por cima da interface. Para mostrar um menu ou painel por cima delas, o Solas captura a página, exibe a imagem no lugar dela e esconde a página. Assim o vidro (backdrop-filter) funciona sobre o conteúdo real, e a página volta quando o painel fecha.

## Créditos

- [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) · [wry e tao](https://github.com/tauri-apps) · [window-vibrancy](https://github.com/tauri-apps/window-vibrancy)
- [adblock-rust](https://github.com/brave/adblock-rust) · [EasyList e EasyPrivacy](https://easylist.to) · [EasyList Portuguese](https://easylist.to)
- Sons gerados com [earshot](https://github.com/Leonxlnx/earshot)

## Licença

[MIT](LICENSE)

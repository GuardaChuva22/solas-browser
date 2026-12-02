# Instruções do Projeto — Solas Browser

## Regra Obrigatória de UI/UX: SEMPRE usar o Design Kit (`ui/kit.js` + `ui/kit.css`)

Toda interface, página, painel, gaveta ou modal do Solas **DEVE** usar exclusivamente os componentes do **Design Kit** definido em `ui/kit.js` e `ui/kit.css`.

### Proibido (NUNCA usar na UI do Solas)
- **NUNCA** usar `<select>` nativo do navegador (abre dropdown nativo do sistema fora do tema). Use **`UI.select(...)`**.
- **NUNCA** usar `<input type="time">`, `<input type="date">`, `<input type="datetime-local">` ou `<input type="color">` nativos. Monte com **`UI.select(...)`**, **`UI.field(...)`** ou **`UI.swatch(...)`**.
- **NUNCA** usar `<input type="number">` com setinhas nativas nem `<input type="range">` cru. Use stepper estilizado com `.field` ou **`UI.slider(...)`** / **`UI.track(...)`**.
- **NUNCA** usar `window.alert`, `window.confirm` ou `window.prompt`. Use `toast(...)`, confirmação inline ou modais próprios.
- **NUNCA** recriar controles segmentados, toggles, campos de texto ou botões do zero quando já existir equivalente no `UI`.

### Componentes disponíveis em `UI` (`ui/kit.js`)
- `UI.select(opts, cur, onChange, { width, placeholder, label })` — dropdown de vidro com ícones, hints, navegação por teclado, busca por digitação e suporte automático a modais (`.over-modal`).
- `UI.seg(opts, cur, onChange, { size })` — controle segmentado com indicador deslizante (`--spring`) e som.
- `UI.field({ placeholder, value, icon, onEnter, onInput, width, autofocus })` — campo de texto com botão limpar e anel de foco.
- `UI.toggle(on, onChange, { label })` — interruptor animado com som.
- `UI.button(label, { variant, icon, size, onClick, title, disabled })` — botão padrão (`primary`, `ghost`, `danger`, `sm`).
- `UI.iconButton(icon, { label, size, onClick, active })` — botão de ícone.
- `UI.slider({ min, max, step, value, width, onInput, onChange, label })` — slider estilizado.
- `UI.track({ value, gradient, label, onInput, onChange })` — trilho com gradiente.
- `UI.chip(label, onRemove)` / `UI.chips(items)` / `UI.badge(text, tone)` / `UI.kbd(combo)` / `UI.swatch(color, opts)`.
- `UI.row(label, sub, control)` / `UI.section(title, ...kids)` / `UI.actions(...btns)` / `UI.note(text)` / `UI.empty(text)`.

### Checklist antes de concluir qualquer mudança de UI
1. Verificar que não há nenhum `<select>`, `type="time"`, `type="date"`, `type="datetime-local"` ou `window.confirm`/`prompt` no código adicionado.
2. Garantir que modais chamem `UI.closeDropdown(true)` ao fechar.
3. Garantir paridade entre tema escuro e tema claro (`.light`) usando apenas tokens CSS do Solas (`--accent`, `--text*`, `--field`, `--hover`, `--line*`, `--ai-*`).
4. Validar sintaxe JS com `node --check` e compilação Rust com `cargo check`.

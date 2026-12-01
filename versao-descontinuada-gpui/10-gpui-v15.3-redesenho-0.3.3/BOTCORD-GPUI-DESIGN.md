# Botcord — guia da interface GPUI (v15.2)

Este guia explica como a interface GPUI está organizada depois do redesenho com o design aprovado do WebView.
Leia antes de mexer em `src/ui_gpui*`.

## Regras do projeto
- Token: somente bot oficial. Nunca armazenar token em config, log ou `voz.log`. Não mostrar o token depois de conectar.
- Interface em português e visualmente igual ao Discord.
- A referência visual é o WebView aprovado: `scratchpad/v9/ui/web/app.css` e `app.js` (ou a versão legada do WebView, se incluída). Se houver divergência, o CSS aprovado vence.

## Mapa de arquivos
| Arquivo | Responsabilidade |
|---|---|
| `src/ui_gpui.rs` | Estado (`BotcordUi`), lógica (`impl BotcordUi`: conexão, comandos, eventos), `run_app`, `impl Render`. |
| `src/ui_gpui/theme.rs` | Tokens de cor (`BG_SIDE`, `TEXT_2`, `BRAND`, ...). Usar só estes valores. |
| `src/ui_gpui/icons.rs` | SVGs próprios (`svg_body`) e `BotcordAssets` (fonte de ativos da janela). |
| `src/ui_gpui/widgets.rs` | `icon`, `avatar`, `guild_content`, `icon_button`, `tool_button`, `primary_button`, `switch_row`. |
| `src/ui_gpui/render.rs` | Regiões: login, `render_server_rail`, `render_sidebar`, `render_chat_header`, `render_message_area`, `render_message`, `render_composer`, `render_members_panel`, popouts e `ui_*`. |

## Como adicionar um ícone
1. Acrescente um braço em `svg_body` (`src/ui_gpui/icons.rs`), usando o `viewBox` 0 0 24 24 e traços pretos
   (o GPUI usa só o canal alfa e pinta com `text_color`).
2. Use `icon("nome", tamanho, cor)` (de `widgets.rs`).

## Regras do GPUI que já causaram erro neste projeto
- `on_click`, `overflow_y_scroll` e `overflow_scroll` exigem `.id(...)` antes (elemento `Stateful`).
- Ramos de `if`/`else` precisam ter o mesmo tipo: use `.into_any_element()` nos dois lados.
- `update_in` exige contexto de janela; a lógica usa `update` e recebe `window` por parâmetro.
- Para o campo de texto multilinha: `Textarea` (compositor) e `Input` (`appearance(false)` para o campo de busca).

## Como validar
- Linux: `cargo check --all-targets` e `cargo test` (31 testes).
- Windows (computador do Davi): `cargo build --release`, abrir a janela em 1440×900 e em 1100×680, conferir
  se nenhuma região corta ou sobrepõe outra, e enviar uma captura para comparar com o WebView.

## Pendências desta interface
- Participantes da call na barra lateral (dados de estado de voz por canal).
- Player de vídeo e reprodução de mensagens de voz (hoje aparecem como cartão).
- Horário no fuso local (hoje UTC, como vem do Discord).
- Resolver menções de cargo e destacar menções de usuário.
- Ligar a troca do ícone do servidor (`UiCommand::GuildIcon`) e o `FetchProfile` no GPUI.

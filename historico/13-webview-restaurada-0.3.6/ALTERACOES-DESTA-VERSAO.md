# Etapa 13 — Volta para a interface WebView (0.3.6)

Decisão: a interface GPUI foi abandonada e o projeto volta a usar WebView (WebView2 no Windows),
que era a versão mais estável. As etapas 06 a 12 (GPUI) permanecem no histórico.

## Origem
- Código copiado da pasta de trabalho WebView (`scratchpad/v9`), a mesma que serviu de referência
  de design aprovado (`ui/web/app.css`, `app.js`, `index.html`).
- Versão do Cargo ajustada para 0.3.6 para manter a ordem do histórico. Nenhuma outra linha foi alterada.
- Compila sem erros (`cargo build`, debug).

## Observação sobre a etapa 05
- A pasta `historico/05-webview-0.3.0` não compila: o `src/ui.rs` mistura código Slint que não tem
  dependência no `Cargo.toml`. Por isso a base escolhida foi a versão WebView de `v9`.

## Pendente
- Não testado com o bot real no Windows nesta etapa.
- As correções feitas no GPUI (lista de membros por servidor, diagnóstico do voz.log) não estão nesta versão.

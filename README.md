# Botcord — trajetória do aplicativo

Cliente de Discord em Rust (bot próprio com token oficial), com a história da interface.
Cada pasta em `historico/` é uma etapa, na ordem em que foi feita.

| Etapa | Pasta | Versão (Cargo) | Interface | Origem |
|---|---|---|---|---|
| 1 | `historico/01-botcord-0.2.0` | 0.2.0 | não verificado | Claude |
| 2 | `historico/02-slint-preview-0.2.0` | 0.2.0 | Slint (preview) | Claude |
| 3 | `historico/03-slint-shot-0.2.0` | 0.2.0 | Slint (captura) | Claude |
| 4 | `historico/04-webview-0.2.0` | 0.2.0 | WebView (HTML/CSS) | Claude |
| 5 | `historico/05-webview-0.3.0` | 0.3.0 | WebView — design aprovado | Claude |
| 6 | `historico/06-gpui-chatgpt-v15.1-0.3.1` | 0.3.1 | GPUI | ChatGPT (sem regressões de compilação corrigidas) |
| 7 | `historico/07-gpui-intermediaria-0.3.1` | 0.3.1 | GPUI | Claude (intermediária, origem a confirmar) |
| 8 | `historico/08-gpui-v15.1-corrigida-0.3.1` | 0.3.1 | GPUI — compila | Claude (correção da v15.1) |
| 9 | `historico/09-gpui-v15.2-redesenho-0.3.2` | 0.3.2 | GPUI — redesenho com regressões | Claude |

Pastas de apoio:
- `relatorios/`: handoffs e o relatório da situação da interface (`RELATORIO-SITUACAO-INTERFACE.md`).
- `tooling/`: scripts de captura e a sonda de teste.
- `capturas/`: telas de referência (WebView aprovado, versões Slint, GPUI).

Não incluído: `target/` (build), logs de compilação e testes, arquivos `.zip`, executáveis e o código de terceiros do Project Phoenix (`vendor/`, enviado pelo usuário como base de referência).
Nenhum token de bot está presente nestes arquivos.

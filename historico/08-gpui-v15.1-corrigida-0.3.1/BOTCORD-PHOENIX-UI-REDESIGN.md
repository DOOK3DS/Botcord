# Botcord v15.1 — revisão de interface GPUI baseada no Project Phoenix

## Objetivo

Corrigir a composição da janela GPUI do Botcord, que estava comprimindo e desalinhando suas regiões. A referência é o projeto público [RoxasYTB/project-phoenix](https://github.com/RoxasYTB/project-phoenix), especialmente os padrões de composição em:

- [`crates/phoenix-app/src/ui/chat.rs`](https://github.com/RoxasYTB/project-phoenix/blob/main/crates/phoenix-app/src/ui/chat.rs): área central do chat separada em cabeçalho, mensagens, compositor e painéis laterais.
- [`crates/phoenix-app/src/ui/sidebar.rs`](https://github.com/RoxasYTB/project-phoenix/blob/main/crates/phoenix-app/src/ui/sidebar.rs): sidebar com largura fixa, `flex_none`, altura integral, `min_h_0`, rolagem e recorte de conteúdo.
- [`crates/phoenix-app/src/app.rs`](https://github.com/RoxasYTB/project-phoenix/blob/main/crates/phoenix-app/src/app.rs): inicialização da janela, dimensões mínimas e composição com `Root`.

A revisão adapta esses princípios ao `gpui-pre 0.3.12` e `gpui-component 0.10.0` fixados pelo Botcord. Não copia o backend do Phoenix nem seus endpoints de conta de usuário.

## O que mudou

1. Trilho de servidores com largura fixa, sem encolher, e lista de servidores com rolagem própria.
2. Sidebar de canais/DMs com largura fixa e região de conteúdo que pode encolher verticalmente sem empurrar o rodapé.
3. Chat central com largura flexível, limites mínimos explícitos e recorte de overflow; cabeçalho e compositor permanecem como regiões fixas, enquanto o histórico ocupa o espaço restante.
4. Lista de membros com largura fixa, rolagem independente e separação visual do chat.
5. Estados de hover e seleção mais claros para servidores, canais, DMs, membros, mensagens e botões.
6. Tamanho mínimo da janela de 1100×680 para preservar o layout de quatro regiões.

## O que foi preservado

- Token exclusivamente de bot oficial.
- Worker, REST, Gateway, cache, comandos, permissões, envio de mensagens e fluxo de voz.
- Painéis de perfil, administração e configurações de áudio existentes.
- WebView2 continua apenas como fallback opcional; GPUI continua sendo a interface padrão.
- Versão mantida em v15.1.

## O que ainda precisa de validação

- `cargo check` e `cargo test` no Windows com a toolchain do Davi.
- Abrir a janela em 1100×680, 1280×720 e 1440×900 e verificar se não há corte/overlap.
- Capturar screenshot depois de conectar um bot com servidores e canais reais.
- Validar que painéis flutuantes não cobrem os botões do cabeçalho em resoluções menores.

O ambiente desta revisão não tinha `rustc`/`cargo` nem servidor gráfico para renderizar a janela. Portanto, não há alegação de build ou screenshot visual aprovado nesta entrega.

## Próxima etapa recomendada

Depois que a janela for aberta no Windows, usar uma captura de tela para ajustar os detalhes de alinhamento. Em seguida, decompor `render_workspace` em componentes menores (server rail, channel sidebar, chat header, message list, composer e side panels), sem misturar esse trabalho com mudanças no backend.

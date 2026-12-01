# Botcord v15.1 — mapa de adaptação do Project Phoenix

Este documento separa o que foi realmente integrado, o que existe apenas como base inicial e o que não deve ser transportado para uma aplicação de bot.

## O que está integrado nesta revisão

| Área do Phoenix | Situação no Botcord v15.1 | Observações |
|---|---|---|
| GPUI nativo | Base integrada | A entrada padrão abre `ui_gpui.rs`; WebView2 só com `legacy-webview`. |
| Navegação por servidores | Integrada em nível inicial | Trilho de servidores, ícones via CDN, lista de canais/categorias e seleção. A revisão v15.1 ajusta largura fixa, rolagem e estados de hover/seleção seguindo os padrões de layout do Phoenix. |
| Chat/compositor | Integrado em nível inicial | Histórico, envio de texto, anexos, GIF/GIPHY, figurinhas e emojis. A revisão v15.1 separa melhor o espaço rolável das regiões fixas do chat. Ainda sem todos os recursos de rich text. |
| Painel de membros | Integrado em nível inicial | Lista, presença disponível e avatar; clicar abre DM quando a API permitir. |
| Administração de servidor | Integrada parcialmente | Ações já existentes no back-end e controles GPUI para operações básicas, sempre condicionadas às permissões do bot. |
| REST/Gateway | Back-end Botcord preservado | Não foi trocado pelo `phoenix-api`. Mantém autenticação `Bot`, intents de bot, `RESUME`, zlib-stream e rate limits do Botcord. |
| Voz e transporte | Back-end Botcord preservado | Voice Gateway, UDP/RTP, Opus e DAVE ficam no `src/voice.rs`. |
| Processamento de áudio | Padrões adaptados do Phoenix | Render tap/feed limitado, AEC3, WebRTC NS High ou RNNoise (modos alternativos), AGC2 e compressor. O pipeline exige validação real. |
| Cache de mensagens | Preservado | Cache LRU atual do Botcord; o Phoenix tem um sistema de cache bem mais amplo. |

## Recursos do Phoenix ainda não portados

São recursos que podem ser avaliados para bots, mas ainda exigem implementação visual e/ou back-end:

- renderizador de Markdown completo, menções, spoilers e code blocks;
- renderização completa de embeds, anexos, GIFs, imagens, áudio e vídeo;
- reações e ações contextuais em mensagens;
- threads, fóruns, posts, pins e histórico/pesquisa avançados;
- editor/compositor com autocomplete, upload arrastando arquivos, polls e respostas avançadas;
- painéis de moderação completos e configurações de cargos/canais mais detalhadas;
- notificações do desktop, atalhos, temas, acessibilidade e preferências de layout;
- painel de voz com lista de participantes, volume individual, soundboard e controles adicionais.

A implementação atual é uma migração real do renderer para GPUI e uma base nativa que substitui WebView2 por padrão; não deve ser descrita como uma cópia integral do Phoenix.

## Recursos de conta de usuário que não serão portados

- login por e-mail/senha/MFA/QR como conta humana;
- lista de amigos, presença pessoal e controles de perfil de usuário;
- recursos que dependem de endpoints ou tokens privados de usuário;
- automação de conta humana/self-bot.

O Botcord aceita somente o token de bot oficial e obedece às permissões e intents concedidas ao aplicativo no Discord Developer Portal.

## Limites de áudio que precisam permanecer explícitos

- AEC3 só recebe como referência o áudio que o Botcord reproduz na saída CPAL. Para cancelar o áudio de jogos/navegador/outros apps, seria necessário um caminho loopback de sistema (por exemplo WASAPI), que ainda não está implementado.
- A captura suporta 32/44,1/48/96 kHz quando disponível e é reamostrada para 48 kHz. A saída exige 48 kHz nesta revisão.
- O atraso AEC é estimado e ajustável; não há calibração acústica automática.
- `render_blocks`, `render_queue_drops` e ERLE são diagnósticos. Zero blocos render ou descartes persistentes indicam que a referência não está chegando adequadamente ao AEC.
- Redução de ruído precisa ser avaliada com amostras comparáveis de voz e ruído; diferença RMS global não comprova SNR nem qualidade perceptual.

## Referência e licenças

- Repositório: https://github.com/RoxasYTB/project-phoenix
- Licenças upstream: dual MIT OR Apache-2.0; cópias em `LICENSES/`.
- As adaptações de áudio estão identificadas nos cabeçalhos de `src/audio.rs` e `src/audio_processing.rs`.
- O Botcord não é afiliado nem endossado pelo Project Phoenix ou Discord.

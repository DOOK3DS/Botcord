## v15.2 — interface GPUI refeita com o design aprovado do WebView

Objetivo: a janela GPUI passa a reproduzir o design aprovado no WebView (tokens de cor, medidas, ícones e
estrutura de regiões). Lógica, comandos, eventos, Gateway, REST, áudio e voz não foram alterados.

### Estrutura do código
- `src/ui_gpui/theme.rs`: tokens de cor copiados de `ui/web/app.css` (mesmos nomes das variáveis CSS).
- `src/ui_gpui/icons.rs`: SVGs derivados do objeto `ICON` de `ui/web/app.js` (+ GIF, figurinha, emoji, enviar).
  Entregues ao GPUI por `with_assets(...)`. Nomes que não existem aqui vão para `gpui-kit-assets` (ícones de reserva).
- `src/ui_gpui/widgets.rs`: avatar com indicador de status, ícone, botão de ícone, botões, interruptor.
- `src/ui_gpui/render.rs`: montagem das regiões (login, trilho, barra lateral, chat, compositor, membros, popouts)
  e as ações visuais (`ui_*`) que chamam os comandos já existentes.
- `src/ui_gpui.rs`: só estado, lógica (`impl BotcordUi` sem alterações de comportamento), `run_app` e `impl Render`.
  O `render_workspace` de 450 linhas foi dividido em regiões.

### Mudanças visuais
- Trilho de servidores: 72px, ícones de 48px, raio 24px que vira 16px no ativo e no hover, indicador lateral
  (40px ativo, 20px no hover), separador e botão de mensagens diretas com o logo.
- Barra lateral 240px: cabeçalho 48px (engrenagem abre a administração do servidor), categorias recolhíveis,
  linhas de 34px com `#` ou ícone de voz, painel de voz conectada com botão de sair, painel do usuário de 52px com
  microfone, fone e configurações. O texto de depuração do rodapé foi removido.
- Cabeçalho do chat 48px: título com ícone, busca de 144px (filtra as mensagens carregadas) e botão de membros.
- Mensagens: coluna de 56px, avatar de 40px, nome com cor do cargo, selo APP, agrupamento de mensagens seguidas
  (até 7 minutos), separadores de data, blocos de código com ```, anexos (imagem até 400×300, cartão de arquivo),
  figurinhas de 160px, embeds com barra colorida, emojis personalizados como `:nome:` e menções como `@nome`.
- Compositor: caixa de 44px com raio 8px, botão + para anexar, GIF, figurinhas, emoji e enviar. Os painéis de
  emoji, figurinhas e GIF flutuam acima da caixa.
- Membros 240px: agrupados por cargo com exibição separada, depois Online e Offline, com indicador de presença.
  Clicar em um membro abre a conversa direta.
- Popouts: perfil do bot (clicar no painel do usuário), configurações de áudio e administração do servidor
  (mesma lógica de antes: permissões, confirmação em dois cliques para expulsar e banir).
- Avisos do app aparecem num aviso fechável em vez de texto fixo no rodapé.
- Versão 0.3.2 (User-Agent e `Cargo.toml`).
- `THIRD-PARTY-NOTICES.md`: aviso para `gpui-kit-assets` (Apache-2.0) e ícones Lucide (ISC).

### Verificação feita
- `cargo check --all-targets` no Linux: sem erros e sem avisos vindos de `src/ui_gpui*`.
- `cargo test`: 31 testes passam.

### Ainda não verificado
- A janela não foi renderizada neste ambiente (sem servidor gráfico). Falta o build no Windows e uma captura de tela
  para comparar com `scratchpad/preview2/target-msgs.png` (referência do WebView).

### Limitações conhecidas
- Horários exibidos em UTC, como vêm do Discord (sem conversão para o fuso local).
- Vídeos aparecem como cartão de arquivo (sem player). Mensagens de voz não são tocadas.
- A barra lateral ainda não lista os participantes da call abaixo do canal de voz (o WebView lista).
- A busca filtra apenas as mensagens já carregadas.
- Menções de cargo (`<@&id>`) não são resolvidas e menções de usuário não têm destaque colorido.

---

## v15.1 — correção do último erro de compilação (painel de membros)

- `src/ui_gpui.rs`, painel de membros (`members_panel`): o ramo `else` era `div()` simples, enquanto o
  ramo com conteúdo era `Stateful<Div>` (tem `.id(...)` e `on_click`). Agora o ramo vazio tem id
  (`members-panel-empty`). Mesmo tipo de erro corrigido na versão anterior.
- Verificação: `cargo check` e `cargo test` passam no Linux (31 testes). O build de Windows ainda precisa ser confirmado no computador do Davi.

---

# Correção incremental — compilação GPUI no Windows

- Corrigido o painel de membros em `src/ui_gpui.rs`: o elemento agora recebe o ID estável `members-panel` antes de chamar `.overflow_scroll()`.
- Na versão GPUI usada pelo Botcord, o método de rolagem é disponibilizado para elementos com estado; por isso, a identidade (`.id(...)`) precisa ser definida antes da chamada de rolagem.
- Nenhuma lógica de autenticação, Gateway, REST, áudio ou comandos do bot foi alterada nesta correção.
- A correção foi feita a partir do erro de compilação reportado no Windows. A nova compilação ainda precisa ser confirmada no computador de destino.

---

## v15.1 — reorganização estrutural da interface GPUI com referência Project Phoenix

Revisão visual incremental da janela nativa, mantendo o back-end e os comandos do Botcord.

- Reorganizado o trilho de servidores para ocupar largura fixa e ter rolagem própria, evitando que muitos servidores empurrem o restante da interface para fora da janela.
- Fixadas as larguras estruturais do trilho e da navegação de canais; as colunas agora usam `flex_none`, `min_h_0`, `min_w_0` e `overflow_hidden/scroll` nos pontos adequados para impedir compressão e sobreposição do conteúdo.
- A lista de canais, DMs, mensagens e servidores ganhou limites de rolagem explícitos, seguindo o padrão de composição usado nas telas `ui/sidebar.rs` e `ui/chat.rs` do Project Phoenix.
- Ajustados estados de hover/seleção das linhas de canal, DM, servidor, membro, mensagens e botões, além da hierarquia de bordas e espaçamentos do cabeçalho/compositor.
- Painel de membros com largura estável e rolagem independente.
- Janela com tamanho mínimo de 1100×680 para preservar as quatro regiões principais sem esmagar o chat.
- Nenhuma chamada REST/Gateway, regra de autenticação, token ou fluxo de áudio foi alterado.

**Limitação de verificação:** esta revisão foi feita por inspeção do código. O ambiente de edição não possui `rustc`/`cargo` e não permite abrir uma janela GPUI; portanto, compilação e aparência final no Windows ainda precisam ser verificadas no computador do Davi. O pacote não deve ser tratado como build validado.

## v15.1 — correção de compilação do GPUI (sem mudar a versão)

Primeiro build real no Windows da migração GPUI falhou com 25 erros em `src/ui_gpui.rs`.
Correções aplicadas, sem mudança de funcionalidade:

- Elementos clicáveis e rolagens agora têm `.id(...)` antes de `on_click` e `overflow_scroll`.
  No gpui-pre 0.3.12 esses métodos pertencem a `StatefulInteractiveElement`, que só existe
  depois de `.id(...)`. Os ids são únicos por item (servidor, canal, DM, membro, emoji, figurinha, GIF, dispositivo).
- `connect`, `send_message` e `add_emoji` recebem `Window` e usam `Entity::update` em vez de
  `update_in`, que exige contexto de janela (`VisualContext`).
- Duas ramificações de `if/else` do painel de administração e de áudio devolviam tipos diferentes
  (`Div` e `Stateful<Div>`); agora ambas são `Stateful<Div>`.
- `audio_processing.rs`: WebRTC NS e RNNoise voltam a ser alternativos (o teste
  `rnnoise_mode_is_separate_from_webrtc_ns_and_keeps_output_finite` falhava porque os dois
  supressores eram criados juntos). Com RNNoise ligado, o NS do WebRTC fica desligado.
- Removido import não usado (`Duration`).

Verificação: `cargo check` e `cargo test` passam no Linux (31 testes). O build para Windows
ainda precisa ser confirmado no computador do Davi, especialmente o código que só existe no Windows
(Credential Manager em `token.rs`, diálogos de arquivo).

Pendências identificadas na verificação (não são erros de compilação):

- `UiCommand::GuildIcon` (troca de ícone do servidor, da v13) não é enviado pela interface GPUI.
  O mesmo vale para `FetchProfile`. Por isso o compilador avisa que nunca são construídos.
- Módulo `rendering.rs` e `RendererBackend` existem só para o WebView opcional; geram avisos de código morto.

---

# Revisão incremental v15.1 — migração real para GPUI e pipeline de áudio inspirado no Phoenix

Esta revisão permanece **v15.1**. Corrige a entrega anterior que, por engano, ainda iniciava `ui::run_app()`/WebView2, apesar do handoff descrever GPUI. O pacote desta revisão seleciona `ui_gpui::run_app()` como entrada padrão.

## Renderer e arquitetura

- `src/main.rs` seleciona GPUI nativo por padrão. O WebView2 fica somente como modo de recuperação/comparação explícito (`--features legacy-webview`).
- `gpui-pre`, `gpui-pre-platform`, `gpui-component` e `gpui-base` foram alinhados aos pacotes e patches Git fixados no `Cargo.toml` do Project Phoenix. O primeiro build exige acesso a GitHub para baixar os patches.
- `src/cdn_http.rs` configura o cliente HTTP de mídia do GPUI; só permite HTTPS em hosts CDN do Discord/GIPHY, nunca encaminha Authorization/Cookie e limita downloads a 24 MiB. O runtime é mantido vivo pela janela principal.
- A interface GPUI liga-se ao worker e ao back-end de bot já existentes via `UiCommand`/`UiEvent`; nenhum endpoint nem login de conta de usuário do Phoenix é usado.
- O shell nativo oferece servidores, canais/DM, chat/compositor, membros, upload, GIF/figurinhas/emojis, perfil do bot, administração com permissão e painel de voz. Isto é uma migração funcional inicial da janela, não paridade total com todas as telas e ferramentas do Phoenix.
- Recursos do Phoenix dependentes de uma conta humana (login por e-mail/senha/QR, amigos, presença/status pessoal e funções exclusivas de usuário) são excluídos.

## Áudio

- Referência AEC3 usa um canal limitado e não bloqueante alimentado pelo áudio realmente escrito no dispositivo de saída; o atraso variável da fila é somado ao atraso de captura.
- A fila de referência descarta em fronteiras de 10 ms para manter o alinhamento dos blocos do APM.
- O processador separa AEC3, WebRTC NS High **ou** RNNoise (modos mutuamente exclusivos), AGC2 com controle digital adaptativo e compressor suave. O microfone mono é processado em blocos de 10 ms e volta a Opus em quadros de 20 ms.
- A captura aceita 32/44,1/48/96 kHz quando o dispositivo oferece e reamostra para 48 kHz. A saída ainda exige 48 kHz.
- O `voz.log` passa a registrar formato/taxa de amostragem, blocos de referência, descartes da fila e ERLE quando o AEC disponibiliza a métrica.
- A referência de AEC contém somente o áudio reproduzido pelo Botcord, não o loopback de todos os aplicativos do Windows.

## Licenças e validação

- Foram incluídas cópias das licenças MIT e Apache-2.0 do Project Phoenix em `LICENSES/`, junto com avisos de atribuição. Os arquivos derivados/adaptados estão marcados.
- `Cargo.toml` passou por validação TOML e os testes de serialização receberam o preenchimento padrão dos novos campos de diagnóstico.
- O ambiente de edição não possui `cargo`, `rustc` ou `rustfmt`; portanto GPUI e o novo caminho de áudio **não foram compilados nem testados contra dispositivos reais nesta sessão**. O primeiro build no Windows atualiza `Cargo.lock` e baixa os patches GPUI do GitHub.

---

# Revisão incremental v15.1 — migração da interface para GPUI nativo

Esta seção registra o estado mais recente da v15.1 e **substitui** as decisões antigas abaixo que ainda descrevem WebView como renderer principal, supressão moderada ou ausência de GPUI. A versão continua v15.1.

## Interface nativa

- `gpui-pre`/`gpui-pre-platform` 0.3.12, `gpui-component` 0.10.0 e `gpui-base` 0.10.0 foram adicionados ao `Cargo.toml`.
- `src/main.rs` inicia `ui_gpui::run_app()` por padrão. `src/ui_gpui.rs` implementa a primeira janela nativa GPUI com layout em trilho de servidores, navegação de canais/DMs, chat/compositor e painel de membros.
- A UI nativa usa os mesmos `UiCommand`/`UiEvent` e `worker.rs`; não duplica autenticação ou REST/Gateway.
- O WebView legado é opcional via `cargo run --features legacy-webview`, que seleciona a janela antiga para comparação/recuperação. `tao` e `wry` agora são dependências opcionais; GPUI permanece como renderer padrão.
- A UI nativa cobre login de bot, servidores/canais/DMs, mensagens, uploads, GIF/GIPHY, figurinhas, emojis, membros, perfil básico do bot, ações administrativas básicas e painel de voz/diagnóstico. O chat de texto associado também abre ao selecionar um canal de voz.
- Corrigida a troca dinâmica entre login e workspace por type-erasure `AnyElement`, para que as duas árvores GPUI concretas possam ser retornadas pelo mesmo `Render`.
- Após uma ação administrativa bem-sucedida, recarrega canais, cargos, permissões e banimentos quando o bot tem essa permissão.
- Ainda não há paridade total com Phoenix: faltam port completo de Markdown/embeds/mídia, reações, threads/fóruns, busca, paginação visual, moderação completa, painel avançado de voz e vários detalhes de acessibilidade/atalhos. Funcionalidades exclusivas de contas de usuário não serão trazidas.
- GPUI já usa renderização acelerada por GPU. A feature `future-gpu-renderer` reserva apenas futuros shaders/pipelines WGPU próprios; não controla a aceleração padrão do GPUI.

## Voz — correções após o teste do usuário

- A supressão WebRTC agora usa `NoiseSuppressionLevel::High` em vez de `Moderate`.
- O pipeline usa `nnnoiseless`/RNNoise como segundo estágio de redução de ruído, com estado persistente e blocos de 10 ms.
- AGC2 tem controlador digital adaptativo ativado explicitamente, mas com ganho limitado a 18 dB, ganho inicial 6 dB e máximo de ruído de saída -55 dBFS, reduzindo o risco de amplificar o ruído de fundo.
- O atraso AEC é aplicado imediatamente antes de cada bloco de captura por `set_stream_delay_ms()`, conforme a API Sonora. Erros agora são propagados ao diagnóstico em vez de ignorados.
- Erros assíncronos de CPAL são enviados à UI e ao `voz.log` sem segredos.
- Diagnóstico apresenta RMS de entrada/saída, diferença RMS, VAD e duração de processamento. RMS não deve ser interpretado isoladamente como SNR.
- A referência AEC vem somente do áudio realmente reproduzido pelo Botcord. Não há captura loopback WASAPI de todo o Windows nesta revisão.

## Dependências e estado de validação

- `nnnoiseless = 0.5.2`, BSD-3-Clause, entrou para RNNoise.
- Avisos de terceiros incluem GPUI, Sonora, nnnoiseless, flate2 e a referência Project Phoenix.
- O contrato de renderização mantém o antigo WebView acessível somente pela feature `legacy-webview`.
- `Cargo.toml` foi validado como TOML e os arquivos/documentos foram revisados estaticamente. O ambiente de edição não tem `cargo`, `rustc` ou `rustfmt`, então **esta migração GPUI ainda não foi compilada**.
- A nova `Cargo.lock` precisa ser gerada no Windows com `cargo build --release` (sem `--locked` na primeira execução), seguida de `cargo test`.
- Não há teste de voz com microfone/alto-falantes reais. O AEC/NS não deve ser considerado validado até testes com fala e ruído gravado e uma call real.

---

# Correção de compilação — v15.1 (após o primeiro build no Windows)

O primeiro build enviado pelo Davi confirmou que o MSVC, Windows SDK, Rust stable e as dependências externas foram instalados/compilados corretamente. A compilação parou somente ao compilar o crate `botcord`, com três diagnósticos que foram corrigidos nesta revisão:

- **`src/gateway.rs`:** `connect_url` era movido por `into_client_request()` e depois usado na mensagem de timeout/diagnóstico. A criação da requisição agora consome `connect_url.clone()`, preservando a URL original para os erros.
- **`src/audio_processing.rs`:** `StreamConfig::new` espera taxa de amostragem `u32` e número de canais `u16`; as duas chamadas agora passam `SAMPLE_RATE` diretamente (já é `u32`) e `1` como canal.

A numeração do produto continua **Botcord v15.1**; esta é uma correção incremental, não uma v16. A correção foi revisada estaticamente, mas ainda precisa ser recompilada no Windows. O log fornecido não contém erros adicionais depois desses três porque a compilação foi interrompida nesse ponto.

---

# Versão 15.1 — pipeline de voz WebRTC, zlib-stream e preparação do renderer nativo

## O que mudou

- **AEC3 (cancelamento de eco):** a dependência `sonora` implementa o pipeline APM baseado em WebRTC. O Botcord passou a enviar ao processador a referência mono do áudio que seu próprio callback CPAL efetivamente reproduz. O APM recebe render e captura em blocos de 10 ms a 48 kHz; a referência render é processada antes do bloco do microfone e continua sendo consumida durante o mute para manter o histórico sincronizado.
- **Supressão de ruído WebRTC NS:** substitui RNNoise isolado por supressão de ruído do mesmo pipeline APM. O padrão usa o nível moderado da biblioteca para evitar redução agressiva e artefatos.
- **AGC2:** controle automático de ganho digital adaptativo e limitador interno. O controlador adaptativo é habilitado explicitamente com `Some(AdaptiveDigital::default())`; o controle de ganho analógico da placa fica desabilitado porque CPAL não oferece uma API portátil uniforme para isso.
- **Compressão dinâmica suave:** compressor próprio depois do APM, com attack/release, knee suave, razão 2.5:1, threshold -16 dBFS e teto -0,1 dBFS.
- **Atraso do AEC configurável:** a interface oferece 0–250 ms, padrão 60 ms; o valor é salvo em config e aplicado na próxima conexão.
- **Gateway `zlib-stream`:** URL normalizada solicita `compress=zlib-stream`. O novo `GatewayInflater` usa um contexto persistente por conexão, acumula dados até `00 00 FF FF`, limita os tamanhos e decodifica JSON sem recriar o contexto entre eventos.
- **Abstração de renderizador:** `RendererSurface` diferencia WebView de superfície nativa e `RendererAction` diferencia execução JS de evento nativo. A interface continua em `tao + wry`; GPUI/WGPU não foi adicionado.
- **Versão do pacote:** Cargo package passa para `0.3.1`, identificado nos User-Agents. Nome do pacote de entrega continua Botcord **v15.1**.

## Detalhes de áudio

O AEC usa apenas o áudio que o Botcord efetivamente envia à saída de som. Ele não consegue cancelar por referência som de navegadores, jogos ou outros programas do Windows. O valor de 60 ms é uma estimativa inicial, não uma calibração automática; o usuário pode ajustar o slider caso exista eco residual ou cortes. Bluetooth e drivers podem acrescentar latência variável. Headset continua recomendado.

O AGC2 está configurado sem controle analógico de volume do microfone; a adaptação é digital. O pipeline trabalha em mono 48 kHz em dois subquadros de 10 ms por frame Opus de 20 ms, e a saída tratada é duplicada para estéreo.

## Dependências e licença

- `sonora = 0.3.0`, BSD-3-Clause, MSRV 1.91.
- `flate2 = 1.1.11`, MIT/Apache-2.0.
- `THIRD-PARTY-NOTICES.md` atualizado; a dependência `nnnoiseless` da v15 não é mais usada na v15.1.

O Cargo.lock incluído ainda precisa ser regenerado no primeiro build porque Cargo não estava instalado no ambiente de edição. Execute `cargo build` sem `--locked` para resolver as novas dependências e escrever o lockfile.

## Preparação futura para GPU

O módulo `src/rendering.rs` agora fornece tipos de superfície e ações, sem fazer o core depender de HTML ou JavaScript. O renderer WebView é o único implementado e continua como padrão. `future-gpu-renderer` é apenas uma feature reservada, sem GPUI/WGPU vinculados nesta versão. Não existe ainda árvore visual nativa nem backend GPU funcional.

## Validação e limitações

- Foram escritos testes Rust para o compressor/APM, referência de reprodução, mute/deafen, zlib-stream e interface abstrata de renderer.
- `cargo test` e `cargo build` não foram executados porque o ambiente de preparação não tem `cargo`/`rustc`.
- Não houve teste real de som, cancelamento acústico, microfone, alto-falante, call do Discord ou Gateway comprimido contra o Discord real.
- O áudio full-duplex e o protocolo de voz continuam precisando de validação integrada no Windows.
- Não declarar a v15.1 pronta para distribuição até passar `cargo test`, `cargo build --release` e teste real de voz.

---

# Versão 15: engenharia inspirada no Project Phoenix

## O que mudou

- **Gateway com retomada de sessão:** o Botcord guarda em memória `session_id`, `resume_gateway_url` e o último número de sequência recebido. Em desconexões recuperáveis, reconecta pela URL de retomada e envia o opcode oficial `RESUME`; em `INVALID_SESSION` não retomável, `4007` ou `4009`, descarta o estado e volta a `IDENTIFY`. A retomada não é gravada em disco. Reconexões usam espera progressiva com jitter.
- **REST com conexões reutilizadas:** todos os `DiscordApi` compartilham um único `reqwest::Client`, aproveitando o pool keep-alive e HTTP/2. Isso reduz a abertura repetida de conexões em cada comando.
- **Rate limit HTTP:** lê `retry-after`, `x-ratelimit-remaining`, `x-ratelimit-reset-after` e indicadores de limite global; aguarda antes de repetir pedidos reproduzíveis (até duas tentativas automáticas) e impede que outras chamadas da mesma rota/global ignorem a pausa. Upload multipart não é repetido automaticamente quando o corpo não pode ser clonado, mas a pausa da rota é registrada.
- **Supressão de ruído:** integrado `nnnoiseless` (RNNoise) no microfone, antes da codificação Opus. Opera a 48 kHz em blocos de 10 ms e escala corretamente o PCM para o algoritmo. A opção fica em Configurações de voz, vem ativada por padrão e passa a valer na próxima conexão de voz.
- **Fluidez da interface:** HTML de cada mensagem é armazenado em cache fraco por objeto (WeakMap), evitando recomputar markdown, embeds, anexos, avatares e componentes em renderizações repetidas. O cache é invalidado quando dados de membros, cargos ou emojis mudam. Há também cache LRU em memória para até 20 canais, com até 100 mensagens por canal: ao voltar a um canal, o histórico aparece imediatamente e é atualizado pela API em segundo plano. Respostas atrasadas de outro canal são descartadas por `channelId`. Mensagens novas rolam suavemente quando o usuário está no fim do histórico.
- **Dependências:** `reqwest` habilita HTTP/2; `nnnoiseless` é BSD-3-Clause. Os detalhes de atribuição estão em `THIRD-PARTY-NOTICES.md`.

## O que foi aproveitado do Project Phoenix e o que ficou de fora

- Aproveitados como referência: separação entre API, Gateway, cache/estado e áudio; retomada de sessão; pool HTTP; rate-limit por rota/global; processamento RNNoise por blocos; cache de renderização e otimização medida.
- A interface **não** foi migrada para GPUI: o Phoenix usa GPUI nativo, enquanto o Botcord já tem a interface aprovada em HTML/CSS/JS dentro de `tao + wry`. Uma troca exigiria reescrever a interface e testar toda a janela/integração; a v15 aplica otimizações compatíveis sem regressão visual deliberada.
- Não foram trazidos protocolos ou endpoints específicos de cliente de usuário, capacidades não documentadas, nem autenticação por token de usuário. Botcord continua usando somente a API oficial de bot.
- RNNoise foi integrado, mas **AEC (cancelamento de eco) e AGC** ainda não foram. O AEC exige alimentar o processador com referência do áudio reproduzido pelos alto-falantes; o motor atual ainda não tem esse caminho sincronizado.
- Não foi ativada compressão `zlib-stream` no Gateway. O Botcord continua usando JSON sem compressão; implementar compressão de fluxo exige um decodificador zlib incremental e testes próprios.

## Limites e validação

- `cargo test` e `cargo build` não puderam ser executados neste ambiente porque `cargo`/`rustc` não estão instalados. O `Cargo.toml` adiciona `nnnoiseless`; por isso, o primeiro `cargo build` no Windows resolverá a dependência e atualizará `Cargo.lock` automaticamente.
- A interface passou por `node --check` e verificações estáticas de marcação/estilos; isso não substitui compilação Rust nem teste real com Discord.
- RESUME, rate limit e RNNoise ainda precisam de teste com um bot real. O filtro aumenta o trabalho de CPU do loop de voz; comparar com/sem filtro em máquina-alvo.
- A sessão do Gateway só fica na memória e é perdida ao fechar o Botcord. Após o programa reiniciar, o app sempre faz `IDENTIFY`.
- Se o Gateway principal reconectar durante uma call, a sessão de voz pode precisar ser refeita manualmente; a retomada da sessão principal não retoma automaticamente o Voice Gateway.

---

# Versão 14: seletor de GIFs, figurinhas e emojis

## O que mudou

- **GIFs:** botão `GIF` no compositor abre um seletor com tendências e pesquisa usando a API oficial do GIPHY. A primeira utilização pede uma chave de API GIPHY para a plataforma Web; a chave é guardada no Gerenciador de Credenciais do Windows e não é armazenada em arquivo. A pesquisa é feita pelo WebView, conforme a documentação do GIPHY, e o seletor mostra a atribuição `Powered by GIPHY`.
- **Figurinhas:** botão abre as figurinhas personalizadas do servidor atual (`GET /guilds/{guild.id}/stickers`). Ao escolher uma, o Botcord envia `sticker_ids` pelo endpoint oficial de criação de mensagens, com `allowed_mentions.parse` vazio.
- **Emojis:** botão abre um catálogo local de emojis Unicode e carrega também os emojis personalizados do servidor (`GET /guilds/{guild.id}/emojis`). Unicode é inserido no ponto do cursor; emojis personalizados são inseridos no formato `<:nome:id>` ou `<a:nome:id>` e renderizados como imagens do CDN do Discord nas mensagens.
- Os três botões acompanham o estado do compositor e ficam desabilitados quando nenhum canal está selecionado.
- O modo `?demo=1` ganhou dados fictícios para pré-visualizar os seletores e simular o envio de figurinhas.

## Limites conhecidos

- A pesquisa de GIFs requer uma chave de API do GIPHY. Chaves beta têm limite de 100 chamadas por hora; o próprio GIPHY exige atribuição. A URL do GIF é enviada como link e a prévia no Discord depende de `Embed Links` e do comportamento de incorporação do cliente.
- O seletor de figurinhas lista somente as figurinhas personalizadas do servidor selecionado. Em DMs não há lista de figurinhas. A seleção envia uma figurinha por mensagem.
- Figurinhas Lottie podem ser enviadas, mas o Botcord ainda não desenha Lottie no histórico: permanece o aviso de substituição existente.
- Emojis Unicode funcionam em servidores e DMs. Emojis personalizados são listados somente no servidor atual; o Discord ainda valida se o bot pode usar cada emoji no canal.
- Não foi possível executar `cargo test` ou `cargo build` neste ambiente porque o executável `cargo` não está instalado. `node --check ui/web/app.js` passou. A integração ainda precisa ser compilada no Windows e testada contra a API real do Discord e uma chave GIPHY válida.

---

# Versão 13: configurações do servidor e chat da call

## O que mudou

- **Permissões do bot por servidor** (`src/admin.rs`): o app calcula o que o bot pode fazer
  (dono, administrador, cargo `@everyone` e cargos do bot). Não considera sobrescritas de
  permissão por canal. Se o bot não tiver a permissão, a aba não aparece.
- **Painel de configurações do servidor** (engrenagem no cabeçalho do servidor), com abas:
  - Visão geral: trocar ícone e nome.
  - Canais: criar, renomear, definir tópico e excluir (texto, voz e categorias).
  - Cargos: criar, renomear, trocar cor, exibir separado e excluir.
  - Membros: cargos, apelido, castigo (silenciar), expulsar e banir (com motivo e apagar mensagens).
  - Banimentos: listar e remover banimento.
- Expulsões, banimentos e demais ações de moderação enviam `X-Audit-Log-Reason` (registro de auditoria).
- Ações destrutivas (excluir, expulsar, banir) pedem um segundo clique no próprio botão.
- **Canal de voz**: clicar no canal abre o chat dele e conecta à call. Clicar de novo não
  desconecta; a saída fica no painel de voz.

## Limites conhecidos

- Não há checagem de permissão por canal (overwrites). Um bot administrador não sofre
  restrição; um bot comum pode ser barrado num canal específico e o Discord devolve o erro.
- Ícone de servidor: PNG ou JPG convertidos para PNG.
- Não testado contra o Discord real neste ambiente (sem acesso à rede da API). Os testes
  Rust cobrem o cálculo de permissões e o formato das datas; o painel foi testado no
  navegador com dados de demonstração (`?demo=1`, `&noadmin=1` para o caso sem administrador).

---

# Alterações desta atualização

## v11 — Interface web (HTML/CSS/JS) dentro de WebView, visual estilo Discord

A interface Slint foi substituída por uma interface web. O back-end em Rust (Gateway, REST, voz,
áudio, token) continua o mesmo; só a camada visual mudou.

### Como funciona
- `src/ui.rs`: abre a janela (`tao`) e o WebView (`wry`, WebView2 no Windows). Traduz as mensagens:
  JavaScript → Rust por `window.ipc.postMessage` (JSON); Rust → JavaScript por `window.botcord.onBackend(evento)`.
- `src/worker.rs`: o worker assíncrono (REST, Gateway, voz), sem nenhuma parte de janela.
- `src/token.rs`: token no Gerenciador de Credenciais do Windows. Fica só no Rust: a página envia o token
  uma vez, no login, e os pedidos seguintes não carregam o token.
- `ui/web/index.html`, `ui/web/app.css`, `ui/web/app.js`: a interface, incorporada no executável (sem arquivos externos).
- Imagens (fotos, banners, ícones de servidor e anexos) são carregadas direto dos CDNs do Discord.

### Visual
- Rail de servidores, barra de canais com categorias e canais de voz (com quem está dentro),
  painel de voz conectada, painel do usuário com mudo, surdina e configurações.
- Cabeçalho do canal, busca, mensagens agrupadas por autor e data, menções, código, links e anexos.
- Lista de membros agrupada por cargo, com status.
- Cartão de perfil com banner, avatar e status. No perfil do bot: trocar foto, banner e nome.
- Configurações de voz em modal, com microfone e saída de áudio.
- Mensagens diretas com busca por ID do usuário.

### Testes
- `cargo test`: 7 testes. Eles conferem que as mensagens enviadas pela página são entendidas pelo Rust,
  e que os eventos do Rust usam os nomes de campo que a página lê.
- Fluxos testados no navegador (com `window.ipc` simulado): login, envio de mensagem, voz (entrar e sair),
  mudo, escolha de dispositivo, DM por ID e exibição de erros.

### Dependências
- Removidos: `slint`, `slint-build`, `build.rs`, `ui/*.slint`.
- Adicionados: `tao`, `wry`.
- No Windows, o WebView2 vem com o Windows 10 e 11 (Microsoft Edge WebView2 Runtime).

---

## v10 — Ajustes de design e edição do perfil do bot

### Layout da interface (Slint)
- Campo de mensagem agora ocupa toda a largura entre a barra lateral e o botão `+`, sem vazar para fora da janela.
- Canais de voz não reservam mais espaço vazio quando não há ninguém dentro.
- Mensagens com anexo mostram o arquivo logo abaixo do texto, sem sobrepor a mensagem seguinte.
- Lista de mensagens usa rolagem com altura real por mensagem.
- Cabeçalho do canal mostra `#`; em mensagens privadas mostra o avatar da pessoa e não mostra o aviso "Voz conectada".
- Painel de membros tem largura fixa, sem empurrar o chat.

### Perfil do bot (recuperado)
- Clicar no próprio avatar, no rodapé, abre o cartão do bot.
- No cartão do bot: **Trocar foto**, **Trocar banner** (diálogo de arquivo, PNG/JPG/GIF/WEBP) e campo de **nome** com botão **Salvar**.
- Nome do bot: 2 a 32 caracteres, enviado por `PATCH /users/@me` (`username`). O Discord limita a frequência de troca.
- Enviar mensagem privada não aparece no próprio cartão.

Validação: `cargo check` passa; layout conferido numa prévia renderizada com dados de exemplo (chat, DMs e cartão do bot).

## v9 — Interface reescrita em Slint (Rust puro, sem WebView), perfil estilo Discord, DMs e histórico paginado

### Interface reescrita em Slint
- **Toda a camada visual foi trocada de egui/eframe para [Slint](https://slint.dev) 1.19** —
  continua Rust puro, sem Electron e sem WebView. A interface é declarada em
  `ui/app.slint` + `ui/theme.slint` + `ui/data.slint`, compilada no build pelo
  `slint-build`, e o módulo `src/ui.rs` virou a cola entre a interface e o backend.
- **O backend não mudou**: Gateway, voz (DAVE/E2EE), REST, áudio e configurações continuam
  exatamente os mesmos módulos validados.
- Tipos trocados entre interface e tarefas assíncronas foram extraídos para `src/events.rs`
  (`UiCommand`/`UiEvent`); `gateway.rs` e `voice.rs` importam de lá.
- **Fonte fixa em "Segoe UI"** — as letras com acento e caracteres especiais voltaram a
  aparecer corretamente (o problema dos quadrados era a fonte embutida do egui).
- Nenhum emoji na interface: ícones (canal de texto `#`, alto-falante, microfone, fone)
  são desenhados com formas e texto simples, então nada vira quadrado.

### Perfil do usuário no clique (igual ao Discord)
- **Clicar em um membro da lista abre um cartão de perfil estilo Discord**: banner,
  avatar grande com ponto de status, nome global, `@username`, selo BOT e o estado de
  presença (Online/Ausente/Não perturbe/Offline) — buscado pela API oficial
  (`GET /users/{id}`), que funciona mesmo sem os intents de membros.
- O cartão tem o botão **"Enviar mensagem privada"** — que abre a DM com a pessoa.
  (Antes, clicar no membro abria a DM direto, sem ver o perfil.)
- Banner e foto do perfil são baixados do CDN e exibidos no cartão.

### Mensagens diretas
- Mensagem enviada **aparece na conversa imediatamente**: o bot não recebe eco das
  próprias mensagens pelo Gateway, então a interface anexa a mensagem a partir da
  resposta do REST (`MessageSent`).
- A lista de DMs continua com selos de não lidas e o campo discreto "Abrir por ID do
  usuário" para casos fora de servidor comum.

### Histórico paginado
- O chat carrega **100 mensagens por página** (antes 50) e mostra o botão fixo
  **"Carregar mensagens anteriores"** no topo sempre que houver mais histórico
  (paginação `?before=` da API oficial).

### Voz: lista de ocupantes sem intent de membros
- O canal de voz mostra **quem está dentro** usando o `member` que vem embutido no
  evento `VOICE_STATE_UPDATE` (nome/apelido), sem depender do intent de membros.

### Configurações de voz
- A janela "CFG" lista microfones e saídas de áudio; a escolha é salva
  (`%APPDATA%\Botcord\config.json`) e **entra em vigor na próxima conexão de voz**.
- O editor de avatar/banner do bot ficou temporariamente fora da interface (voltará
  em versão futura); os comandos REST correspondentes continuam no código.

### Interno
- `build.rs` novo: compila `ui/app.slint` via `slint-build`.
- `Cargo.toml`: `eframe`/`egui` removidos; `slint` 1.19 + `slint-build` adicionados.
- `src/ui.rs` reescrito: estado do app (`UiState`) espelhado nos modelos do Slint,
  worker assíncrono único (REST + Gateway + voz) com canal std para eventos e
  encaminhamento por `slint::invoke_from_event_loop`.
- Cache de imagens guarda os pixels crus (`CachedImage`, enviável entre fios); a
  conversão para `slint::Image` acontece só no fio da interface.
- Token continua salvo **apenas** no Gerenciador de Credenciais do Windows
  (`Botcord` / `discord-bot-token`) — nunca em arquivo.

Validação: `cargo check`, `cargo build` e `cargo test` (7 testes) passam no Windows.

## v8 — Interface estilo Discord/OpenCord, avatares e mensagens diretas (egui)

A interface foi reformulada usando o OpenCord (`github.com/estopassoli/opencord`) como
**referência visual** — apenas o visual: o Botcord continua falando só com os servidores
oficiais do Discord, em Rust puro (egui), sem Electron.

### Visual novo
- Paleta de tokens do OpenCord aplicada ao app inteiro: rail `#111317`, barra de canais
  `#1b1d22`, chat `#24262c`, painéis elevados `#2e3138`, interativos `#3a3d45`, bordas
  `#383b42`, texto `#eef0f3`/`#b0b5bf`/`#969ca7`, destaque `#4d56fd`.
- Cantos arredondados, widgets com estados hover/ativo coerentes, seleção na cor de
  destaque e hiperlinks na cor de link.

### Avatares dos usuários (o que faltava)
- **Foto de perfil de todo mundo agora aparece**: membros do servidor, autores das
  mensagens do chat e participantes dos canais de voz. As fotos vêm do CDN do Discord
  (`cdn.discordapp.com/avatars/…`) e ficam em cache de textura na sessão.
- Sem foto (usuário sem avatar ou falha no download): **iniciais sobre uma cor
  determinística derivada do id**, no mesmo esquema do OpenCord.
- **Canais de voz mostram quem está dentro**: abaixo de cada canal de voz aparecem as
  linhas `avatar + nome` de cada participante (antes só mostrava "· N").
- **Lista de membros à direita** com avatar 32 px + ponto de status (online/ausente/
  não perturbe/offline) e nome na cor do cargo mais alto — clicar em um membro agora
  abre uma conversa privada com ele.

### Mensagens diretas (DMs)
- Botão 💬 no topo do rail de servidores abre a lista de **Mensagens Diretas**.
- A lista mostra cada conversa com avatar, nome e **selo de mensagens não lidas**;
  mensagens privadas novas marcam o selo automaticamente (e o botão 💬 fica com um
  ponto vermelho).
- Para **o bot responder alguém em privado**: clique no membro na lista de membros de
  um servidor, ou digite o ID do usuário na barra da lista de DMs. A conversa abre como
  um chat normal, com histórico, envio de mensagens e anexos — tudo pela API oficial
  (`GET/POST /users/@me/channels`).
- Cabeçalho do chat em DM mostra o avatar da pessoa e `@ nome`.

### Interno
- `models.rs`: `Member` e `MessageAuthor` agora carregam o hash do avatar; novos
  `DmChannel` e `avatar_url`; `DiscordMessage.guild_id` (ausente em DMs, usado para
  separar mensagens privadas de mensagens de servidor).
- `discord.rs`: `dm_channels()` e `open_dm()`.
- `gateway.rs`: membros chegam com avatar.
- `ui.rs`: módulo `theme` com a paleta, componente de avatar reutilizável
  (`user_avatar`) e telas de canais/DM/membros refeitas.

Validação: `cargo check` e `cargo test` (7 testes) passam no Windows.

## Voz: áudio do bot deixou de sair atrasado e falhando (robótico)

Depois que o áudio passou a funcionar nos dois sentidos, o que o bot **enviava** (a voz
dele para as outras pessoas) saía atrasado, falhando e com efeito robótico — enquanto o
áudio recebido ficava normal. A causa estava no relógio de envio, em `src/voice.rs`:

1. **Relógio de envio ficava mais lento que o tempo real.** O envio de áudio usa um
   temporizador de 20 ms (1 quadro por tick). O temporizador estava com o comportamento
   `Delay`, que **empurra o próximo tick para 20 ms depois do fim de cada iteração do
   loop** — e o mesmo loop também processa o WebSocket, o DAVE e os pacotes UDP. Ou seja,
   sempre que uma iteração demorava, o envio inteiro atrasava; com o tempo o bot enviava
   menos quadros do que capturava do microfone, a fila de áudio crescia (atraso crescente)
   e, ao bater no limite de 1 segundo, amostras eram jogadas fora (falhas, som robótico).
   Corrigido com `MissedTickBehavior::Skip`: o tick atrasado resolve imediatamente e o
   relógio volta ao cronograma, mantendo o envio em tempo real.

2. **Fila do microfone limitada a 200 ms (antes: 1 s).** Com uma fila de até 10 quadros,
   o atraso do envio nunca passa de 200 ms; o excedente é descartado do lado mais antigo.
   Antes o limite era 1 s, o que permitia segundos de atraso acumulado.

3. **Desmutar não manda mais áudio velho.** Antes, enquanto mudo, a fila continuava
   enchendo; ao desmutar, um bloco de áudio antigo saía de uma vez (mais atraso). Agora
   o mudo limpa a fila imediatamente.

4. **Pré-buffer de 60 ms.** O envio só começa depois de acumular 3 quadros (e volta a
   esperar sempre que a fila esvazia). Isso absorve a variação de relógio entre o
   microfone e o temporizador e elimina estalos por fila vazia.

5. **Diagnóstico novo no `voz.log`** (linha `voz: stats`): `env_5s` (pacotes enviados nos
   últimos 5 s — o ideal é ~50 quando alguém está falando), `fila_ms` (atraso atual da
   fila do microfone), `caidos` (quadros descartados por atraso) e `tardios` (ticks do
   relógio atrasados, indicando loop sobrecarregado). Com isso, se o problema voltar, o
   log mostra exatamente onde.

Validação: `cargo check` e `cargo test` (7 testes) passam no Windows.

## Voz: áudio funcionando nos dois sentidos (correção do erro "conectado, mas sem som")

O bot ficava conectado na chamada sem transmitir nem receber áudio. Quatro causas reais foram
corrigidas em `src/voice.rs`, conferidas contra as implementações de referência oficiais
(`@discordjs/voice`, dysnomia e `davey` da Snazzah) e contra o whitepaper (daveprotocol.com):

1. **Recepção (AAD da criptografia de transporte errado).** No modo `aead_xchacha20_poly1305_rtpsize`
   o AAD é o cabeçalho RTP com os CSRCs **mais apenas o preâmbulo de 4 bytes da extensão**
   (perfil 0xBEDE + comprimento). Os *dados* da extensão ficam **dentro** da região cifrada
   (regra do SRTP, RFC 3711 §3.1, citada na documentação de voz do Discord) e são descartados
   depois de descriptografar. O código anterior usava o cabeçalho inteiro (24 bytes) como AAD,
   então **100% dos pacotes recebidos falhavam** na descriptografia de transporte. Corrigido,
   incluindo o tratamento do padding RTP.

2. **Envio (sessão DAVE nunca ficava pronta).** Depois de processar um commit (op 29) ou
   welcome (op 30) é **obrigatório** chamar `DaveSession::prepare_transition` — é isso que gera
   os ratchets de chave e coloca a sessão em estado pronto. O código anterior nunca chamava,
   então `dave_pronto` ficava `false` para sempre e o áudio saía sem E2EE (o SFU descarta).
   Também faltava chamar `DaveSession::execute_transition` ao receber o op 22 (execute
   transition) — sem isso o codificador nunca recebia a chave de envio. Agora o fluxo
   welcome/commit → prepare_transition → op 23 → op 21/op 22 → execute_transition está
   completo, com transição 0 executada imediatamente, passthrough nos rebaixamentos
   (op 21 com versão 0) e descarte de quadros sem chave de envio (para não vazar áudio
   sem E2EE). O welcome agora também valida os usuários reconhecidos do op 11.

3. **Handshake engolia mensagens do servidor.** O `read_until` antigo descartava, sem
   processar, todas as mensagens que chegassem antes da etapa esperada do handshake — entre
   elas o op 5 (mapeamento SSRC → usuário, necessário para descriptografar o DAVE) e os opcodes
   11/13 (clients connect/disconnect). Agora o handshake processa todas as mensagens e os
   binários MLS que chegarem no caminho.

4. **`seq_ack` do heartbeat incompleto.** No gateway v8 as mensagens de **texto** também
   carregam `seq`, e o código só contava as binárias. Corrigido (afeta retomada com buffer).

Detalhe adicional de protocolo: o quadro recebido passa **completo** (com o marcador 0xFAFA) ao
`DaveSession::decrypt`, como as referências fazem; quadros de silêncio de 3 bytes exatos
(`0xF8FFFE`) não passam pelo DAVE. Estatísticas novas no `voz.log`: `dave_versao`, `dave_pronto`,
`dave_cifra` e `rebaixado`.

Validação: `cargo check` e `cargo test` (7 testes) passam. O teste com bot real (voz log de
`%APPDATA%\Botcord\voz.log`) ainda precisa ser feito — indicadores de sucesso: `dave_pronto=true`,
`dave_cifra=true`, `falha_transporte=0` e `decodificados` crescendo quando alguém fala.

## Canais, categorias, cargos e canais de voz

- Canais agora seguem a ordem do servidor (`position` e `parent_id`), não mais o nome. Canais sem categoria aparecem primeiro, depois cada categoria com os canais dela.
- Categorias aparecem como títulos. Canais de voz e palco aparecem com o número de pessoas dentro.
- Cargos do servidor aparecem na lista de canais, com a cor de cada um, do maior para o menor.
- Clicar em um canal de voz faz o bot entrar nele (mudo e ensurdecido). Use "Sair do canal de voz" para sair.
- A entrada em voz usa o Voice Gateway v8 e criptografia `aead_xchacha20_poly1305_rtpsize`. O bot envia silêncio Opus para manter a sessão. Não há captura nem reprodução de áudio.
- Intent `GUILD_VOICE_STATES` adicionada (não é privilegiada).
- A conexão de voz ainda não foi testada com um bot real.

## Interface: campo de mensagem e imagens

- Corrigido o campo de escrita sumido: ele agora fica num painel inferior fixo, com botões Anexar e Enviar. Enter envia.
- Ícones dos servidores são baixados do CDN do Discord e aparecem na barra lateral e no cabeçalho do canal. Sem ícone, continua a letra.
- Anexos de imagem aparecem como prévia dentro do chat.
- Ainda não implementado: entrar em chamada de voz.

## Correção do HTTP 400 no Gateway

- Corrigida a montagem da URL do Gateway (`normalize_gateway_url` em `discord.rs`). A URL `wss://gateway.discord.gg` virava `wss://gateway.discord.gg?v=10...`, sem o `/`, e o handshake falhava com HTTP 400.
- Erro de handshake agora mostra status, cabeçalhos relevantes, corpo e URL usada, sem token.
- Estados do Gateway unificados em `GatewayPhase`; o indicador não mostra mais estados contraditórios.
- Testes unitários da normalização de URL. Testado em Linux (`cargo test`); a conexão real e a compilação no Windows ainda precisam ser validadas.

- Corrigida a interpretação do estado de conexão: o aplicativo só indica o bot como online após receber `READY`/`RESUMED` do Gateway.
- Implementado processamento de `READY`, `RESUMED`, `GUILD_CREATE`, `GUILD_DELETE` e `MESSAGE_CREATE`.
- Melhorado o handshake WebSocket, timeout, heartbeat, heartbeat ACK, ping/pong, cancelamento e detalhes de erros.
- Se a intenção privilegiada `MESSAGE_CONTENT` for recusada com 4014, o Botcord tenta entrar em modo limitado com intents padrão para manter o bot online e carregar servidores.
- O token pode ser guardado no Gerenciador de Credenciais do Windows e recuperado automaticamente na próxima inicialização.
- Adicionado controle para esquecer a credencial salva.
- A janela de perfil agora tem abas Avatar/Banner, prévia local da imagem e ação separada para aplicar no Discord.
- Preservados os recursos existentes de envio de texto e anexos.

## Como atualizar

1. Feche o Botcord que está aberto.
2. Extraia este ZIP para uma nova pasta (ou substitua a pasta de código anterior).
3. Execute `INSTALAR-E-COMPILAR.bat`.
4. Quando terminar, abra o novo `Botcord.exe`. O token guardado no Windows deverá ser carregado automaticamente.

Esta atualização contém código-fonte, não um executável pré-compilado. A compilação precisa ser executada no Windows com o BAT porque este ambiente não dispõe de toolchain Windows/MSVC.

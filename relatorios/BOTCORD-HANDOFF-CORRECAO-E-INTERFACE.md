# Botcord: documento de passagem (correção de compilação e interface GPUI)

**Para quem é este documento:** a próxima IA que vai corrigir a interface do Botcord. Leia tudo antes de editar. Ele junta três coisas: o histórico do projeto, o que foi feito na correção de compilação e o estado atual da interface GPUI, que o Davi acha horrível.

**Ordem de leitura recomendada:**

1. Este documento (visão geral e estado atual).
2. `BOTCORD-HANDOFF-v15.1.md` dentro do projeto (documento canônico, escrito antes desta correção).
3. `PHOENIX-PORT-STATUS.md` dentro do projeto (o que foi portado do Project Phoenix e o que não foi).
4. `ALTERACOES-DESTA-VERSAO.md` dentro do projeto (histórico de cada versão, com a correção mais recente no topo).

**Fonte do que está aqui:** as versões e o histórico vêm do que o Davi enviou e da conversa. O que foi verificado no código e no build aparece com a indicação "verificado". O que não foi visto, como a aparência real da tela, aparece como "não verificado". Não há screenshot da tela GPUI neste documento.

---

## 1. Regras inegociáveis

- O Botcord opera **somente** com token de bot oficial do Discord. Nunca implementar token de usuário, self-bot, login de conta pessoal por e-mail, senha, QR ou automação que se passe por pessoa.
- O token nunca vai para arquivo de configuração, log, `voz.log`, mensagem de erro, saída de diagnóstico ou interface depois de conectado. Ele fica em memória no processo Rust e, se o usuário pedir para lembrar, no Gerenciador de Credenciais do Windows.
- Envios de texto e figurinha usam `allowed_mentions.parse` vazio.
- Ações de moderação verificam permissão do bot e enviam motivo de auditoria. Excluir, expulsar e banir pedem confirmação explícita.
- Não copiar o `phoenix-api` nem endpoints de conta de usuário do Project Phoenix.
- A interface deve estar em **português brasileiro**, ser amigável para leigos e ficar **visualmente próxima do Discord**.

---

## 2. A ideia do projeto

Botcord é um cliente desktop para Windows, escrito em Rust, que opera um bot oficial do Discord como se fosse um perfil. O usuário pode:

- conectar com o token de um bot;
- trocar foto, banner e nome do bot;
- ver servidores, canais de texto, canais de voz e mensagens diretas;
- ler e enviar mensagens, com figurinhas, GIFs, emojis e arquivos;
- acompanhar canais de voz, com chat de texto da call e conexão de voz;
- administrar o servidor dentro das permissões que o Discord dá ao bot.

O Davi fala português brasileiro. Ele quer um app "o mais leve possível" e pediu, desde o início, uma interface parecida com o Discord.

---

## 3. Histórico completo

As fases abaixo juntam o que estava no histórico da conversa e o que o próprio projeto documenta. Onde a informação veio só da documentação, isso está dito.

### Fase 1: egui (versões v3 a v5 e "corrigido")

- Primeiro cliente em Rust, com interface egui.
- Corrigidos: HTTP 400 no Gateway (a URL era montada com `?v=10` sem barra; hoje um parser de URL resolve isso), editor de mensagens, ícones, ordem dos canais, layout dos cargos.
- Tentativa de voz completa: protocolo DAVE, captura do microfone, Opus, saída de áudio. **A voz não funcionou nos dois sentidos e nunca foi confirmada pelo Davi.** Os ajustes que existiam nessa fase ainda não foram portados para o `src/voice.rs` atual: op 23 depois do welcome, variantes de AAD com remoção da extensão, log de estatísticas e nova tentativa em `UnexpectedUser`.

### Fase 2: Slint (v9 e v10)

- Troca para Slint. O layout ficou fora de ordem e a edição de perfil (foto, banner, nome) não funcionava bem.
- A v10 corrigiu o perfil. Depois foi substituída.

### Fase 3: instalador do Windows

- `INSTALAR-E-COMPILAR.bat` e `tools/instalar-dependencias.ps1` instalam o Visual Studio Build Tools e o Rust.
- Problemas corrigidos: arquivo do bootstrapper travado; `rustup-init` renomeado (o rustup escolhe o comportamento pelo nome do executável, por isso o arquivo precisa se chamar `rustup-init.exe`); código de saída do rustup mal lido porque a saída do comando se misturava com o retorno. A correção foi `| Out-Host` antes de `return [int]$LASTEXITCODE`.
- **Confirmado pelo Davi:** instalação e compilação funcionaram naquela época.

### Fase 4: interface web em WebView (v11)

- A interface foi reescrita em **HTML, CSS e JavaScript puro**, dentro de um WebView (`tao` e `wry`, WebView2 no Windows). O back-end em Rust continuou o mesmo.
- Visual inspirado no Discord, com paleta escura, avatares, mensagens e composer.
- **Aprovada pelo Davi:** "Ficou muito bom o redesign. Está perfeito."

### Fase 5: mídia (v12)

- Renderização de figurinhas (PNG e APNG; Lottie não é desenhado), GIFs, mensagens de áudio com forma de onda, vídeos MP4, embeds de bots e webhooks, componentes (só exibição), mensagens de sistema (entrada e boosts).
- Aviso quando a intenção **Message Content** não está ativa no Developer Portal.
- Testado no navegador com dados de demonstração. Não testado com o CDN real.
- Resposta do assistente sobre webhooks: bots podem enviar mensagens por webhook (por exemplo, mensagens de boas-vindas como a Lorita faz), mas isso não foi implementado. Webhook não pode ser usado para se passar por uma pessoa real.

### Fase 6: configurações do servidor e chat da call (v13)

- Painel de configurações do servidor, aberto pela engrenagem no cabeçalho. Só mostra as abas que o bot pode administrar:
  - Visão geral: trocar ícone e nome.
  - Canais: criar, renomear, definir tópico e excluir.
  - Cargos: criar, renomear, trocar cor, exibir separado e excluir.
  - Membros: cargos, apelido, castigo, expulsão e banimento, com motivo e opção de apagar mensagens.
  - Banimentos: listar e remover.
- Permissões calculadas no Rust (`src/admin.rs`): dono, ADMINISTRATOR, `@everyone` e cargos do bot. Não considera sobrescritas por canal.
- Clicar em canal de voz abre o chat dele e conecta o bot à call.
- Testes: 11 testes Rust passaram. O painel foi testado no navegador com dados de demonstração. **Não foi testado contra o Discord real.**

### Fase 7: migração para GPUI nativo (v15 e v15.1)

- A interface web foi **substituída por GPUI nativo** (`src/ui_gpui.rs`), que é a interface padrão agora. O WebView ficou como fallback opcional, com a feature `legacy-webview`.
- O GPUI vem do fork do Project Phoenix (`https://github.com/RoxasYTB/project-phoenix`), pinado no commit `29af93c01b00c75ec8fea80920e60edef78d3449`. Versões: `gpui-pre` 0.3.12, `gpui-component` 0.10.0, `gpui-base` 0.10.0, `gpui-pre-platform` 0.3.12, com features `wayland`, `x11` e `font-kit`.
- O documento do Phoenix diz que a migração é **uma primeira etapa**, não paridade completa. O que não foi portado está em `PHOENIX-PORT-STATUS.md`.
- O áudio foi reestruturado no `audio_processing.rs`: AEC3 e WebRTC NS (via Sonora), RNNoise (via `nnnoiseless`) como modo alternativo, AGC2 separado e compressor suave.
- **O Davi tentou compilar no Windows** (`C:\Users\DAVI\Downloads\v9`, `cargo build --release`, Rust 1.100.1). As dependências compilaram. O código do projeto falhou com 25 erros em `ui_gpui.rs`. A correção está na seção 4.

---

## 4. Correção de compilação feita (v15.1, sem mudar a versão)

### O erro original

Log completo com o erro: 25 erros, todos em `src/ui_gpui.rs`, mais 1 aviso de import não usado em `audio_processing.rs`.

| Tipo de erro | Quantidade | Causa |
|---|---|---|
| `no method named on_click found for struct gpui::Div` | 16 | Em gpui-pre 0.3.12, `on_click` pertence a `StatefulInteractiveElement`, que só existe depois de `.id(...)`. |
| `no method named overflow_scroll found for struct gpui::Div` | 6 | Mesmo motivo: pertence a `StatefulInteractiveElement`. |
| `the trait bound gpui::Context<BotcordUi>: VisualContext is not satisfied` | 3 | `Entity::update_in` exige contexto de janela (`VisualContext`), e o `cx` de um método de `Context<Self>` não é um contexto de janela. |

### Como foi corrigido

1. **Ids em todo elemento clicável ou rolável.** Foram 28 substituições. Exemplos: `.id("send-button")`, `.id("connect-button")`, `.id("dm-list")`, `.id(format!("guild-{id}"))`, `.id(format!("channel-{id}"))`, `.id(format!("member-{user_id}"))`, `.id(format!("emoji-{symbol}"))`, `.id(format!("input-device-{label}"))`. Nas funções auxiliares `small_action`, `tool_button` e `setting_row`, o id vem do rótulo.
2. **Assinaturas com janela.** `connect(&mut self, window, cx)`, `send_message(&mut self, window, cx)` e `add_emoji(&mut self, emoji, window, cx)` agora recebem `Window`. Os listeners passam `window` (`cx.listener(|this, _, window, cx| ...)`). Dentro deles, `self.composer.update(cx, |state, cx| state.set_value(..., window, cx))` no lugar de `update_in`.
3. **Tipos iguais em `if/else`.** O painel de administração e o de áudio usavam `div().child("")` como ramo vazio, que é `Div`, enquanto o ramo com conteúdo era `Stateful<Div>`. Os ramos vazios ganharam id (`admin-panel-empty` e `settings-panel-empty`). A categoria de canal, que devolvia `Div` cedo com `return`, ganhou id (`category-{id}`).
4. **Import não usado** `Duration` removido de `audio_processing.rs`.

### Correção funcional extra (não era erro de compilação)

- O teste `rnnoise_mode_is_separate_from_webrtc_ns_and_keeps_output_finite` falhava. O motivo: `build_front_apm` criava o WebRTC NS sempre que `noise_suppression` estava ligado, mesmo com o RNNoise também ligado. O documento do Phoenix diz que os dois são modos alternativos, para não empilhar supressores.
- Correção: `let webrtc_ns = options.noise_suppression && !options.noise_cancellation;`. O NS do WebRTC só entra quando o RNNoise está desligado.

### Verificação

- `cargo check` passa no Linux, com o mesmo `Cargo.toml`, o mesmo commit do fork e a mesma versão de dependências.
- `cargo test` passa: **31 de 31**.
- Build de Windows **não foi verificado** aqui. A checagem Linux usa o mesmo código, mas o código só do Windows (Credential Manager em `token.rs`, `rfd`, caminhos) não é compilado nessa checagem.
- Para compilar no Linux desta sandbox foi preciso instalar `libxkbcommon-x11-dev` (além de `libwayland-dev`, `libxkbcommon-dev`, `libfontconfig1-dev`, `libfreetype-dev`, `libasound2-dev` e `libssl-dev`, que já estavam presentes). No Windows isso não é necessário.

### Avisos que sobraram (não impedem o build)

- `UiCommand::GuildIcon` (troca de ícone do servidor, da v13) e `FetchProfile` nunca são enviados pela interface GPUI. Por isso o compilador avisa que nunca são construídos. **A troca de ícone da v13 foi perdida na migração para GPUI.**
- `rendering.rs` (`RendererKind`, `RendererSurface`, `RendererAction`, `RendererBackend`, `WebViewRenderer`, `ACTIVE_RENDERER`, `RENDERER_ID`, `FUTURE_GPU_PIPELINE_FEATURE`, `backend_id`) é código morto, pois só serve para o WebView opcional.

### Lockfile

O `Cargo.lock` que veio no zip original estava incompleto. O `cargo` o regenerou durante a verificação, com 450 pacotes. O lockfile novo está no pacote. Os resultados não mudam para o build do Windows, porque o `Cargo.lock` é independente de plataforma.

### Pacote entregue

`botcord-rust-v15.1-correcao-compilacao.zip`, sem `target/`, com 38 entradas (arquivos e pastas). Inclui a correção, o `ALTERACOES-DESTA-VERSAO.md` com a seção nova e o `Cargo.lock` regenerado.

---

## 5. Estado atual da interface GPUI (o que precisa ser corrigido)

### Mapa do arquivo

Arquivo: `src/ui_gpui.rs`, 1177 linhas. Tudo de interface está aqui, exceto `src/rendering.rs` (código morto) e o WebView antigo (`src/ui.rs` e `ui/web/`, só com `legacy-webview`).

| Região | Linhas (aprox.) | Conteúdo |
|---|---|---|
| Constantes de cor | 25 a 34 | Paleta fixa: `BG 0x1e1f22`, `SIDEBAR 0x2b2d31`, `CHAT 0x313338`, `PANEL 0x232428`, `ELEVATED 0x383a40`, `TEXT 0xf2f3f5`, `MUTED 0xb5bac1`, `ACCENT 0x5865f2`, `GREEN 0x23a55a`, `RED 0xda373c`. |
| `run_app` | 39 a 64 | Abre a janela GPUI. |
| `struct BotcordUi` | 65 a 116 | Estado da interface: servidores, canais, mensagens, DMs, membros, token, status, painéis abertos, dispositivos de áudio, configuração de voz. |
| Lógica (`impl BotcordUi`) | 117 a 593 | Conexão, eventos vindos do worker (`handle_event`), abertura de servidor, DM e canal, envio de mensagens, emojis, figurinhas, GIFs (GIPHY), ações de administração, perfil do bot, configurações de áudio. |
| `render_login` | 594 a 619 | Tela de token e botão "Conectar ao Discord". |
| `render_workspace` | 620 a 1066 | **Uma função com cerca de 450 linhas.** Monta o trilho de servidores, a barra lateral de canais/DMs, o cabeçalho do chat, a lista de mensagens, os painéis de emoji, figurinha e GIF, o composer, a lista de membros e os painéis de administração e de configurações de áudio. |
| `impl Render` | 1067 a 1078 | Escolhe entre login e workspace. |
| Componentes auxiliares | 1079 a 1177 | `render_message`, `render_member`, `render_guild_icon`, `render_avatar`, `small_action`, `tool_button`, `setting_row`. |

### Layout atual (pela estrutura do código)

Quatro colunas dentro de uma janela:

1. **Trilho de servidores**, 72 px de largura, com um botão "B" (logo), um botão "DM" e os ícones dos servidores (48 px, ícone do CDN ou iniciais).
2. **Barra lateral**, 246 px de largura: título do servidor (ou "Mensagens diretas"), lista de canais com categorias, e um painel no rodapé com estado de voz, estado do Gateway, usuário do bot e botão de engrenagem.
3. **Chat**: cabeçalho de 58 px, lista de mensagens com rolagem, composer com caixa de texto e botões de emoji, figurinha e GIF.
4. **Lista de membros**, à direita, quando aberta.

Painéis flutuantes, posicionados com `absolute`: perfil do bot, administração do servidor (`show_admin`) e configurações de voz (`show_settings`).

### Problemas prováveis (inferidos do código, não vistos na tela)

**Atenção:** eu não renderizei a interface GPUI. Não tenho screenshot dela. A lista abaixo é o que se percebe lendo o código. A IA que for corrigir deve confirmar visualmente, se for possível.

- **Tudo está em uma função de 450 linhas.** Dificulta mudar o layout sem quebrar outra parte. Sugestão: separar em componentes (trilho, barra lateral, cabeçalho do chat, lista de mensagens, composer, painéis).
- **Medidas fixas em pixels em todo lugar** (`px(52.)`, `px(246.)`, `px(58.)`, etc.). Não há escala nem responsividade.
- **Cores fixas no código.** Não há tema nem variáveis. A paleta imita o Discord, mas os tons estão espalhados.
- **Tipografia sem hierarquia clara.** Muitos textos usam `text_xs`, `text_sm` e `font_weight` de forma ad hoc.
- **Painéis flutuantes sem ordem de camada definida** e posicionados com valores fixos (`top(px(70.))`, `right(px(560.))`).
- **Mensagens sem os recursos da v12.** A tela GPUI ainda não renderiza embeds, anexos de mídia, áudio com forma de onda, vídeos nem prévias animadas de GIF e figurinha. Só texto e alguns elementos básicos.
- **Administração parcial.** `submit_admin_action` existe, mas a tela só expõe renomear servidor, criar canal de texto/voz e criar cargo. Não há painel de membros, castigo, expulsão, banimento, banimentos nem edição de canais e cargos, que existiam na v13 (WebView).
- **Troca de ícone do servidor ausente** (ver seção 4).
- **Sem atalhos, tooltips, acessibilidade ou navegação por teclado.**
- **Rolagem**: as áreas que usam `overflow_scroll` têm id, mas não há barra de rolagem visível configurada nem comportamento de "ir para o fim" na lista de mensagens.

### O ponto de decisão que precisa ser levado ao Davi

A interface WebView (v11 a v13) foi **aprovada pelo Davi** ("Está perfeito"). A migração para GPUI aconteceu depois, e a regra do próprio projeto (`BOTCORD-HANDOFF.md`) diz: **não voltar ao WebView como interface padrão sem pedido do Davi.** Por isso, antes de qualquer mudança grande, a próxima IA deve perguntar ao Davi uma destas opções:

1. **Melhorar o GPUI** até chegar ao nível visual que ele quer. Mais trabalho, mas segue a decisão de arquitetura atual.
2. **Voltar a interface padrão para o WebView** (feature `legacy-webview` vira padrão), que ele já aprovou visualmente. Menos trabalho para a interface, e a parte de back-end continua igual.
3. **Ter as duas**, com a escolha no próprio app.

Se o Davi escolher a opção 1, o caminho sugerido é: primeiro definir o design (paleta, tipografia, espaçamento, componentes), depois refazer `render_workspace` em componentes menores, depois portar mídia e administração.

---

## 6. Como verificar a interface

### Desenvolvimento no Linux (sandbox)

```bash
cd v9
cargo check          # compila o projeto
cargo test           # 31 testes; devem passar
```

Pré-requisitos de sistema no Linux (Debian/Ubuntu): `libxkbcommon-dev`, `libxkbcommon-x11-dev`, `libwayland-dev`, `libfontconfig1-dev`, `libfreetype-dev`, `libasound2-dev`, `libssl-dev`, `libxcb1-dev`, `pkg-config`. Não confirmei se a janela abre em Linux com Xvfb; isso não foi testado.

### No Windows (o ambiente do Davi)

```powershell
cargo build --release
cargo test
```

Ou use `INSTALAR-E-COMPILAR.bat`, que chama o build release.

### Captura de tela

Não há modo demo na tela GPUI (o modo demo existia só no WebView). Para ver a interface sem Discord, a opção mais simples é ter uma captura feita pelo próprio Davi, ou adicionar um modo demo ao `ui_gpui.rs` que preencha os estados com dados falsos (como o `Demo` do `app.js`). Isso ajuda muito na correção visual.

---

## 7. Arquivos importantes

| Caminho (dentro do projeto `v9/`) | Papel |
|---|---|
| `src/main.rs` | Inicia `ui_gpui::run_app()` por padrão. Com `--features legacy-webview`, inicia o WebView. |
| `src/ui_gpui.rs` | Interface GPUI nativa. **Foco da correção visual.** |
| `src/worker.rs` | Recebe `UiCommand` e devolve `UiEvent`. Orquestra REST, Gateway, admin, voz. |
| `src/events.rs` | Tipos `UiCommand`, `UiEvent` e `VoiceDiagnostics`. Ao adicionar comando, atualizar worker, UI e testes. |
| `src/discord.rs` | Cliente REST de bot, rate limits, HTTP reutilizado, `request()` genérico com `X-Audit-Log-Reason`. |
| `src/gateway.rs` | Gateway v10 para bots, RESUME, zlib-stream, intents. |
| `src/admin.rs` | Permissões do bot por servidor (`GuildAccess`), ações administrativas (`AdminAction`). |
| `src/voice.rs` | Protocolo de voz, DAVE, UDP/RTP, Opus. Ainda com a falha de áudio. |
| `src/audio.rs` | CPAL, dispositivos, reamostragem para 48 kHz, fila de referência para AEC. |
| `src/audio_processing.rs` | Sonora (AEC3, NS), RNNoise, AGC2, compressor e métricas. |
| `src/cdn_http.rs` | Cliente de mídia do GPUI. Só HTTPS para CDNs listados, remove `Authorization` e `Cookie`, limite de 24 MiB. |
| `src/models.rs` | Structs do Discord. |
| `src/config.rs` | Opções de áudio, sem token. |
| `src/token.rs` | Token de bot e chave GIPHY no Credential Manager (Windows). |
| `src/ui.rs`, `ui/web/`, `src/rendering.rs` | WebView antigo (fallback) e código morto ligado a ele. |
| `Cargo.toml` | Dependências, features e patches Git do Phoenix. |

---

## 8. Pendências (em ordem de prioridade)

1. **Decidir com o Davi a direção visual** (ver seção 5): melhorar o GPUI ou voltar ao WebView aprovado.
2. **Confirmar o build no Windows** com a correção da seção 4 (`cargo build --release` e `cargo test`). Se falhar, pedir o log completo.
3. **Corrigir a interface** conforme a decisão do item 1.
4. Portar para a tela GPUI a troca de ícone do servidor e a administração completa (membros, castigo, expulsão, banimento, canais e cargos com edição).
5. **Voz:** portar os ajustes da fase egui para `src/voice.rs` e testar com o `voz.log` do Davi, sem tokens. Confirmar áudio nos dois sentidos.
6. Portar para GPUI: Markdown, embeds, anexos, áudio, vídeo, prévias de GIF e figurinha, reações, threads, busca e paginação do histórico.
7. Limpar código morto (`rendering.rs` e `FetchProfile`).
8. Esclarecer com o Davi o pedido "visualização de vídeo e áudio direto" (dúvida antiga, ainda aberta).

---

## 9. Pontos a manter ao trabalhar

- Responder ao Davi em **português brasileiro**, de forma direta, sem recapitular etapas.
- Manter o `ALTERACOES-DESTA-VERSAO.md` atualizado a cada mudança.
- Não aumentar a versão principal: o Davi pediu para manter **v15.1** até ele pedir mudança de versão.
- Atualizar `THIRD-PARTY-NOTICES.md` se mexer em código do Phoenix.
- Ao mudar comando ou evento, atualizar o worker, a interface e os testes de serialização.
- Dizer sempre o que foi testado e o que não foi, especialmente o build no Windows e a aparência da tela.

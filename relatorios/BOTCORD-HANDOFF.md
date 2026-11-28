# Botcord: documento de passagem do projeto

Este documento resume o projeto até a versão **v13** para quem vai continuar o trabalho (inclusive outra IA). Leia tudo antes de mexer no código. O histórico de cada versão está em `ALTERACOES-DESTA-VERSAO.md`, dentro do projeto.

---

## 1. A ideia do projeto

**Botcord** é um cliente de Discord para computador (Windows é o alvo principal), escrito em Rust, que entra **somente com um bot oficial** do Discord. O objetivo é administrar um bot como se fosse um perfil: trocar foto, banner e nome, ler e enviar mensagens (texto, figurinhas, GIFs, áudios, vídeos), acompanhar canais de voz e configurar o servidor, sempre dentro das permissões que o próprio Discord concede ao bot.

Três princípios não são negociáveis:

1. **Só token de bot oficial.** Nunca usar token de usuário, self-bot ou qualquer automação que finja ser uma pessoa.
2. **O token nunca sai do Rust.** Ele fica no Gerenciador de Credenciais do Windows (`keyring`). Não vai para arquivo de configuração, log, `voz.log` nem para a interface depois da conexão.
3. **Leve e nativo.** Sem Electron. A janela é nativa (`tao`) e a interface roda no WebView do sistema (WebView2 no Windows).

O dono do projeto é o Davi. Ele fala português brasileiro e prefere respostas diretas, com a interface sempre em português. A interface deve ficar **parecida com o Discord**.

---

## 2. Trajetória até aqui

| Fase | O que aconteceu | Situação |
|---|---|---|
| **1. Versão egui** (v3 a v5, depois "corrigido") | Primeiro cliente em Rust com interface egui. Corrigidos: HTTP 400 no Gateway (a URL era montada com `?v=10` sem barra; agora um parser de URL resolve), editor de mensagens, ícones, ordem dos canais, layout dos cargos. Tentativa de voz completa (protocolo DAVE, mic, Opus, saída de áudio). | A linhagem egui ficou para trás. A voz **não funcionou nos dois sentidos** e nunca foi confirmada. |
| **2. Slint** (v9 e v10) | Troca para Slint. O layout saiu fora de ordem e a edição de perfil (foto, banner, nome) não funcionava bem. v10 corrigiu o perfil. | Substituída na fase 4. |
| **3. Instalador Windows** | `INSTALAR-E-COMPILAR.bat` e `tools/instalar-dependencias.ps1` instalam Visual Studio Build Tools e Rust. Problemas corrigidos: arquivo do bootstrapper travado, `rustup-init` renomeado (o rustup escolhe o comportamento pelo nome do executável, então ele precisa se chamar `rustup-init.exe`), código de saída do rustup mal lido. | **Confirmado pelo Davi**: instalação e compilação funcionaram. |
| **4. Interface web** (v11) | Interface reescrita em **HTML/CSS/JS** dentro de um WebView (`tao` + `wry`). O Rust continua fazendo Gateway, REST, voz e token. Visual inspirado no Discord. | **Aprovada pelo Davi**: "Está perfeito." |
| **5. Mídia** (v12) | Renderização de figurinhas (PNG/APNG, GIF, Lottie não desenhado), GIFs, mensagens de áudio (com forma de onda), vídeos MP4, embeds de bots e webhooks, componentes, mensagens de sistema (entrada e boosts). Aviso quando a intenção **Message Content** não está ativa. | Testado no navegador com dados de demonstração. Não testado com o CDN real do Discord. |
| **6. Servidor e chat da call** (v13) | Painel de configurações do servidor, filtrado pelas permissões do bot (Visão geral, Canais, Cargos, Membros, Banimentos). Clicar em canal de voz abre o chat dele e conecta à call. | Testado no navegador e com testes Rust (11 passam). **Não testado contra o Discord real.** |

### Pendências que vêm do começo do projeto

- **Áudio de voz nos dois sentidos continua quebrado** (ou não confirmado). Os ajustes de voz feitos na fase egui (op 23 depois do welcome, variantes de AAD e remoção da extensão, log de estatísticas, nova tentativa em `UnexpectedUser`) **ainda não foram portados** para o `src/voice.rs` do v9/v13. Esse é o próximo passo técnico mais importante, e o teste precisa do `voz.log` do Davi, **sem tokens nem valores de sessão**.
- O Davi perguntou sobre "visualização de vídeo e áudio direto". Ainda não ficou claro o que ele quer dizer. Perguntar antes de implementar.

---

## 3. Estado atual (v13)

### O que funciona (no código, com testes ou no navegador)

- Conexão com token de bot. Token salvo no Gerenciador de Credenciais do Windows.
- Lista de servidores, canais (com categorias na ordem do Discord) e mensagens privadas.
- Histórico de mensagens com paginação ("carregar mensagens anteriores"), envio de texto e de arquivos.
- Mensagens ao vivo pelo Gateway (`MESSAGE_CREATE`), filtradas pelo canal aberto.
- Mídia: figurinhas, GIFs, áudio, vídeo MP4, embeds, componentes (só exibição), mensagens de sistema.
- Perfil do bot: foto, banner, nome (com validação de 2 a 32 caracteres).
- Lista de membros com cargos e presença, painel de perfil.
- Configurações de voz (escolha de microfone e saída), salvas em `config`.
- **Configurações do servidor (v13)**: ícone, nome, criar/editar/excluir canais (com tópico em canais de texto), criar/editar/excluir cargos (nome, cor, exibir separado), cargos de membros, apelido, castigo, expulsão e banimento (com motivo e registro de auditoria), lista e remoção de banimentos. Cada aba só aparece se o bot tiver a permissão.
- **Chat da call (v13)**: clicar em canal de voz abre o chat dele. A conexão de voz continua separada e sai pelo painel de voz.

### O que não funciona ou não foi implementado

- Áudio de voz (ver seção 2).
- Envio de mensagens por **webhook** (para mensagens de boas-vindas, como a Lorita faz). É possível pela API, mas não foi implementado.
- Responder a **botões e interações** (componentes). Os botões aparecem, mas não fazem nada.
- Figurinhas **Lottie** (formato 3) não são desenhadas; aparecem como texto de substituição.
- Permissões **por canal** (sobrescritas de canal) não são calculadas. O bot pode aparecer com permissão num servidor e ser barrado num canal específico. O Discord devolve o erro e o app mostra a mensagem.
- Não testado contra o Discord real: mídia do CDN, permissões de administração e as ações da v13.

---

## 4. Linguagens e tecnologias

| Parte | Linguagem / tecnologia | Onde está |
|---|---|---|
| Back-end (Gateway, REST, voz, token, áudio) | **Rust** (edição 2021) | `src/` |
| Janela e WebView | Rust com `tao` 0.38 e `wry` 0.58 (WebView2 no Windows, WebKitGTK no Linux) | `src/ui.rs` |
| Interface | **HTML, CSS e JavaScript puro** (sem framework, sem build) | `ui/web/` |
| Instalador | **PowerShell** e **arquivo em lote (.bat)** | `INSTALAR-E-COMPILAR.bat`, `tools/instalar-dependencias.ps1` |
| Testes de interface | Node.js com Playwright e Chromium (só para desenvolvimento, não entra no pacote) | scripts de teste em `scratchpad/` |

Slint e egui foram usados antes e **não fazem parte do projeto atual**. Python foi usado só para editar arquivos durante o desenvolvimento, não é parte do app.

### Crates principais

`tokio` (assíncrono), `reqwest` 0.12 com rustls (REST), `tokio-tungstenite` 0.26 (Gateway e voz), `serde` / `serde_json`, `anyhow`, `keyring` 3.6 (só Windows), `rfd` 0.15 (diálogos de arquivo), `image` 0.25, `base64`, `cpal` 0.15 (áudio), `davey` 0.2 (DAVE), `opus-rs` 0.1 (Opus), `chacha20poly1305` 0.10, `futures-util`, `tao` 0.38, `wry` 0.58.

---

## 5. Arquitetura

```
┌────────────────────────────┐        JSON        ┌──────────────────────────────┐
│  Interface (ui/web)        │ ─── ipc.postMessage ─▶ │  ui.rs (janela e Shell)      │
│  index.html, app.css,      │ ◀── onBackend(JSON) ── │  traduz WebMessage → UiCommand│
│  app.js (IIFE, estado S)   │                    └──────────────┬───────────────┘
└────────────────────────────┘                                   │ canal tokio
                                                   ┌──────────────▼───────────────┐
                                                   │  worker.rs (runtime tokio)   │
                                                   │  gateway.rs, discord.rs,     │
                                                   │  admin.rs, voice.rs, audio.rs│
                                                   └──────────────┬───────────────┘
                                                                  │ UiEvent (canal std)
                                                                  ▼
                                                     ui.rs → JS: {"kind": "...", "data": ...}
```

### Módulos do Rust

- `main.rs`: declara os módulos e chama `ui::run_app()`.
- `ui.rs`: janela, WebView, `WebMessage` (o que a página envia), `Shell` (token, configuração, envio de comandos), abrir links no navegador, escolher imagem. Tem o teste `page_messages_deserialize`, que garante que toda mensagem da página é entendida.
- `worker.rs`: recebe `UiCommand`, faz a ação e devolve `UiEvent`. Um braço por comando.
- `events.rs`: enums `UiCommand` (interface → worker) e `UiEvent` (worker → interface, serializado em camelCase). Tem o teste `events_use_the_names_the_page_reads`.
- `gateway.rs`: conexão WebSocket com o Gateway v10, intents (com retirada de intenções privilegiadas quando o Discord recusa, código 4014), heartbeat, eventos.
- `discord.rs`: cliente REST (`DiscordApi`). Métodos específicos e `request()` genérico, que envia `X-Audit-Log-Reason`.
- `admin.rs` (v13): permissões do bot por servidor (`effective_permissions`, `GuildAccess`), ações de administração (`AdminAction`), formatação de data do castigo, testes.
- `voice.rs`: protocolo de voz (DAVE, transporte AEAD). **Ainda com a falha de áudio.**
- `audio.rs`: lista de dispositivos de entrada e saída.
- `models.rs`: structs do Discord (usuário, servidor, canal, cargo, membro, mensagem, anexo, DM). Tem o teste `parses_media_webhook_and_system_messages`.
- `token.rs`: salvar, ler e apagar o token no Gerenciador de Credenciais (no Linux, não faz nada).
- `config.rs`: configuração de dispositivos de áudio, em arquivo sem token.

### Interface (`ui/web`)

- `index.html`: esqueleto com marcação das telas (login, app, modal de voz, painel do servidor, toast). Contém `/*__CSS__*/` e `/*__JS__*/`, que o Rust substitui na hora de montar a página.
- `app.css`: variáveis de cor no `:root` (paleta escura do Discord), layout, mensagens, mídia, painel do servidor (`.gs-*`).
- `app.js`: IIFE com estado `S`, mapa `handlers` (um por `kind` de evento), ações do usuário (`chooseGuild`, `chooseChannel`, `clickVoiceChannel`, `openGuildSettings` etc.), renderizadores e **modo demo** (`?demo=1`, com `&voice=1`, `&nocontent=1` e `&noadmin=1`).

### Protocolo entre interface e Rust

- **Interface → Rust:** JSON com `type` em camelCase, por exemplo `{"type":"loadMessages","channelId":"..."}`. A administração usa `{"type":"admin","guildId":"...","action":{"action":"kick","userId":"...","reason":"..."}}`.
- **Rust → interface:** `{"kind":"messagesLoaded","data":...}`. Os campos seguem camelCase (`channelId`, `guildId`, `userId`).
- **Regra:** ao criar uma mensagem ou evento novo, atualize ao mesmo tempo o enum Rust, o `WebMessage` (ou o `UiEvent`), o `handlers`/`handle` do JavaScript e **os testes** que listam as mensagens. Se esquecer um, os testes Rust quebram ou a interface fica muda.

---

## 6. Como compilar e testar

```bash
cd v9
cargo test          # 11 testes: permissões, datas, eventos, mensagens da página, mídia, URL do Gateway
cargo build         # deve sair sem avisos
```

No Windows, use `INSTALAR-E-COMPILAR.bat` (instala as dependências e compila). No Linux de desenvolvimento, foram instalados `webkit2gtk-4.1-dev`, `libgtk-3-dev` e `libxdo-dev`. **O caminho de janela (`ui.rs`) ainda não foi compilado para Windows neste ambiente**, então o primeiro build no Windows do Davi é um teste importante.

Para testar a interface sem Discord, abra `ui/web/index.html` no navegador com `?demo=1`. Monte o HTML de teste juntando CSS e JS no lugar dos marcadores. Os scripts de navegador (Playwright) ficam na pasta de trabalho da sessão e **não estão no pacote**. Se precisar deles, peça ao Davi ou recrie a partir da seção 5.

### Como entregar

- Gere o zip **sem a pasta `target/`** (ela é muito grande). Exemplo: `zip -r botcord-rust-vN.zip v9 -x "v9/target/*"`.
- Coloque o zip em `/mnt/user-data/outputs/` e envie ao Davi.
- Atualize `ALTERACOES-DESTA-VERSAO.md` com uma seção nova no topo. Descreva o que mudou, os limites e o que não foi testado.

Zips antigos: `botcord-rust-v10-design.zip` e `botcord-rust-v11-web.zip` foram removidos porque estão superados pela v12 e v13. Os zips mais antigos (`corrigido`, `v3`, `v4`, `v5`) continuam lá só para histórico.

---

## 7. Regras de segurança (valem sempre)

- **Nunca** aceitar, sugerir ou implementar token de usuário, self-bot ou automação de conta pessoal.
- **Nunca** gravar o token em arquivo, log, `voz.log`, configuração ou mensagem de erro. Os erros mostrados ao Davi também não podem conter o token.
- **Nunca** deixar o token chegar à interface depois da conexão. A página só envia o token no momento do login (e ele vai direto para o Rust).
- `allowed_mentions` com `parse: []` em todo envio, para o bot não mencionar todo mundo sem querer.
- Webhooks: podem enviar mensagens com nome e avatar personalizados, mas **não** para se passar por uma pessoa real. Esse limite é da política do Discord e deve ser respeitado.
- Ações de moderação sempre com motivo (`X-Audit-Log-Reason`). Exclusões, expulsões e banimentos exigem confirmação em dois cliques.
- Imagens do Discord vêm de `cdn.discordapp.com`. O app não baixa nada de outros sites além de links abertos no navegador (só `http` e `https`).

---

## 8. Lições aprendidas (para não repetir)

- O Gateway devolve `wss://gateway.discord.gg` sem barra. Concatenar `?v=10` direto gera HTTP 400. Use um parser de URL.
- Sem a intenção **Message Content** ativa no Developer Portal, as mensagens chegam vazias (texto, anexos, embeds e GIFs). O app mostra um aviso.
- `serde` com `rename_all` em enum **não** renomeia os campos das variantes. Use também `rename_all_fields = "camelCase"`.
- Na interface, `message.type` é o campo certo (não `message.kind`).
- O rustup escolhe o comportamento pelo **nome do executável**. Não renomeie o `rustup-init.exe`.
- Nos instaladores, `Invoke-RustupInit` precisa de `| Out-Host` antes de `return [int]$LASTEXITCODE`. Sem isso, o código de saída vira uma lista misturada com a saída.
- Ao usar `page.waitForSelector` em teste com elemento escondido, use `{ state: 'attached' }`.
- A divisão de dados do Discord em `ADMINISTRATOR` (1 << 3) dá todas as permissões. Por isso `effective_permissions` retorna `u64::MAX` nesse caso.

---

## 9. Próximos passos recomendados (em ordem)

1. **Pedir ao Davi o `voz.log` atual** (sem tokens) e portar os ajustes de voz da fase egui para `src/voice.rs`. Testar entrada e saída de áudio.
2. **Testar a v13 no Discord real**: trocar ícone, criar canal, criar cargo, aplicar castigo, banir e remover banimento. Cada ação deve aparecer no registro de auditoria do servidor.
3. **Confirmar o chat da call**: enviar e ler mensagens num canal de voz com o bot como admin e como membro comum.
4. **Compilar no Windows** (`cargo build`) e corrigir o que aparecer no caminho da janela.
5. Esclarecer com o Davi o pedido de "visualização de vídeo e áudio direto".
6. Depois, se ele quiser: envio por webhook (mensagem de boas-vindas), resposta a botões e desenho de figurinhas Lottie.

---

## 10. Como continuar sem mudar a trajetória

- Mantenha **Rust no back-end** e **HTML/CSS/JS puro na interface**. Não troque por framework nem Electron sem o Davi pedir.
- Mantenha a **interface em português** e o visual **parecido com o Discord**.
- Antes de implementar, leia `ALTERACOES-DESTA-VERSAO.md` e este documento. Peça confirmação quando a mudança for grande ou puder afetar o token.
- Para cada funcionalidade nova: comando no Rust, teste de nome de campos, handler na interface, teste de navegador com `?demo=1` e uma seção no changelog.
- Diga claramente o que **não** foi testado contra o Discord real. O Davi precisa saber disso antes de confiar na funcionalidade.
- Responda ao Davi em português, de forma direta, e entregue o zip do projeto (sem `target/`) quando houver mudança.

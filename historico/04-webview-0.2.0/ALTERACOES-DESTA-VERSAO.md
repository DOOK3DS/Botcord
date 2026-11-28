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

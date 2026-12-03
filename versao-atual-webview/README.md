# Botcord (Rust) — atualização de conexão e perfil

Cliente desktop nativo para controlar **uma conta de bot do Discord** através da API oficial. O aplicativo autentica exclusivamente com o token do bot, nunca com token de usuário.

> **Estado desta atualização:** código-fonte atualizado para corrigir a conexão com o Gateway, tornar o estado online dependente do evento `READY`, guardar o token com proteção do Windows e adicionar prévia visual de avatar/banner. A compilação desta atualização ainda precisa ser feita no Windows usando `INSTALAR-E-COMPILAR.bat`.

## O que mudou nesta versão

### 0.3.16 — painel do usuário, efeitos sonoros e seletor de mídia

- **Card inferior redesenhado no desenho do Discord:** um único card sangrando sobre a barra de servidores, com o **painel de voz** em cima (ping, "Voz conectada", canal/servidor, supressão de ruído desativada e desconectar, mais câmera/tela/atividades desativados e o megafone dos efeitos sonoros) e o **painel do usuário** embaixo — cartão com **placa de identificação**, microfone e saída como botões divididos (com chevron para os dispositivos) e a engrenagem de configurações.
- **Efeitos sonoros pelo microfone (Myinstants):** o botão do megafone abre um painel com categorias, busca e a lista de sons públicos do myinstants.com; clicar num som baixa o MP3, decodifica e injeta o áudio no **fluxo do microfone da call** — quem está na call ouve o efeito como se saísse do mic do usuário. O rodapé "Powered by Myinstants" atende aos termos do site.
- **Status do bot com a bolinha certa:** ao escolher Online, Ausente, Não perturbe ou Invisível no menu de status, a bolinha muda na hora no card do usuário, na lista de membros e no cartão de perfil — antes só o texto mudava e a bolinha continuava verde.
- **Seletor de emoji, GIF e figurinha** ao lado do campo de mensagem, com abas e busca.
- **Perfil do membro no estilo Discord:** moldura de avatar, efeito de perfil, placa de identificação, bio do servidor, servidores em comum, pronomes/bio global quando a API liberar e status personalizado.
- Limites: sem call conectada o som não é enviado (o app avisa); bio global, pronomes e coleção de jogos dependem de endpoint que o Discord recusa para tokens de bot.

### Conexão e lista de servidores

- O aplicativo agora diferencia **token validado pela API** de **bot efetivamente online no Gateway**. A interface só mostra `BOT ONLINE` depois de receber `READY` ou `RESUMED`.
- O cliente processa `READY`, `RESUMED`, `GUILD_CREATE`, `GUILD_DELETE` e `MESSAGE_CREATE`.
- A lista de servidores é preenchida pelos eventos recebidos do Gateway. As guilds presentes em `READY` podem chegar inicialmente como indisponíveis; o aplicativo aguarda `GUILD_CREATE` para exibir os dados completos.
- O WebSocket usa o endereço devolvido por `GET /gateway/bot`, com `v=10` e `encoding=json`, e envia o `User-Agent` do aplicativo.
- **Correção do HTTP 400 no handshake:** a URL do Gateway era montada com `trim_end_matches('/')` e concatenação de texto. O Discord devolve `wss://gateway.discord.gg` (sem barra), o que gerava `wss://gateway.discord.gg?v=10...`; a linha de requisição ficava sem `/` e o Discord respondia HTTP 400. Agora `normalize_gateway_url()` (em `discord.rs`) usa um parser de URL, preserva host e caminho, garante `/` e substitui `v`/`encoding` sem duplicar. Verificado por testes unitários e pela comparação do request-target gerado.
- Se o handshake ainda falhar, o aviso mostra a URL usada, o status HTTP, cabeçalhos relevantes e o início do corpo da resposta, sem expor o token.
- O indicador de estado do Gateway usa uma única fonte (`GatewayPhase`): Desconectado, Conectando, Autenticando, Online, Modo limitado, Reconectando ou Erro de conexão.
- Heartbeats, ACKs, heartbeat solicitado pelo Discord, cancelamento e reconexão foram tratados explicitamente.
- Mensagens de erro agora mostram a causa retornada pelo WebSocket, incluindo código e motivo de encerramento do Gateway, em vez de esconder tudo atrás de uma mensagem genérica.
- Se o Discord rejeitar `Message Content Intent` com o código `4014`, o Botcord tenta automaticamente novamente sem essa intenção. Assim, o bot ainda pode ficar online e listar servidores; o conteúdo textual das mensagens fica limitado até habilitar **Bot → Privileged Gateway Intents → Message Content Intent** no Developer Portal.

### Token salvo com segurança

- Quando **Lembrar token com segurança neste computador** está marcado, o token é gravado no **Gerenciador de Credenciais do Windows** pelo backend nativo do Windows (não em arquivo de texto, JSON ou dentro da pasta do projeto).
- Na próxima inicialização, o Botcord recupera o token e tenta conectar automaticamente.
- A opção **Esquecer token salvo** remove a credencial do Windows.
- Desmarcando a opção de lembrar, o token não será mantido para a próxima inicialização e uma credencial anterior será removida após a validação do novo token.
- A dependência `keyring` é incluída somente no alvo Windows.

### Perfil com prévia

- A janela Perfil do bot ganhou abas **Avatar** e **Banner**.
- É possível selecionar a imagem, ver uma prévia dentro de um cartão de perfil e só então aplicar a alteração no Discord.
- Avatar e banner mantêm prévias separadas enquanto a janela permanece aberta.
- O envio continua usando o endpoint oficial já usado pela versão anterior.

### Ajuste de imagem (foto, banner e ícone do servidor)

- Foto do bot, banner do bot e ícone do servidor passam pela mesma tela de recorte antes do envio.
- Arraste a imagem para posicionar e use o zoom de 100% a 400%; foto e ícone têm prévia circular.
- Saídas: foto em 512×512, banner em 960×340 e ícone do servidor em 512×512.
- O recorte é calculado no JavaScript (`app.js`) e enviado ao Rust em PNG. O upload continua nos endpoints oficiais (`PATCH /users/@me` e `PATCH /guilds/{id}`).

### Recursos preservados

- Interface em HTML, CSS e JavaScript (`ui/web/`) dentro de um WebView (WebView2 no Windows), com o back-end em Rust. Sem Electron.
- Listagem de canais de texto e anúncios.
- Carregamento das últimas 50 mensagens.
- Envio de mensagens de texto.
- Envio de arquivos como anexos, incluindo vídeos compatíveis com os limites do Discord.
- Atualização de avatar/banner usando a API do Discord.

## Requisitos

- Windows 10 ou Windows 11 de 64 bits (x64).
- Conexão com a internet durante a preparação, a compilação e o uso do aplicativo.
- Espaço livre em disco: Microsoft C++ Build Tools e Windows SDK podem ocupar vários gigabytes.
- Uma aplicação e uma conta de bot criadas no Discord Developer Portal: https://discord.com/developers/applications

## Preparação e compilação automáticas no Windows

O ZIP inclui `INSTALAR-E-COMPILAR.bat`. Extraia **todo o ZIP** para uma pasta local e dê duplo clique nesse arquivo. Não é necessário abrir CMD/PowerShell nem digitar comandos.

O BAT verifica as dependências e, quando algo estiver faltando:

1. Solicita elevação de administrador pelo UAC do Windows, somente quando necessária.
2. Baixa o Microsoft Visual Studio Build Tools oficial com workload C++ (MSVC) e componentes recomendados, incluindo Windows SDK.
3. Instala Rust stable e Cargo pelo instalador oficial do Rust, configurados para Windows x64 MSVC.
4. Carrega o ambiente do linker `link.exe` usando `vcvars64.bat`.
5. Compila o projeto em modo Release.
6. Copia o resultado para `Botcord.exe` na pasta principal.

A primeira instalação do compilador C++ pode baixar vários gigabytes. Mantenha a internet ativa e não feche a janela. Se o instalador indicar que é necessária uma reinicialização, reinicie o Windows e execute o BAT novamente.

O instalador usa servidores oficiais da Microsoft (`aka.ms`) e do Rust (`static.rust-lang.org`). Não usa GitHub Actions, GitHub, Chocolatey nem Winget.

## Configuração do bot no Discord

1. Abra o Discord Developer Portal e selecione sua aplicação.
2. Entre em **Bot** e copie o token do bot. Nunca publique esse token em GitHub, prints ou mensagens.
3. Em **Bot → Privileged Gateway Intents**, habilite **Message Content Intent** para que o bot receba o conteúdo completo das mensagens. Se ela estiver desabilitada, o Botcord ainda tenta entrar em modo limitado para mostrar o bot online e carregar servidores, mas o texto das mensagens pode não ficar disponível. Depois de habilitar a intenção, desconecte e conecte o bot novamente para iniciar uma sessão com a permissão atualizada.
4. Gere o convite OAuth2 do bot com as permissões necessárias para os servidores e canais que deseja acessar.
5. Execute o Botcord e cole o token. Deixe marcada a opção de lembrar o token para reconexão automática.

Permissões de servidor/canal necessárias conforme o uso:

- View Channels
- Read Message History
- Send Messages
- Attach Files

O bot não consegue ler canais aos quais não tem acesso. Se a API devolver `403`, confira permissões e sobrescritas no canal.

## Segurança

- Use exclusivamente o token de bot, com prefixo de autenticação `Bot`.
- Não use token de uma conta pessoal. Automatizar uma conta normal (self-bot) viola as regras do Discord e pode levar ao encerramento da conta.
- O token salvo usa o Gerenciador de Credenciais do Windows. Ele não é escrito em arquivos de configuração do Botcord.
- O aplicativo envia requisições diretamente à API oficial do Discord; não há servidor intermediário.
- O envio de mensagem utiliza `allowed_mentions: { "parse": [] }` por padrão para evitar menções involuntárias.

## Limites da plataforma

Este programa controla uma **conta de bot**; não transforma o bot em uma conta humana:

- Bots não têm lista de amigos e não podem participar de DMs em grupo comuns.
- O bot só vê servidores, canais e mensagens aos quais foi autorizado e recebeu permissões.
- O bot não herda Nitro nem os recursos de uma conta pessoal.
- Vídeos são enviados como anexos. A reprodução inline depende do formato, tamanho e cliente Discord que recebe a mensagem.
- A API oficial valida se avatar e banner podem ser alterados para aquela conta. Se houver restrição, o app exibe o erro retornado pelo Discord.
- Ainda não há compartilhamento de tela, threads, fóruns, respostas, reações, busca, notificações nativas ou gerenciamento completo de permissões. Chamadas de voz funcionam (envio e recebimento de áudio); os botões de câmera, tela e atividades existem na interface mas estão desativados, à espera das funções futuras.

## Estrutura

```text
botcord-rust/
├── Cargo.toml
├── README.md
├── INSTALAR-E-COMPILAR.bat
├── tools/
│   └── instalar-dependencias.ps1
└── src/
    ├── main.rs      # inicialização da janela nativa
    ├── ui.rs        # interface, perfil, token e eventos
    ├── discord.rs   # REST API, mensagens, anexos e perfil
    ├── gateway.rs   # WebSocket, heartbeat e eventos
    └── models.rs    # modelos de dados do Discord
```

## Próximos passos

1. Compilar esta atualização no Windows (`INSTALAR-E-COMPILAR.bat`) e validar o Gateway com o token real do bot. Esta versão foi compilada e testada apenas em Linux (`cargo test`, 5 testes de URL passando); a conexão real com o Discord ainda não foi testada.
2. Se o Discord indicar `4014`, habilitar Message Content Intent no Developer Portal e reconectar.
3. Validar a gravação e restauração do token no Gerenciador de Credenciais do Windows.
4. Continuar a evolução da interface de mensagens, incluindo avatares, Markdown, embeds, preview de anexos, reações, respostas, DMs e notificações.

## Licença

MIT para o código deste protótipo. Discord é uma marca de terceiros; este projeto não é oficial nem afiliado ao Discord.

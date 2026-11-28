# Alterações desta atualização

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

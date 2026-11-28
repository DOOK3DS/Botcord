# Botcord: situação atual da voz (para outra opinião)

Este documento resume o problema para ser lido por outra IA ou por outra pessoa. Não contém o token do bot. Os IDs de usuário e canal foram substituídos por marcadores.

## 1. O que é o projeto

Botcord é um cliente de desktop escrito em Rust, com interface egui/eframe 0.31. Ele faz login com o token de um bot próprio da Discord Developer Portal, usando só a API oficial. Não usa conta de usuário nem self-bot. Já funciona: lista servidores, canais em ordem com categorias, cargos, mensagens, envio de texto e arquivos, foto do bot e banner, ícones de servidor e imagens inline.

Restrições do projeto:
- Só Rust com egui. Sem Electron, sem WebView.
- Token guardado no Gerenciador de Credenciais do Windows (keyring). Nunca em texto puro e nunca em log.
- O app roda no Windows, mas o desenvolvimento e os testes de compilação acontecem em Linux, sem acesso ao Discord real.

## 2. Objetivo atual

O bot precisa entrar num canal de voz, transmitir o microfone escolhido pelo usuário e tocar o áudio das outras pessoas na saída de som escolhida. O usuário escolheu a opção de voz completa: DAVE (criptografia de ponta a ponta exigida pelo Discord), captura de microfone, Opus e saída de som.

Hoje o bot consegue entrar e ficar conectado na call, mas **não há áudio em nenhum dos dois sentidos**. Ninguém ouve o bot e o bot não ouve ninguém.

## 3. Pilha técnica

- Gateway principal: tokio-tungstenite 0.26, Gateway v10, intents GUILDS, GUILD_MEMBERS, GUILD_VOICE_STATES, GUILD_PRESENCES, GUILD_MESSAGES, MESSAGE_CONTENT.
- Gateway de voz: WebSocket v8 (`wss://<endpoint>/?v=8`).
- UDP: descoberta de IP (74 bytes), depois RTP.
- Criptografia de transporte: `aead_xchacha20_poly1305_rtpsize` com chacha20poly1305 0.10.
- DAVE: crate `davey` 0.2.0 (OpenMLS), `DAVE_PROTOCOL_VERSION = 1`.
- Opus: `opus-rs` 0.1 (puro Rust, porque `audiopus` exige cmake e não podia ser instalado).
- Áudio: `cpal` 0.15, 48 kHz, 2 canais.

## 4. Histórico de problemas de voz e o que já foi corrigido

| Sintoma | Causa | Situação |
|---|---|---|
| Close 4017 "E2EE/DAVE protocol required" | O Discord passou a exigir DAVE | Implementado DAVE com `max_dave_protocol_version: 1` no IDENTIFY |
| Close 4006 "Session is no longer valid" logo após conectar | Heartbeat de voz enviado no formato antigo (`"d": <número>`). O v8 exige `{"t": ..., "seq_ack": ...}` | Corrigido |
| Mensagens binárias do DAVE nunca processadas | O servidor manda binário com prefixo `[seq u16][opcode][payload]`, e líamos o seq como opcode | Corrigido |
| Close 4006 com outra pessoa no canal | Não é o mesmo problema. Ver seção 6 | Em aberto |
| `UnexpectedUser(<id>)` quando há outra pessoa na call | Proposta do DAVE citava um usuário antes do opcode 11 (clients connect) | Corrigido: o ID do erro é adicionado à lista de reconhecidos e a verificação é refeita. A assinatura MLS continua sendo checada |
| Loop de entrar e sair | Lógica de recuperação automática que eu mesmo tinha adicionado, reentrando a cada 4006 | Removida |

Agora a conexão fica estável, com ou sem outras pessoas. O que falta é o áudio.

## 5. Estado atual (log real de um teste)

Trechos do `voz.log` (IDs substituídos):

```
voz: conectando endpoint=c-gru02-XXXX.discord.media:2087 canal=<id-canal>
voz: recebido op 8 (handshake)
voz: enviado op 0                          <- IDENTIFY
voz: recebido op 2 (handshake)             <- READY
voz: enviado op 1                          <- SELECT_PROTOCOL
voz: recebido op 11 / 5 / 18 / 20 / 4 (handshake)
voz: SESSION_DESCRIPTION modo="aead_xchacha20_poly1305_rtpsize" dave_versao=1
voz: recebido op 15
voz: recebido binário op 25 seq 5          <- external sender
voz: recebido binário op 27 seq 6          <- proposals
voz: DAVE reconheceu usuário antes do opcode 11
voz: enviado op 3 / op 5
voz: recebido binário op 30 seq 7          <- welcome
voz: DAVE welcome aceito, pronto=false
voz: stats mic_amostras=479040 enviados=165 recebidos=0 ... dave_pronto=false
voz: falha transporte len=107 cabecalho=24 ext=true pt=120 ssrc=<ssrc>
voz: falha transporte len=146 cabecalho=24 ext=true pt=120 ssrc=<ssrc>
voz: stats ... enviados=1703 recebidos=2574 falha_transporte=2574 falha_dave=0 decodificados=0 ... dave_pronto=false
```

Leitura dos números:
- **Microfone:** funciona. Milhões de amostras capturadas. Os pacotes de voz saem (`enviados` cresce).
- **Envio:** `dave_pronto=false` em todas as sessões. Enquanto não está pronto, `Dave::encrypt` devolve o Opus puro, sem a camada DAVE. O Discord, que exige DAVE, provavelmente descarta isso.
- **Recebimento:** 100% dos pacotes recebidos falham na descriptografia de transporte (`falha_transporte == recebidos`). Todos com `ext=true` (cabeçalho com extensão RTP, 24 bytes). Nenhum chega ao Opus.
- **DAVE:** o welcome (op 30) é aceito, mas o estado não vira pronto. O servidor nunca manda op 21 (prepare transition) nem op 22 (execute transition) nesse fluxo. Também não vejo op 24 (prepare epoch) nas sessões com outras pessoas.
- **Modo e chave:** o servidor confirma `aead_xchacha20_poly1305_rtpsize`, então a chave de 32 bytes vem do SESSION_DESCRIPTION, que é o que pedimos.

Sessão de teste sozinho (sem outras pessoas): entra, fica conectada, sem erro. O áudio não foi testado sozinho.

## 6. Hipóteses

**A. Descriptografia de transporte (recepção).** Todo pacote com extensão falha. Hipóteses:
1. O AAD do modo rtpsize não é o cabeçalho inteiro com a extensão, como implementamos. Pode ser só o cabeçalho base com CSRC, ou o cabeçalho sem os dados da extensão.
2. A posição do nonce está errada. Usamos os 4 últimos bytes do pacote como contador big-endian, preenchido com zeros até 24 bytes. Nosso envio faz o mesmo com `seal`.
3. A chave é diferente da que o servidor usa (improvável, o modo confirmado bate).

Já implementado: tentativa de 5 variantes de AAD/corpo, registrando qual autentica. Resultado ainda não testado.

**B. DAVE não fica pronto (envio).** O welcome é aceito e `is_ready()` continua falso. Possibilidades:
1. Falta uma transição que não estamos tratando (op 22) ou um comando que deveríamos enviar (op 23, "ready for transition").
2. `davey` só fica pronto quando recebe a época (op 24) ou quando `execute_transition` roda com a versão certa. Nossa `ready_for_transition` devolve vazio quando `transition_id == 0`.
3. Nossa resposta ao proposals (op 28, commit) pode não estar saindo ou pode estar sendo rejeitada. Já adicionei log dos binários enviados, mas ainda não testei.

**C. Relação entre A e B.** Se a recepção estiver errada, o bot não recebe as chaves do transporte. Se o DAVE não estiver pronto, o áudio sai sem criptografia. Os dois podem ser causas independentes.

## 7. Onde está o código (scratchpad/botcord/botcord-rust/src)

- `voice.rs`
  - `run` e `session`: conexão, handshake, SELECT_PROTOCOL, SESSION_DESCRIPTION, criação do cipher.
  - `Dave`: `reinit`, `on_external_sender`, `on_proposals`, `on_commit`, `on_welcome`, `ready_for_transition`, `on_prepare_transition`, `execute_transition`, `on_prepare_epoch`, `encrypt`, `decrypt`, `ready`.
  - `run_loop`: heartbeat (op 3 com `{t, seq_ack}`), relógio de 20 ms, captura do microfone, Opus, `dave.encrypt`, RTP, `seal`, envio UDP, estatísticas a cada 5 s.
  - `handle_text` (opcodes 5, 11, 12, 13, 21, 22, 23, 24, 31...), `handle_binary` (25, 27, 29, 30).
  - `receive_packet`: parsing RTP, variantes de AAD, `dave.decrypt`, Opus, `playback.push`.
  - `seal`: monta o pacote `[cabeçalho][ciphertext][nonce 4 bytes]`.
  - `unexpected_user`: extrai o ID de `UnexpectedUser(id)`.
- `gateway.rs`: Gateway principal, `VoiceSignal`, `try_start`, `handle_voice_dispatch` (VOICE_STATE_UPDATE, VOICE_SERVER_UPDATE), `voice_state_payload` (op 4).
- `audio.rs`: dispositivos, `AudioEngine` (mic em `Mutex<Receiver>`, playback), `pick_config` (48 kHz).
- `config.rs`: escolhas de dispositivo e `log_line` (grava `voz.log` em `%APPDATA%\Botcord`).
- `ui.rs`: painéis, configurações de áudio, comandos `JoinVoice` e `LeaveVoice`.

Log de diagnóstico: `%APPDATA%\Botcord\voz.log`. Contém opcodes e códigos de fechamento, sem tokens e sem valores de sessão.

## 8. Perguntas para a outra opinião

1. No modo `aead_xchacha20_poly1305_rtpsize`, o AAD é exatamente o cabeçalho RTP com CSRC e a extensão (`cabeçalho`, `ext`), ou a extensão fica de fora? O corpo cifrado começa depois da extensão ou depois do cabeçalho base?
2. Os pacotes de áudio do Discord vêm sempre com extensão de cabeçalho? Se sim, qual é o formato dela (profile 0xBEDE e tamanho em palavras de 32 bits)?
3. Depois do welcome (op 30) com `transition_id == 0`, o cliente deve considerar a sessão pronta imediatamente, ou precisa de um op 22 ou de uma época (op 24)? Quais operações deixam o `davey` com `is_ready() == true`?
4. Em grupos com outras pessoas, quem envia o commit (op 28) depois do op 27 de proposals? Nós, neste caso, ou o servidor?
5. Algum motivo para o servidor não mandar op 21/22 depois de um welcome sem transição?
6. Vale comparar com a implementação do songbird (Rust) ou do discord.js/voice nesses pontos? Quais trechos são mais úteis para checar?

## 9. Ambiente e limitações

- Compilação e testes unitários só em Linux, com cargo. Os 7 testes atuais passam.
- Não há acesso ao Discord real a partir do ambiente de desenvolvimento. Tudo que falta é validado só pelo `voz.log` que o usuário envia após testar.
- Build do Windows (`INSTALAR-E-COMPILAR.bat`) ainda não verificado.
- Opus via `opus-rs` é pura Rust, sem libopus. Qualidade e latência ainda não avaliadas.

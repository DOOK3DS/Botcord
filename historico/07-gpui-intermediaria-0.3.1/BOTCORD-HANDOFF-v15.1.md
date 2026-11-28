# BOTCORD — documento de passagem v15.1 (migração GPUI)

Leia tudo antes de alterar o código. O número de versão permanece **v15.1**. Esta revisão substitui a janela WebView como caminho padrão por GPUI nativo, mas ainda é uma migração inicial: não é paridade completa com o Project Phoenix.

## 1. Objetivo e regras inegociáveis

Botcord é um cliente desktop para operar **somente um bot oficial do Discord**. Nunca implementar token de usuário, login por e-mail/senha/QR de usuário, self-bot ou automação que se passe por pessoa. O token permanece no processo Rust e no Gerenciador de Credenciais do Windows quando o usuário pede para lembrar; nunca em arquivos de config ou logs.

A interface deve ser em português brasileiro, amigável para leigos e visualmente próxima do Discord. GPUI é o renderer padrão. O núcleo Discord não deve depender da UI.

## 2. Arquitetura atual

```text
src/ui_gpui.rs (GPUI nativo)
   │ UiCommand / UiEvent
src/worker.rs (Tokio)
   ├── src/discord.rs (REST, HTTP pool, rate limits)
   ├── src/gateway.rs (Gateway v10, intents, heartbeat, RESUME, zlib-stream)
   ├── src/admin.rs (permissões e operações administrativas)
   ├── src/voice.rs (Voice Gateway, UDP/RTP, DAVE, Opus)
   ├── src/audio.rs (CPAL, dispositivos, captura/reprodução, referência render)
   └── src/audio_processing.rs (Sonora/WebRTC APM + RNNoise + compressor)
```

- `src/main.rs`: inicia `ui_gpui::run_app()` por padrão; com `--features legacy-webview`, compila e inicia explicitamente `ui::run_app()` para comparação. GPUI continua declarado como dependência nessa configuração.
- `src/ui_gpui.rs`: interface GPUI nativa e integração aos comandos/eventos existentes. O token permanece apenas em memória no processo Rust para autorizar os comandos; ele não é enviado a HTML/JavaScript, não aparece em logs e só é persistido no Credential Manager quando o usuário escolhe lembrar.
- `src/rendering.rs`: indica `GpuiNative` como renderer ativo, fornece contrato para o antigo WebView opcional.
- `src/cdn_http.rs`: cliente de mídia do GPUI, permite apenas HTTPS em CDNs explicitamente listados, remove Authorization/Cookie e limita downloads a 24 MiB.
- `src/ui.rs` + `ui/web/`: implementação antiga; somente fallback com `--features legacy-webview`.
- `src/events.rs`: tipos `UiCommand`, `UiEvent` e `VoiceDiagnostics`. Ao adicionar comandos/eventos, atualizar worker, UI e testes de serialização.
- `src/worker.rs`: orquestra as tarefas assíncronas e traduz eventos para a UI.
- `src/discord.rs`: cliente REST oficial de bot, rate limits e conexões HTTP reutilizadas.
- `src/gateway.rs`: Gateway v10 oficial para bots, retomada de sessão em memória e transporte zlib-stream.
- `src/admin.rs`: cálculo de permissões e ações administrativas condicionadas às permissões do bot.
- `src/voice.rs`: protocolo de voz, DAVE, UDP/RTP e codificação/decodificação Opus.
- `src/audio.rs`: CPAL, escolha de dispositivos, reamostragem de entrada para 48 kHz, buffers de captura/reprodução e fila de referência AEC.
- `src/audio_processing.rs`: Sonora APM (AEC3/NS), WebRTC NS ou RNNoise em modo alternativo, AGC2 separado e compressor suave e métricas de render/ERLE.
- `src/config.rs`: opções de áudio apenas, sem tokens.
- `src/token.rs`: token de bot e chave GIPHY em Credential Manager no Windows.

## 3. Migração GPUI nesta revisão

Dependências alinhadas ao snapshot de referência: `gpui-pre` 0.3.12 (`gpui`), `gpui-pre-platform` 0.3.12 (`gpui_platform`), `gpui-component` 0.10.0 e `gpui-base` 0.10.0. O `Cargo.toml` inclui os patches Git pinados utilizados pelo workspace do Phoenix; a primeira compilação exige acesso a GitHub para baixar esses snapshots. A interface usa janela nativa com layout de quatro áreas: trilho de servidores, canais/DM, chat/compositor e membros; painéis de voz, perfil e administração ficam dentro da janela.

Recursos já ligados à UI nativa nesta primeira etapa:

- Login com token de bot oficial e opção de guardar no Credential Manager.
- Lista de servidores, canais de texto/voz e DMs. Ao clicar em canal de voz, a UI abre o chat de texto desse canal e solicita a conexão de voz.
- Histórico e eventos de mensagens, envio de texto e upload.
- Seletor de emojis Unicode/personalizados, figurinhas do servidor e pesquisa GIPHY.
- Lista de membros e início de DM ao clicar em membro.
- Renomear servidor, criar canal de texto/voz e criar cargo, sempre verificando permissões.
- Perfil básico do bot: nome, avatar e banner.
- Configurações de microfone/saída, AEC, WebRTC NS High ou RNNoise (mutuamente exclusivos), AGC, compressor e diagnóstico.

Limites ainda existentes na UI GPUI: não tem ainda todo o renderer de Markdown/embeds/anexos de mídia do WebView; reações, threads/fóruns, busca avançada, paginação visual de histórico, preview animado real de GIF/figurinhas, ações completas de moderação e painel de participantes de voz com volume individual precisam ser portados. O backend antigo pode ter comandos, mas eles ainda precisam de controles visuais. Recursos de conta de usuário do Phoenix (amigos, perfil pessoal, login QR/e-mail/senha e DMs de grupo de usuário) não pertencem a um bot e não devem ser adicionados.

## 4. O que foi aproveitado do Project Phoenix

O Phoenix é uma referência de interface GPUI, composição de componentes, organização por módulos e engenharia de voz. Seu `phoenix-api` é voltado a cliente de conta de usuário; não reutilizar endpoints/fluxos de autenticação de usuário. O Botcord usa seu próprio cliente REST/Gateway de bot oficial e apenas padrões de arquitetura, UI e processamento que podem ser adaptados. Ver `THIRD-PARTY-NOTICES.md`.

## 5. Voz: pipeline desta revisão

O pipeline de captura é convertido para mono 48 kHz e quadros de 10 ms (480 samples). A entrada aceita 32/44,1/48/96 kHz quando o dispositivo suporta; a saída do dispositivo permanece em 48 kHz nesta revisão:

1. `process_render_f32` recebe a referência mono do sinal que `write_output()` efetivamente envia à saída CPAL.
2. Antes de cada bloco de captura, `set_stream_delay_ms()` recebe o atraso ajustável (0–250 ms). A API Sonora exige chamada no mesmo thread de `process_capture_f32`.
3. AEC3 cancela componentes correlacionados com a referência render.
4. Um único supressor fica ativo: WebRTC NS `High` (aprox. 18 dB em sinais apropriados) **ou** RNNoise (`nnnoiseless`) em quadros persistentes de 480 samples. Os modos são mutuamente exclusivos para evitar cascata excessiva.
5. AGC2 usa controlador digital adaptativo explicitamente habilitado, ganho máximo de 18 dB e limitador; controlador analógico de hardware permanece desabilitado.
6. Compressor suave opcional reduz picos antes de Opus.

Diagnóstico exposto: RMS de entrada e saída, diferença RMS, probabilidade VAD e tempo de processamento. A diferença RMS total não é SNR isolado. O teste sintético de ruído constante tenta garantir redução acima de 2 dB, mas não é executado nesta sessão.

Limites: AEC só consegue cancelar o sinal de referência que o Botcord reproduz; não recebe loopback de todo o Windows. O atraso 60 ms é inicial, não autocalibrado. Drivers e Bluetooth podem introduzir latência variável. Fone de ouvido continua recomendado. A captura aceita 32/44,1/48/96 kHz (quando disponíveis) e é reamostrada para 48 kHz; a saída CPAL ainda exige 48 kHz e 1–2 canais. Qualquer falha do dispositivo é mostrada como erro e também entra em `voz.log` sem tokens.

## 6. Comunicação e cache mantidos

- Gateway usa `RESUME` quando a sessão ainda pode ser retomada, com backoff/jitter e fallback a `IDENTIFY` quando necessário.
- `zlib-stream` usa inflater persistente por conexão e limites de tamanho.
- REST usa `reqwest::Client` compartilhado, pool HTTP e controle de rate limit por rota/global.
- Histórico em cache LRU até 20 canais × 100 mensagens. Respostas atrasadas são filtradas por `channelId`.

## 7. Compilação e testes

Ambiente alvo: Windows 10/11 x64, Visual Studio Build Tools com C++/MSVC, Windows SDK e Rust stable 1.91+. O usuário já tem Rust 1.100.1 e MSVC instalado.

Na primeira compilação após a migração GPUI, Cargo precisa resolver as dependências e regenerar `Cargo.lock`. Também precisa baixar os patches Git do snapshot fixado do Project Phoenix, portanto é necessária conexão com GitHub. Execute sem `--locked`:

```powershell
cargo build --release
cargo test
```

WebView legado somente para diagnóstico comparativo (a execução da feature seleciona a janela antiga):

```powershell
cargo run --features legacy-webview
```

O instalador `INSTALAR-E-COMPILAR.bat` chama o build release. O pacote não deve incluir `target/`.

**Estado desta entrega:** TOML e estrutura do pacote foram verificados, mas o ambiente desta sessão não tem `cargo`, `rustc` ou `rustfmt`. A nova dependência GPUI e o novo shell ainda precisam do primeiro build real no Windows. Não afirmar que compilei/testei a UI GPUI. Após compilar, rodar todos os testes. Se houver erros, enviar log completo para correção.

## 8. Segurança e licenças

- Nunca usar `Authorization` de usuário; aceitar só token Bot.
- Nunca registrar tokens em `voz.log`, config, mensagens de erro, saída de diagnóstico ou UI após conectar.
- `allowed_mentions.parse` vazio nos envios de texto/figurinhas.
- Ações de moderação devem verificar permissões e usar motivo de auditoria; excluir/banir/expulsar exige confirmação explícita.
- Não copiar o cliente pessoal `phoenix-api` para o Botcord. Não usar endpoints privados ou não documentados.
- Consulte `THIRD-PARTY-NOTICES.md` antes de distribuir binários.

## 9. Próximas tarefas recomendadas

1. Fazer `cargo build --release` e `cargo test` no Windows; resolver os erros antes de considerar esta build executável.
2. Aperfeiçoar layout GPUI com componentes reutilizáveis, temas, escala, atalhos, tooltips, acessibilidade e navegação de teclado.
3. Portar Markdown, links, embeds, imagens, vídeos, áudio e prévias de sticker para GPUI.
4. Portar reações, threads, fóruns, busca e paginação do histórico.
5. Trazer as telas completas de moderação já disponíveis no backend (membros/cargos/banimentos/timeout) com permissões por canal.
6. Construir painel de voz nativo (participantes, dispositivo, volume individual quando aplicável, mute/deafen e indicadores de rede).
7. Validar a voz com ruído de fundo gravado, voz sintética, microfone real, alto-falante real e call real. Ajustar atraso AEC a partir das medidas, não por tentativa cega.
8. Se necessário, adicionar captura de loopback WASAPI para referência de som do Windows, com consentimento do usuário; sem isso, AEC não pode cancelar áudio de outros aplicativos.

Não aumentar a versão principal: manter v15.1 até o usuário pedir uma mudança de versão.

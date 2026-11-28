# Botcord — cliente desktop nativo para bots do Discord (v15.1)

O **Botcord** é um cliente desktop escrito em Rust para administrar e operar exclusivamente **bots oficiais do Discord**. A interface principal foi migrada de WebView2 para **GPUI nativo**; o GPUI usa renderização acelerada por GPU. O núcleo de API, Gateway, credenciais, workers e voz continua em Rust e é compartilhado com a interface.

> Esta entrega continua sendo **v15.1**. É a primeira etapa da migração para GPUI, não uma declaração de paridade completa com o Project Phoenix nem uma v16.

## O que muda nesta revisão da v15.1

- GPUI (`gpui-pre` 0.3.12) é o renderer principal no Windows.
- `gpui-component` 0.10.0 fornece campos de entrada e área de composição.
- O WebView antigo fica opcional pela feature `legacy-webview`; não é carregado no modo padrão.
- Imagens e avatares usam um cliente HTTP GPUI separado, sem Authorization e com allowlist HTTPS de CDNs do Discord/GIPHY e limite de 24 MiB por arquivo.
- A interface nativa inclui login de bot, trilho de servidores, DMs, canais, histórico e envio de mensagens, membros, seletor de emoji/figurinhas/GIPHY, upload de arquivo, perfil do bot e ações básicas de administração condicionadas às permissões.
- Configurações de voz e diagnóstico de nível RMS, VAD e tempo de processamento ficam acessíveis no painel nativo.
- O núcleo continua usando a mesma API oficial de bot e o mesmo worker; a migração da interface não introduz autenticação de usuário.

## Arquitetura

```text
GPUI nativo (src/ui_gpui.rs)
          │ HTTP de mídia restrito (src/cdn_http.rs)
          │ UiCommand / UiEvent
          ▼
Worker assíncrono (src/worker.rs)
          │
   ┌──────┴────────┐
   ▼               ▼
REST + Gateway   Voice Engine
Discord bot      Voice Gateway / UDP / DAVE / Opus
   │               │
   └──────┬────────┘
          ▼
  Modelos, cache e configurações
```

`src/rendering.rs` registra o renderer ativo e conserva o antigo WebView como fallback opcional. A feature `future-gpu-renderer` fica reservada para pipelines/shaders WGPU próprios; ela não é necessária para a aceleração de GPU que o GPUI já utiliza.

## Comparação com Project Phoenix

O [Project Phoenix](https://github.com/RoxasYTB/project-phoenix) foi usado como referência de UX, organização modular e engenharia. O Botcord adota GPUI e componentes compatíveis, mas não reutiliza o `phoenix-api` de conta de usuário nem seus fluxos de login. O produto mantém autenticação de bot oficial.

Alguns recursos de clientes de usuário não existem para bots na API do Discord e, portanto, não serão simulados: login por e-mail/senha/QR, lista de amizades de uma conta pessoal, configurações de usuário, status pessoal, chamadas privadas de usuário e ações que dependam de token de usuário.

## Voz: pipeline e limites

O caminho de captura passa por:

1. referência render mono de 48 kHz e AEC3 quando habilitado;
2. **um** modo de redução de ruído por vez: WebRTC NS `High` ou RNNoise (`nnnoiseless`) em blocos persistentes de 10 ms;
3. AGC2 digital adaptativo com teto de ganho conservador (18 dB) e limitador;
4. compressor suave opcional antes da codificação Opus.

As opções WebRTC NS e RNNoise são mutuamente exclusivas na interface. Isso evita encadear dois supressores que podem remover consoantes e transientes da voz.

A referência AEC vem do áudio que o próprio Botcord escreve no dispositivo de saída. O AEC **não** recebe loopback de todo o Windows e não consegue cancelar diretamente o áudio de jogos, navegador ou outros aplicativos. O atraso entre reprodução e captura deve ser calibrado para os dispositivos reais. A captura aceita 32, 44,1, 48 e 96 kHz (quando oferecidos pelo microfone) e é reamostrada para 48 kHz; a saída continua exigindo suporte a 48 kHz nesta revisão.

O painel apresenta RMS de entrada/saída, VAD e tempo de processamento. O seletor de ruído oferece os modos WebRTC NS High e RNNoise separadamente. RMS não é uma medição isolada de SNR; os testes sintéticos verificam redução em ruído estável, mas não substituem teste com voz real, teclado, ventilador, alto-falantes e microfone do computador.

## O que ainda não tem paridade com Phoenix

Esta é uma primeira migração de janela, não a conclusão de todo o produto. Ainda precisam ser implementados/validados na UI nativa: Markdown e embeds completos, reações, threads/fóruns, busca e paginação integrada ao histórico, prévias de mídia completas, telas completas de moderação (cargos/membros/banimentos), perfis visuais com avatar/banner carregados, gerenciamento de voz com participantes/volume individual, notificações e acessibilidade/atalhos mais abrangentes. Recursos exclusivos de contas de usuário ficam intencionalmente fora do Botcord.

A conexão de voz e o cancelamento de eco ainda precisam de teste em hardware real. Não considerar o processamento acústico validado apenas porque as dependências compilam.

## Segurança

- Somente token de bot oficial com autenticação `Bot`; nunca token de usuário ou self-bot.
- O token nunca é gravado em `config.json`, logs ou `voz.log`.
- No Windows, a opção de lembrar usa o Gerenciador de Credenciais do Windows (`keyring`).
- A chave GIPHY é uma credencial separada guardada no Gerenciador de Credenciais.
- Envios de texto usam `allowed_mentions` restrito para evitar menções globais não intencionais.
- O bot só pode usar as operações e permissões concedidas pelo Discord no servidor/canal.

## Dependências e compilação

- Windows 10/11 x64 como alvo principal.
- Visual Studio Build Tools com workload C++/MSVC e Windows SDK.
- Rust stable 1.91 ou superior; o usuário testou anteriormente Rust 1.100.1.
- GPUI: `gpui-pre`/`gpui-pre-platform` 0.3.12; `gpui-component`/`gpui-base` 0.10.0.
- Sonora 0.3.x e `nnnoiseless` 0.5.2 para processamento de voz.

Extraia o pacote completo e execute `INSTALAR-E-COMPILAR.bat`. Esta revisão adiciona GPUI e patches Git fixados ao snapshot do Phoenix, então o Cargo precisará resolver/atualizar o `Cargo.lock` e baixar os repositórios Git na primeira compilação. Não use `--locked` até que o lockfile tenha sido regenerado.

Para desenvolvimento, dentro da pasta que contém `Cargo.toml`:

```powershell
cargo build --release
cargo test
```

Opcionalmente, para abrir a janela WebView antiga (modo de comparação; GPUI continua sendo o padrão):

```powershell
cargo run --features legacy-webview
```

## Estado desta entrega

- A versão entregue usa GPUI nativo por padrão; o antigo WebView2 é opcional pela feature `legacy-webview`.
- As dependências GPUI e os patches Git são fixados no snapshot do Project Phoenix; será necessário acesso à internet/GitHub na primeira compilação para obtê-los.
- O pipeline de voz separa AEC3, WebRTC NS ou RNNoise (modos alternativos), AGC2 e compressor, sincroniza a referência de saída com a captura e registra atraso, quedas da fila e ERLE quando disponível.
- A captura aceita taxas nativas de 32, 44,1, 48 e 96 kHz e converte para 48 kHz; a saída exige 48 kHz nesta revisão.
- **Não foi possível compilar nesta sessão**, pois o ambiente de edição não contém `cargo`/`rustc`. A migração GPUI ainda precisa de `cargo build --release` e `cargo test` no Windows.
- Não foi realizado teste real de voz com hardware. Resultados de AEC/NS devem ser medidos no PC do usuário.

O Botcord é independente, não oficial e não afiliado ao Discord ou ao Project Phoenix.

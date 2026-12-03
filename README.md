# 🤖 Botcord — o Discord do seu robô

**Botcord** é um programa para Windows que deixa você **usar o Discord com um robô (bot)**:
ver os servidores, conversar nos canais, ver quem está online e entrar na chamada de voz, tudo em uma tela que parece o Discord. 🎉

> ⚠️ **Só use o token de um bot criado no Portal de Desenvolvedores do Discord.** Nunca use o token da sua conta pessoal.

---

## 👀 Veja a evolução do design

Cada tela abaixo é um momento da história do projeto. ➡️ **Da esquerda para a direita, o tempo passa.**

<table>
  <tr>
    <td align="center" width="25%">
      <img src="docs/imagens/01-webview-entrada.png" width="100%" alt="Tela de entrada WebView"/><br/>
      <b>0️⃣ Tela de entrada</b><br/>WebView — o começo 🌱
    </td>
    <td align="center" width="25%">
      <img src="docs/imagens/02-slint-inicial.png" width="100%" alt="Primeiro protótipo, em Slint"/><br/>
      <b>1️⃣ Primeiro protótipo</b><br/>Slint — interface nativa 🌱
    </td>
    <td align="center" width="25%">
      <img src="docs/imagens/03-webview-design-aprovado.png" width="100%" alt="Design aprovado, em WebView"/><br/>
      <b>2️⃣ Design aprovado ✅</b><br/>WebView — cara de Discord 💜
    </td>
    <td align="center" width="25%">
      <img src="docs/imagens/04-gpui-redesenho.png" width="100%" alt="Tentativa de redesenho, em GPUI"/><br/>
      <b>3️⃣ Tentativa GPUI</b><br/>Descontinuada 🧪
    </td>
  </tr>
  <tr>
    <td align="center" colspan="4">
      <img src="docs/imagens/05-gpui-perfil.png" width="50%" alt="Perfil do bot, em GPUI"/><br/>
      <b>4️⃣ Perfil do bot (GPUI)</b><br/>Foto e banner com ajuste visual 🖼️
    </td>
  </tr>
</table>

💡 **Versão atual: a 2️⃣ (WebView) — v0.3.8.** É a que recebe atualizações constantes. As outras ficaram guardadas para quem quiser estudar.

---

## 🎯 A versão atual em detalhes (WebView — v0.3.8)

Esta é a versão que você vai usar. Ela roda **HTML, CSS e JavaScript dentro de um WebView (WebView2 no Windows)**, com o back-end em **Rust nativo**. Sem Electron, leve e rápido.

### O que funciona hoje ✅

| Ícone | O que é |
|---|---|
| 🏠 | Lista de **servidores** (a barra da esquerda) |
| #️⃣ | **Canais** de texto e 🔊 canais de voz |
| 💬 | **Conversar** e ver as últimas 50 mensagens |
| 👥 | Ver os **membros**, quem está online e quem não está |
| 🎙️ | Entrar na **chamada de voz** (chat da call + conexão de voz) |
| 📨 | **Mensagens privadas** (DMs) |
| 🖼️ | Trocar a **foto** e o **banner** do robô — **com prévia e ajuste de zoom/posição** |
| ⚙️ | **Configurações** do servidor (canais, cargos, membros, banimentos) |
| 🎨 | **Mídia completa**: figurinhas (PNG/APNG), GIFs, áudio com forma de onda, vídeos MP4, embeds, componentes |
| 🔒 | Token salvo no **Gerenciador de Credenciais do Windows** (não em arquivo) |

### Novidades da v0.3.8 (última atualização)

- **Ajuste de foto e banner**: ao escolher "Trocar foto" ou "Trocar banner", abre uma tela para **posicionar a imagem e dar zoom (100% a 400%)** antes de enviar. Foto vira círculo 512×512; banner fica 960×340.
- **Conexão robusta**: corrige o erro HTTP 400 no handshake do Gateway (URL normalizada com parser), mostra erros detalhados do WebSocket, e tenta reconexão automática.
- **Status real do bot**: a interface só mostra `BOT ONLINE` depois de receber `READY` ou `RESUMED` do Gateway.
- **Fallback de intenção**: se o Discord rejeitar `Message Content Intent` (código 4014), o Botcord entra em **modo limitado** — o bot fica online e lista servidores; o texto das mensagens fica limitado até você habilitar a intenção no Developer Portal.
- **Token seguro**: opção "Lembrar token com segurança" grava no **Credential Manager do Windows**; "Esquecer token salvo" remove de lá.

---

## 🧭 Qual pasta usar?

| | Pasta | Situação |
|---|---|---|
| ✅ **Use esta** | [`versao-atual-webview/`](versao-atual-webview/) | Recebe atualizações constantes (v0.3.8+) |
| 🗃️ Só para estudar | [`versao-descontinuada-gpui/`](versao-descontinuada-gpui/) | Não recebe mais atualizações |
| 📚 Histórico | [`historico/`](historico/) | Os primeiros protótipos (etapas 01 a 05) |

---

## 🛠️ Como instalar (passo a passo)

> 🧑‍🤝‍🧑 **Na primeira vez, peça ajuda a alguém de confiança.** Depois, fica fácil!

### 1. Crie o seu robô 🤖
- Entre no [Portal de Desenvolvedores do Discord](https://discord.com/developers/applications).
- Clique em **New Application** e depois em **Bot**.
- Clique em **Reset Token** e **copie o código** que aparecer. Guarde-o em um lugar seguro. 🔑

### 2. Baixe o programa 📥
- Clique no botão verde **Code** deste repositório e depois em **Download ZIP**.
- Abra o arquivo ZIP e **extraia tudo** para uma pasta, por exemplo a Área de Trabalho.

### 3. Prepare o computador ⚙️
- Entre na pasta `versao-atual-webview`.
- Dê **dois cliques** em `INSTALAR-E-COMPILAR.bat`. 🖱️
- Se o Windows perguntar **\"Deseja permitir alterações?\"**, clique em **Sim**.
- Espere terminar. Pode demorar bastante na primeira vez. ☕

> O BAT instala: Microsoft C++ Build Tools (workload C++), Windows SDK, Rust stable + Cargo (MSVC x64), compila em Release e copia `Botcord.exe` para a pasta principal.

### 4. Entre no seu robô 🚪
- Abra o programa (`Botcord.exe`).
- Cole o código do robô no campo **\"Token do bot\"**.
- Marque **\"Lembrar token com segurança neste computador\"** para reconexão automática.
- Clique em **Entrar**. 🎉

---

## 🎮 O que dá para fazer (resumo visual)

| Área | O que você vê |
|---|---|
| **Barra da esquerda** | Seus servidores (ícones) + botão "Mensagens diretas" |
| **Barra lateral** | Canais de texto (#) e voz (🔊), organizados por categoria |
| **Centro** | Conversa do canal selecionado — mensagens, mídia, embeds |
| **Direita** | Lista de membros (abre/fecha), com cargos e status online |
| **Cabeçalho do chat** | Nome do canal, busca local, botões de voz (mutar, ensurdecer, sair) |
| **Compositor** | Caixa de texto + botões: emoji 😀, figurinha 🎨, GIF 🎞️, anexo 📎, enviar ➤ |
| **Perfil do bot** | Abas **Avatar** e **Banner** com prévia, zoom e posicionamento antes de salvar |

---

## 🔒 Segurança (para ficar tranquilo)

- 🔐 O token do robô fica guardado no **Gerenciador de Credenciais do Windows**, e não em arquivos comuns.
- 🙈 O token **nunca** aparece em registros (logs) nem na tela depois de entrar.
- 🚫 Nenhum token de robô está neste repositório.
- 🤖 Use exclusivamente token de **bot** (prefixo `Bot `). Automatizar conta pessoal (self-bot) viola as regras do Discord.
- 🌐 O aplicativo fala **direto com a API oficial do Discord**; não há servidor intermediário.
- 📝 Envio de mensagem usa `allowed_mentions: { "parse": [] }` por padrão (evita menções involuntárias).

---

## 🗂️ Estrutura do repositório (para desenvolvedores)

```
Botcord-main/
├── versao-atual-webview/        ✅ versão em desenvolvimento (WebView, v0.3.8+)
│   ├── src/                     # Rust: main, ui, discord, gateway, voice, token, models, config, audio, admin, worker, events
│   ├── ui/web/                  # HTML, CSS, JS (interface no WebView)
│   ├── Cargo.toml / Cargo.lock
│   ├── INSTALAR-E-COMPILAR.bat  # Instalador automático Windows
│   ├── ALTERACOES-DESTA-VERSAO.md
│   └── README.md
├── versao-descontinuada-gpui/   🗃️ etapas 06 a 12 (GPUI nativo, não atualizada)
├── historico/                   📚 etapas 01 a 05 (protótipos egui, Slint, WebView inicial)
├── docs/imagens/                🖼️ imagens da evolução (este README)
├── relatorios/                  📝 relatórios técnicos e handoffs
├── tooling/                     🧰 scripts de captura de tela
├── capturas/                    📸 telas de referência
└── LICENSE / README.md
```

**Não são versionados:** `target/`, logs de compilação, executáveis, `.zip`, cache do WebView2.

---

## 📦 Requisitos

- Windows 10 ou Windows 11 de 64 bits (x64)
- Conexão com a internet (para instalar dependências, compilar e usar)
- Espaço em disco: Build Tools + SDK podem ocupar vários GB
- Uma aplicação e um bot no [Discord Developer Portal](https://discord.com/developers/applications)

---

## 🔮 Próximos passos (roadmap)

1. **Validar build no Windows** com token real e testar voz nos dois sentidos (DAVE/Opus).
2. **Portar para WebView**: reações, respostas, threads, fóruns, stickers, busca, paginação de histórico, notificações nativas.
3. **Melhorias de UX**: atalhos de teclado, tooltips, acessibilidade, tema sincronizado com Discord.
4. **Administração completa** já funciona no WebView (v13) — manter e expandir.

---

## 📄 Licença

MIT para o código deste protótipo. Discord é uma marca de terceiros; este projeto não é oficial nem afiliado ao Discord.
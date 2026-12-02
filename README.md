# 🤖 Botcord — o Discord do seu robô

**Botcord** é um programa para Windows que deixa você **usar o Discord com um robô (bot)**:
ver os servidores, conversar nos canais, ver quem está online e entrar na chamada de voz, tudo em uma tela que parece o Discord. 🎉

> ⚠️ **Só use o token de um bot criado no Portal de Desenvolvedores do Discord.** Nunca use o token da sua conta pessoal.

---

## ⭐ A versão de agora — 0.3.15 (WebView)

**É nesta que a gente mexe todo dia.** Se você vai usar, testar ou acompanhar o projeto, comece por aqui:

### 👉 [`versao-atual-webview/`](versao-atual-webview/)

| | |
|---|---|
| **Versão** | 0.3.15 |
| **Como a tela é feita** | HTML + CSS + JavaScript dentro de um WebView (WebView2 no Windows) |
| **Motor** | Rust — sem Electron |
| **Situação** | ✅ É a versão que recebe atualizações |

### 🆕 Novidade mais recente: moldura, placa e menu do usuário no estilo do Discord

A interface ficou mais parecida com o Discord (e com o projeto Phoenix, usado como referência):

- **moldura do avatar:** agora aparece também nos outros usuários, com 1,2x o tamanho do avatar; molduras animadas se movem quando o ponteiro passa por cima;
- **placa de identificação (nameplate):** gradiente na cor da paleta e imagem alinhada à direita, com fade perto do texto, na lista de membros e no perfil;
- **menu do usuário** com clique direito: ver perfil, mencionar, mensagem privada, copiar ID e cargos com marca de seleção;
- **painel do usuário** no rodapé da lista de canais, com microfone, fone e engrenagem no estilo do Discord;
- **lista de servidores** com cantos arredondados, pastas com nome e cor e ordem estável ao entrar e sair;
- **emojis personalizados** continuam aparecendo como imagem nas mensagens, embeds e botões.

### 🖼️ Ajustar foto, banner e ícone do servidor

Quando você escolhe **Trocar foto**, **Trocar banner** ou **Trocar ícone** (nas configurações do servidor), abre uma tela para ajeitar a imagem **antes** de enviar:

- arraste a imagem para posicionar onde quiser;
- use o zoom de **100% a 400%** (botões **−** e **+** ou a barra);
- a foto e o ícone do servidor aparecem em círculo, igual no Discord; o banner aparece já na proporção final;
- **Salvar** envia o recorte (foto em **512×512**, banner em **960×340**, ícone do servidor em **512×512**);
- **Cancelar** descarta tudo e a tecla **Esc** fecha a tela.

Limites: imagem de até **10 MB**, nos formatos PNG, JPG, GIF e WEBP.

### 🧩 O que já funciona nesta versão

- conectar com o token do bot e ver a lista de servidores;
- status do bot: **online, ausente, não perturbe e invisível**;
- canais de texto, anúncios e canais de voz;
- ler as últimas **50 mensagens** e enviar mensagens de texto;
- enviar arquivos e vídeos como anexos;
- trocar **foto**, **banner** e **nome** do bot, e o **ícone do servidor**;
- mensagens privadas e lista de membros (quem está online ou não);
- entrar na chamada de voz;
- lembrar o token com segurança no computador.

📄 Quer os detalhes? Leia o [`ALTERACOES-DESTA-VERSAO.md`](versao-atual-webview/ALTERACOES-DESTA-VERSAO.md) e o [`README.md`](versao-atual-webview/README.md) da versão atual.

<details>
<summary>🕓 Ver atualizações recentes</summary>

- **0.3.15** — moldura e placa dos outros usuários corrigidas, visual do Phoenix e menu do usuário.
- **0.3.14** — placa de identificação na lista de membros e moldura de avatar no perfil.
- **0.3.13** — alinhamento da lateral de servidores e limpeza das marcas de arraste.
- **0.3.12** — ordem dos servidores na lateral e pastas com nome e cor.
- **0.3.11** — lista de servidores com cantos arredondados, como no Discord.
- **0.3.10** — emojis personalizados aparecem como imagem nas mensagens, embeds e botões.
- **0.3.9** — o ajuste de imagem (zoom e posição) agora também vale para o ícone do servidor.
- **0.3.8** — ajuste de foto e banner do bot com zoom e posição.
- **0.3.7** — status do bot (online, ausente, não perturbe, invisível).

</details>

---

## 👀 De onde a gente veio

Cada tela abaixo é um momento da história. **Da esquerda para a direita, o tempo passa.**
A **2️⃣ WebView** é a que usamos hoje — as outras ficaram guardadas para estudo.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/imagens/02-slint-inicial.png" width="100%" alt="Primeiro protótipo, em Slint"/><br/>
      <b>1️⃣ Primeiro protótipo</b><br/>Slint — o começo 🌱
    </td>
    <td align="center" width="50%">
      <img src="docs/imagens/03-webview-design-aprovado.png" width="100%" alt="Design aprovado, em WebView"/><br/>
      <b>2️⃣ ⭐ VERSÃO ATUAL (0.3.15)</b><br/>WebView — cara de Discord 💜
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/imagens/04-gpui-redesenho.png" width="100%" alt="Tentativa de redesenho, em GPUI"/><br/>
      <b>3️⃣ Tentativa em GPUI</b><br/>Descontinuada 🧪
    </td>
    <td align="center" width="50%">
      <img src="docs/imagens/05-gpui-perfil.png" width="100%" alt="Perfil do bot, em GPUI"/><br/>
      <b>4️⃣ Perfil do bot</b><br/>Foto e banner 🖼️ — descontinuada
    </td>
  </tr>
</table>

---

## 🧭 Qual versão usar?

| | Pasta | Situação |
|---|---|---|
| ⭐ **Use esta** | [`versao-atual-webview/`](versao-atual-webview/) | Recebe atualizações |
| 🗃️ Só para estudar | [`versao-descontinuada-gpui/`](versao-descontinuada-gpui/) | Não recebe mais atualizações |
| 📚 Histórico | [`historico/`](historico/) | Os primeiros protótipos |

---

## 🛠️ Como instalar (passo a passo)

> 🧑‍🤝‍🧑 **Na primeira vez, peça ajuda a alguém de confiança.** Depois, fica fácil!

**1. Crie o seu robô** 🤖
- Entre no [Portal de Desenvolvedores do Discord](https://discord.com/developers/applications).
- Clique em **New Application** e depois em **Bot**.
- Clique em **Reset Token** e **copie o código** que aparecer. Guarde-o em um lugar seguro. 🔑

**2. Baixe o programa** 📥
- Clique no botão verde **Code** deste repositório e depois em **Download ZIP**.
- Abra o arquivo ZIP e **extraia tudo** para uma pasta, por exemplo a Área de Trabalho.

**3. Prepare o computador** ⚙️
- Entre na pasta `versao-atual-webview`.
- Dê **dois cliques** em `INSTALAR-E-COMPILAR.bat`. 🖱️
- Se o Windows perguntar **"Deseja permitir alterações?"**, clique em **Sim**.
- Espere terminar. Pode demorar bastante na primeira vez. ☕

**4. Entre no seu robô** 🚪
- Abra o programa.
- Cole o código do robô no campo **"Token do bot"**.
- Clique em **Entrar**. 🎉

---

## 🎮 O que dá para fazer

| Ícone | O que é |
|---|---|
| 🏠 | Lista de **servidores** (a barra da esquerda) |
| #️⃣ | **Canais** de texto e 🔊 canais de voz |
| 💬 | **Conversar** e ver as mensagens |
| 👥 | Ver os **membros**, quem está online e quem não está |
| 🎙️ | Entrar na **chamada de voz** |
| 📨 | **Mensagens privadas** |
| 🖼️ | Trocar a **foto** e o **banner** do robô |
| ⚙️ | **Configurações** |

---

## 🔒 Segurança (para ficar tranquilo)

- 🔐 O código do robô fica guardado no **Gerenciador de Credenciais do Windows**, e não em arquivos comuns.
- 🙈 O código **nunca** aparece em registros (logs) nem na tela depois de entrar.
- 🚫 Nenhum código de robô está neste repositório.

---

## 🗂️ Para quem é desenvolvedor

```
versao-atual-webview/        ⭐ versão em desenvolvimento (WebView 0.3.15)
versao-descontinuada-gpui/   🗃️ etapas 06 a 12, interface GPUI
historico/                   📚 etapas 01 a 05 (protótipos)
docs/imagens/                🖼️ imagens desta página
relatorios/                  📝 relatórios e handoffs
tooling/                     🧰 scripts de captura de tela
capturas/                    📸 telas de referência
```

Não são versionados: `target/`, logs de compilação, executáveis e arquivos `.zip`.

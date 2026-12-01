# 🤖 Botcord — o Discord do seu robô

**Botcord** é um programa para Windows que deixa você **usar o Discord com um robô (bot)**:
ver os servidores, conversar nos canais, ver quem está online e entrar na chamada de voz, tudo em uma tela que parece o Discord. 🎉

> ⚠️ **Só use o token de um bot criado no Portal de Desenvolvedores do Discord.** Nunca use o token da sua conta pessoal.

---

## 👀 Veja a evolução do design

Cada tela abaixo é um momento da história do projeto. ➡️ **Da esquerda para a direita, o tempo passa.**

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/imagens/02-slint-inicial.png" width="100%" alt="Primeiro protótipo, em Slint"/><br/>
      <b>1️⃣ Primeiro protótipo</b><br/>Slint — o começo 🌱
    </td>
    <td align="center" width="50%">
      <img src="docs/imagens/03-webview-design-aprovado.png" width="100%" alt="Design aprovado, em WebView"/><br/>
      <b>2️⃣ Design aprovado</b><br/>WebView — cara de Discord 💜
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/imagens/04-gpui-redesenho.png" width="100%" alt="Tentativa de redesenho, em GPUI"/><br/>
      <b>3️⃣ Tentativa em GPUI</b><br/>Descontinuada 🧪
    </td>
    <td align="center" width="50%">
      <img src="docs/imagens/05-gpui-perfil.png" width="100%" alt="Perfil do bot, em GPUI"/><br/>
      <b>4️⃣ Perfil do bot</b><br/>Foto e banner 🖼️
    </td>
  </tr>
</table>

💡 **Versão atual:** a **2️⃣ (WebView)**. As outras ficaram guardadas para quem quiser estudar.

---

## 🧭 Qual versão usar?

| | Pasta | Situação |
|---|---|---|
| ✅ **Use esta** | [`versao-atual-webview/`](versao-atual-webview/) | Recebe atualizações |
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
versao-atual-webview/        ✅ versão em desenvolvimento (WebView)
versao-descontinuada-gpui/   🗃️ etapas 06 a 12, interface GPUI
historico/                   📚 etapas 01 a 05 (protótipos)
docs/imagens/                🖼️ imagens desta página
relatorios/                  📝 relatórios e handoffs
tooling/                     🧰 scripts de captura de tela
capturas/                    📸 telas de referência
```

Não são versionados: `target/`, logs de compilação, executáveis e arquivos `.zip`.

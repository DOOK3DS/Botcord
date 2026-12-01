# Botcord

Cliente de Discord para **bots próprios**: você entra com o token de um bot criado no Developer Portal e usa o
bot como se fosse uma conta, com servidores, canais, mensagens, mensagens privadas, membros e chamadas de voz.

> Use somente tokens de bots oficiais criados no Developer Portal do Discord. O app não aceita nem foi feito para
> contas de usuário.

## Versões

| Versão | Pasta | Estado |
|---|---|---|
| **Atual — WebView** | [`versao-atual-webview/`](versao-atual-webview/) | Recebe atualizações |
| Descontinuada — GPUI | [`versao-descontinuada-gpui/`](versao-descontinuada-gpui/) | Só para estudo e correções de design |
| Etapas antigas | [`historico/`](historico/) | Protótipos iniciais (Slint e WebView) |

A versão atual usa uma janela nativa do Windows (WebView2) com a interface em HTML, CSS e JavaScript, e um
núcleo em Rust para conexão com o Discord, áudio e voz.

## Evolução do design

Cada imagem mostra um momento da trajetória do projeto.

### Entrada no app — WebView (atual)
![Tela de entrada do Botcord na versão WebView](docs/imagens/01-webview-entrada.png)

### Protótipo inicial — Slint
![Protótipo inicial em Slint](docs/imagens/02-slint-inicial.png)

### Design aprovado — WebView
![Design aprovado no WebView](docs/imagens/03-webview-design-aprovado.png)

### Tentativa com GPUI — redesenho
![Redesenho em GPUI](docs/imagens/04-gpui-redesenho.png)

### Perfil do bot — GPUI
![Perfil do bot em GPUI, com troca de foto e banner](docs/imagens/05-gpui-perfil.png)

## O que o app faz

- Entrada com token de bot. O token fica no Gerenciador de Credenciais do Windows, nunca em arquivos de configuração.
- Lista de servidores, categorias e canais de texto e de voz.
- Mensagens com anexos, respostas, embeds e figurinhas.
- Mensagens privadas.
- Lista de membros agrupada por cargo, com status.
- Chamadas de voz pelo próprio bot, com opções de microfone, saída de áudio e supressão de ruído.
- Perfil do bot: troca de foto, banner e nome.
- Painel de administração para servidores em que o bot tem permissão.

## Estrutura do repositório

```
versao-atual-webview/        versão em desenvolvimento (WebView)
versao-descontinuada-gpui/   etapas 06 a 12, com interface GPUI
historico/                   etapas 01 a 05 (protótipos iniciais)
docs/imagens/                imagens desta página
relatorios/                  handoffs e relatórios de situação
tooling/                     scripts de captura de tela e sondas de teste
capturas/                    telas de referência
```

## Como compilar (Windows)

1. Instale o Rust (rustup) e o Visual Studio Build Tools com a carga de trabalho C++.
2. Entre em `versao-atual-webview/` e rode `INSTALAR-E-COMPILAR.bat`, ou use `cargo build --release`.
3. Abra o executável gerado e cole o token do seu bot.

## Segurança

- O token nunca vai para logs nem para o arquivo `voz.log`.
- Nenhum token de bot está presente neste repositório.
- Arquivos de build (`target/`), logs de compilação, executáveis e arquivos `.zip` não são versionados.

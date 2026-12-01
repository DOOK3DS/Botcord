# Alterações desta versão — 0.3.10

## Emojis personalizados como imagem
- Emojis de servidor enviados por bots e webhooks — `<:nome:id>` e `<a:nome:id>` — agora aparecem como **imagem** na conversa, inclusive os animados (GIF).
- Antes eles eram convertidos em texto `:nome:` pelo renderizador; agora viram `<img>` apontando para `https://cdn.discordapp.com/emojis/{id}.{png|gif}`.
- Vale para o texto das mensagens, títulos/descrições/campos de embed, botões e menus de bot.
- Emojis dentro de código (`inline` e blocos ``` ```) continuam como texto, sem virar imagem.
- Emojis Unicode (😀 🎉 ❤️) passaram a usar a fonte de emoji do sistema (Segoe UI Emoji / Noto Color Emoji).

## Como funciona
- `ui/web/app.js`: `renderContent` deixa de trocar a tag por `:nome:`; ela guarda o `<img class="emoji">` em um placeholder (como já era feito com código e links) para o markdown e a linkificação não estragarem o HTML, e restaura no fim.
- `ui/web/app.css`: nova regra `.content .emoji` (1.375em, alinhada à linha) e fontes de emoji adicionadas ao `--font`.

## Verificação
- `node --check app.js` passou.
- Teste manual do `renderContent` com emoji normal, animado, dentro de código, com menção e com link: todos renderizam como esperado.
- `cargo check` e `cargo test` ainda não rodaram nesta máquina (sem toolchain Rust disponível).
- Ainda não testado com o Discord real.

---

# Alterações da versão 0.3.9

## Ajuste de imagem no ícone do servidor
- O botão **Trocar ícone** (Configurações do servidor → Visão geral) agora abre a mesma tela de ajuste usada na foto e no banner do bot.
- Arraste a imagem para posicionar e use o zoom de **100% a 400%**, com os botões **−** e **+** ou a barra.
- A prévia aparece em círculo, como no Discord, e o recorte final é salvo em **512×512**.
- **Salvar** envia o recorte ao Discord. **Cancelar** descarta a escolha e a tecla **Esc** fecha a tela.
- Limites: imagem original de até 10 MB; formatos PNG, JPG, GIF e WEBP.

## Como funciona
- Rust (`ui.rs`): o pedido `pickGuildIcon` passou a abrir o editor (`open_image_for_edit("guild_icon", …)`), guardando o `guildId`. O recorte chega por `saveGuildIcon`, é gravado em PNG temporário e segue pelo mesmo caminho de antes (`UiCommand::GuildIcon`).
- Interface (`app.js`): o editor ganhou o tipo `guild_icon` (moldura quadrada de 240 px e saída 512×512) e reutiliza as mesmas contas de arrasto, zoom e recorte da foto e do banner.
- O envio ao Discord não mudou: `discord.rs::update_guild_icon` continua convertendo o arquivo em PNG e chamando `PATCH /guilds/{id}`.
- Após salvar, o ícone novo aparece na tela na hora (o worker emite `GuildUpsert` com o servidor atualizado), sem precisar reconectar.

## Verificação
- Teste de desserialização da interface cobre `saveProfileImage` e `saveGuildIcon`.
- `cargo check` e `cargo test` ainda não rodaram nesta máquina (sem toolchain Rust disponível).
- Ainda não testado com o Discord real nem o envio do recorte do ícone.

---

# Alterações da versão 0.3.8

## Ajuste de foto e banner do bot
- Ao escolher **Trocar foto** ou **Trocar banner**, abre uma tela para ajustar a imagem antes de enviar.
- Arraste a imagem para posicionar e use o zoom (de 100% a 400%), com botões **−** e **+** ou a barra.
- A foto aparece em círculo, como no Discord. O banner aparece na proporção do banner final.
- **Salvar** envia o recorte: foto em 512×512 e banner em 960×340. **Cancelar** descarta a escolha.
- Tecla **Esc** fecha a tela de ajuste.

## Como funciona
- Rust (`ui.rs`): lê a imagem escolhida e envia para a tela; ao salvar, recebe o recorte em PNG, grava um arquivo temporário e envia ao Discord pelo mesmo caminho de antes.
- Interface (`app.js`): mostra a pré-visualização e calcula o recorte com as mesmas contas do editor GPUI (`image_edit.rs`).
- Limites: imagem original de até 10 MB; formatos PNG, JPG, GIF e WEBP.

## O que não mudou
- Troca de nome do bot, status (online, ausente, não perturbe, invisível), voz, servidores, mensagens e membros.

## Verificação
- `cargo check` passa.
- Tela de ajuste testada no navegador com uma imagem de exemplo: abre, aplica zoom, sem erros de JavaScript.
- Ainda não testado com o Discord real nem o envio do recorte ao servidor.

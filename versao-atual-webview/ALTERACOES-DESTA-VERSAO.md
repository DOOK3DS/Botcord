# Alterações desta versão — 0.3.8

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

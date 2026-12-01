# Alterações desta versão — 0.3.12

## Ordem dos servidores
- Arraste qualquer servidor para mudar a posição na lateral.
- A ordem fica salva no computador (`config.json`) e volta igual ao abrir o app.
- Servidores novos entram no fim da lista.

## Pastas de servidores
- Arraste um servidor **sobre o meio de outro** para criar uma pasta com os dois.
- Arraste um servidor **sobre o meio de uma pasta** para colocá-lo dentro dela.
- Clique na pasta para abrir ou fechar. Fechada, ela mostra até 4 ícones dos servidores.
- **Clique com o botão direito** na pasta para abrir o menu:
  - **Configurações de pasta**: mudar o nome (até 32 letras) e a cor. Também dá para excluir a pasta; os servidores voltam para a lista.
  - **Fechar todas as pastas**.
- Pastas podem ser arrastadas para mudar de posição.

## Detalhes técnicos
- Interface (`app.js`, `app.css`): a lista é montada a partir da ordem salva. Durante um arraste, a lista não é redesenhada, para o arraste não ser cancelado.
- Rust (`config.rs`, `ui.rs`): nova seção `guild_layout` no `config.json`. Os dados são validados antes de salvar (cor em formato `#rrggbb`, nome limitado a 32 letras). Arquivos antigos sem essa seção continuam funcionando.

## O que não mudou
- Ícones, foto e banner do bot, status, voz, mensagens, membros e configurações do servidor.

## Verificação
- `cargo check` passa.
- Testado no navegador: reordenação por arraste, criação de pasta, abertura da pasta, menu, janela de configurações (nome e cor) e exclusão sem erros de JavaScript.
- Ainda não testado com o Discord real nem com a lista de servidores de verdade do bot.

# Alterações desta versão — 0.3.14

## Painel do usuário, no estilo do Discord
- Avatar com bolinha de status (clique no avatar para mudar o status).
- Nome e situação embaixo, em duas linhas.
- Botões: microfone com seta ao lado (abre as opções de áudio), fone e engrenagem.
- O botão de status separado foi removido; o status agora fica no avatar.

## Molduras e placas de identificação dos outros usuários
- **Moldura do avatar:** aparece sobre a foto nas mensagens, na lista de membros e no perfil, quando o usuário tem uma.
- **Placa de identificação (nameplate):** aparece como faixa no perfil, com o nome da placa.
- As informações vêm dos dados que o Discord envia para cada usuário (`avatar_decoration_data` e `collectibles`). Os dados chegam pelo Gateway (mensagens e membros) e pelo perfil.

## Ainda não feito
- **Efeitos de perfil:** não estão nos dados que o app recebe hoje. Precisariam de outra consulta ao Discord; fica para uma próxima versão.

## Verificação
- `cargo check` passa.
- Painel do usuário testado no navegador, sem erros de JavaScript.
- Molduras e placas ainda não testadas com dados reais do Discord. Se algum usuário tiver uma e ela não aparecer, o próximo passo é conferir os dados que chegam.

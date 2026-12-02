# Alterações desta versão — 0.3.14

## Placa de identificação (nameplate)
- Na lista de membros, quem tem placa mostra a imagem da placa como fundo da linha, com o nome por cima.
- No perfil (popout), a placa aparece como faixa com o nome da placa.
- Os dados vêm do campo `collectibles.nameplate` do Discord (documentado oficialmente).

## Moldura do avatar
- A moldura do seu próprio avatar (painel do bot) agora também aparece, porque os dados do usuário conectado passam a ser registrados ao entrar.
- Molduras dos outros membros aparecem quando o Discord envia `avatar_decoration_data` junto com o membro.

## Efeitos de perfil: não disponível
- Os efeitos de perfil (como a animação de folhas em volta do cartão) não estão na documentação pública do Discord para bots. Por isso o app não consegue buscar esses dados de forma confiável. Não foi implementado.

## Verificação
- `cargo check` passa.
- Interface testada no navegador: sem erros de JavaScript ao registrar moldura e placa.
- Placa e moldura de outros usuários ainda não conferidas com dados reais do Discord.

## Correção: molduras e placas dos membros (ainda 0.3.14)
- Quando a lista de membros carrega, o app consulta, um por vez e com pausa de 350 ms, os dados de cada membro (até 200 por lista). Assim a placa e a moldura aparecem mesmo quando o Discord não manda esses dados no Gateway.
- Membros que já foram consultados nesta sessão não são consultados de novo.
- Em servidores grandes, as placas podem levar alguns minutos para aparecer por completo.

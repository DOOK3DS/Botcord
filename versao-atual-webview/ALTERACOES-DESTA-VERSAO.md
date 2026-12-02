# Alterações desta versão — 0.3.15

## Moldura e placa dos outros usuários (correção principal)
- O Discord manda `avatar_decoration_data` e `collectibles` no objeto **do membro** (o que vale naquele servidor). O objeto global do usuário nem sempre traz esses campos. Agora o app lê os dois níveis, dando preferência ao do membro.
- Um dado bom não é mais apagado quando outra fonte manda o campo vazio.
- A consulta individual (REST) só acontece para membros que chegaram sem esses campos, então a fila do worker não fica minutos presa carregando a lista.

## Visual da moldura e da placa (referência: Phoenix)
- Moldura com 1,2x o tamanho do avatar (antes 1,25x), centralizada.
- Molduras animadas (`asset` começando com `a_`) só trocam para a versão em movimento quando o ponteiro passa pelo avatar.
- URL nova da moldura: `media/v1/collectibles-shop/{sku}/static?asset=...`, com o caminho antigo (`avatar-decoration-presets`) como alternativa se a imagem falhar.
- Placa de identificação com o gradiente da paleta e a imagem alinhada à direita, com máscara de fade perto do texto, na lista de membros e no perfil.

## Menu do usuário (clique direito)
- Abre em membros, mensagens, painel do bot e no cartão de perfil.
- Itens: **Ver perfil**, **Mencionar**, **Mensagem privada**, **Copiar ID** e **Cargos** com marca de seleção (quando o bot pode gerenciar cargos).

## Efeitos de perfil: indisponível
- Os efeitos de perfil (como a animação em volta do cartão) dependem de `GET /users/{id}/profile`, que o Discord bloqueia para tokens de bot (403). Não há como implementar com os dados atuais.

## Verificação
- `cargo test --release`: 13 testes passando, incluindo 2 novos para moldura/placa no nível do membro.
- `node --check` passa e a página não registra erros de JavaScript.
- Testado no modo de demonstração: moldura, placa, gradiente, troca para a versão animada no hover, menu do usuário e marcação de cargos (dados simulados).
- Não testado com dados reais do Discord: algumas URLs de CDN podem variar. Se a imagem nova falhar, o app tenta o caminho antigo e, se também falhar, remove a imagem sem quebrar a interface.

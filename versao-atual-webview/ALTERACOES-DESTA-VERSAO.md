# Alterações desta versão — 0.3.16

## Moldura nova (avatar frame)
- Lê `collectibles` nos dois formatos que o Discord usa: objeto (`{ nameplate }`, `{ avatar_frame }`) e lista de itens (`type: 2` placa, `type: 3` moldura).
- Quando só o `sku_id` vem no membro/perfil, busca `/collectibles-products/{sku}` para pegar as camadas e desenha a moldura em volta do avatar.
- As camadas respeitam a ordem `back`/`front`; sem produto acessível, usa o `asset`/SKU direto na loja.
- A moldura antiga (`avatar_decoration_data`) continua funcionando do mesmo jeito.

## Efeitos de perfil (melhor esforço)
- O app tenta `GET /users/{id}/profile` com o token do bot e lê `profile_effect` de `user_profile`/`guild_member_profile`.
- Antes disso, usa o `profile_effect` que já vem no objeto do usuário (`GET /users/{id}`) e o `profile_effect_id` do membro, então o efeito pode aparecer sem depender do perfil de cliente.
- Com o `sku_id`, busca `/collectibles-products/{sku}` e desenha as camadas animadas atrás do conteúdo do cartão de perfil, com o quadro estático como alternativa.
- Se o Discord bloquear o perfil de cliente para bots (403), a tentativa falha em silêncio: nada de erro na tela e o resto do cartão continua normal.

## Cartão de perfil: bio e servidores em comum
- A bio específica do servidor (`bio` do objeto do membro) agora aparece no cartão, com botão **Ver biografia completa** quando o texto passa de três linhas.
- Os **servidores em comum** são calculados com o que o app já viu ao carregar as listas de membros: cada servidor onde o membro apareceu entra na lista, com o servidor atual primeiro.
- Quando o endpoint de perfil completo liberar, os dados dele (bio global, pronomes e servidores) completam a lista; sem resposta, nada de informação inventada.

## Status personalizado
- O texto do status personalizado (atividade do tipo 4) aparece no cartão de perfil, logo abaixo do status de presença.
- Na lista de membros, quem está online ganha uma segunda linha discreta com o status, como no Discord; o texto longo termina em reticências.
- Atualiza ao vivo pelo `PRESENCE_UPDATE` e também na carga inicial (`GUILD_MEMBERS_CHUNK`), sem consulta extra ao Discord.
- Quando a pessoa apaga o status, a linha some sozinha.

## Seletor de emoji, GIF e figurinha
- Três botões novos ao lado do campo de mensagem (emoji, GIF e figurinha) abrem um painel com as abas **Emoji**, **GIFs** e **Figurinhas**, com campo de busca.
- **Emoji**: traz os emojis personalizados do servidor (`/guilds/{id}/emojis`) junto com um conjunto de emojis comuns; clicar insere `:nome:` (ou o caractere) no texto da mensagem.
- **GIFs**: mostra os em alta e busca pelo endpoint de GIFs do Discord (tenor/klipy); clicar envia o link do GIF na conversa.
- **Figurinhas**: lista as figurinhas do servidor (`/guilds/{id}/stickers`) e os pacotes padrão (`/sticker-packs`); clicar envia a figurinha direto.
- O painel fecha no ×, no Esc ou ao clicar fora; a busca de GIFs espera 350 ms antes de consultar o Discord.
- Enviar GIF ou figurinha confirma a mensagem na conversa, porque o Gateway não ecoa as mensagens do próprio bot.

## Barra inferior esquerda (card do rail)
- Um único **card** no canto inferior esquerdo, com borda de 1 px e raio de 8, sangrando por cima da barra de servidores (mesma posição do card do Discord). Dentro dele ficam, em cima o **painel de voz** e embaixo o **painel do usuário**.
- **Painel de voz** (só aparece durante a call): primeira linha com o indicador de ping, o título **Voz conectada** e o canal/servidor; à direita o botão de **supressão de ruído** (aparece desativado, "em breve") e o de **desconectar**. Segunda linha com quatro botões de colunas iguais (32 px, raio 8, borda de 1 px): **câmera, compartilhar tela e atividades** — estruturalmente prontos mas **desativados** — e **efeitos sonoros** (megafone), o único ativo; o painel de sons abre para cima dessa fileira.
- **Painel do usuário**: cartão do bot com a **placa de identificação** (avatar 32 px + nome/status por cima do gradiente e da arte da placa, igual à lista de membros) e, à direita, **microfone** e **saída** como botões divididos (parte principal + chevron de dispositivos) e a **engrenagem** de configurações. Os chevrons abrem as configurações de voz, que já listam os dispositivos de entrada e saída.
- Mudo e surdo usam fundo vermelho a 12 % (24 % no hover) com o ícone em vermelho, como no Discord; os ícones mudam para a variante cortada.
- Clicar no cartão da conta abre o **cartão de perfil por cima dele**, alinhado à esquerda (8 px de vão), como no Discord — antes ele aparecia do outro lado da janela.

## Status do bot (bolinha)
- A **bolinha de status agora acompanha a escolha do menu** (Online, Ausente, Não perturbe, Invisível) em três lugares: no avatar do card do usuário, na linha do bot na lista de membros e no cartão de perfil. Antes o texto mudava para "Ausente" mas a bolinha continuava verde.
- A troca é aplicada na hora nos três lugares, sem esperar o Discord responder.
- No próprio bot, **Invisível** aparece como "Invisível" no card e no cartão de perfil; na lista de membros ele cai na seção **Offline**, apagado, como os outros membros invisíveis — igual ao Discord.
- Corrigido o rótulo "Não pertubar" para "Não perturbe" nos cartões de perfil dos membros.
- O modo de demonstração agora inclui o próprio bot na lista de membros, para conferir esse comportamento.

## Efeitos sonoros (Myinstants)
- O botão do megafone, dentro do painel de voz, abre o painel **Efeitos sonoros** com campo de busca, categorias em forma de pílula e a lista de sons; rodapé **Powered by Myinstants** (exigido pelos termos do site).
- O Rust lê o HTML público do myinstants.com (categorias, sons de categoria e busca) e guarda as respostas em memória — o site não tem API aberta e limita a 100 consultas por dia.
- Clicar num som baixa o MP3, decodifica (`symphonia`) e mistura o áudio no **fluxo do microfone**: quem está na call ouve o efeito como se saísse do mic do usuário.
- O som toca mesmo com o microfone mutado (é ação explícita, como no soundboard do Discord), sai em 48 kHz estéreo — o mesmo formato da fala — e é limitado a 20 s de fila (o começo mais antigo é descartado).
- Sons decodificados ficam em cache (até 48) para tocar de novo sem baixar; a fila é limpa ao entrar e ao sair da call.
- Sem call conectada, o clique avisa "Entre em um canal de voz…" em vez de tentar enviar.

## Compatibilidade
- `avatar_decoration_data`, `nameplate` e o menu do usuário não mudaram.
- O merge de cosméticos nunca apaga um dado bom só porque outra fonte mandou o campo vazio (`null`).
- A consulta de moldura/efeito é opcional e feita uma vez por usuário; a lista de membros não fica presa esperando o Discord.

## Verificação
- `cargo test --release`: 27 testes passando, incluindo os novos de bio/efeito/moldura no perfil, de status personalizado e do soundboard (categorias, sons, busca, ID3 e resample).
- `node --check` passa e a página não registra erros de JavaScript.
- Testado no modo de demonstração com moldura, placa, efeito, bio, servidores em comum e status personalizado simulados.
- O seletor foi testado no demo: abas, emojis do servidor, busca de GIFs, envio de GIF e envio de figurinha funcionam e o painel fecha no Esc e no clique fora.
- O card inferior foi testado no demo (com e sem call): painel de voz com ping, título e botões, colunas iguais dos botões de mídia, megafone abrindo o painel de sons ancorado na fileira, placa no cartão do usuário, microfone/saída divididos com chevron abrindo as configurações, estado mudo/surdo em vermelho e o rodapé do Myinstants.
- Os quatro status foram testados no demo (online, ausente, não perturbe e invisível): a bolinha muda junto no card, na lista de membros e no cartão de perfil, e o invisível aparece apagado na seção Offline.
- Limitação: o Discord recusa `GET /users/{id}/profile` para tokens de bot (`20001`). Por isso a bio global e a coleção de jogos só aparecem se o endpoint responder; a bio do servidor, os cosméticos vindos no membro/usuário e os servidores em comum locais continuam funcionando.

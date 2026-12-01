# Alterações desta versão — 0.3.7

## Status do bot (online, ausente, não perturbe, invisível)

**O que o usuário vê**
- Um botão com um pontinho colorido no painel do bot, ao lado do microfone.
- Ao clicar, abre um menu com quatro opções: Online, Ausente, Não perturbe e Invisível.
- A opção escolhida aparece embaixo do nome do bot e no pontinho.

**Como funciona (lado do Rust)**
- A interface envia `setPresence` com o status escolhido (`ui.rs`).
- O comando passa pelo `worker.rs` até o Gateway (`GatewayCommand::SetPresence`).
- O Gateway valida o status, envia a atualização de presença (opcode 3) e confirma com o evento `presenceChanged`.
- O status fica guardado no estado compartilhado (`SelfState.presence`), então continua valendo quando o app reconecta, porque é enviado também no IDENTIFY.

**O que não mudou**
- Mute, ensurdecer, entrada e saída de voz, lista de servidores, mensagens, membros, perfil e configurações continuam como estavam.

## Verificação
- `cargo check` passa.
- JavaScript da interface verificado com análise de sintaxe.
- Ainda não testado com o bot real no Discord.

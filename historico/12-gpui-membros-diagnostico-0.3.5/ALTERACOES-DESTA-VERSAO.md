# Etapa 12 — Versão 0.3.5

## Lista de membros
- Os membros passam a ser guardados por servidor. Ao trocar de servidor, a lista volta a aparecer.
- Os pedaços (chunks) de membros enviados pelo Discord são somados, e não mais substituídos.
- Entradas, saídas e mudanças de status atualizam também servidores que não estão abertos.

## Diagnóstico
- O voz.log registra a quantidade de servidores recebidos no pacote inicial e cada GUILD_CREATE (somente IDs e contagens, sem tokens).

## Pendente (sem reprodução ainda)
- Servidor exibido a menos (esperado: 2, mostrado: 1).
- Conexão de call (bot aparece offline e não entra no canal).
- Fechamento do app ao abrir o editor de banner/foto.

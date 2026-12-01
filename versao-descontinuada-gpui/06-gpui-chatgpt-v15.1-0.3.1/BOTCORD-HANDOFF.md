# Botcord — documento de passagem canônico

**Leia primeiro `BOTCORD-HANDOFF-v15.1.md`.** Esse é o documento de passagem atualizado da versão 15.1 e substitui este arquivo histórico.

A arquitetura visual principal agora é **GPUI nativo** (`src/ui_gpui.rs`). O WebView2 antigo só deve ser compilado como fallback explícito pela feature `legacy-webview`; não retorne ao WebView como interface padrão sem pedido do Davi.

Regra inegociável: o Botcord opera somente com token de bot oficial e endpoints/permissões de bot do Discord. Não implemente token de usuário, self-bot, login de usuário por e-mail/senha/QR, nem copie o `phoenix-api` para autenticação de conta pessoal.

A v15.1 GPUI ainda é uma primeira etapa de migração, não paridade completa com o Project Phoenix. O handoff `BOTCORD-HANDOFF-v15.1.md` registra os módulos migrados, limitações, áudio, build e próximas etapas. Atualize também `ALTERACOES-DESTA-VERSAO.md` e `THIRD-PARTY-NOTICES.md` a cada mudança relevante.

# Integração com VS Code / VSCodium (Grifo Bridge)

> **Estado: proposta. Não existe extensão nem código dela neste repositório.**

## Direção
- Extensão local que fala com o Grifo em `127.0.0.1` (o editor é só mais uma interface; o cérebro continua sendo o Grifo Agent em Rust).
- Painel de conversa, status da tarefa e pasta autorizada.
- Contexto enviado ao modelo só por ação do usuário.
- **Diff antes de aplicar** qualquer mudança; terminal controlado, com confirmação para operações perigosas.
- Compatibilidade planejada com VS Code e VSCodium.

## Pré-requisitos de segurança (hoje ausentes)
Autenticação local das rotas (token), sandbox de comandos, confirmação de operações destrutivas, registro auditável das ações. Sem isso, **não** exponha o servidor além de `127.0.0.1`.

## Etapa seguinte possível
Servidor MCP expondo as ferramentas do Grifo a outros clientes compatíveis (também planejado).

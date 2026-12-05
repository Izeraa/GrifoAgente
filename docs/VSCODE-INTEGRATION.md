# Integração local do Grifo Agent com VS Code

## Objetivo e estado

A meta é usar VS Code como interface local do Grifo, mantendo agente, modelos e SQLite no computador. **Ainda não existe extensão VS Code neste repositório.**

O backend já oferece POST /api/chat (SSE), GET/POST /api/config, GET/POST /api/history, GET /api/fs/list e GET /api/fs/read. O servidor escuta em 127.0.0.1:3000 e a configuração autoriza uma pasta por vez.

## Arquitetura recomendada

```text
VS Code
  | extensão Grifo (TypeScript)
  | HTTP local + SSE
  v
Grifo Agent (Rust / Axum)
  | adaptador de modelo
  | ferramentas autorizadas
  | SQLite / histórico
  | Tree e Handoff (quando integrados)
  v
Llamafile local ou provedor configurado
```

A extensão deve ser um cliente fino. Não deve duplicar agentes, ferramentas ou memória, nem conectar diretamente ao modelo.

## Primeira versão

1. Comando “Grifo: Abrir painel”.
2. Campo de conversa com streaming.
3. Indicador de backend conectado/desconectado.
4. Mostrar pasta autorizada.
5. Solicitar autorização explícita para uma pasta.
6. Enviar arquivo selecionado somente após ação do usuário.
7. Mostrar diff antes de aplicar alteração.
8. Não executar comandos de terminal automaticamente.

## Segurança e contrato

Antes de implementar, estabilizar formatos da API e adicionar testes. A extensão deve:

- Conectar somente a http://127.0.0.1:3000 por padrão.
- Não expor API em interfaces de rede.
- Não enviar todo o workspace automaticamente.
- Não enviar segredos, arquivos ignorados ou binários por padrão.
- Exigir confirmação para escrita e apresentar diffs.
- Tratar desconexão, timeout, SSE interrompido e erros.
- Não guardar chaves de provedores em texto claro.

A API atual não tem autenticação. Loopback reduz exposição à rede, mas não substitui autenticação se o servidor aceitar conexões externas.

## MCP como opção futura

Um servidor MCP local pode ser avaliado se trouxer interoperabilidade útil. Não é pré-requisito para a primeira extensão. Não implemente dois protocolos antes de estabilizar contratos e testes do backend.

## Testes de aceite

- [ ] Detecta Grifo parado e instrui como iniciar.
- [ ] Conecta ao backend local.
- [ ] Streaming sem truncamento.
- [ ] Erros aparecem sem travar painel.
- [ ] Não lê fora da pasta autorizada.
- [ ] Nenhum arquivo muda sem revisão/consentimento.
- [ ] Funciona offline quando o modelo local está disponível.

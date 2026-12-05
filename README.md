# Grifo Agent 🦅

> Um agente local em evolução: Rust coordena interface, modelo, ferramentas autorizadas e persistência.

**Fotografia documental da branch main em 05/12/2026.** Consulte IMPLEMENTATION_STATUS.md para distinguir código existente de planejamento.

## O que existe hoje

- Backend Rust 2021 com Tokio e Axum.
- Interface web servida pelo backend.
- Integração com Llamafile via API compatível com OpenAI (/v1).
- Teste de conexão consultando /v1/models.
- Conversa transmitida por Server-Sent Events (SSE).
- Ferramentas Yoagent para listar, ler, pesquisar, escrever e editar arquivos dentro da pasta autorizada.
- SQLite para persistir até 60 mensagens recentes do chat.
- Rotas locais para listar e ler arquivos da pasta autorizada.

Isso é uma base funcional, mas ainda não é toda a arquitetura planejada.

## O que ainda não está pronto nesta branch

- Não foi encontrado src/tree.rs na branch main consultada.
- Não foi encontrado src/handoff.rs.
- Não foi encontrado src/llamafile.rs dedicado; a integração está em runner.rs e server.rs.
- Não há seleção de múltiplos provedores: o código usa ModelConfig::local para Llamafile.
- Não há extensão VS Code.
- Não há módulos Professores ou sistema de Mascarados implementados como arquitetura modular.

Você informou que outras cópias/ZIPs podem conter tree.rs. Não descarte essas cópias: compare-as com a branch remota antes de sincronizar. Esta documentação descreve somente o estado remoto consultado.

## Requisitos e execução

Recomendado: Linux, Rust/Cargo, um servidor Llamafile acessível e uma pasta de projeto para autorizar.

Na raiz:

```bash
chmod +x run.sh
./run.sh
```

O menu permite iniciar/parar o servidor, executar cargo build ou cargo run. Também é possível iniciar diretamente com ./run.sh 1.

Interface: http://127.0.0.1:3000

Observação: o antigo readme.txt menciona cargo.sh, mas o script versionado nesta branch é run.sh.

## Configuração

Na interface, informe:
- URL do Llamafile terminando em /v1. Exemplo: http://127.0.0.1:8080/v1 se estiver na mesma máquina.
- Caminho absoluto de uma pasta existente que será autorizada.

Se o modelo estiver no celular, use o IP atual do celular na rede local e a porta configurada. Não reutilize cegamente IPs de configurações antigas.

## Ferramentas e segurança

Ferramentas disponíveis no fluxo do agente: list_files, read_file, search, write_file e edit_file. A escrita depende da opção correspondente. A ferramenta bash do Yoagent não é disponibilizada.

Os caminhos são limitados à pasta autorizada; a resolução canonicalizada bloqueia tentativas comuns de escapar com ../ e links simbólicos externos.

O servidor escuta em 127.0.0.1:3000. Não o exponha na rede nem altere para 0.0.0.0 sem implementar autenticação, autorização e revisar CORS e limites de requisição.

## Limites fixos observados

| Limite | Valor | Arquivo |
|---|---:|---|
| Contexto informado ao Yoagent | 8.192 tokens | src/runner.rs |
| Tokens máximos de resposta | 1.024 | src/runner.rs |
| Saída de ferramenta | 6.000 caracteres | src/runner.rs |
| Rodadas de ferramentas | 6 | src/runner.rs |
| Timeout sem evento | 120 segundos | src/runner.rs |
| Leitura da rota /api/fs/read | 200.000 bytes | src/server.rs |
| Histórico | 60 mensagens | src/database.rs |

O limite de 200.000 bytes é da rota HTTP /api/fs/read; não é prova do limite interno de ReadFileTool. Testar esses caminhos separadamente. Não aumentar contexto sem conferir o contexto real do servidor e os recursos do modelo. Modelos pequenos precisam de perfis conservadores.

## Documentação

- ARCHITECTURE.md — arquitetura observada e arquitetura desejada.
- IMPLEMENTATION_STATUS.md — pronto, parcial, ausente e não verificado.
- ROADMAP.md — etapas futuras.
- docs/VSCODE-INTEGRATION.md — integração local planejada.
- CHANGELOG.md — histórico documental.

## Mascarados 🎭 e Professores 👨‍🏫

Mascarados são personas de prompt sobre um modelo; são simples e econômicos, mas não especialistas estruturais. Professores são módulos de software reais, com código, lógica, ferramentas, processos e resultados verificáveis. Analista, Implementador e Revisor/QA são planejados, não implementados nesta branch.

Princípios: inventariar antes de alterar; preservar dados e funcionalidades; não substituir módulos sem análise; não chamar planejamento de implementação; exigir testes e evidências, não apenas compilação.

> O Grifo não deve ser poderoso porque utiliza o maior modelo de IA. Deve ser poderoso porque sabe aproveitar a IA que tem, o conhecimento que acumulou e as ferramentas que construiu.

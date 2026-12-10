# Mapa do código — Grifo Agent

Este mapa descreve os caminhos observados no snapshot de referência do [AI-HANDOFF.md](../AI-HANDOFF.md). Confirme a árvore atual com `git ls-files` antes de usar o documento como inventário definitivo.

## 1. Raiz

| Caminho | Responsabilidade |
|---|---|
| `Cargo.toml` | Pacote Rust, edição e dependências diretas |
| `Cargo.lock` | Versões resolvidas das dependências |
| `run.sh` | Menu de execução/build do projeto |
| `README.md` | Apresentação, uso, limites e links de documentação |
| `ARCHITECTURE.md` | Visão da arquitetura existente |
| `IMPLEMENTATION_STATUS.md` | Separação entre código, testes e pendências |
| `ROADMAP.md` | Evoluções planejadas |
| `CHANGELOG.md` | Histórico resumido de mudanças |
| `grifo-config.example.json` | Exemplo de configuração sem credenciais reais |
| `.gitignore` | Exclusões do controle de versão |
| `.github/workflows/rust.yml` | CI Rust |
| `AI-HANDOFF.md` | Entrada principal para continuidade por IA |

## 2. Backend Rust — `src/`

| Arquivo | Papel atual | Atenção ao alterar |
|---|---|---|
| `main.rs` | Ponto de entrada. Prepara dados locais, carrega configuração, inicializa SQLite, cria scheduler, registra handlers, restaura tarefas e inicia Axum. | Ordem de inicialização importa: handlers precisam estar registrados antes da restauração de tarefas. |
| `system/mod.rs` | Módulo Sistema: declara pasta autorizada, caminhos seguros, Git, símbolos, Tree e workspace. Teste garante que não importa `intelligence` nem `server`. | Funciona sem nenhuma IA. |
| `system/config.rs` | `SystemConfig` (pasta autorizada), `SharedSystemConfig` e `current_folder`. Salva em `grifo-system-config.json`. | Independente da config de IA. |
| `system/filesystem.rs` | Única política de caminhos: `resolve_inside`, `resolve_file`, `PathError`, limite de 200 KB. | API HTTP e ferramentas da IA devem usar isto; não reimplemente. |
| `intelligence/mod.rs` | Módulo de Inteligências: configuração da IA, provedores, seleção, chat com ferramentas. | Acesso a arquivos/Git/Tree só via `crate::system`. |
| `intelligence/config.rs` | `AgentConfig` (provedor, URL, chave, modelo), `SharedConfig`, validação e compatibilidade do JSON legado; remove segredo da resposta pública. | Não contém a pasta autorizada; o campo antigo `agent_folder` do JSON é ignorado. |
| `server.rs` | Estado compartilhado, handlers e montagem das rotas HTTP; serve arquivos de `web/`. | Não concentrar regras de domínio ou SQL novo aqui sem necessidade. Revisar autenticação e limites em cada rota. |
| `intelligence/single.rs` | Integração Yoagent, chat SSE, construção de ferramentas, execução e limites de contexto/rodadas/saída. | Ferramentas com escrita têm efeito colateral; fallback/retry precisa considerar idempotência. Não oferecer shell livre. |
| `intelligence/orchestrator.rs` | Seleção global: IA principal e alternativas (tabela `orchestration_settings`). | Hoje só seleciona; o Orquestrador como executor ainda não existe. |
| `intelligence/llm.rs` | Chamada HTTP simples a endpoint compatível com OpenAI, sem o ciclo completo de ferramentas do runner. | Não confundir com o chat Yoagent; é caminho separado usado pela análise da Árvore. |
| `database.rs` | Histórico de chat, conexões de provedores, modelos e histórico Git no banco principal. | Alterações de schema devem ser compatíveis e testadas com bancos já existentes. |
| `history_memory.rs` | Arquivo externo de sessões históricas por projeto, seleção lexical limitada e auditoria de contexto enviado. | Histórico é evidência não verificada; preservar isolamento fora do workspace e permissões privadas. |
| `history_memory.rs` | Arquivo externo de sessões históricas por projeto, seleção lexical limitada e auditoria de contexto enviado. | Histórico é evidência não verificada; preservar isolamento fora do workspace e permissões privadas. |
| `system/tree.rs` | Persistência, importação/exportação, varredura, manifesto, prompt e operações da Árvore. | Um SQLite por subprojeto; preservar IDs e relações em migrações. |
| `system/git.rs` | Inspeção Git e sincronização/pesquisa de metadados. | Integração intencionalmente somente leitura; raiz Git deve ser a pasta autorizada. |
| `system/symbols.rs` | Índice lexical Rust de declarações e referências de chamadas; impacto e símbolos do diff. | Não é parser semântico; homônimos e chamadas dinâmicas podem ser ambíguos. |
| `knowledge.rs` | Cruza metadados do histórico Git com nós, funções e relações das árvores. | Consulta somente leitura; não infere dependências ausentes. |
| `intelligence/providers/mod.rs` | Tipos de domínio e ranking determinístico de candidatos por custo, saúde, prioridade, latência e capacidades. | No snapshot, ranking ainda não é o mesmo que o roteamento real do runner. |
| `intelligence/providers/catalog.rs` | Descobre modelos por `GET /models` e persiste IDs/nome no catálogo SQLite. | Descoberta não confirma custo nem capacidades. |
| `intelligence/providers/runtime.rs` | Seleciona uma conexão cadastrada elegível para chamadas em runtime; fallback para configuração legada se nenhuma for elegível. | Não implementa fallback de tentativa entre provedores. |
| `core/mod.rs` | Declara o núcleo de tarefas. | Mantenha módulos pequenos e contratos explícitos. |
| `core/task.rs` | Tipos de tarefa, classes, status e snapshot. | Mudanças de status exigem atualização de persistência e testes de recuperação. |
| `core/resource_budget.rs` | Perfil econômico de workers e capacidade de fila. | Valores são estáticos; não alegar adaptação automática à RAM. |
| `core/scheduler.rs` | Registro de handlers, filas por classe, workers, cache, submissão e recuperação. | Cuidado com tarefas repetidas após queda; efeitos externos exigem idempotência/deduplicação. |
| `system/workspace/mod.rs` | Declara componentes de workspace. | — |
| `system/workspace/inventory.rs` | Handler `workspace.inventory`: inventário de metadados da pasta autorizada. | Não lê conteúdo de todos os arquivos. |
| `system/workspace/projects.rs` | Cadastro, inventário, leitura e índice lexical do Gerenciador de Projetos. | Refresh atual reprocessa inventário; não é incremental real. |
| `storage/mod.rs` | Declara armazenamento local. | — |
| `storage/paths.rs` | Centraliza `GrifoAgente/`, permissões e migração de dados legados. | Migrações não devem sobrescrever destinos; preservar WAL/SHM e fazer backup. |
| `storage/task_repository.rs` | Persistência SQLite de tarefas, payloads, resultados, erros e evidências. | Manter transações e integridade das FKs. |

## 3. Frontend — `web/`

| Caminho | Papel |
|---|---|
| `web/index.html` | Portal/entrada da aplicação |
| `web/shared/shared.js` | Código compartilhado: chat, configuração e fonte do modelo |
| `web/grifo/grifo.html` | Tela do Modo Grifo; usa os assets do mascote Grifo cientista |
| `web/grifo/grifo.js` | Lógica do Modo Grifo |
| `web/grifo/grifo.css` | Estilos do Modo Grifo |
| `web/grifo/arvore.html` | Editor visual da Árvore |
| `web/grifo/arvore.js` | Estado, edição, relações, árvore/grafo, importação e operações da Árvore |
| `web/grifo/arvore.css` | Estilos da Árvore |
| `web/grifo/shapes.js` | Biblioteca de formas e renderização visual usada pela Árvore |
| `web/grifo/projetos.html` | Gerenciador de Projetos |
| `web/grifo/projetos.js` | Navegação por colunas, preview e envio de arquivo à IA |
| `web/grifo/projetos.css` | Estilos do Gerenciador de Projetos |
| `web/yoagent/yoagent.html` | Tela do Modo Yoagent |
| `web/yoagent/yoagent.js` | Lógica do Modo Yoagent |
| `web/yoagent/yoagent.css` | Estilos do Modo Yoagent |
| `web/yoagent/yoagent-avatar.jpg`, `yoagent-banner.png` | Recursos visuais |
| `web/grifo/grifo-avatar.jpg`, `grifo.jpg` | Recursos visuais |
| `web/_antigos/` | Arquivos legados mantidos; não presumir que fazem parte do fluxo ativo |

## 4. Bibliotecas e dependências

As versões exatas ficam no `Cargo.toml` e no `Cargo.lock`.

| Crate | Responsabilidade |
|---|---|
| tokio | Runtime async, sincronização e I/O |
| axum | Rotas e servidor HTTP |
| tower-http | Serviço de arquivos estáticos |
| tokio-stream | Stream de eventos para SSE |
| async-trait | Traits assíncronas |
| sha2 | Hash SHA-256 |
| serde / serde_json | Dados estruturados e JSON |
| reqwest | HTTP cliente com TLS via rustls |
| yoagent | Agente, configuração de modelo, mensagens e ferramentas |
| rusqlite | SQLite embarcado |

### Bibliotecas externas que não devem ser presumidas

- Não há React, Vue, Angular, Electron, Tauri, GTK ou Qt listados como dependências diretas.
- O frontend atual é HTML/CSS/JS.
- Não existe integração MCP implementada no snapshot.
- Não existe módulo de execução shell arbitrária no runner.

## 5. Arquivos de documentação

| Documento | Para que serve |
|---|---|
| `AI-HANDOFF.md` | Continuidade geral por IA |
| `docs/MEMORIA-HISTORICA-E-CONTEXTO.md` | Memória externa, seleção lexical e auditoria de contexto |
| `docs/IDENTIDADE-VISUAL-GRIFO.md` | Especificação do mascote oficial |
| `docs/REVISAO-POR-OUTRA-IA.md` | Protocolo de revisão colaborativa por outra IA |
| `docs/MEMORIA-HISTORICA-E-CONTEXTO.md` | Memória externa, seleção lexical e auditoria de contexto |
| `docs/IDENTIDADE-VISUAL-GRIFO.md` | Especificação do mascote oficial |
| `docs/REVISAO-POR-OUTRA-IA.md` | Protocolo de revisão colaborativa por outra IA |
| `docs/AI-CODE-MAP.md` | Mapa de arquivos e responsabilidades |
| `docs/AI-DATA-MODEL.md` | Bancos, tabelas e relações |
| `docs/AI-API-REFERENCE.md` | Inventário de rotas HTTP |
| `README.md` | Entrada para usuários e desenvolvedores |
| `ARCHITECTURE.md` | Arquitetura atual |
| `IMPLEMENTATION_STATUS.md` | Evidências e estado de implementação |
| `ROADMAP.md` | Plano futuro |
| `docs/ARQUITETURA-MODULAR.md` | Arquitetura modular alvo |
| `docs/EXECUTOR-TAREFAS.md` | Scheduler e tarefas |
| `docs/PROJETOS-E-LEITURA.md` | Gerenciador de Projetos |
| `docs/SQLITE-ARCHITECTURE.md` | Estrutura da Árvore e relações |
| `docs/DADOS-LOCAIS.md` | Dados locais e migração |
| `docs/PROVIDERS.md` | Fontes de modelo; conferir consistência com roteamento atual |
| `docs/PROVIDER-ORCHESTRATION.md` | Arquitetura alvo multi-provedor |
| `docs/ROTEAMENTO-PROVEDORES.md` | Roteamento atual em runtime |
| `docs/GRIFO-LIMITES.md` | Limites numéricos |
| `docs/FILOSOFIA.md` | Princípios do projeto |
| `docs/PLANO-EVOLUCAO.md` | Plano de evolução |
| `docs/RELATORIO-INTEGRACAO.md` | Relatório de integração |

## 6. Como descobrir o fluxo real

Quando uma função não estiver clara:
1. Comece pelo símbolo em `main.rs` ou pela rota em `server.rs`.
2. Siga a chamada para o módulo de domínio.
3. Localize o acesso ao banco e a definição do schema.
4. Verifique a tela JS que chama a rota, se aplicável.
5. Leia os testes que exercitam a função.
6. Compare documentação e código. Registre discrepâncias.

Comandos úteis:
```bash
rg -n 'route\(|nest\(|merge\(' src/server.rs
rg -n 'CREATE TABLE|CREATE INDEX|ALTER TABLE' src
rg -n 'pub async fn|pub fn|async fn' src
rg -n 'fetch\(|/api/' web
```


## Módulos de domínio criados em 09/12/2026

| Arquivo | Responsabilidade | Limite atual |
|---|---|---|
| `src/ant_hat.rs` | Contratos de intenção, propriedade e ciclo de vida da missão. | Regras de domínio; persistência ainda em `task_intelligence.rs`. |
| `src/handoff.rs` | Contrato canônico versionado para transferência independente de executor. | Ainda não conectado ao armazenamento legado `work_task_handoffs`. |
| `src/octopus_hat.rs` | Contratos de conhecimento com proveniência, confiabilidade, validação, limites de memória e inserção sem sobrescrita de IDs. | Ainda não consulta as fontes existentes; pacote em memória limitado a 1 MiB de conteúdo. |

Os três módulos são declarados em `src/main.rs`. Consulte `docs/verdades/FUNDACAO-MODULOS-ANTHAT-HANDOFF-OCTOPUSHAT.md` para o escopo e a sequência de integração.

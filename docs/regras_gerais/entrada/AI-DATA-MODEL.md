# Modelo de dados e SQLite — Grifo Agent

Este documento descreve os bancos identificados no código do snapshot de referência. Sempre confirme os schemas em `CREATE TABLE` no código antes de criar migrações.

## 1. Diretório local

O armazenamento local é centralizado por `src/storage/paths.rs` em `GrifoAgente/`.

```text
GrifoAgente/
├── grifo.sqlite3
├── tasks.sqlite3
├── projects.sqlite3
├── grifo-config.json
├── grifo-secrets.json
└── trees/
    ├── <nome>.sqlite
    └── ...
```

O diretório recebe modo Unix 0700; configuração e segredos recebem 0600. Permissões não equivalem a criptografia.

## Memória histórica externa (fora dos bancos SQLite)

A memória de conversas implementada em `src/history_memory.rs` é armazenada em arquivos JSON fora do workspace, sob `XDG_DOCUMENTS_DIR` ou `~/Documentos/GrifoAgente/<projeto>/Historico/Conversas/`. A auditoria de contexto enviado fica em `Contextos/Contextos_Enviados/`. Esses arquivos não são tabelas do `grifo.sqlite3`; não os confundir com `chat_history` nem com conhecimento confirmado. Consulte `docs/MEMORIA-HISTORICA-E-CONTEXTO.md` para limites e classificação.

## 2. Banco principal — `grifo.sqlite3`

Conexão e schema central em `src/database.rs`; outros módulos também acrescentam tabelas ao mesmo arquivo.

### Histórico de chat
- `chat_history`: `id`, `role`, `content`, `created_at`.
- Armazena mensagens de usuário/assistente; a leitura da conversa carrega as últimas 60 mensagens.
- Não confundir com todos os dados de sessão/contexto que o navegador pode enviar ao chat.

### Histórico Git
- `git_repositories`: ID estável derivado de SHA-256 do caminho canônico, raiz, branch, HEAD e timestamp da última sincronização.
- `git_commits`: hash, short hash, autor, data, assunto, vinculado ao repositório.
- `git_commit_files`: caminhos associados a commits.
- O conteúdo dos arquivos não é copiado para essas tabelas.
- A pesquisa consulta apenas commits já sincronizados.
- Mover o projeto pode alterar o caminho canônico e, consequentemente, o ID calculado do repositório.

### Conexões de provedores
- `provider_connections`: nome, provider, tipo (direct/aggregator/local), base_url, modelo selecionado, access_tier, enabled, priority, secret_ref e timestamps.
- A chave real não deve ficar nessa tabela. `secret_ref` aponta para uma entrada em `grifo-secrets.json`.
- Tier permitido no schema: `free`, `paid`, `unknown`.
- Tipo permitido: `direct`, `aggregator`, `local`.

### Catálogo de modelos
- `provider_models`: provider_id, model_id, display_name, access_tier, streaming, tool_calling, vision, structured_json, context_window, discovered_at.
- Chave primária composta: provider_id + model_id.
- A descoberta registra o que o endpoint informa sobre IDs/nomes. Campos de custo/capacidade não devem ser tratados como confirmados se forem desconhecidos.
- No snapshot, o roteador em runtime ainda usa o modelo selecionado diretamente em `provider_connections.model`, não escolhe automaticamente a partir de `provider_models`.

### Índice lexical de símbolos Rust
Definido em `src/system/symbols.rs`:
- `code_symbols`: repo_id, path, name, kind, line_start, line_end.
- `code_calls`: repo_id, caller_path, caller_name, target_name, line.
- É um índice lexical. Chamadas por nome podem ser ambíguas; não representa resolução semântica completa.

## 3. Banco de tarefas — `tasks.sqlite3`

Definido em `src/storage/task_repository.rs`.

### `tasks`
- `id`: INTEGER PRIMARY KEY AUTOINCREMENT.
- `kind`: identificador do handler, por exemplo `workspace.inventory`.
- `class`: `io`, `cpu` ou `network`.
- `status`: `queued`, `running`, `succeeded` ou `failed`.
- `submitted_at`, `started_at`, `finished_at`.
- `payload_json`: payload persistido antes do enfileiramento.
- `result_json`: resultado serializado.
- `error`: erro textual.

### `task_evidence`
- Evidência associada a `task_id`.
- `evidence_type` e `content_json`.
- UNIQUE(task_id, evidence_type).
- FK para tasks com ON DELETE CASCADE.
- Evidências atuais registram resultado e erro.

### Recuperação
- Scheduler carrega até 256 tarefas recentes na inicialização.
- Tarefas `running` são convertidas em `queued` e reenfileiradas.
- Tarefas pendentes são reenfileiradas depois do registro do handler.
- Se handler não existir ou não houver worker para a classe, a tarefa é marcada como failed.
- Uma queda após efeito externo e antes de persistir o resultado pode causar repetição. Handlers com efeitos externos precisam de idempotência/deduplicação.

## 4. Banco de Projetos — `projects.sqlite3`

Definido em `src/system/workspace/projects.rs`.

### `projects`
Cadastro de cada pasta/projeto, raiz canônica, data da última varredura e contagens.

### `project_files`
Inventário por caminho relativo, extensão, tamanho, linhas, SHA-256 e conteúdo textual quando permitido.

### `project_symbols`
Declarações lexicais encontradas, vinculadas ao projeto/arquivo, com tipo, linha e assinatura.

Limites do snapshot:
- Até 3000 arquivos.
- Profundidade máxima 16.
- Até 256 KiB por arquivo textual.
- Até 20 MiB de conteúdo total.
- Atualização refaz inventário/índice em transação; não é atualização incremental real.
- O índice lexical inicial cobre linguagens comuns, mas não é parser semântico.

## 5. Bancos da Árvore — `trees/<nome>.sqlite`

Cada subprojeto da Árvore tem seu próprio SQLite, definido em `src/system/tree.rs`.

### `tree_nodes`
Nós de arquivo/diretório e outros elementos visuais:
- `id`, `name`, `path`, `node_type`, `emoji`, `parent_id`.
- `shape`, posição e dimensões `x/y/w/h`, cor.
- `idx` (índices hierárquicos serializados), link.
- `status`, `percent`, `note`.

### `tree_arrows`
Relações entre nós:
- `from_node_id`, `to_node_id`, `arrow_type`, `label`.
- Tipos aceitos: `contains`, `includes`, `calls`, `depends_on`, `coexists`.
- UNIQUE(from_node_id, to_node_id, arrow_type).
- FK para nós com exclusão em cascata.
- As setas possuem direção; a relação `coexists` é interpretada como simétrica pela interface/consultas apropriadas.

### `tree_functions`
Funções relacionadas ao nó:
- `node_id`, `name`, `signature`, `language`, `status`, `summary`.
- Status: `exists` ou `missing`.
- UNIQUE(node_id, name).

### `tree_meta`
Metadados auxiliares chave/valor.

### Importante sobre árvore e grafo
Árvore e grafo não são bancos independentes neste projeto. A visão em grafo reorganiza visualmente os mesmos nós e relações persistidos no banco da Árvore. A mudança de layout não deve ser confundida com alteração da hierarquia lógica salva.

## 6. Relações entre bancos

No desenho atual:
- `grifo.sqlite3` contém metadados e índices centrais.
- `tasks.sqlite3` isola o histórico operacional de tarefas.
- `projects.sqlite3` mantém inventário e conteúdo indexado de projetos.
- Cada banco em `trees/` mantém a estrutura relacional do subprojeto.
- O módulo `knowledge.rs` cruza caminhos e metadados entre o histórico Git do banco principal e os bancos da Árvore.
- Relações entre bancos são feitas por IDs, caminhos canônicos ou caminhos de arquivo; não existe ainda um catálogo global completo de entidades com integridade referencial entre todos os bancos.

Não inventar JOIN entre bancos sem verificar os caminhos e a estratégia real de conexão. Não usar rowid de bancos diferentes como se fosse um identificador global.

## 7. Regras para migrações

1. Fazer backup de todos os arquivos SQLite antes de alteração estrutural.
2. Considerar arquivos `-wal` e `-shm`; não copiar apenas o arquivo principal com conexões abertas.
3. Preservar IDs, chaves compostas, índices e relações.
4. Usar transações para migrações que alteram várias tabelas.
5. Não apagar colunas/tabelas antigas sem verificar instalações existentes.
6. Criar testes que inicializem schema antigo e confirmem migração.
7. Testar reinicialização e leitura dos dados após migração.
8. Nunca incluir dados pessoais ou chaves de usuários em fixtures, commits ou documentação.

## 8. Auditoria pendente do repositório

O snapshot do Git listava `grifo.sqlite3` na raiz, apesar de a política atual reservar dados persistentes para `GrifoAgente/` e ignorar essa pasta. O `.gitignore` não deixa de rastrear arquivos já adicionados. Verifique se o banco raiz é um artefato de desenvolvimento e se contém dados pessoais antes de removê-lo do histórico/controle de versão. Também há um binário `grifo-git` versionado; confirme se ele é artefato gerado e se deve ser substituído por build reproduzível. Não publicar conteúdo do banco nem credenciais durante essa auditoria.

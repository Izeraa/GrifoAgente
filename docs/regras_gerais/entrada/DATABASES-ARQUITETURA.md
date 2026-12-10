> **ATUALIZAÇÃO ARQUITETURAL — leia primeiro:** este documento registra inspeções e decisões anteriores sobre a persistência. Para a reconstrução atual, prevalece [DATABASE-REBUILD-AND-SQL-CONTRACT.md](DATABASE-REBUILD-AND-SQL-CONTRACT.md). Bancos antigos são legados até serem totalmente compreendidos; não devem ser migrados automaticamente nem usados como modelo aprovado para os bancos novos. Os contratos SQL, REGRAS e FUNCOES definidos no documento normativo são obrigatórios. A descrição abaixo não comprova que os bancos atuais já estejam reconstruídos ou integrados.

---

# Grifo Agent — Arquitetura e documentação técnica dos bancos SQLite

**Documento de referência da camada de persistência**

- Repositório: `Izeraa/GrifoAgente`
- Linguagem principal: Rust
- Persistência: SQLite
- Diretório de dados: `GRIFO_DATA_DIR` ou `Database/` (raiz do repositório)
- Escopo: bancos, tabelas, índices físicos, índices de código, índices lógicos §, árvores, relações, preservação e evolução.

> Esta documentação distingue estruturas confirmadas no código de itens que ainda exigem inventário. Ela não substitui os esquemas executáveis nem autoriza inferir tabelas que não foram inspecionadas.

---

## 1. Por que os bancos são fundamentais

O SQLite é infraestrutura central do Grifo Agent. É nele que diferentes subsistemas mantêm informações persistentes que permitem ao Grifo recuperar contexto, compreender a estrutura dos projetos, acompanhar alterações e coordenar inteligências executoras.

A camada de persistência sustenta, entre outras capacidades:

- Histórico conversacional.
- Histórico Git e arquivos modificados por commit.
- Configurações de provedores e modelos.
- Índices derivados do código-fonte.
- Catálogo de conhecimento lógico §.
- Árvores de conhecimento independentes.
- Tarefas, missões, eventos, artefatos e continuidade da Sentinela.
- Backups e inventário dos bancos locais.

O valor da arquitetura não está apenas em guardar registros, mas em preservar relações entre eles e permitir consultas cruzadas.

## 2. Três tipos diferentes de índices

A palavra *índice* possui três significados distintos no Grifo. Eles não podem ser misturados.

### 2.1. Índices físicos do SQLite

São estruturas internas criadas com `CREATE INDEX` para acelerar consultas.

Exemplo:

```sql
CREATE INDEX idx_code_symbols_name
ON code_symbols(repo_id, name);
```

Esse índice acelera a localização de registros de símbolos por repositório e nome. Não representa conhecimento nem contém o código da função.

### 2.2. Índices de código

São registros que o próprio Grifo deriva da análise de arquivos-fonte.

Tabelas principais:

- `code_symbols`: declarações identificadas no código.
- `code_calls`: referências a chamadas identificadas pelo analisador.

São dados derivados e reconstruíveis por reindexação. Não são a memória permanente do projeto.

### 2.3. Índices lógicos §

São identificadores hierárquicos de conhecimento e classificação, implementados em `src/indices.rs`.

Exemplos:

```text
§ 1
§ 1.1
§ 1.2
§ 1.2.1
§ 2
§ 2.1
```

Não são índices SQL, símbolos ou caminhos de diretórios. Representam áreas, responsabilidades, assuntos e relações conceituais do projeto.

O código normaliza o prefixo § e espaços externos, aceita de um a cinco componentes numéricos e limita cada componente a nove caracteres. A profundidade máxima é definida por `MAX_DEPTH = 5`.

**Regra:** atualizar índices de código não deve apagar nem reconstruir o catálogo lógico §.

## 3. Diretório de dados e inventário

Arquivo: `src/storage/paths.rs`.

Constantes e caminhos conhecidos:

- `GRIFO_DATA_DIR`: variável de ambiente que redefine o diretório de dados.
- Padrão: `Database`, relativo ao diretório de trabalho atual (`GRIFO_DATA_DIR=GrifoAgente/Database` restaura o padrão da revisão anterior).
- `grifo.sqlite3`: banco principal.
- `projects.sqlite3`: nome reservado ao catálogo de projetos do workspace.
- `tasks.sqlite3`: nome reservado à fila persistente do agendador.
- `trees/`: diretório dos bancos das árvores, com extensão `.sqlite`.

Estrutura conceitual:

```text
GrifoAgente/
└── Database/
    ├── grifo.sqlite3
    ├── projects.sqlite3
    ├── tasks.sqlite3
    ├── trees/
    │   ├── ProjetoA.sqlite
    │   ├── ProjetoB.sqlite
    │   └── ProjetoC.sqlite
    ├── backups/
    ├── DATABASE-REGISTRY.txt
    └── DATABASE-*.txt
```

### 3.1. Banco principal — grifo.sqlite3

É o banco compartilhado por diversos módulos. O código de `database.rs`, `system/symbols.rs` e `indices.rs` abre esse mesmo arquivo. A documentação da Sentinela também identifica nele as tabelas de missões, eventos, artefatos e configurações.

Domínios conhecidos incluem histórico, Git, provedores, símbolos, chamadas, índices lógicos, tarefas de trabalho e Sentinela.

### 3.2. projects.sqlite3

`storage/paths.rs` define o nome e o identifica como banco do catálogo de projetos do gerenciador de workspace. O módulo de caminhos não declara seu esquema. As tabelas, colunas e relações precisam ser documentadas a partir do módulo que efetivamente o abre e modifica.

### 3.3. tasks.sqlite3

O nome é definido como banco da fila persistente do agendador. A existência do caminho no inventário não comprova que o arquivo esteja presente em toda instalação. Seu esquema precisa ser confirmado no repositório antes de alterações.

### 3.4. trees/*.sqlite

Cada subprojeto possui um banco independente em `trees/`. O esquema é definido em `src/system/tree.rs` e contém `tree_nodes`, `tree_arrows`, `tree_functions` e `tree_meta`.

### 3.5. Inventário e bancos legados

`sqlite_inventory()` lista bancos encontrados no diretório de dados e locais legados relativos ao diretório atual. O inventário:

- Lista `grifo.sqlite3`, `projects.sqlite3` e `tasks.sqlite3` somente quando os arquivos existem.
- Lista arquivos `.sqlite` dentro de `trees/`.
- Pode listar o banco principal e árvores legadas com prefixo `legacy-root/`.
- Evita duplicar caminhos canônicos já encontrados.
- Não abre, move nem altera os bancos.

Portanto, inventário de caminhos e inventário de esquemas são tarefas diferentes.

## 4. Conexões, WAL e integridade

### 4.1. Banco principal

`src/database.rs` abre `grifo.sqlite3`, configura timeout de espera de cinco segundos e executa:

```sql
PRAGMA journal_mode=WAL;
PRAGMA foreign_keys=ON;
```

Os módulos de símbolos e índices lógicos também definem timeout de cinco segundos. O módulo de símbolos cria suas tabelas e índices no banco principal. O módulo de índices lógicos ativa chaves estrangeiras na conexão.

### 4.2. Bancos das árvores

`src/system/tree.rs` configura igualmente WAL, chaves estrangeiras e timeout de cinco segundos ao abrir cada banco de árvore.

### 4.3. Arquivos auxiliares WAL

Durante o uso, SQLite pode manter arquivos auxiliares:

```text
grifo.sqlite3
grifo.sqlite3-wal
grifo.sqlite3-shm
```

Não se deve apagar manualmente arquivos WAL/SHM enquanto houver conexões ou operações ativas. Backups devem utilizar o mecanismo próprio de backup ou uma estratégia consistente com o estado do SQLite.

## 5. Esquema conhecido do banco principal

Os esquemas abaixo foram conferidos nos módulos correspondentes ou documentados como estruturas existentes. A inicialização de cada módulo pode ocorrer em momentos diferentes; nem todas as tabelas são necessariamente criadas por uma única função.

### 5.1. chat_history

Definida em `src/database.rs`.

```sql
CREATE TABLE IF NOT EXISTS chat_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    role TEXT NOT NULL CHECK(role IN ('user','assistant')),
    content TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
```

| Campo | Função |
|---|---|
| `id` | Identificador da mensagem |
| `role` | `user` ou `assistant` |
| `content` | Conteúdo |
| `created_at` | Data/hora de criação |

`load_history()` recupera as últimas 60 mensagens em ordem cronológica. `replace_history()` substitui o histórico persistido e mantém no máximo as últimas 60 mensagens recebidas.

Essa tabela oferece continuidade conversacional básica. Não substitui memória técnica estruturada, histórico de missões ou conhecimento do projeto.

### 5.2. git_repositories

```sql
CREATE TABLE IF NOT EXISTS git_repositories (
    id TEXT PRIMARY KEY,
    root_path TEXT NOT NULL UNIQUE,
    branch TEXT NOT NULL,
    head_hash TEXT NOT NULL,
    last_synced_at TEXT NOT NULL DEFAULT (datetime('now'))
);
```

O identificador é calculado com SHA-256 sobre o caminho raiz do repositório.

| Campo | Função |
|---|---|
| `id` | Identificador derivado do caminho |
| `root_path` | Caminho raiz único |
| `branch` | Branch acompanhada |
| `head_hash` | HEAD registrado |
| `last_synced_at` | Última sincronização |

### 5.3. git_commits

```sql
CREATE TABLE IF NOT EXISTS git_commits (
    repo_id TEXT NOT NULL,
    hash TEXT NOT NULL,
    short_hash TEXT NOT NULL,
    author TEXT NOT NULL,
    authored_at TEXT NOT NULL,
    subject TEXT NOT NULL,
    PRIMARY KEY(repo_id, hash),
    FOREIGN KEY(repo_id)
        REFERENCES git_repositories(id) ON DELETE CASCADE
);
```

A chave primária composta identifica um commit dentro de um repositório. A chave estrangeira aplica a relação com `git_repositories`; `ON DELETE CASCADE` remove os commits associados quando o repositório é removido.

### 5.4. git_commit_files

```sql
CREATE TABLE IF NOT EXISTS git_commit_files (
    repo_id TEXT NOT NULL,
    commit_hash TEXT NOT NULL,
    path TEXT NOT NULL,
    PRIMARY KEY(repo_id, commit_hash, path),
    FOREIGN KEY(repo_id, commit_hash)
        REFERENCES git_commits(repo_id, hash) ON DELETE CASCADE
);
```

Registra os caminhos associados a cada commit, não cópias do conteúdo dos arquivos.

### 5.5. provider_connections

```sql
CREATE TABLE IF NOT EXISTS provider_connections (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    provider TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('direct','aggregator','local')),
    base_url TEXT NOT NULL,
    model TEXT NOT NULL DEFAULT '',
    access_tier TEXT NOT NULL CHECK(access_tier IN ('free','paid','unknown')),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0,1)),
    priority INTEGER NOT NULL DEFAULT 0,
    secret_ref TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
```

| Campo | Função |
|---|---|
| `id` | Identificador |
| `name` | Nome amigável |
| `provider` | Provedor |
| `kind` | `direct`, `aggregator` ou `local` |
| `base_url` | Endpoint |
| `model` | Modelo associado |
| `access_tier` | `free`, `paid` ou `unknown` |
| `enabled` | Estado habilitado |
| `priority` | Prioridade |
| `secret_ref` | Referência ao segredo |
| `created_at`, `updated_at` | Datas de criação e atualização |

`secret_ref` é uma referência, não o conteúdo da credencial. Segredos não devem ser copiados para documentação, logs ou relatórios.

## 6. Índices físicos conhecidos no banco principal

Criados pelos módulos de persistência:

| Índice | Tabela e colunas | Finalidade |
|---|---|---|
| `idx_git_commits_date` | `git_commits(repo_id, authored_at DESC)` | Histórico de commits por data |
| `idx_git_commit_files_path` | `git_commit_files(repo_id, path)` | Busca por caminho |
| `idx_git_commits_subject` | `git_commits(repo_id, subject)` | Busca por assunto |
| `idx_provider_connections_enabled` | `provider_connections(enabled, priority DESC)` | Seleção/ordenação de conexões |
| `idx_code_symbols_name` | `code_symbols(repo_id, name)` | Busca de símbolos |
| `idx_code_calls_target` | `code_calls(repo_id, target_name)` | Busca de referências por alvo |
| `idx_logical_project_code` | `logical_indices(project_key, code)` | Consulta do catálogo por projeto/código |
| `idx_logical_nodes_index` | `logical_index_nodes(index_id)` | Nós associados a um índice |
| `idx_logical_nodes_path` | `logical_index_nodes(path)` | Busca de nós por caminho |
| `idx_logical_files_path` | `logical_index_files(path)` | Busca de associações por arquivo |
| `idx_logical_rel_from` | `logical_index_relations(from_index_id)` | Relações de saída |
| `idx_logical_rel_to` | `logical_index_relations(to_index_id)` | Relações de entrada |

Esses índices físicos são otimizações. Sua criação não equivale à criação de novos conceitos ou dados de conhecimento.

## 7. Índice de código — code_symbols

Arquivo: `src/system/symbols.rs`.

O módulo faz análise lexical conservadora de arquivos Rust. Não executa o código e não altera os arquivos analisados.

Esquema:

```sql
CREATE TABLE IF NOT EXISTS code_symbols (
    repo_id TEXT NOT NULL,
    path TEXT NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    line_start INTEGER NOT NULL,
    line_end INTEGER NOT NULL,
    PRIMARY KEY(repo_id, path, name, kind)
);
```

Tipos de declaração reconhecidos pelo analisador:

- `function`
- `struct`
- `enum`
- `trait`
- `type`
- `const`
- `static`
- `mod`

Campos:

| Campo | Função |
|---|---|
| `repo_id` | Identificador do projeto |
| `path` | Caminho relativo do arquivo |
| `name` | Nome da declaração |
| `kind` | Tipo da declaração |
| `line_start` | Linha inicial |
| `line_end` | Linha final |

O parser usa `tokenize()` e `parse_symbols()`. Ignora espaços, comentários de linha e bloco (inclusive aninhados), strings e literais de caracteres reconhecidos pelo tokenizer.

**Limitação:** não é um parser completo de Rust nem uma análise semântica baseada em AST. Não substitui compilador, resolução de nomes ou análise de tipos.

## 8. Referências de chamadas — code_calls

Também implementada em `src/system/symbols.rs`.

```sql
CREATE TABLE IF NOT EXISTS code_calls (
    repo_id TEXT NOT NULL,
    caller_path TEXT NOT NULL,
    caller_name TEXT NOT NULL,
    target_name TEXT NOT NULL,
    line INTEGER NOT NULL,
    PRIMARY KEY(repo_id, caller_path, caller_name, target_name, line)
);
```

| Campo | Função |
|---|---|
| `repo_id` | Projeto |
| `caller_path` | Arquivo da origem |
| `caller_name` | Função que contém a referência |
| `target_name` | Nome chamado |
| `line` | Linha da referência |

O analisador identifica nomes seguidos por parênteses e exclui uma lista de palavras e macros comuns. Isso é uma aproximação lexical.

Uma expressão como `objeto.salvar()` pode ser registrada como referência ao nome `salvar`, sem provar qual método foi resolvido. Chamadas de macros, métodos e funções homônimas podem gerar ambiguidades.

**Regra de uso:** `code_calls` é um índice de referências por nome, não um grafo semântico perfeito. Não deve, isoladamente, autorizar alterações complexas.

## 9. Construção, limites e reindexação de código

A função pública é:

```rust
pub fn index(workspace: &str)
```

O fluxo conhecido:

1. Canonicaliza o caminho do workspace.
2. Calcula SHA-256 do caminho para formar `repo_id`.
3. Percorre arquivos `.rs`.
4. Ignora diretórios `target`, `.git`, `node_modules` e `vendor`.
5. Analisa arquivos e extrai símbolos e referências.
6. Atualiza as tabelas em transação.
7. Retorna contagens e arquivos ignorados por tamanho.

Limites definidos:

```rust
const MAX_FILES: usize = 3000;
const MAX_BYTES: u64 = 1_000_000;
```

Arquivos acima de 1 MB são ignorados e relacionados no resultado. A coleta para ao atingir o limite de arquivos.

Antes de inserir os dados novos, o módulo remove os registros derivados daquele `repo_id`:

```sql
DELETE FROM code_symbols WHERE repo_id = ?1;
DELETE FROM code_calls WHERE repo_id = ?1;
```

A operação é feita dentro de uma transação. Ela reconstrói somente os índices de código daquele repositório.

**Não significa apagar:** histórico de conversas, Git, provedores, índices §, árvores, informações manuais ou bancos independentes.

## 10. Análise de impacto e símbolos alterados

### 10.1. impact()

`impact(workspace, path)` consulta símbolos encontrados no arquivo e referências externas aos seus nomes. Pode ajudar a identificar chamadores potenciais e áreas que merecem revisão.

O limite observado é de até 300 registros de chamadores por consulta de nome.

Como a busca é por nome, resultados podem ser ambíguos quando funções diferentes compartilham o mesmo nome em módulos distintos.

### 10.2. changed_symbols()

`changed_symbols(workspace, path)` relaciona o diff entre `HEAD^` e `HEAD` com os intervalos dos símbolos indexados.

O mecanismo usa intervalos de linhas novas do diff. Por isso:

- Remoções puras podem não aparecer como símbolos alterados.
- Símbolos removidos exigem comparação com informação anterior ou análise do diff completo.
- A indexação precisa estar atualizada em relação ao HEAD usado.
- Chamadores dos símbolos afetados exigem análise de impacto separada.

Para auditoria, combinar esse resultado com Git, snapshots anteriores, hashes de artefatos e inspeção do diff.

## 11. Catálogo lógico § — logical_indices

Arquivo: `src/indices.rs`.

O catálogo organiza conhecimento por projeto e código lógico. O esquema principal:

```sql
CREATE TABLE IF NOT EXISTS logical_indices (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_key TEXT NOT NULL,
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    classification TEXT NOT NULL DEFAULT 'system',
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT(datetime('now')),
    updated_at TEXT NOT NULL DEFAULT(datetime('now')),
    UNIQUE(project_key, code)
);
```

| Campo | Função |
|---|---|
| `id` | Identificador interno |
| `project_key` | Projeto |
| `code` | Código § normalizado |
| `name` | Nome da área |
| `classification` | Classificação, padrão `system` |
| `description` | Descrição |
| `created_at` | Criação |
| `updated_at` | Atualização |

A combinação `project_key + code` é única. O mesmo código pode existir em projetos diferentes.

### 11.1. logical_index_files

```sql
CREATE TABLE IF NOT EXISTS logical_index_files (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    index_id INTEGER NOT NULL REFERENCES logical_indices(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'member',
    source_tree TEXT,
    source_node_id INTEGER,
    UNIQUE(index_id, path)
);
```

Associa arquivos a índices lógicos. A unicidade é por `index_id + path`, permitindo que o mesmo arquivo participe de vários índices.

### 11.2. logical_index_nodes

```sql
CREATE TABLE IF NOT EXISTS logical_index_nodes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    index_id INTEGER NOT NULL REFERENCES logical_indices(id) ON DELETE CASCADE,
    tree_name TEXT NOT NULL,
    tree_node_id INTEGER NOT NULL,
    path TEXT,
    UNIQUE(tree_name, tree_node_id)
);
```

Associa um índice lógico a um nó de uma árvore. A restrição única atual é `tree_name + tree_node_id`; portanto, um mesmo nó não pode ser associado a vários índices por esta tabela no esquema atual.

### 11.3. logical_index_relations

```sql
CREATE TABLE IF NOT EXISTS logical_index_relations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_key TEXT NOT NULL,
    from_index_id INTEGER NOT NULL REFERENCES logical_indices(id) ON DELETE CASCADE,
    to_index_id INTEGER NOT NULL REFERENCES logical_indices(id) ON DELETE CASCADE,
    relation TEXT NOT NULL CHECK(
        relation IN ('contains','includes','calls','depends_on','coexists')
    ),
    label TEXT,
    UNIQUE(from_index_id, to_index_id, relation),
    CHECK(from_index_id <> to_index_id)
);
```

Tipos de relação aceitos:

- `contains`
- `includes`
- `calls`
- `depends_on`
- `coexists`

A tabela guarda a relação dirigida entre dois índices, com projeto e rótulo opcional. A restrição impede autorrelação e duplicidade da mesma relação entre o mesmo par.

### 11.4. Hierarquia e relações não são a mesma coisa

A hierarquia § organiza o conhecimento. As relações descrevem conexões funcionais ou conceituais entre áreas.

Exemplo ilustrativo:

```text
§ 2.1 — Missões
    depends_on → § 1.1 — Memória
    calls       → § 2.3 — Sentinela

§ 2.3 — Sentinela
    depends_on → § 1.2 — Inteligência
```

Um índice não representa necessariamente uma pasta. Um arquivo pode pertencer a mais de um índice e uma área pode reunir arquivos de diferentes diretórios.

**Princípio:** mover ou renomear um arquivo não deve apagar automaticamente seu significado lógico. As associações precisam ser reconciliadas, não descartadas indiscriminadamente.

## 12. Árvores de conhecimento — trees/*.sqlite

Arquivo: `src/system/tree.rs`.

Cada árvore é um banco independente, cujo nome é validado antes de abrir o arquivo. O diretório é criado quando necessário. A conexão ativa WAL e chaves estrangeiras.

### 12.1. tree_nodes

```sql
CREATE TABLE IF NOT EXISTS tree_nodes (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL DEFAULT '',
    path TEXT UNIQUE,
    node_type TEXT NOT NULL DEFAULT 'file'
        CHECK(node_type IN ('file','directory')),
    emoji TEXT,
    parent_id INTEGER,
    shape TEXT NOT NULL DEFAULT 'Archives',
    x REAL NOT NULL DEFAULT 0,
    y REAL NOT NULL DEFAULT 0,
    w REAL NOT NULL DEFAULT 220,
    h REAL NOT NULL DEFAULT 105,
    color TEXT NOT NULL DEFAULT '',
    idx TEXT NOT NULL DEFAULT '[]',
    link TEXT,
    status TEXT NOT NULL DEFAULT 'em andamento',
    percent INTEGER NOT NULL DEFAULT 0,
    note TEXT NOT NULL DEFAULT ''
);
```

Os nós representam arquivos ou diretórios e armazenam também dados de visualização, classificação textual, status, progresso, notas e vínculo opcional.

Observações importantes:

- `path` é único quando não nulo.
- `parent_id` representa a organização hierárquica dos nós; o esquema apresentado não declara chave estrangeira para esse campo.
- `idx` é texto com padrão `[]`, usado pelo editor da árvore. Não é a tabela `logical_indices`.
- A coluna `link` e colunas de status/progresso/notas são adicionadas por migrações a bancos antigos quando ausentes.

### 12.2. tree_arrows

```sql
CREATE TABLE IF NOT EXISTS tree_arrows (
    id INTEGER PRIMARY KEY,
    from_node_id INTEGER NOT NULL REFERENCES tree_nodes(id) ON DELETE CASCADE,
    to_node_id INTEGER NOT NULL REFERENCES tree_nodes(id) ON DELETE CASCADE,
    arrow_type TEXT NOT NULL DEFAULT 'depends_on'
        CHECK(arrow_type IN ('contains','includes','calls','depends_on','coexists')),
    label TEXT,
    UNIQUE(from_node_id, to_node_id, arrow_type)
);
```

Armazena relações dirigidas entre nós. As relações apontam para `tree_nodes` e são removidas em cascata quando o nó referenciado é removido.

### 12.3. tree_functions

```sql
CREATE TABLE IF NOT EXISTS tree_functions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    node_id INTEGER NOT NULL REFERENCES tree_nodes(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    signature TEXT,
    language TEXT,
    status TEXT NOT NULL DEFAULT 'exists'
        CHECK(status IN ('exists','missing')),
    summary TEXT,
    UNIQUE(node_id, name)
);
```

Registra funções associadas a nós, com assinatura, linguagem, estado e resumo.

### 12.4. tree_meta

```sql
CREATE TABLE IF NOT EXISTS tree_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
```

Armazena metadados chave/valor da árvore.

### 12.5. Índices físicos das árvores

```sql
CREATE INDEX idx_tree_arrows_from ON tree_arrows(from_node_id);
CREATE INDEX idx_tree_arrows_to ON tree_arrows(to_node_id);
CREATE INDEX idx_tree_functions_node ON tree_functions(node_id);
CREATE INDEX idx_tree_nodes_parent ON tree_nodes(parent_id);
```

O código também contém migração de `tree_arrows` para incluir `coexists` no CHECK, preservando IDs, endpoints, tipos e rótulos. Migrações adicionam colunas ausentes em bancos antigos.

## 13. Relação entre índices lógicos e árvores

São duas camadas distintas:

| Estrutura | O que representa |
|---|---|
| `logical_indices` | Catálogo de áreas e classificação § |
| `logical_index_files` | Arquivos associados a áreas lógicas |
| `logical_index_nodes` | Associação entre catálogo e nós de árvores |
| `logical_index_relations` | Relações entre áreas lógicas |
| `tree_nodes` | Elementos da árvore |
| `tree_arrows` | Relações entre elementos da árvore |
| `tree_functions` | Funções associadas a nós |
| `tree_meta` | Metadados da árvore |
| `tree_nodes.idx` | Campo textual do nó |

O catálogo lógico conecta conhecimento entre arquivos e árvores, mas não substitui o conteúdo dos bancos das árvores.

As árvores podem conter organização e dados manuais. Esses dados devem ser preservados em reindexações automáticas do código.

## 14. Sentinela, missões e continuidade

A Sentinela utiliza o banco principal e mantém estruturas próprias, documentadas em `docs/SENTINELA-ARQUITETURA.md`.

Tabelas identificadas nessa documentação:

- `sentinel_missions`: sessões de observação, estado, objetivo, tarefa e executor.
- `sentinel_events`: eventos e chamadas de ferramentas observadas.
- `sentinel_artifacts`: caminhos, operações, hashes e validações.
- `sentinel_proposals`: propostas de análise associadas a evidências.
- `sentinel_settings`: configurações do runtime local.
- `work_tasks`: tarefas de trabalho.
- `work_task_status_history`: transições de estado.
- `work_task_handoffs`: snapshots de continuidade.

As missões registram provedor e modelo executor. A Sentinela observa e correlaciona evidências; o Grifo continua responsável por planejar, distribuir e decidir.

A auditoria deve combinar evidências independentes:

- Arquivos e hashes observados pelo runner.
- Git e diffs.
- Símbolos indexados.
- Referências de chamadas.
- Índices lógicos §.
- Nós e relações das árvores.
- Resultados de testes e verificações determinísticas.

A Sentinela não deve interpretar uma referência lexical como prova semântica nem tratar relato da IA executora como evidência suficiente.

## 15. Modelo de conhecimento integrado

Visão conceitual:

```text
                         GRIFO AGENT
                              |
                    Inteligência / Orquestração
                              |
                      Camada de persistência
                              |
                +-------------+-------------+
                |             |             |
           grifo.sqlite3  projects.sqlite3  tasks.sqlite3
                |
      +---------+----------+-----------------------+
      |         |          |          |            |
   Histórico   Git     Provedores  Símbolos    Índices §
      |         |          |          |            |
 chat_history commits provider_  code_symbols logical_indices
             commit_files connections code_calls logical_index_*
                                                    |
                                             trees/*.sqlite
                                                    |
                                      tree_nodes / tree_arrows /
                                      tree_functions / tree_meta

                Sentinela / Missões / Eventos / Artefatos
                              |
                   Auditoria e continuidade
                              |
                       Decisões do Grifo
```

O desenho é conceitual. Não afirma que todos os bancos possuam chaves estrangeiras entre si. Cada relação deve ser confirmada pelo esquema e pelo código que a implementa.

## 16. Regras de preservação e segurança

1. Não apagar o banco principal para reconstruir índices de código.
2. Não apagar bancos de árvores durante reindexação.
3. Não confundir dados derivados com memória permanente.
4. Não apagar arquivos WAL/SHM enquanto o banco estiver em uso.
5. Usar transações em atualizações relacionadas.
6. Respeitar chaves estrangeiras e restrições UNIQUE/CHECK.
7. Preservar informações manuais das árvores.
8. Fazer backup antes de migrações estruturais.
9. Registrar versão e finalidade das migrações.
10. Não assumir que arquivos listados no inventário possuem um esquema conhecido.
11. Não alterar tabelas desconhecidas sem inspecionar seu módulo de persistência.
12. Não armazenar segredos em texto claro na documentação, logs ou relatórios.
13. Validar caminhos e identidade do projeto antes de associar arquivos.
14. Tratar referências lexicais como evidências aproximadas, não como resolução semântica.

## 17. Estratégia de evolução da camada de dados

### Etapa 1 — Inventário completo

Inspecionar todos os módulos que abrem ou modificam SQLite e registrar:

- Arquivos de banco.
- Tabelas e colunas.
- Tipos e valores padrão.
- Chaves primárias e estrangeiras.
- Restrições CHECK e UNIQUE.
- Índices físicos.
- Migrações e versões.
- Funções de leitura, escrita e exclusão.

### Etapa 2 — Integridade e backup

Adicionar ou consolidar verificações de:

- `PRAGMA integrity_check`.
- `PRAGMA foreign_key_check`.
- Consistência de associações entre índices e árvores.
- Registros órfãos.
- Compatibilidade de versões de esquema.
- Backup consistente antes de migrações.

### Etapa 3 — Consultas de conhecimento

Permitir recuperação contextual por:

- Projeto e workspace.
- Índice lógico §.
- Arquivo e símbolo.
- Chamadas e impacto.
- Árvore, nó e relação.
- Missão, evento e artefato.
- Histórico Git.

### Etapa 4 — Auditoria integrada

Correlacionar alterações reais com símbolos, relações, índices lógicos e árvores, mantendo a distinção entre evidência observada, inferência e informação manual.

### Etapa 5 — Memória compartilhada entre IAs

Permitir que diferentes modelos consultem o mesmo estado persistente, recebam pacotes de continuidade e retomem missões sem repetir trabalho já comprovadamente concluído.

## 18. Inventário de confirmação

| Componente | Situação nesta documentação |
|---|---|
| Caminhos e nomes dos bancos | Confirmados em `storage/paths.rs` |
| Inventário de bancos existentes | Implementação de listagem confirmada |
| `chat_history` | Esquema confirmado em `database.rs` |
| Tabelas Git | Esquemas confirmados em `database.rs` |
| `provider_connections` | Esquema confirmado em `database.rs` |
| Índices físicos de histórico/provedores | Confirmados em `database.rs` |
| `code_symbols` e `code_calls` | Esquemas confirmados em `system/symbols.rs` |
| Índices físicos de símbolos/chamadas | Confirmados em `system/symbols.rs` |
| `logical_indices` | Esquema confirmado em `indices.rs` |
| `logical_index_files` | Esquema confirmado em `indices.rs` |
| `logical_index_nodes` | Esquema confirmado em `indices.rs` |
| `logical_index_relations` | Esquema confirmado em `indices.rs` |
| Esquema das árvores | Confirmado em `system/tree.rs` |
| Migrações das árvores | Mecanismos identificados em `system/tree.rs` |
| Tabelas da Sentinela e tarefas | Identificadas na documentação de arquitetura; inventariar DDL e migrações no código |
| Esquema de `projects.sqlite3` | Pendente de inspeção |
| Esquema de `tasks.sqlite3` | Pendente de inspeção |
| Inventário global de migrações | Pendente |
| Relações entre todos os bancos | Pendente de inspeção; não presumir FKs entre arquivos |

## 19. Princípio arquitetural

O Grifo não deve conhecer um projeto apenas pela localização de seus arquivos. Deve conhecer o que cada parte significa, onde está implementada, a quais responsabilidades pertence, como se relaciona com outras partes, quais alterações sofreu e qual trabalho ainda falta.

- Índices de código descrevem declarações e referências encontradas na implementação.
- Índices lógicos § organizam significado e responsabilidade.
- Árvores preservam conhecimento estruturado e relações entre nós.
- Git registra a evolução do código.
- Histórico e tarefas preservam continuidade.
- Sentinela registra observações e evidências.
- Grifo integra essas fontes e decide os próximos passos.

**A força do Grifo Agent está na combinação entre inteligência, memória persistente, organização lógica e conhecimento verificável do próprio projeto. A camada de databases é infraestrutura fundamental dessa inteligência.**

## 20. Separação entre código, dados ativos e histórico

O projeto mantém três áreas distintas:

1. **Raiz do repositório:** código-fonte e recursos de desenvolvimento. Bancos operacionais não devem nascer diretamente nesta raiz.
2. **`Database/`:** bancos SQLite ativos, árvores, backups, registro e documentação TXT gerada pela Database Intelligence.
3. **`Documentos/GrifoAgente/NomeDoProjeto/`:** histórico de conversas, contextos enviados e registros antigos mantidos por `src/history_memory.rs`.

O histórico em Documentos fica fora do diretório operacional. Consultá-lo não significa que suas informações sejam atuais nem concede permissão de escrita. As IAs devem verificar decisões antigas contra o estado atual do código e dos bancos.

Workspaces também podem ter uma pasta própria `Database/`. A função `database_intelligence::refresh_project_databases(workspace)` inspeciona e documenta esses bancos sem mesclá-los aos bancos centrais. A integração automática dessa função ao ciclo de vida de workspaces permanece como etapa posterior.

A migração do antigo caminho padrão `GrifoAgente/` para `Database/` é protegida pela política de backup verificado de `storage::startup`. Bancos principais, catálogo de projetos, fila de tarefas e árvores são migrados sem sobrescrever destinos existentes. Se o backup não for seguro, a migração é bloqueada. O diretório de histórico em Documentos não participa dessa migração.

A documentação detalhada e as regras de acesso estão em [DATABASE-INTELLIGENCE.md](DATABASE-INTELLIGENCE.md).

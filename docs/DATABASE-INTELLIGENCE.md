# Database Intelligence — organização, inventário e segurança

## Objetivo

A camada Database Intelligence permite ao Grifo identificar os bancos SQLite existentes, inspecionar seus esquemas e produzir documentação TXT ao lado dos bancos. O esquema real do SQLite é a fonte técnica de verdade; os TXT são relatórios derivados, regeneráveis e não substituem o banco.

## As três áreas do projeto

### 1. Raiz do repositório

A raiz contém código-fonte, configuração de compilação, documentação de desenvolvimento e recursos necessários para construir e executar o Grifo Agent. Bancos operacionais não devem ser criados diretamente nessa raiz.

### 2. Dados ativos — `Database/`

Caminho padrão relativo ao diretório de trabalho:

```text
GrifoAgente/
└── Database/
    ├── grifo.sqlite3
    ├── projects.sqlite3
    ├── tasks.sqlite3
    ├── trees/
    │   └── *.sqlite
    ├── backups/
    │   └── AAAAMMDDTHHMMSSZ/
    ├── DATABASE-REGISTRY.txt
    ├── DATABASE-RULES.txt
    ├── DATABASE-grifo.txt
    ├── DATABASE-projects.txt
    ├── DATABASE-tasks.txt
    └── DATABASE-<nome-da-arvore>.txt
```

Os arquivos de banco só aparecem quando o respectivo módulo os inicializa ou cria. Os TXT são gerados pela Database Intelligence durante a inicialização, depois que os módulos de persistência são inicializados. O diretório é privado no Linux (permissão 0700) e os relatórios gerados recebem permissão 0600.

`GRIFO_DATA_DIR` continua permitindo escolher outro diretório de dados. Quando definida, ela prevalece sobre o caminho padrão.

### 3. Histórico — `Documentos/GrifoAgente/NomeDoProjeto/`

O módulo `src/history_memory.rs` já mantém arquivos históricos fora do workspace, usando `XDG_DOCUMENTS_DIR` quando disponível e, caso contrário, `~/Documentos`.

Estrutura funcional já utilizada:

```text
Documentos/
└── GrifoAgente/
    └── NomeDoProjeto/
        ├── Historico/
        │   └── Conversas/
        ├── Contextos/
        │   └── Contextos_Enviados/
        └── ...
```

Essa área guarda registros antigos, conversas arquivadas e auditorias de contexto. Ela não é um diretório de bancos operacionais. O histórico é evidência do que foi registrado, não prova de que uma afirmação continua verdadeira.

## Bancos particulares de cada projeto

Um workspace pode manter seus próprios bancos em:

```text
<workspace>/
└── Database/
    ├── projeto.sqlite3
    ├── DATABASE-REGISTRY.txt
    ├── DATABASE-RULES.txt
    └── DATABASE-projeto.txt
```

A função pública `database_intelligence::refresh_project_databases(workspace)` inspeciona essa pasta e gera os relatórios ao lado dos bancos. Ela não mescla os dados com o banco central. A integração automática desse refresh ao ciclo de abertura/seleção de cada workspace é uma etapa posterior; a função já está disponível para esse ponto de integração.

## Migração do caminho antigo

Antes, o caminho padrão era `GrifoAgente/` e, na revisão seguinte, `GrifoAgente/Database/`. Agora é `Database/` (raiz do repositório). Bancos que já estejam em `GrifoAgente/Database/` não são lidos nem movidos automaticamente; `GRIFO_DATA_DIR=GrifoAgente/Database` continua usando-os.

Na inicialização, o Grifo identifica bancos e arquivos legados na pasta antiga. A migração dos bancos principais, catálogo de projetos, fila de tarefas, árvores e arquivos de configuração só é permitida depois de backup completo e verificado, conforme a política existente de `storage::startup`.

- Se o backup for verificado, os arquivos legados elegíveis são movidos sem sobrescrever destinos existentes.
- Se o backup falhar ou ficar incompleto, a migração é bloqueada e o Grifo entra em modo degradado.
- Dados que não forem reconhecidos pela migração permanecem no local antigo.
- O conteúdo de `Documentos/GrifoAgente/` não é movido nem apagado por essa migração.
- A pasta antiga de backups não é apagada automaticamente.

## O que a Database Intelligence faz

Implementação: `src/database_intelligence.rs`.

- Percorre o diretório central de dados em busca de arquivos SQLite.
- Ignora a pasta `backups/` ao produzir o inventário operacional.
- Abre cada banco inspecionado em modo SQLite somente leitura.
- Registra `PRAGMA user_version` e `PRAGMA integrity_check`.
- Lista objetos de esquema e SQL de criação.
- Lista colunas, tipos, nulabilidade, valores padrão e chaves primárias.
- Registra chaves estrangeiras encontradas.
- Gera um registro global e um TXT por banco.
- Oferece refresh separado para a pasta `Database/` de um workspace.

A inspeção não executa migrações, não cria tabelas e não grava no banco inspecionado.

## Regras de segurança para IAs

1. Identificar banco, caminho, projeto, finalidade e responsável antes de consultar ou alterar.
2. Banco desconhecido ou histórico começa em somente leitura.
3. A documentação TXT ajuda a compreender o banco, mas o esquema real prevalece.
4. Histórico não é estado atual: verificar fatos e decisões no código, banco operacional e Git.
5. Consultar histórico não concede permissão para modificá-lo.
6. Nenhuma IA pode executar migração ou exclusão estrutural sem autorização e backup verificado.
7. Não apagar arquivos `-wal` ou `-shm` enquanto o SQLite estiver em uso.
8. Não misturar bancos de projetos diferentes sem relação explícita.
9. Distinguir memória permanente, registros históricos e índices derivados reconstruíveis.
10. Registrar fatos observados, inferências, propostas e decisões confirmadas como categorias diferentes.

## Limites atuais

A implementação inicial documenta e inspeciona bancos; não é ainda um sistema geral de autorização SQL nem um executor autônomo de migrações. O esquema de cada banco deve ser inspecionado no próprio arquivo. A atualização automática dos TXT de bancos de workspace depende de integrar `refresh_project_databases` ao ciclo de vida do workspace.

## Arquivos de implementação relacionados

- `src/database_intelligence.rs`
- `src/storage/paths.rs`
- `src/storage/startup.rs`
- `src/storage/backup.rs`
- `src/history_memory.rs`
- `docs/DATABASES-ARQUITETURA.md`

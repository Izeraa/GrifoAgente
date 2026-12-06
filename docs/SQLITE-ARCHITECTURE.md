# Arquitetura SQLite

## Bancos existentes

| Banco | Onde | Responsável | Conteúdo |
|---|---|---|---|
| `grifo.sqlite3` | raiz | `database.rs` | `chat_history(id, role, content, …)`; só as últimas 60 mensagens são lidas |
| `trees/<nome>.sqlite` | pasta `trees/` | `tree.rs` | Um banco por **subprojeto** (cada aba/página do editor) |
| `handoff/` | — | — | **Planejado**, não existe |

Não há dados duplicados entre o histórico e a Árvore. **Os bancos não foram fundidos**, e nenhuma fusão é recomendada agora.

## Esquema de `trees/<nome>.sqlite`

- `tree_nodes`: `id`, `name`, `path` (único, pode ser nulo), `node_type` (`file`/`directory`), `emoji`, `parent_id`, `shape`, `x y w h` (posição e tamanho no editor), `color`, `idx` (JSON com Indice1–5, o código §), `link` (subprojeto vinculado), `status` (`em andamento`/`concluido`), `percent`, `note` (descrição).
- `tree_arrows`: `id`, `from_node_id`, `to_node_id`, `arrow_type` (`contains`, `includes`, `calls`, `depends_on`, `coexists`), `label`; único por (origem, destino, tipo). A relação `coexists` é simétrica: A coexiste com B e B coexiste com A; o banco normaliza os IDs para evitar duplicatas e o editor desenha pontas nos dois lados. Índices em `from_node_id` e `to_node_id` aceleram consultas de entrada e saída.
- `tree_functions`: `id`, `node_id`, `name`, `signature`, `language`, `status` (`exists`/`missing`), `summary`; único por (nó, nome). A layer **Text** do desenho é a vista em texto desta tabela (uma linha por função; `✗` no início = `missing`).
- `tree_meta`: `key`/`value`; a chave `meta` guarda JSON com traçado das setas, zoom/posição, `prefix` (código do subprojeto pai) e `parent` (nome da página pai).

## Representações visuais\n\nA interface oferece duas vistas sobre os mesmos registros: a árvore preserva a disposição hierárquica e a visão de grafo organiza temporariamente os nós conforme as conexões registradas em `tree_arrows`. A alternância não cria tabelas ou bancos adicionais e restaura a disposição anterior ao voltar para a árvore. Os comandos de entrada e saída destacam as arestas direcionais relacionadas ao nó selecionado; `coexists` aparece nos dois sentidos.\n\n## Níveis e páginas

Indice1 = projeto, Indice2 = subprojeto, e assim até Indice5. Cada elemento guarda no máximo cinco posições de índice (`idx` é persistido como JSON), preservando a estrutura de índices e subíndices sem ultrapassar os cinco níveis disponíveis no elemento. Um nó de pasta pode ter `link` para outro `.sqlite`; a página vinculada continua a numeração a partir do `prefix`.

## Inicialização e migração

- Cada abertura usa WAL, `foreign_keys=ON`, `busy_timeout` de 5 s e `CREATE TABLE IF NOT EXISTS`.
- Bancos criados antes das colunas `link`, `status`, `percent`, `note` e `summary` ganham-nas por `ALTER TABLE` automático em `open()`.
- Bancos antigos também migram `tree_arrows` para aceitar `coexists`, copiando as relações existentes antes de substituir a tabela; os índices de entrada/saída são criados automaticamente.
- A migração preserva os registros de setas existentes, mas deve ser validada com `cargo check` e uma cópia de banco real antes de usar em produção. Faça backup antes.
- Gravar a árvore (`PUT`) é transacional: nós que continuam existindo mantêm as funções; nós removidos levam as suas junto (`ON DELETE CASCADE`).
- A varredura de pasta só cria nós novos e atualiza `parent_id` dos existentes: **não apaga notas, descrições nem funções**.

## Backup

Com o servidor parado, copie `grifo.sqlite3` e `trees/*.sqlite` (os arquivos `-wal`/`-shm` vêm junto se existirem), ou use `sqlite3 arquivo ".backup destino"`. Não há rotina automática de backup.

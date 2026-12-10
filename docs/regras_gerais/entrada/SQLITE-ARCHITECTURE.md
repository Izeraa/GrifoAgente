# Arquitetura SQLite

## Bancos existentes

| Banco | Onde | Responsável | Conteúdo |
|---|---|---|---|
| `grifo.sqlite3` | raiz | `database.rs` | `chat_history(id, role, content, …)`; só as últimas 60 mensagens são lidas |
| `trees/<nome>.sqlite` | pasta `trees/` | `system/tree.rs` | Um banco por **subprojeto** (cada aba/página do editor) |
| `handoff/` | — | — | **Planejado**, não existe |

Não há dados duplicados entre o histórico e a Árvore. **Os bancos não foram fundidos**, e nenhuma fusão é recomendada agora.

## Esquema de `trees/<nome>.sqlite`

- `tree_nodes`: `id`, `name`, `path` (único, pode ser nulo), `node_type` (`file`/`directory`), `emoji`, `parent_id`, `shape`, `x y w h` (posição e tamanho no editor), `color`, `idx` (JSON com até cinco segmentos do índice §), `link` (subprojeto vinculado), `status` (`em andamento`/`concluido`), `percent`, `note` (descrição).
- `tree_arrows`: `id`, `from_node_id`, `to_node_id`, `arrow_type` (`contains`, `includes`, `calls`, `depends_on`, `coexists`), `label`; único por (origem, destino, tipo). A relação `coexists` é simétrica: A coexiste com B e B coexiste com A; o banco normaliza os IDs para evitar duplicatas e o editor desenha pontas nos dois lados. Índices em `from_node_id` e `to_node_id` aceleram consultas de entrada e saída.
- `tree_functions`: `id`, `node_id`, `name`, `signature`, `language`, `status` (`exists`/`missing`), `summary`; único por (nó, nome). A layer **Text** do desenho é a vista em texto desta tabela (uma linha por função; `✗` no início = `missing`).
- `tree_meta`: `key`/`value`; a chave `meta` guarda JSON com traçado das setas, zoom/posição, `prefix` (código do subprojeto pai) e `parent` (nome da página pai).

## Representações visuais

A interface oferece duas vistas sobre os mesmos registros: a árvore preserva a disposição hierárquica e a visão de grafo organiza temporariamente os nós conforme as conexões registradas em `tree_arrows`. A alternância não cria tabelas ou bancos adicionais e restaura a disposição anterior ao voltar para a árvore. Os comandos de entrada e saída destacam as arestas direcionais relacionadas ao nó selecionado; `coexists` aparece nos dois sentidos.

## Índices §: hierarquia e conjuntos

O símbolo `§` identifica um endereço hierárquico. Cada segmento separado por ponto acrescenta uma posição ou nível à localização do elemento. O segmento final `.0` marca a entrada de um conjunto/recipiente (por exemplo, uma pasta); os elementos dentro dele recebem posições como `.1`, `.2` etc. O agrupamento também pode ser lógico — seção ou parágrafo — e não precisa corresponder a uma pasta física.

Exemplo conceitual:

```text
§ 1       elemento/pasta de referência
§ 1.1.0   conjunto contido em § 1
§ 1.1.1   primeiro elemento dentro do conjunto
§ 1.1.2   segundo elemento dentro do conjunto
§ 1.2     outro elemento no nível de § 1
§ 1.3     outro elemento no nível de § 1
```

A numeração indica posição estrutural, **não relação semântica**. Elementos vizinhos ou irmãos não são automaticamente relacionados. Relações de conteúdo, dependência, chamada, inclusão ou coexistência devem ser registradas explicitamente em `tree_arrows`.

A mesma estrutura pode organizar projetos de software, apostilas, matérias, capítulos, assuntos, subassuntos e agrupamentos menores. Índice, classificação do elemento, relações e profundidade/complexidade (cavalos ♘) são dimensões diferentes. A explicação completa, incluindo regras, exemplos e limites atuais, está em [INDICES-E-ESTRUTURA-HIERARQUICA.md](INDICES-E-ESTRUTURA-HIERARQUICA.md).

## Limite técnico atual

O campo `idx` e o editor armazenam no máximo cinco segmentos por nó (Indice1–Indice5). Esse é um limite da implementação atual, não um limite conceitual da árvore. A varredura atual cria `.0` para diretórios físicos; agrupamentos lógicos como parágrafos ainda dependem de representação explícita no editor. A truncagem para cinco segmentos não cria automaticamente um novo mapa SQLite: um vínculo `link` precisa ser registrado.

## Inicialização e migração

- Cada abertura usa WAL, `foreign_keys=ON`, `busy_timeout` de 5 s e `CREATE TABLE IF NOT EXISTS`.
- Bancos criados antes das colunas `link`, `status`, `percent`, `note` e `summary` ganham-nas por `ALTER TABLE` automático em `open()`.
- Bancos antigos também migram `tree_arrows` para aceitar `coexists`, copiando as relações existentes antes de substituir a tabela; os índices de entrada/saída são criados automaticamente.
- A migração preserva os registros de setas existentes, mas deve ser validada com `cargo check` e uma cópia de banco real antes de usar em produção. Faça backup antes.
- Gravar a árvore (`PUT`) é transacional: nós que continuam existindo mantêm as funções; nós removidos levam as suas junto (`ON DELETE CASCADE`).
- A varredura de pasta só cria nós novos e atualiza `parent_id` dos existentes: **não apaga notas, descrições nem funções**.

## Backup

Com o servidor parado, copie `grifo.sqlite3` e `trees/*.sqlite` (os arquivos `-wal`/`-shm` vêm junto se existirem), ou use `sqlite3 arquivo ".backup destino"`. Não há rotina automática de backup.

# Modos de chat DIF e LEGO

**Status:** implementados (v1) como módulos independentes em `src/modes/`. Substituem as notas
exploratórias "Modo DIF" e "Modo LEGO", que descreviam apenas a ideia.

Ambos seguem a mesma divisão de trabalho: a **IA externa** raciocina e decide; o **Grifo** executa a
parte mecânica de forma determinística (sem IA dentro) e **recusa em vez de adivinhar**.

## Módulos

| Arquivo | Responsabilidade |
|---|---|
| `modes/units.rs` | Divide um texto em unidades numeradas, **sem perdas** (concatenar devolve os mesmos bytes). Heurística independente de linguagem: nova unidade após linhas em branco quando a próxima linha começa na coluna 0 e não é `}`/`)`/`]`. |
| `modes/dif.rs` | Motor de patches estruturados + mapa numerado. |
| `modes/lego.rs` | Loja SQLite de blocos (ID permanente, posição mutável) + importador/exportador. |
| `modes/fileio.rs` | Leitura na pasta autorizada e gravação atômica com backup. |
| `modes/tools.rs` | Ferramentas de IA, expostas só no modo correspondente. |
| `modes/routes.rs` | Rotas HTTP. |
| `modes/mod.rs` | `ChatMode` (`guided`/`free`/`dif`/`lego`) e instruções de prompt de cada modo. |

## Modo DIF

1. `dif_map` (ou `GET /api/dif/map?path=`): arquivo como unidades `{n, hash, label, lines}` + `file_hash`.
2. `dif_apply` (ou `POST /api/dif/apply`): `{path, file_hash, ops, dry_run, write}`.
   Operações: `insert_after`, `insert_before`, `replace`, `delete` (apontam `at:{n,hash}`),
   `insert_start`, `insert_end`.

Garantias:
- Todas as referências valem para a numeração **original** do mapa (sem renumeração no meio do patch).
- `file_hash` e o hash de cada unidade referenciada precisam bater; senão nada é gravado.
- Tudo-ou-nada; conflitos (`replace`+`delete` na mesma unidade) são recusados.
- Unidades não mencionadas permanecem idênticas byte a byte; `replace` preserva o espaçamento.
- CRLF e ausência de quebra de linha final são preservados.
- Gravação atômica com backup `<arquivo>.bak.<carimbo>`; `dry_run` simula sem escrever.
- Limites: 100 operações por patch, 100 KB por conteúdo, 200 KB por arquivo.

## Modo LEGO

Lojas em `Database/lego/<nome>.sqlite` (`lego_blocks`, `lego_meta`, `user_version=1`; bancos de outra
versão/esquema são recusados sem alteração). Ferramentas `lego_map`, `lego_get`, `lego_edit`
(`import`, `insert`, `update`, `move`, `delete`, `export`) e rotas `GET /api/lego`,
`GET /api/lego/{nome}/map`, `GET /api/lego/{nome}/blocks/{id}`, `POST /api/lego/{nome}/edit`.

- Blocos são referenciados pelo **ID** (nunca muda); a posição (1..N) muda ao inserir/mover/remover.
- `import` seguido de `export` devolve o arquivo **idêntico byte a byte**; o exportador não insere separadores.
- `update`/`delete` exigem o hash do bloco visto no mapa.
- Blocos novos terminam em quebra de linha por padrão (`ensure_newline:false` grava literalmente).
- O mapa não traz conteúdo: a IA pede só os blocos de que precisa (`lego_get`), reduzindo tokens.
- Registrado no catálogo (`lego`, por workspace), no inventário e, portanto, nos backups.

## Integração com o chat

`mode: "dif" | "lego"` no `/api/chat`. Ambos usam o orçamento de contexto ampliado do modo livre e
recebem apenas as próprias ferramentas extras. Ferramentas continuam opt-in (configurações) e
gravar exige a escrita ligada. Em `/api/work-tasks`, `dif`/`lego` são gravados como `free`
(contrato `guided|free` do banco de tarefas, sem migração).

## Limites conhecidos

- A divisão em unidades é heurística (não é um parser). Se errar uma fronteira nada se perde, mas a
  inserção pode cair num ponto inesperado — use `dry_run` e confira o mapa.
- A permissão de escrita vem do cliente (como nas rotas `/api/fs/*`); ver auditoria de segurança.
- As unidades não usam a numeração § da Árvore nem o índice de símbolos; a ligação é trabalho futuro.
- DIF e LEGO são independentes: ainda não há patch DIF aplicado sobre blocos LEGO.
- A documentação por banco (`docs/verdades/Database/`) da família `lego` ainda não foi gerada
  (`scripts/gerar-verdades-database.py`).

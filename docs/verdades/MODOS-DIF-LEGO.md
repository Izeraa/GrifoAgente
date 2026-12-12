# Modos de chat DIF e LEGO

**Estado do código:** os dois modos estão implementados como módulos em `src/modes/`.
**Estado da documentação:** esta página descreve o comportamento observado no código; não afirma que
todas as integrações futuras estejam concluídas.

A divisão de trabalho é: a **IA externa** analisa e decide; o **Grifo** executa operações mecânicas
determinísticas e recusa referências inconsistentes. Os módulos não contêm uma IA própria.

## 1. Módulos

| Arquivo | Responsabilidade |
|---|---|
| `src/modes/units.rs` | Divide texto em unidades numeradas, preservando a concatenação byte a byte. Usa heurística independente de linguagem; não é parser. |
| `src/modes/dif.rs` | Gera mapas e aplica patches estruturados a arquivos. |
| `src/modes/lego.rs` | Mantém lojas SQLite de blocos, com ID permanente e posição mutável; importa e exporta arquivos. |
| `src/modes/fileio.rs` | Lê arquivos da pasta autorizada e grava atomicamente, criando backup quando substitui arquivo existente. |
| `src/modes/tools.rs` | Expõe ferramentas específicas de cada modo ao executor de IA. |
| `src/modes/routes.rs` | Expõe as rotas HTTP dos dois modos. |
| `src/modes/mod.rs` | Define `ChatMode` e os complementos de prompt de DIF e LEGO. |

## 2. Modo DIF

### Fluxo observado

1. A IA chama `dif_map` ou `GET /api/dif/map?path=`.
2. O Grifo lê o arquivo UTF-8 dentro da pasta autorizada e devolve `file_hash` e uma lista de unidades com número, hash curto, rótulo, primeira linha e quantidade de linhas.
3. A IA prepara um patch e chama `dif_apply` ou `POST /api/dif/apply`.
4. O Grifo confere o hash do arquivo e os hashes das unidades referenciadas, monta o resultado em memória e só grava quando a escrita está habilitada e `dry_run` é falso.

### Operações

- `insert_after` e `insert_before`: inserem conteúdo em relação a uma unidade referenciada.
- `replace`: substitui uma unidade.
- `delete`: remove uma unidade.
- `insert_start` e `insert_end`: inserem no início ou no fim sem referência a unidade.

As referências `{n, hash}` são resolvidas contra a numeração original do mapa. O patch não renumera unidades durante a aplicação.

### Garantias e limites

- O hash do arquivo e os hashes das unidades referenciadas precisam corresponder; divergência faz a operação ser recusada antes da gravação.
- O motor rejeita patch vazio, mais de 100 operações, conteúdo de operação acima de 100.000 bytes e conflitos de substituição/remoção sobre a mesma unidade.
- A aplicação é montada em memória antes da escrita. Unidades não alteradas são copiadas do texto original.
- A gravação real revalida o arquivo imediatamente antes de escrever e usa gravação atômica; se o destino já existe, cria backup `.bak.<carimbo>`.
- `dry_run=true` simula e não grava. A ausência de `write` habilitado também impede a gravação.
- O motor adapta o conteúdo inserido ao padrão LF/CRLF do arquivo. A heurística de unidades não compreende a sintaxe da linguagem.
- O arquivo é lido como UTF-8 e está sujeito ao limite definido pelo Sistema em `MAX_FILE_BYTES`; não confundir esse limite com o limite por operação.

## 3. Modo LEGO

### Estrutura da loja

Cada loja é um arquivo SQLite com as tabelas `lego_blocks` e `lego_meta`, e `PRAGMA user_version=1`.
O DDL proprietário está em `src/modes/lego.rs`. O trio de referência do schema v1 está em
`docs/verdades/Database/lego/_modelo-lego-v1+{sql,regras,FUNCOES}.txt`.

- `lego_blocks.id`: identidade permanente do bloco.
- `lego_blocks.position`: posição mutável, mantida em sequência de 1 a N.
- `lego_blocks.content`: conteúdo textual do bloco.
- `lego_meta`: metadados chave/valor; `source` registra o caminho textual do arquivo importado.

### Operações

- `import`: importa um arquivo da pasta autorizada. Uma loja não vazia só é substituída quando `replace=true`.
- `map`: retorna IDs, posições, rótulos, linhas, tamanho e hash, sem incluir o conteúdo completo.
- `get`: recupera o conteúdo de um bloco específico pelo ID.
- `insert`, `update`, `move` e `delete`: alteram blocos e/ou posições.
- `export`: concatena os blocos por posição e grava o arquivo na pasta autorizada.

O ID não muda ao mover um bloco. A posição muda ao inserir, mover ou remover blocos.
O exportador não insere separadores: importa seguido de exporta preserva os bytes do texto original,
desde que os blocos não tenham sido alterados.

### Conferência de conteúdo

`update` e `delete` aceitam um hash esperado. **No código atual, o hash é opcional**: se enviado,
precisa ter pelo menos 8 caracteres e corresponder ao prefixo do hash atual. Portanto, não afirmar
que essas operações sempre exigem hash. O mapa fornece o hash curto para que o cliente possa
enviá-lo como proteção contra edição baseada em conteúdo desatualizado.

Blocos novos e atualizados recebem quebra de linha final por padrão; `ensure_newline:false` desativa
esse comportamento e grava o conteúdo literalmente.

### Limites e proteção

- Máximo de 5.000 blocos por loja.
- Máximo de 200.000 bytes por bloco.
- A inicialização cria schema apenas quando o banco está vazio e `user_version=0`.
- Versões diferentes são recusadas sem migração automática.
- Quando `user_version=1`, a inicialização confere as colunas obrigatórias de
  `lego_blocks` e `lego_meta` e a presença do índice `idx_lego_blocks_position`. Se faltar
  qualquer elemento obrigatório, recusa a abertura sem tentar reparar ou alterar o banco.
- O módulo não configura explicitamente `busy_timeout`, `foreign_keys=ON` ou WAL.
- O caminho dos arquivos de loja é atualmente `Database/lego/<nome>.sqlite`, resolvido por
  `storage::paths::lego_store_path`. O catálogo declara o LEGO como `PerWorkspace`, mas o
  caminho implementado é global sob `data_dir()`; essa divergência precisa ser resolvida antes
  de afirmar isolamento físico por workspace ou mover lojas existentes.
- O inventário de backups inclui arquivos da pasta LEGO. Isso não significa que o banco seja
  reconstruível: o catálogo o marca como dado permanente.

## 4. Integração com o chat

- O chat aceita `mode: "dif"` e `mode: "lego"`.
- Cada modo recebe suas próprias ferramentas extras; os dois não compartilham automaticamente
  ferramentas entre si.
- DIF expõe `dif_map` e `dif_apply`. LEGO expõe `lego_map` e `lego_get`; `lego_edit` só é
  registrada quando a escrita está habilitada.
- Em ambos, a pasta de trabalho é a pasta autorizada do Sistema.
- O banco de tarefas mantém o contrato `guided|free`; `dif` e `lego` são normalizados para
  `free` ao criar tarefas, sem alterar o schema desse banco.

## 5. Testes existentes no código

Os módulos contêm testes unitários para divisão sem perdas, hashes, operações DIF, preservação de
IDs e posições LEGO, importação/exportação, limites, recusa de banco desconhecido, gravação atômica
e rotas HTTP. A existência desses testes não significa que tenham sido executados nesta atualização.
Consulte o resultado do GitHub Actions para o commit correspondente.

## 6. Limites e evoluções ainda não implementadas

- A divisão em unidades é heurística, não parser da linguagem. A inserção pode cair numa fronteira
  inesperada; conferir o mapa e usar `dry_run` quando necessário.
- As unidades DIF e os blocos LEGO ainda não estão integrados à numeração § da Árvore nem ao índice
  de símbolos.
- DIF e LEGO são independentes: não existe aplicação de patch DIF diretamente sobre blocos LEGO.
- O fluxo atual não implementa o contrato mais avançado de patch baseado em IDs estáveis da Tree,
  nem registra automaticamente patches aplicados/rejeitados/pendentes no Handoff.
- A abertura de bancos LEGO versão 1 agora confere as colunas obrigatórias de
  `lego_blocks` e `lego_meta`, além do índice `idx_lego_blocks_position`. Se a estrutura estiver
  incompleta, a abertura é recusada sem executar DDL corretivo. A validação verifica a estrutura
  mínima conhecida; não substitui uma auditoria de integridade de todos os dados de cada loja.
- O catálogo agora classifica LEGO como `Active`, coerente com o caminho global efetivamente
  implementado em `Database/lego/<nome>.sqlite`. Isso corrige a descrição falsa de
  `PerWorkspace`; não implementa isolamento por projeto nem migra lojas existentes.
- A ferramenta `lego_edit` agora descreve corretamente o hash como opcional em `update` e
  `delete`. Quando fornecido, ele ativa a proteção otimista contra edição concorrente; sem hash,
  essa proteção não é aplicada.
- A política de escrita das rotas ainda depende do campo recebido do cliente e permanece como
  pendência da auditoria geral de permissões do Sistema.

## 7. Regra de preservação

Não mover, apagar, renomear, recriar ou migrar lojas LEGO existentes automaticamente. Qualquer
mudança futura de localização ou schema exige decisão explícita, backup consistente, plano de
migração e verificação de preservação dos IDs permanentes.

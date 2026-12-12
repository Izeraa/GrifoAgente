# Referência histórica — Modos DIF/LEGO e fundação AntHAT/Handoff/OctopusHAT

> **Natureza deste documento:** registro histórico consolidado a partir de documentação recebida em 12/12/2026. Parte do material descreve uma revisão anterior do Grifo Agent. Ele foi preservado porque registra decisões, contratos, responsabilidades e planos que não estavam reunidos na documentação atual.
>
> **Não é uma declaração automática do estado atual do código.** Quando uma afirmação histórica divergir da implementação atual, consulte primeiro [a auditoria de veracidade](../verdades/AUDITORIA-DIF-LEGO-ANTHAT-HANDOFF-OCTOPUSHAT.md) e depois os documentos atuais em `docs/verdades/`. Este arquivo não substitui os contratos atuais nem autoriza tratar funcionalidades planejadas como implementadas.

**Data de referência explícita no material:** 09/12/2026 para a fundação AntHAT/Handoff/OctopusHAT.  
**Origem:** ZIP documental fornecido pelo usuário em 12/12/2026.  
**Finalidade:** preservar conhecimento de uma versão anterior e facilitar a continuidade por outras IAs e colaboradores.

## 1. Arquivos históricos de origem

O material recebido continha oito documentos:

1. `MODOS-DIF-LEGO.md`
2. `_modelo-lego-v1+sql.txt`
3. `_modelo-lego-v1+regras.txt`
4. `_modelo-lego-v1+FUNCOES.txt`
5. `dif+sql.txt`
6. `dif+regras.txt`
7. `dif+FUNCOES.txt`
8. `FUNDACAO-MODULOS-ANTHAT-HANDOFF-OCTOPUSHAT.md`

Os três arquivos LEGO descreviam o modelo comum do schema v1. Os três arquivos DIF cumpriam a função equivalente de contrato de dados, regras e funções, embora o DIF não tenha banco SQLite próprio. Os dois documentos Markdown apresentavam a visão geral dos modos e a separação arquitetural dos módulos.

## 2. Princípio comum dos modos DIF e LEGO

A documentação histórica descreve uma divisão intencional de trabalho:

- **IA externa:** interpreta o objetivo, raciocina sobre o conteúdo e decide qual alteração deseja.
- **Grifo:** executa operações mecânicas, estruturadas e determinísticas.
- **Regra de segurança:** quando uma referência, hash, caminho ou condição não corresponde ao esperado, o Grifo deve recusar a operação em vez de adivinhar.

Os modos não pretendem substituir a capacidade de compreensão da IA. Eles oferecem mecanismos controlados para que uma IA externa trabalhe com arquivos ou blocos sem precisar reescrever cegamente todo o conteúdo.

## 3. Modo DIF — contrato histórico

### 3.1 Responsabilidade

O DIF foi concebido como motor de patches estruturados sobre arquivos de texto. Não possui banco SQLite próprio. Seu estado de trabalho é calculado a partir do arquivo atual, do mapa e do patch recebido.

O contrato histórico de entrada inclui:

- `path`: caminho do arquivo dentro da pasta autorizada;
- `file_hash`: hash do arquivo usado para construir o mapa;
- `ops`: lista de operações;
- `dry_run`: indica simulação sem gravação;
- `write`: indica se a operação solicitada pode gravar.

Cada operação usa uma destas variantes:

| Operação | Referência | Conteúdo |
|---|---|---|
| `insert_after` | `at: { n, hash }` | texto a inserir depois da unidade |
| `insert_before` | `at: { n, hash }` | texto a inserir antes da unidade |
| `replace` | `at: { n, hash }` | novo conteúdo da unidade |
| `delete` | `at: { n, hash }` | não se aplica |
| `insert_start` | início do arquivo | texto a inserir |
| `insert_end` | fim do arquivo | texto a inserir |

A referência `UnitRef` é composta por `n` (número da unidade) e `hash` (identificador curto do conteúdo da unidade).

### 3.2 Mapa e unidades

O mapa expõe:

- caminho;
- hash SHA-256 do arquivo;
- quantidade de linhas;
- lista de unidades;
- número, hash, rótulo, primeira linha e quantidade de linhas de cada unidade.

A divisão em unidades é heurística e independente da linguagem. A propriedade pretendida é ser sem perdas: concatenar as unidades recompõe o texto original. Isso não transforma a divisão em parser sintático e não garante que toda fronteira escolhida seja semanticamente ideal.

As referências de um patch valem para a numeração original do mapa. O motor não deve renumerar as unidades no meio da aplicação do mesmo patch.

### 3.3 Garantias e limites registrados historicamente

O material descreve:

- conferência do hash do arquivo e das unidades referenciadas;
- recusa de referências inexistentes ou hashes divergentes;
- recusa de conflitos, como substituir e apagar a mesma unidade;
- aplicação tudo-ou-nada;
- preservação byte a byte das unidades não mencionadas;
- preservação do espaçamento ao substituir uma unidade;
- preservação de CRLF e da ausência de quebra de linha final;
- simulação com `dry_run`;
- gravação atômica e backup antes de substituir o arquivo;
- limites históricos de 100 operações, 100.000 bytes por conteúdo e 200.000 bytes por arquivo.

O documento de regras também registrava que não havia histórico persistente próprio de patches, árvore DIF ou integração de patch diretamente sobre blocos LEGO. Essas ausências faziam parte do estado descrito naquela revisão, não de uma promessa de implementação futura automática.

### 3.4 Superfícies de acesso descritas

A documentação histórica cita as ferramentas `dif_map` e `dif_apply`, além das rotas:

- `GET /api/dif/map`
- `POST /api/dif/apply`

Também descreve a exposição das ferramentas apenas no modo de chat DIF.

## 4. Modo LEGO — contrato histórico

### 4.1 Responsabilidade

O LEGO transforma um arquivo de texto em uma sequência de blocos persistidos em SQLite. Cada bloco possui identidade própria e posição dentro da sequência.

A ideia central é separar identidade e ordenação:

- **ID:** identifica permanentemente o bloco;
- **posição:** indica sua localização atual na sequência e pode mudar;
- **conteúdo:** texto armazenado no bloco.

A IA solicita o mapa e recupera apenas os blocos necessários, em vez de receber obrigatoriamente o conteúdo inteiro da loja. O banco guarda e ordena os blocos; a interpretação do código continua sendo responsabilidade da IA externa.

### 4.2 Modelo físico histórico

O modelo v1 documentado no material contém:

- tabela `lego_blocks`: `id`, `position`, `content`, `created_at`, `updated_at`;
- tabela `lego_meta`: chave e valor;
- índice `idx_lego_blocks_position`;
- `PRAGMA user_version=1`.

O arquivo histórico de SQL fornecido contém uma cláusula `CHECK(position >= 0)`. **Essa cláusula não deve ser copiada como descrição do DDL atual sem conferência:** a auditoria do código atual identificou divergência entre esse SQL antigo e o DDL efetivamente usado pelo módulo.

### 4.3 Operações e funções descritas

A documentação enumera as operações:

- `import`: importa arquivo para uma loja;
- `insert`: cria bloco em posição indicada;
- `update`: altera conteúdo de um bloco;
- `move`: move um bloco sem trocar sua identidade;
- `delete`: remove bloco e ajusta a sequência;
- `export`: recompõe o arquivo.

As ferramentas históricas são `lego_map`, `lego_get` e `lego_edit`. As rotas documentadas são:

- `GET /api/lego`
- `GET /api/lego/{nome}/map`
- `GET /api/lego/{nome}/blocks/{id}`
- `POST /api/lego/{nome}/edit`

O material também registra que blocos novos/editados recebem quebra de linha final por padrão, com opção para preservar o texto literalmente.

### 4.4 Regras históricas e ressalvas atuais

A documentação recebida afirmava que `update` e `delete` exigiam hash do bloco visto no mapa. Essa afirmação é **histórica e divergente do código atual**: a implementação aceita a ausência do hash esperado e só faz a comparação quando o hash é fornecido. O prompt do modo também precisa ser coerente com o comportamento real.

Outras afirmações históricas sobre WAL, `busy_timeout`, `foreign_keys=ON`, validação de schema e ciclo de vida por workspace também foram comparadas com o código e estão detalhadas na auditoria atual. Não as trate como propriedades atuais sem conferir a implementação.

### 4.5 Preservação do arquivo

A intenção arquitetural registrada é que importar e exportar preserve o texto original, sem introduzir separadores artificiais. As posições devem formar uma sequência contínua e o ID deve permanecer estável quando um bloco é movido.

O material descreve lojas em `Database/lego/<nome>.sqlite`. O caminho e o ciclo de vida efetivos devem ser lidos no catálogo e em `src/storage/paths.rs`, não inferidos da documentação antiga.

## 5. Fundação AntHAT, Handoff e OctopusHAT — visão histórica

O documento datado de 09/12/2026 apresenta a separação de três responsabilidades independentes da identidade de qualquer modelo executor.

### 5.1 AntHAT — autoridade da missão

Arquivo histórico: `src/ant_hat.rs`.

Responsabilidade descrita: coordenar a missão pertencente ao Grifo e manter a autoridade sobre o ciclo de vida das tarefas.

Conceitos registrados:

- `MissionIntent`: objetivo, modo, escopo, não-objetivos, critérios de aceitação e verificações;
- `MissionStatus`: estados tipados;
- `MissionControl`: identidade da tarefa, proprietário e estado;
- validação de objetivo, limites e transições;
- persistência do estado da tarefa.

A decisão arquitetural é evitar duas autoridades concorrentes para o ciclo de vida da missão. O AntHAT coordena a missão; a montagem e serialização do contexto são delegadas ao Handoff.

### 5.2 Handoff — contrato canônico de transferência

Arquivo histórico: `src/handoff.rs`.

Responsabilidade descrita: transformar o contexto reunido em snapshots canônicos e independentes do executor.

O contrato histórico inclui:

- identificador de formato `grifo.handoff`;
- versão própria do schema;
- missão com proprietário Grifo;
- executor anterior como metadado opcional;
- progresso, itens concluídos, pendências e bloqueios;
- evidências com origem e indicação de verificação;
- referências de artefatos e hashes;
- referências de contexto;
- validação estrutural mínima.

A documentação descreve persistência de versões na tabela `work_task_handoffs`, dentro do banco existente `work_tasks.sqlite3`. O contador de versão da linha é independente da versão do schema JSON.

O princípio registrado é que o campo textual `packet` não deve ser copiado para o contrato canônico. A projeção textual é neutra e não deve conter instruções específicas de um fornecedor ou modelo.

**Limite importante para uso atual:** snapshot de contexto de missão não é sinônimo de cópia imutável do conteúdo de um arquivo. Referências e hashes de artefatos não significam, por si só, que os bytes do artefato foram capturados e preservados.

### 5.3 OctopusHAT — conhecimento com proveniência

Arquivo histórico: `src/octopus_hat.rs`.

Responsabilidade descrita: organizar conhecimento proveniente de diferentes fontes sem apagar sua origem nem transformar documentação em fato observado.

O material enumera fontes tipadas, incluindo:

- Árvore e índices;
- símbolos;
- Git e histórico;
- tarefas e Sentinela;
- documentação de bancos;
- catálogo declarativo;
- schema e inspeção SQLite;
- entrada humana;
- declarações de executores;
- inferências do próprio Grifo.

Também descreve níveis de confiabilidade distintos, como informação documentada, observada, confirmada, histórica não revalidada, inferida e desconhecida.

A distinção semântica central é:

- **Documented:** uma fonte documental declara a informação;
- **Observed:** o Grifo observou diretamente o evento ou estado;
- **Confirmed:** uma fonte verificada sustenta explicitamente a afirmação;
- **HistoricalUnverified:** informação histórica ainda não revalidada;
- **Inferred:** conclusão inferida;
- **Unknown:** informação desconhecida.

Uma regra escrita em TXT não deve ser promovida automaticamente a observação ou confirmação.

O documento histórico registra limites para pacotes em memória e declara que OctopusHAT não cria outro banco de conhecimento. A intenção é consultar fontes existentes, manter referências e evitar duplicação de dados.

## 6. Limites de integração registrados no documento de 09/12/2026

O material afirmava que:

- os três módulos estavam registrados em `src/main.rs`;
- não foram adicionadas dependências nem criadas tabelas/bancos nessa etapa;
- AntHAT já entregava contexto ao Handoff;
- Handoff já persistia e listava snapshots;
- integração com OctopusHAT, adaptadores específicos por executor e retomada de versão ainda estavam pendentes.

As próximas conexões propostas eram:

1. manter AntHAT como autoridade do ciclo de vida da missão;
2. manter Handoff como formato canônico e histórico versionado de contexto;
3. ensinar OctopusHAT a localizar e interpretar documentos de bancos, classificando-os como `Documented`;
4. comparar documentação com catálogo, schema e inspeções reais em modo somente leitura;
5. reunir conhecimento de Árvore, índices, Git, histórico e Sentinela sem promover inferências ou dados históricos a fatos confirmados;
6. criar adaptadores por executor e leitura/retomada de versões a partir do contrato canônico.

Esses itens são o plano registrado naquela revisão. Para saber quais foram concluídos depois, consulte a auditoria e o código atual.

## 7. Princípios arquiteturais que vale preservar

Mesmo sendo material de uma versão anterior, os documentos registram princípios úteis para a continuidade do Grifo:

1. **A missão pertence ao Grifo; o executor é substituível.**
2. **O conhecimento mantém proveniência.** Toda afirmação deve carregar sua origem e seu nível de confiabilidade.
3. **Documentação não é observação.** Uma declaração em arquivo não prova que o comportamento continua ativo.
4. **A IA decide; o Grifo executa operações mecânicas verificáveis.**
5. **DIF e LEGO têm responsabilidades distintas.** Uma integração entre eles exige contrato e implementação explícitos.
6. **Snapshots de contexto não devem ser confundidos com versionamento de conteúdo de arquivos.**
7. **Não duplicar fontes de verdade.** Adaptadores devem consultar dados existentes e preservar referências, em vez de criar cópias concorrentes sem necessidade.

## 8. Relação com a documentação atual

Este registro histórico deve ser lido em conjunto com:

- [Auditoria de veracidade DIF, LEGO, AntHAT, Handoff e OctopusHAT](../verdades/AUDITORIA-DIF-LEGO-ANTHAT-HANDOFF-OCTOPUSHAT.md) — confronto entre afirmações documentais e implementação encontrada;
- [Verdades do Modo DIF e LEGO](../verdades/MODOS-DIF-LEGO.md) — estado atual documentado dos modos;
- [Documentação de bancos](../verdades/Database/) — contratos atuais dos bancos, quando existentes.

**Regra de precedência:** para comportamento atual, prevalecem código e testes atuais; para o desenho histórico e decisões registradas nesta revisão anterior, este documento preserva o conteúdo de referência; para divergências já investigadas, prevalece a auditoria atual até que uma nova verificação seja feita.

## 9. Nota de manutenção

Ao evoluir qualquer um desses módulos:

- não apagar este registro apenas porque a implementação mudou;
- não copiar regras antigas para documentos de verdades atuais sem validar o código;
- registrar mudanças de responsabilidade e de contrato;
- manter explícita a diferença entre implementado, testado, observado, planejado e histórico;
- atualizar a auditoria quando uma divergência for corrigida ou quando uma integração passar a existir.

Este documento existe para que uma IA futura consiga entender não apenas o que o Grifo faz hoje, mas também quais decisões e intenções arquiteturais já foram registradas e por que elas importam.

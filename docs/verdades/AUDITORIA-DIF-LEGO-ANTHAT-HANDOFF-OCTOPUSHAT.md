# Auditoria de veracidade — DIF, LEGO, AntHAT, Handoff e OctopusHAT

**Data da auditoria:** 12/12/2026  
**Base examinada:** repositório `Izeraa/GrifoAgente`, commit de referência `086fdfc4fc5d6fb6a58d781cbd31381f84c3c5c6`.  
**Materiais comparados:** ZIP documental enviado em 12/12/2026 (oito arquivos) e código/documentação disponíveis no branch padrão durante a auditoria.

## 1. Escopo e método

Esta auditoria compara afirmações dos documentos com o código Rust e com a documentação versionada no repositório. Foram examinados, entre outros:

- `src/modes/{units,dif,lego,fileio,tools,routes,mod}.rs`;
- `src/ant_hat.rs`, `src/handoff.rs`, `src/octopus_hat.rs`;
- `src/octopus_hat/database_docs.rs` e `database_inspection.rs`;
- `src/main.rs`, `src/server.rs`, `src/storage/catalog.rs` e `src/storage/paths.rs`;
- `docs/verdades/MODOS-DIF-LEGO.md` e o trio de referência LEGO no repositório.

**Critérios:**

- **Confirmado no código:** a implementação correspondente foi localizada.
- **Confirmado por teste existente:** há teste que cobre o comportamento; isso, isoladamente, não prova que o teste foi executado nesta auditoria.
- **CI aprovado:** o GitHub Actions executou a etapa indicada e terminou com sucesso.
- **Parcial/divergente:** a afirmação só é verdadeira com ressalvas, está desatualizada ou contradiz o código.
- **Não implementado/não localizado:** não foi encontrada a integração ou operação descrita no escopo examinado.

A CI do commit de referência foi consultada: execução **#256** (run ID `48980489526`) terminou com sucesso. O job incluiu validação da documentação SQLite, verificação de formatação, compilação e testes. Isso confirma o resultado daquela execução, mas não torna automaticamente verdadeiras todas as frases dos documentos nem substitui a inspeção de bancos locais reais.

Esta é uma auditoria estática do repositório e da CI. Não foram abertos os bancos de dados locais do usuário, nem foi feita validação manual da interface em navegador.

## 2. Modo DIF

### Confirmado

- DIF não possui banco SQLite próprio. O módulo trabalha com arquivos e estruturas em memória.
- A IA externa propõe o patch; o Grifo aplica operações determinísticas.
- O mapa contém hash do arquivo e unidades numeradas com hash de conteúdo.
- As referências às unidades usam a numeração original do mapa.
- As operações implementadas são `insert_after`, `insert_before`, `replace`, `delete`, `insert_start` e `insert_end`.
- O motor recusa referências incompatíveis e conflitos, monta a alteração antes de gravar e oferece simulação por `dry_run`.
- A gravação real passa por `fileio`, que fornece gravação atômica e backup.
- As ferramentas DIF são expostas no modo DIF; há rotas HTTP próprias.
- O DIF não mantém histórico persistente próprio de patches aplicados, recusados ou pendentes.
- DIF e LEGO continuam independentes: não foi localizada aplicação de patch DIF diretamente sobre blocos LEGO.

### Ressalvas

- A divisão em unidades é heurística, não um parser de Rust, C, JavaScript ou outras linguagens. A propriedade sem perdas garante que concatenar as unidades recompõe o texto, não que cada fronteira seja semanticamente correta.
- A existência de testes no código não equivale à execução manual de cada cenário. A CI #256 passou no conjunto de testes do commit consultado.
- A permissão de escrita das rotas HTTP DIF inclui o campo `write` recebido no corpo da requisição. Isso não deve ser descrito como uma autorização independente imposta pelo servidor. A ferramenta do chat, por outro lado, recebe a permissão do executor.

## 3. Modo LEGO

### Confirmado

- Cada loja é um arquivo SQLite em `Database/lego/<nome>.sqlite`.
- O schema v1 contém `lego_blocks` e `lego_meta`; o índice `idx_lego_blocks_position` ordena os blocos.
- O ID do bloco é permanente; a posição é mutável e as operações Rust mantêm a sequência.
- A importação usa a divisão sem perdas compartilhada com DIF; a exportação concatena os blocos sem inserir separadores.
- O código atual confere, ao abrir uma loja com `user_version=1`, a presença das colunas obrigatórias de `lego_blocks` e `lego_meta` e do índice `idx_lego_blocks_position`. Não executa DDL corretivo nessa abertura.
- O código recusa versões/esquemas desconhecidos em vez de migrá-los automaticamente.
- `MAX_BLOCK_BYTES=200_000` e `MAX_BLOCKS=5_000`.
- A ferramenta `lego_edit` só é incluída no conjunto de ferramentas do chat quando a escrita do executor está habilitada. A função central `run_action` também exige `write`.

### Divergências encontradas nos documentos

1. **Hash obrigatório em update/delete — afirmação falsa.**  
   `Store::check_hash` só compara o hash quando um valor é fornecido. `run_action` passa `params["hash"].as_str()`, que pode ser `None`. Portanto, sem hash, update/delete podem prosseguir sem proteção otimista. O nome do teste `update_and_delete_require_matching_hash` não altera esse contrato: o código da função é a fonte determinante.

2. **Prompt do modo LEGO contradiz o código.**  
   Em `src/modes/mod.rs`, o texto de instrução diz que update/delete exigem hash. Isso deve ser corrigido para dizer que o hash é opcional, mas recomendado; quando enviado, precisa corresponder ao bloco visto no mapa.

3. **PRAGMAs de conexão atribuídos ao LEGO — não encontrados.**  
   O ZIP afirma que LEGO configura `foreign_keys=ON`, `busy_timeout=5s` e `journal_mode=WAL`. A abertura atual em `Store::open_at` usa `Connection::open` e chama a inicialização do schema; não localizei essas configurações no módulo LEGO. Não documentar esses PRAGMAs como ativos sem uma implementação explícita.

4. **DDL com `CHECK(position >= 0)` — não corresponde ao código atual.**  
   O `SCHEMA_SQL` em `src/modes/lego.rs` declara `position INTEGER NOT NULL`, sem essa cláusula CHECK. O arquivo SQL do ZIP contém a cláusula e, portanto, não representa fielmente o DDL que o código atual cria.

5. **Documentação canônica LEGO desatualizada.**  
   O arquivo versionado `docs/verdades/Database/lego/_modelo-lego-v1+regras.txt` ainda diz que bancos v1 não passam por `validate_schema` e que a conexão não faz validação estrutural. Isso contradiz o código atual e a descrição atualizada em `docs/verdades/MODOS-DIF-LEGO.md`, que já registra a validação mínima de colunas e índice. O trio precisa ser regenerado/reconciliado.

6. **Ciclo de vida por workspace — afirmação desatualizada.**  
   O ZIP e o trio antigo classificam LEGO como `PerWorkspace`. O catálogo atual declara `Lifecycle::Active` e o caminho implementado é global sob `data_dir()/lego/<nome>.sqlite`. Isso não implementa isolamento físico por workspace.

7. **A validação do schema é mínima, não uma auditoria completa.**  
   O código confere nomes de colunas e presença do índice. Não confere todos os tipos, nulabilidade, defaults, PKs, constraints, integridade de dados ou equivalência integral ao DDL. Não descrever isso como validação completa do banco.

## 4. AntHAT

### Confirmado

- `ant_hat.rs` contém os tipos de intenção da missão, estados tipados, regras de transição e persistência de tarefas.
- O banco `work_tasks.sqlite3` contém `work_tasks`, `work_task_status_history` e `work_task_handoffs`.
- O módulo AntHAT é registrado no startup e inicializa seu banco.
- Os modos de chat DIF e LEGO são normalizados para `free` no contrato de tarefas `guided|free`.
- O módulo Handoff está separado e é responsável pelo formato canônico dos snapshots; isso não transfere a propriedade do ciclo de vida da missão para o executor.

### Ressalva

A autoridade do AntHAT sobre o ciclo de vida é uma responsabilidade de arquitetura e de código do módulo. Não se deve inferir, apenas pelo nome ou pelo registro do módulo, que todos os fluxos de interface ou integrações futuras estejam completos.

## 5. Handoff

### Confirmado

- Existe o formato canônico `grifo.handoff`, com `schema_version` próprio.
- Cada missão recebe versões sequenciais na tabela `work_task_handoffs`; o número `version` da linha é independente de `schema_version` no JSON.
- O módulo grava snapshots em transação e oferece leitura de uma versão exata, listagem e projeção para JSON/texto/messages.
- O snapshot preserva identidade da missão como pertencente ao Grifo, executor anterior opcional, decisões, evidências, contexto e referências de artefatos.
- A estrutura de artefato guarda metadados como caminho, hashes antes/depois, estado, operação, validação e tamanho.

### Limites que precisam ficar explícitos

1. **Referência de artefato não é snapshot do conteúdo do artefato.**  
   `ArtifactReference` guarda caminho e metadados/hashes opcionais; não armazena os bytes do arquivo nem cria uma versão imutável do conteúdo do arquivo.

2. **Integridade SHA-256 do snapshot (schema v2).**  
   O Handoff calcula SHA-256 sobre os bytes UTF-8 do JSON serializado, persiste o digest em `snapshot_sha256` e confere o valor antes da desserialização na leitura canônica. A listagem também informa `integrity: valid|mismatch`. A migração v1→v2 preenche os hashes dos registros existentes sem reescrever `snapshot_json`. Como os registros v1 não tinham digest anterior, a migração não consegue detectar alterações que já tivessem ocorrido antes dela. SHA-256 sem chave/assinatura compara integridade, mas não autentica a autoria nem resiste a alguém que consiga alterar simultaneamente JSON e hash.

3. **Proteção contra alteração/exclusão acidental.**  
   O schema v2 instala triggers SQLite que rejeitam UPDATE e DELETE em `work_task_handoffs`. Isso protege contra operações SQL comuns, mas não é inviolabilidade criptográfica: alguém com controle do banco ainda pode remover triggers ou substituir o arquivo. Como a tabela mantém FK com `ON DELETE CASCADE`, a proteção também impede apagar uma tarefa que tenha handoffs; essa retenção é deliberada e deve ser considerada por qualquer futura política de arquivamento/expurgo.

4. **Leitura de legado tem dois níveis.**  
   `list` consegue devolver o JSON armazenado como valor genérico. Já `get_version` desserializa para `HandoffSnapshot` e valida formato/schema; um JSON legado ou incompatível pode não ser recuperável por essa leitura canônica.

5. **Retomada completa e adaptadores por executor não devem ser declarados concluídos** sem evidência adicional. A projeção neutra existe; ela não prova integração completa com todos os executores.

## 6. OctopusHAT

### Confirmado

- `octopus_hat.rs` define itens de conhecimento, referências de proveniência, níveis de confiabilidade e validação de pacotes em memória.
- Existem adaptadores/módulos para documentação de bancos, inspeção de banco, símbolos, índices lógicos, árvores e histórico Git.
- Não há banco próprio do OctopusHAT.
- A distinção entre `Documented`, `Observed`, `Confirmed`, `HistoricalUnverified`, `Inferred` e `Unknown` existe no contrato de tipos. Documentação não é automaticamente promovida a observação.
- A integração ampla com as fontes e a montagem de um pacote completo de conhecimento continuam sendo trabalho pendente.

### Limitações concretas encontradas

1. **O adaptador de documentação não procura recursivamente.**  
   `database_docs.rs` procura exatamente `docs/verdades/Database/<database_key>+{sql,regras,FUNCOES}.txt`. Os documentos LEGO examinados estão em `docs/verdades/Database/lego/_modelo-lego-v1+...`; os documentos DIF são descritos pelo índice de modos em outra família/pasta. O adaptador atual não localiza automaticamente esses formatos aninhados/alternativos.

2. **A inspeção física não resolve lojas LEGO nomeadas.**  
   `database_inspection.rs` resolve o `file_name` literal do catálogo. A entrada LEGO usa o padrão `lego/<arquivo>.sqlite`; isso não equivale a enumerar as lojas reais `lego/<nome>.sqlite`. É necessário um adaptador específico que liste lojas e inspecione cada uma, ou uma seleção explícita de loja.

3. **O tipo `DatabaseSchema` não prova que exista um adaptador dedicado de schema.**  
   O enum aceita essa fonte, mas o adaptador de inspeção examinado registra o resultado como `DatabaseInspection`. Não afirmar que todos os tipos de fonte já têm integração funcional.

4. **Registro do módulo não é integração operacional.**  
   `main.rs` registra `mod octopus_hat`, mas a inspeção do startup e das rotas examinadas não mostrou inicialização própria, endpoint ou orquestração automática do OctopusHAT. Os adaptadores são fundação disponível para uso futuro, não prova de integração end-to-end.

## 7. Implicações para a futura revisão de artefatos da Colmeia

Não reutilizar Handoff como se já fosse um versionador universal de arquivos.

O que pode ser aproveitado:
- identidade da missão e relação com o executor;
- convenção de proveniência e confiabilidade do OctopusHAT;
- referências de artefatos e hashes quando já disponíveis;
- histórico versionado de snapshots de contexto da missão.

O que ainda falta para revisão de artefatos:
- captura persistente do conteúdo exato (ou referência imutável verificável) de cada versão;
- hash calculado e validado no momento da captura;
- identidade da versão revisada ligada ao pedido e à resposta;
- política de retenção e proteção contra alteração retroativa;
- distinção entre metadado declarado, arquivo observado e conteúdo efetivamente capturado;
- integração explícita com os fluxos de revisão da Colmeia.

A revisão de um artefato deve apontar para uma versão concreta. Uma referência de caminho que continua apontando para um arquivo mutável não satisfaz esse requisito.

## 8. Correções documentais recomendadas

1. Regenerar/reconciliar o trio LEGO com o DDL e a inicialização atuais.
2. Corrigir a instrução de prompt LEGO para hash opcional/recomendado em update/delete.
3. Remover do contrato LEGO as afirmações de WAL, busy timeout, foreign keys e CHECK(position), salvo se forem implementadas e testadas deliberadamente.
4. Corrigir o ciclo de vida LEGO para refletir o catálogo atual e explicar que as lojas ficam em diretório global, sem isolamento por workspace.
5. Documentar Handoff como histórico versionado de snapshots de contexto, não como armazenamento de conteúdo de arquivos.
6. Documentar a limitação atual dos adaptadores OctopusHAT para caminhos de documentação e lojas LEGO.
7. Manter DIF e LEGO independentes até existir contrato, implementação e testes explícitos de integração.

## 9. Conclusão

A arquitetura geral descrita no documento de fundação é, em grande parte, compatível com o código: AntHAT administra missões, Handoff persiste snapshots versionados e OctopusHAT fornece contratos/adaptadores de conhecimento ainda não integrados de ponta a ponta.

Entretanto, os documentos LEGO recebidos contêm afirmações incorretas ou desatualizadas sobre hashes obrigatórios, PRAGMAs SQLite, DDL, ciclo de vida por workspace e validação do schema. O trio LEGO já versionado no repositório também está desatualizado em pontos importantes. Handoff tem versões de contexto, mas não captura o conteúdo de artefatos; OctopusHAT ainda não consegue localizar/inspecionar automaticamente as lojas LEGO reais com o adaptador genérico atual.

**Decisão recomendada:** antes de implementar versionamento de artefatos na Colmeia, corrigir a documentação e definir o contrato específico de captura/versionamento. Não criar a implementação assumindo que Handoff ou OctopusHAT já fornecem essa capacidade completa.

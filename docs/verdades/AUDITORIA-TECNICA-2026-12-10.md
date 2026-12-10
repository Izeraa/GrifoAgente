# Grifo Agent — Auditoria técnica e registro de pendências

**Data:** 10/12/2026  
**Branch analisada:** `main`  
**Commit de referência:** `c1bf94b42b02fc50f54889119d3879356c9b6c7c`  
**Escopo:** registro documental dos achados da auditoria. **Nenhum código foi alterado nesta etapa. Nenhum banco foi movido, migrado, apagado ou reparado.**

> Este documento registra problemas e diferenças identificados na auditoria de referência. Não é uma garantia de que todos os defeitos possíveis do repositório foram encontrados. Antes de qualquer correção, confira novamente o HEAD e reproduza o achado no código atual.

## 1. Resumo executivo

O Grifo já possui uma base funcional ampla: ferramentas de workspace, separação inicial entre Sistema e Inteligências, provedores, árvores e índices, Git read-only, símbolos, tarefas, Handoff persistido, Sentinela, OctopusHAT, DIF, LEGO e Scheduler.

O risco mais importante encontrado não é a ausência de toda essa infraestrutura, mas a **falta de alinhamento entre decisões arquiteturais, caminhos efetivamente usados pelo código e documentação histórica**. Também existem responsabilidades de banco que ainda apontam para um banco legado, integrações incompletas e limites de autorização/auditoria que precisam ser centralizados.

### Estado da validação na referência

Na auditoria, o GitHub Actions associado ao commit de referência apresentou conclusão bem-sucedida: `cargo fmt --all -- --check`, `cargo check --all-targets` e `cargo test --all-targets`; 193 testes passaram.

Isso comprova as verificações automatizadas daquela execução. **Não comprova** teste manual da interface, uso com provedor real, inferência local, migração de dados ou funcionamento ponta a ponta de todos os fluxos.

Execução observada: https://github.com/Izeraa/GrifoAgente/actions/runs/48630638612

---

## 2. Achados prioritários — P1

### P1.1 — A decisão de armazenamento por projeto ainda não está aplicada nos caminhos do código

**Decisão arquitetural aprovada:**

- Dados internos gerais do Grifo permanecem na área de dados do programa, em `Database/`.
- Bancos estruturais específicos do projeto selecionado devem ficar em `<raiz-do-projeto>/GrifoAgenteProjeto/ArquivosSqlite/`.
- O histórico fica fora da raiz do projeto, em `~/Documentos/GrifoAgenteDocumentos/<projeto>/`.
- A pasta `docs/` do projeto continua pertencendo ao próprio projeto.
- Não realizar migração automática nem mover/apagar bancos existentes sem plano explícito, backup e verificação.

**Estado observado no código:**

- `src/storage/paths.rs` ainda resolve dados por `data_dir()` com padrão `Database/`; `trees_dir()` aponta para `Database/trees/`; `lego_dir()` aponta para `Database/lego/`.
- Não foi encontrado um resolvedor implementado para `GrifoAgenteProjeto/ArquivosSqlite/`.
- `src/history_memory.rs` ainda constrói o histórico sob o sufixo `GrifoAgente`, e não `GrifoAgenteDocumentos`.
- A função considera `XDG_DOCUMENTS_DIR` quando absoluto; caso contrário, usa `$HOME/Documentos`. O nome final do diretório-base ainda é o antigo.
- `src/ant_hat.rs` mantém uma localização de auditoria textual antiga: `Documentos/GrifoAgente/<projeto>/Contextos/Contextos_Enviados`.
- `src/server.rs` arquiva conversas por meio de `history_memory::archive_conversation`, portanto o fluxo de histórico continua alcançando a implementação antiga.
- A árvore continua armazenada sob `Database/trees/`, e as lojas LEGO sob `Database/lego/`, em vez da pasta estrutural do projeto definida na decisão.

**Risco adicional:** o histórico é separado pelo nome final do workspace sanitizado. Dois projetos diferentes com o mesmo nome podem acabar compartilhando o mesmo diretório de histórico. A implementação futura deve decidir uma identidade estável de projeto, sem inventar agora um formato ou migrar diretórios automaticamente.

**Arquivos para revisão:**
- `src/storage/paths.rs`
- `src/history_memory.rs`
- `src/ant_hat.rs`
- `src/server.rs`
- `docs/verdades/ARCHITECTURE.md`

**Ação futura:** desenhar um resolvedor central de caminhos e mapear cada consumidor antes de alterar qualquer caminho. Planejar migração separadamente, com backup, detecção de colisões, preservação dos bancos e confirmação explícita.

### P1.2 — `grifo.sqlite3` está classificado como legado/quarentena, mas ainda recebe uso ativo

O catálogo de armazenamento classifica `grifo.sqlite3` como legado/em quarentena, fora do runtime ativo. Apesar disso:

- `src/intelligence/orchestrator.rs` ainda abre esse banco para persistir `orchestration_settings`.
- `src/intelligence/providers/catalog.rs` ainda abre esse banco para persistir `provider_models`.
- O mesmo módulo consulta `provider_connections` nessa conexão, embora essa tabela pertença ao banco `providers.sqlite3`.
- Em uma instalação limpa, a consulta de `provider_connections` nesse banco pode falhar porque a tabela esperada não está nele.
- `paths::inventory_for()` não inclui `Database/grifo.sqlite3` como banco ativo; portanto, dados ainda escritos nele podem ficar fora do inventário/backup normal.

O problema também aparece registrado em `docs/verdades/Database/ACHADOS-E-METODO.txt`, mas precisa ser tratado como pendência de runtime, não apenas como nota documental.

**Arquivos para revisão:**
- `src/intelligence/orchestrator.rs`
- `src/intelligence/providers/catalog.rs`
- `src/storage/paths.rs`
- `src/storage/catalog.rs`
- `docs/verdades/Database/ACHADOS-E-METODO.txt`

**Ação futura:** inspecionar schema e dados reais; identificar quais tabelas e registros ainda são necessários; fazer backup; transferir cada responsabilidade para o banco correto; ajustar catálogo/inventário e criar testes de instalação limpa e de descoberta de modelos. Não apagar `grifo.sqlite3` antes de confirmar que nenhum dado necessário permanece nele.

### P1.3 — Documentação central contém afirmações contraditórias ou antigas

Foram identificadas divergências entre documentos:

- `docs/AI-HANDOFF.md` contém trechos que dizem que ainda não existe contrato canônico de Handoff versionado e persistido. O código observado já possui contrato `grifo.handoff` versionado e snapshots persistidos em `work_task_handoffs`.
- Em outras partes, o próprio Handoff descreve a persistência, criando contradição dentro do mesmo documento.
- O mesmo arquivo contém mapas antigos de caminhos e módulos, como referências a `GrifoAgente/trees`, `projects.sqlite3`, `grifo.sqlite3` e módulos que já não refletem a organização atual.
- `docs/verdades/Database/README.txt` afirma que todo banco ativo fica em `Database/` e que árvores ficam em `Database/trees/`. Isso conflita com a decisão arquitetural atual de manter bancos estruturais dentro de `GrifoAgenteProjeto/ArquivosSqlite/`.
- O README afirma que `cargo test` e `scripts/gerar-verdades-database.py --check` garantem a documentação de todos os bancos, mas o workflow CI observado não executa esse script.
- `docs/verdades/MODOS-DIF-LEGO.md` ainda descreve as lojas LEGO em `Database/lego/` e afirma um registro por workspace no catálogo/inventário; isso precisa ser reavaliado junto da decisão de armazenamento.
- Há descrições antigas de Task Intelligence, Orquestrador e provedores no Handoff que não correspondem ao estado observado mais recente.

**Arquivos para revisão:**
- `docs/AI-HANDOFF.md`
- `docs/verdades/ARCHITECTURE.md`
- `docs/verdades/IMPLEMENTATION_STATUS.md`
- `docs/verdades/Database/README.txt`
- `docs/verdades/MODOS-DIF-LEGO.md`
- `docs/verdades/Database/ACHADOS-E-METODO.txt`

**Ação futura:** estabelecer uma hierarquia documental clara:
1. decisão/arquitetura desejada;
2. estado real implementado e validado;
3. limitações e pendências;
4. histórico de decisões e entregas.

Não apagar registros históricos úteis. Marcar explicitamente o que está superado e apontar para a decisão atual.

---

## 3. Pendências arquiteturais e de integração — P2

### P2.1 — Ainda falta uma política central de permissões do Sistema

O módulo `SystemConfig` gerencia a pasta autorizada e o filesystem possui proteções importantes: canonicalização, bloqueio de traversal e de symlinks que escapem da raiz, limites de leitura e cancelamento.

Entretanto, na referência auditada não existia um contrato central como `src/system/permissions.rs` que autorize cada operação por política única. A permissão de escrita aparece como parâmetro/controle em ferramentas e APIs (por exemplo, `write: true`), em vez de ser sempre decidida por uma política central do Sistema.

**Importante:** isso não significa que o servidor esteja totalmente desprotegido. O servidor observado estava vinculado ao loopback e possuía verificações de Host/Origin; o filesystem também aplicava limites de caminho. O achado é a ausência de uma política central e consistente por ação.

**Ação futura:** definir autorização central para leitura, escrita, Git, banco de dados e operações destrutivas; integrar ferramentas e rotas a esse contrato. Fazer isso antes de expor APIs remotamente ou confiar em clientes não confiáveis.

### P2.2 — Orquestrador atual faz seleção/fallback, não colaboração multi-IA completa

O módulo `src/intelligence/orchestrator.rs` é, na referência, principalmente persistência de seleção/configuração. O runtime tenta a conexão principal e alternativas disponíveis, mas escolhe um executor por vez para a geração.

Isso é fallback entre provedores, não colaboração multiagente na mesma missão.

Ainda faltam, para o objetivo de colaboração multi-IA:
- decomposição de missão em partes;
- delegação de subtarefas;
- dependências e ordem de execução;
- troca estruturada de resultados e evidências;
- avaliação cruzada;
- tratamento e resolução de divergências.

Não classificar o fallback existente como inexistente ou defeituoso: ele é uma capacidade diferente e já tem utilidade. O gap é em relação ao Orquestrador colaborativo planejado.

### P2.3 — Scheduler tem infraestrutura, mas poucos trabalhos conectados

`src/core/scheduler.rs` já possui filas, workers, classes de recursos e persistência. Na inicialização observada, o handler registrado era `workspace.inventory`.

Portanto, o Scheduler existe, mas ainda não coordena uma variedade ampla de trabalhos do Grifo.

Manter as responsabilidades distintas:
- AntHAT organiza a missão e seu ciclo de vida;
- Scheduler executa jobs em segundo plano;
- Orquestrador coordena inteligências;
- Sentinela observa e audita ações mediadas;
- OctopusHAT organiza e recupera conhecimento.

### P2.4 — OctopusHAT ainda não é a camada unificada de recuperação de contexto

OctopusHAT já possui contratos e adaptadores iniciais para fontes como documentação, árvores, índices, Git e símbolos. Porém, na referência auditada, o AntHAT ainda recuperava fontes por lógica própria; não havia integração completa em um `KnowledgeBundle` unificado com proveniência e confiança.

**Ação futura:** definir contrato de pacote de conhecimento com origem, evidência, confiança, escopo e limites; conectar recuperação do AntHAT a esse contrato sem duplicar indexação nem fazer o modelo inventar relações.

### P2.5 — Sentinela não observa universalmente todas as operações

Sentinela audita operações mediadas pelo runner, registrando missões, eventos e evidências como hashes. Isso é valioso, mas não equivale a auditar todas as operações do Sistema.

Rotas diretas e operações executadas por caminhos fora do runner podem não aparecer no diário. Portanto, não afirmar que a Sentinela possui auditoria universal do Grifo.

**Ação futura:** integrar auditoria aos pontos centrais de execução/autorização do Sistema e definir quais operações devem gerar eventos, com minimização de dados sensíveis.

### P2.6 — Database Intelligence e CI não estão alinhados

- `scripts/gerar-verdades-database.py` ainda contém referências a módulos antigos, incluindo `src/task_intelligence.rs` e `src/knowledge.rs`, enquanto o código atual observado usa `ant_hat.rs` e `octopus_hat.rs`.
- O workflow `.github/workflows/rust-validation.yml` observado não executa `scripts/gerar-verdades-database.py --check`.
- Assim, a afirmação de que o CI garante a atualização dos três documentos de cada banco não corresponde ao workflow auditado.

**Ação futura:** atualizar o gerador após confirmar o inventário real e adicionar sua verificação ao CI. Não gerar ou sobrescrever documentos de banco sem validar os caminhos, schemas e funções atuais.

---

## 4. Higiene e rastreabilidade do repositório — P2/P3

### 4.1 — Bancos SQLite já rastreados pelo Git

Dez arquivos SQLite apareciam versionados em `Database/`, embora o `.gitignore` tente ignorar `/Database/*.sqlite*`.

O `.gitignore` não remove arquivos que já estão rastreados. Não se deve removê-los automaticamente: primeiro é necessário identificar se são fixtures, bancos de demonstração, dados de desenvolvimento ou arquivos necessários para inicialização/testes.

### 4.2 — Arquivo `grifo-git` na raiz

Foi observado um arquivo de aproximadamente 11,7 MB chamado `grifo-git` na raiz. Sua finalidade não foi confirmada e não foi encontrada referência clara no código/documentação revisados.

Investigar tipo, origem, conteúdo e uso antes de qualquer decisão. Não apagar apenas por parecer artefato.

### 4.3 — Licença do repositório

Na referência auditada, o GitHub não declarava uma licença e não havia arquivo `LICENSE`, embora já existisse intenção de adotar uma licença permissiva MIT/BSD-like.

A decisão ainda precisa ser tomada e formalizada pelo mantenedor. Não inserir uma licença sem aprovação explícita do texto e das consequências.

### 4.4 — Módulos extensos

`src/server.rs` tinha aproximadamente 2.500 linhas e `src/intelligence/single.rs` aproximadamente 1.700 linhas.

Isso não é por si só um bug. É um ponto de manutenção: futuras extrações devem ocorrer gradualmente, preservando contratos e testes, sem uma refatoração ampla motivada apenas pelo tamanho.

---

## 5. Capacidades já observadas — não confundir com pendências

Os seguintes fundamentos foram identificados no código da referência e não devem ser descritos como ausentes:

- Filesystem do Sistema com resolução dentro da pasta autorizada, bloqueio de traversal e symlinks escapando da raiz, leitura textual em streaming, limites e cancelamento.
- Separação inicial entre configuração do Sistema e camada de Inteligências, com teste arquitetural impedindo imports de Inteligências/servidor pelo módulo `system/`.
- Single IA com ferramentas do Sistema e runtime de provedores.
- Catálogo/configuração de provedores e credenciais separadas do banco.
- Fallback entre conexões elegíveis.
- Árvore persistida em SQLite, índices lógicos §, símbolos Rust e análise lexical de impacto.
- Git read-only e sincronização de metadados.
- AntHAT com tarefas, estados, contexto inicial e continuidade.
- Handoff com contrato `grifo.handoff` versionado e snapshots persistidos em `work_task_handoffs`.
- Sentinela com diário de operações mediadas pelo runner, hashes e continuidade.
- OctopusHAT com contratos/adaptadores iniciais de conhecimento.
- DIF com operações condicionadas a hashes e verificação de conflitos.
- LEGO com blocos de IDs permanentes, importação/exportação e preservação byte a byte.
- Scheduler com filas, workers, classes de recursos e persistência.

Essas capacidades também possuem limites descritos nas seções anteriores. Código presente, compilação, testes unitários, CI, teste HTTP e teste manual com provedor real são níveis diferentes de evidência.

---

## 6. Ordem recomendada para uma futura correção

Esta ordem é uma proposta de trabalho, não autorização para executar agora:

1. **Armazenamento:** desenhar e implementar o resolvedor central de caminhos, incluindo detecção de colisões e plano de migração com backup.
2. **Banco legado:** auditar `grifo.sqlite3`, transferir responsabilidades para os bancos corretos e corrigir inventário/backup.
3. **Permissões:** criar o contrato central de autorização do Sistema e integrá-lo a ferramentas e rotas.
4. **Documentação:** alinhar Handoff, Database README, Architecture, Implementation Status e documentação DIF/LEGO.
5. **Conhecimento e auditoria:** integrar OctopusHAT ao fluxo de contexto e ampliar os pontos de auditoria da Sentinela.
6. **Scheduler:** conectar novos tipos de trabalho de forma gradual.
7. **Orquestração:** evoluir de fallback de provedor para colaboração multi-IA somente depois de estabilizar contratos, permissões, armazenamento e evidências.
8. **CI:** executar o verificador Database Intelligence e manter os documentos gerados alinhados ao código.
9. **Higiene:** investigar bancos versionados, `grifo-git` e formalizar a licença com decisão do mantenedor.

## 7. Regras obrigatórias para quem continuar o trabalho

1. Confira o HEAD atual da `main`; esta auditoria é uma fotografia do commit de referência, não uma garantia sobre commits posteriores.
2. Reproduza o achado antes de corrigi-lo.
3. Não confunda arquitetura aprovada com implementação concluída.
4. Não migre, mova, apague, recrie ou sobrescreva bancos silenciosamente.
5. Antes de alterar armazenamento, inventarie bancos, tabelas, caminhos, consumidores e backups.
6. Preserve dados antigos até confirmar sua finalidade e a conclusão de uma migração validada.
7. Prefira correções pequenas, com testes direcionados e commits claros.
8. Registre separadamente o que foi implementado, compilado, testado automaticamente e validado manualmente.
9. Não declare colaboração multi-IA, auditoria universal ou recuperação unificada de conhecimento antes de integrar e validar os fluxos correspondentes.
10. O mantenedor decide prioridades e mudanças de produto; uma IA colaboradora não deve alterar objetivos silenciosamente.

---

**Conclusão:** o Grifo já tem muitas peças importantes. O trabalho seguinte é conectar essas peças sob contratos coerentes, alinhar os caminhos reais com as decisões e tornar as evidências confiáveis. Esta etapa apenas registra o mapa de problemas; nenhuma correção de código ou migração foi executada.
